//! The adb protocol (AOSP adb/protocol.txt) on a device's Wireless debugging port: CNXN,
//! then STLS and TLS 1.3 with the paired key, then streams (OPEN, WRTE, OKAY, CLSE) for
//! the commands run on the device.

use crate::{Error, Key};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const CNXN: u32 = 0x4e58_4e43;
const STLS: u32 = 0x534c_5453;
const AUTH: u32 = 0x4854_5541;
const OPEN: u32 = 0x4e45_504f;
const OKAY: u32 = 0x5941_4b4f;
const WRTE: u32 = 0x4554_5257;
const CLSE: u32 = 0x4553_4c43;

const VERSION: u32 = 0x0100_0001;
const STLS_VERSION: u32 = 0x0100_0000;
const MAX_DATA: u32 = 256 * 1024;

enum Stream {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Stream::Plain(s) => s.read(buf),
            Stream::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Stream::Plain(s) => s.write(buf),
            Stream::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Stream::Plain(s) => s.flush(),
            Stream::Tls(s) => s.flush(),
        }
    }
}

struct Message {
    command: u32,
    arg0: u32,
    arg1: u32,
    data: Vec<u8>,
}

/// A connection to one device's adbd.
pub struct Device {
    stream: Stream,
    max_data: usize,
    /// What the device said about itself in CNXN: `device::ro.product.model=...;...`.
    pub banner: String,
    next_id: u32,
}

impl std::fmt::Debug for Device {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Device")
            .field("banner", &self.banner)
            .finish_non_exhaustive()
    }
}

impl Device {
    /// Connects to the Wireless debugging port `addr` (not the pairing port) with a key
    /// the device has been paired with.
    pub fn connect(addr: SocketAddr, key: &Key) -> Result<Device, Error> {
        let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10))?;
        tcp.set_read_timeout(Some(Duration::from_secs(60)))?;
        tcp.set_nodelay(true)?;
        let mut d = Device {
            // A second handle on the socket for the plain part; TLS takes the first.
            stream: Stream::Plain(tcp.try_clone()?),
            max_data: MAX_DATA as usize,
            banner: String::new(),
            next_id: 1,
        };
        d.send(CNXN, VERSION, MAX_DATA, b"host::\0")?;
        let mut m = d.receive()?;
        if m.command == STLS {
            d.send(STLS, STLS_VERSION, 0, &[])?;
            let name = rustls::pki_types::ServerName::IpAddress(addr.ip().into());
            let conn = rustls::ClientConnection::new(key.tls_config()?, name)
                .map_err(|e| Error::Tls(e.to_string()))?;
            let mut tls = rustls::StreamOwned::new(conn, tcp);
            while tls.conn.is_handshaking() {
                tls.conn.complete_io(&mut tls.sock).map_err(|e| {
                    Error::NotPaired(format!(
                        "the device turned the connection down ({e}): pair PeroxIDE with it first"
                    ))
                })?;
            }
            d.stream = Stream::Tls(Box::new(tls));
            m = d.receive()?;
        }
        match m.command {
            CNXN => {
                d.max_data = (m.arg1 as usize).clamp(4096, MAX_DATA as usize);
                d.banner = String::from_utf8_lossy(&m.data).trim_end_matches('\0').to_string();
                Ok(d)
            }
            AUTH => Err(Error::NotPaired(
                "the device asks for USB-style authorisation: use its Wireless debugging port and pair first".into(),
            )),
            c => Err(Error::Protocol(format!("unexpected {} after CNXN", name(c)))),
        }
    }

    /// Runs `command` on the device (adb's `exec:`, no terminal), feeding it `input`,
    /// and returns what it printed (stdout and stderr together).
    pub fn exec(&mut self, command: &str, input: Option<&mut dyn Read>) -> Result<Vec<u8>, Error> {
        let local = self.next_id;
        self.next_id += 1;
        let mut service = format!("exec:{command}").into_bytes();
        service.push(0);
        self.send(OPEN, local, 0, &service)?;
        let remote = loop {
            let m = self.receive()?;
            match m.command {
                OKAY if m.arg1 == local => break m.arg0,
                CLSE if m.arg1 == local => {
                    return Err(Error::Protocol(format!("the device refused `{command}`")));
                }
                _ => {}
            }
        };
        let mut out = Vec::new();
        let mut closed = false;
        if let Some(input) = input {
            let mut chunk = vec![0u8; self.max_data];
            loop {
                let n = read_full(input, &mut chunk)?;
                if n == 0 {
                    break;
                }
                self.send(WRTE, local, remote, &chunk[..n])?;
                // One write in flight: wait for its OKAY, taking any output meanwhile.
                loop {
                    let m = self.receive()?;
                    match m.command {
                        OKAY if m.arg1 == local => break,
                        WRTE if m.arg1 == local => {
                            out.extend_from_slice(&m.data);
                            self.send(OKAY, local, remote, &[])?;
                        }
                        CLSE if m.arg1 == local => {
                            closed = true;
                            break;
                        }
                        _ => {}
                    }
                }
                if closed {
                    break;
                }
            }
        }
        while !closed {
            let m = self.receive()?;
            match m.command {
                WRTE if m.arg1 == local => {
                    out.extend_from_slice(&m.data);
                    self.send(OKAY, local, remote, &[])?;
                }
                CLSE if m.arg1 == local => closed = true,
                _ => {}
            }
        }
        self.send(CLSE, local, remote, &[])?;
        Ok(out)
    }

    /// `command`'s output as text.
    pub fn shell(&mut self, command: &str) -> Result<String, Error> {
        Ok(String::from_utf8_lossy(&self.exec(command, None)?).into_owned())
    }

    /// Installs (or updates) the APK at `path` with the package manager, as `adb install
    /// -r` does: no installer screen. Returns the package manager's answer.
    pub fn install(&mut self, path: &std::path::Path) -> Result<String, Error> {
        let mut file = std::fs::File::open(path)?;
        let size = file.metadata()?.len();
        let out = self.exec(
            &format!("cmd package install -r -S {size}"),
            Some(&mut file),
        )?;
        let text = String::from_utf8_lossy(&out).trim().to_string();
        if text.contains("Success") {
            Ok(text)
        } else {
            Err(Error::Install(text))
        }
    }

    fn send(&mut self, command: u32, arg0: u32, arg1: u32, data: &[u8]) -> Result<(), Error> {
        let mut head = Vec::with_capacity(24 + data.len());
        for v in [
            command,
            arg0,
            arg1,
            data.len() as u32,
            data.iter().map(|&b| b as u32).sum::<u32>(),
            command ^ 0xffff_ffff,
        ] {
            head.extend_from_slice(&v.to_le_bytes());
        }
        head.extend_from_slice(data);
        self.stream.write_all(&head)?;
        self.stream.flush()?;
        Ok(())
    }

    fn receive(&mut self) -> Result<Message, Error> {
        let mut head = [0u8; 24];
        self.stream.read_exact(&mut head)?;
        let word =
            |i: usize| u32::from_le_bytes(head[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]));
        let (command, len, magic) = (word(0), word(3) as usize, word(5));
        if magic != command ^ 0xffff_ffff || len > 16 * 1024 * 1024 {
            return Err(Error::Protocol("a garbled message from the device".into()));
        }
        let mut data = vec![0u8; len];
        self.stream.read_exact(&mut data)?;
        Ok(Message {
            command,
            arg0: word(1),
            arg1: word(2),
            data,
        })
    }
}

fn read_full(r: &mut dyn Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

fn name(c: u32) -> String {
    String::from_utf8_lossy(&c.to_le_bytes()).into_owned()
}
