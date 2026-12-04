//! Pairing with a device's Wireless debugging code (AOSP adb/pairing_auth and
//! pairing_connection): TLS 1.3 to the pairing port, SPAKE2 on the code and the TLS
//! session's exported key, then each side's public key, encrypted with AES-128-GCM under
//! a key derived from SPAKE2's. Afterwards adbd trusts this key on its connect port.

use crate::spake2::Spake2;
use crate::{Error, Key};
use ring::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::hkdf;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const VERSION: u8 = 1;
const SPAKE2_MSG: u8 = 0;
const PEER_INFO: u8 = 1;
const PEER_INFO_SIZE: usize = 8192;
const ADB_RSA_PUB_KEY: u8 = 0;
const DEVICE_GUID: u8 = 1;

/// Pairs with the device whose pairing port is `addr`, using the six-digit `code` it
/// shows. Returns the device's id (its adb serial over TLS).
pub fn pair(addr: SocketAddr, code: &str, key: &Key) -> Result<String, Error> {
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10))?;
    tcp.set_read_timeout(Some(Duration::from_secs(30)))?;
    tcp.set_nodelay(true)?;
    let name = rustls::pki_types::ServerName::IpAddress(addr.ip().into());
    let conn = rustls::ClientConnection::new(key.tls_config()?, name)
        .map_err(|e| Error::Tls(e.to_string()))?;
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    while tls.conn.is_handshaking() {
        tls.conn
            .complete_io(&mut tls.sock)
            .map_err(|e| Error::Tls(e.to_string()))?;
    }
    let mut exported = [0u8; 64];
    tls.conn
        .export_keying_material(&mut exported, b"adb-label\0", None)
        .map_err(|e| Error::Tls(e.to_string()))?;

    let mut password = code.trim().as_bytes().to_vec();
    password.extend_from_slice(&exported);
    let mut random = [0u8; 64];
    getrandom::fill(&mut random).map_err(|e| Error::Key(e.to_string()))?;
    let spake = Spake2::start(
        true,
        b"adb pair client\0",
        b"adb pair server\0",
        &password,
        &random,
    );
    write_packet(&mut tls, SPAKE2_MSG, &spake.message())?;
    let their = read_packet(&mut tls, SPAKE2_MSG)?;
    let shared = spake.finish(&their).ok_or(Error::Pairing(
        "the device's answer wasn't a valid SPAKE2 message".into(),
    ))?;
    let mut cipher = Cipher::new(&shared)?;

    let mut info = vec![0u8; PEER_INFO_SIZE];
    info[0] = ADB_RSA_PUB_KEY;
    let public = key.android_public().as_bytes();
    let n = public.len().min(PEER_INFO_SIZE - 2);
    info[1..1 + n].copy_from_slice(&public[..n]);
    let sealed = cipher.seal(info)?;
    write_packet(&mut tls, PEER_INFO, &sealed)?;
    let theirs = read_packet(&mut tls, PEER_INFO)?;
    // A wrong code gives a different key: the device's peer info doesn't decrypt.
    let theirs = cipher.open(theirs).map_err(|_| {
        Error::Pairing("the pairing code was wrong (or it has expired): try a new one".into())
    })?;
    let id = if theirs.first() == Some(&DEVICE_GUID) {
        let end = theirs[1..]
            .iter()
            .position(|&b| b == 0)
            .map_or(theirs.len(), |p| p + 1);
        String::from_utf8_lossy(&theirs[1..end]).into_owned()
    } else {
        String::new()
    };
    tls.conn.send_close_notify();
    let _ = tls.flush();
    Ok(id)
}

fn write_packet(w: &mut impl Write, kind: u8, payload: &[u8]) -> Result<(), Error> {
    let mut packet = vec![VERSION, kind];
    packet.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    packet.extend_from_slice(payload);
    w.write_all(&packet)?;
    w.flush()?;
    Ok(())
}

fn read_packet(r: &mut impl Read, kind: u8) -> Result<Vec<u8>, Error> {
    let mut head = [0u8; 6];
    r.read_exact(&mut head).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            Error::Pairing(
                "the device closed the connection: the code was wrong or has expired".into(),
            )
        } else {
            e.into()
        }
    })?;
    let size = u32::from_be_bytes([head[2], head[3], head[4], head[5]]) as usize;
    if head[0] != VERSION || head[1] != kind || size > PEER_INFO_SIZE * 2 {
        return Err(Error::Pairing(format!(
            "unexpected packet from the device (version {}, type {}, {size} bytes)",
            head[0], head[1]
        )));
    }
    let mut payload = vec![0u8; size];
    r.read_exact(&mut payload)?;
    Ok(payload)
}

/// AES-128-GCM with a key from HKDF-SHA256 over SPAKE2's, and a counter as the nonce for
/// each direction (pairing_auth's Aes128Gcm).
struct Cipher {
    key: LessSafeKey,
    sent: u64,
    received: u64,
}

impl Cipher {
    fn new(shared: &[u8]) -> Result<Cipher, Error> {
        let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]).extract(shared);
        let info = [&b"adb pairing_auth aes-128-gcm key"[..]];
        let okm = prk
            .expand(&info, &AES_128_GCM)
            .map_err(|_| Error::Pairing("key derivation failed".into()))?;
        Ok(Cipher {
            key: LessSafeKey::new(UnboundKey::from(okm)),
            sent: 0,
            received: 0,
        })
    }

    fn nonce(counter: u64) -> Nonce {
        let mut n = [0u8; 12];
        n[..8].copy_from_slice(&counter.to_le_bytes());
        Nonce::assume_unique_for_key(n)
    }

    fn seal(&mut self, mut data: Vec<u8>) -> Result<Vec<u8>, Error> {
        self.key
            .seal_in_place_append_tag(Self::nonce(self.sent), Aad::empty(), &mut data)
            .map_err(|_| Error::Pairing("encryption failed".into()))?;
        self.sent += 1;
        Ok(data)
    }

    fn open(&mut self, mut data: Vec<u8>) -> Result<Vec<u8>, ring::error::Unspecified> {
        let n = self
            .key
            .open_in_place(Self::nonce(self.received), Aad::empty(), &mut data)?
            .len();
        self.received += 1;
        data.truncate(n);
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_one_side_seals_the_other_opens() {
        let mut a = Cipher::new(&[3; 64]).unwrap();
        let mut b = Cipher::new(&[3; 64]).unwrap();
        for msg in [b"one".to_vec(), b"two".to_vec()] {
            let sealed = a.seal(msg.clone()).unwrap();
            assert_eq!(b.open(sealed).unwrap(), msg);
        }
        let mut c = Cipher::new(&[4; 64]).unwrap();
        assert!(c.open(a.seal(b"x".to_vec()).unwrap()).is_err());
    }
}
