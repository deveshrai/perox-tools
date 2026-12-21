//! The connection: to an MQTT broker over TCP or TLS, on a thread of its own, or to the
//! demo home. Either way what arrives comes through one channel as [`Event`]s.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use rumqttc::{Client, Event as MqttEvent, MqttOptions, Packet, QoS, Transport};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Broker {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub user: String,
    pub password: String,
    pub client_id: String,
    /// Topic filters to follow.
    pub subscribe: Vec<String>,
    /// A certificate authority (PEM) for a broker whose certificate isn't signed by a
    /// public one, as self-hosted brokers' often aren't. None: the system's.
    pub ca_file: Option<std::path::PathBuf>,
}

impl Default for Broker {
    fn default() -> Self {
        Broker {
            host: String::new(),
            port: 1883,
            tls: false,
            user: String::new(),
            password: String::new(),
            client_id: String::new(),
            subscribe: vec!["#".into()],
            ca_file: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Connected,
    /// Lost, and trying again (the reason).
    Retrying(String),
    Message {
        topic: String,
        payload: Vec<u8>,
        retain: bool,
        qos: u8,
    },
}

/// A live connection. Dropping it closes it.
pub struct Link {
    client: Client,
    stop: Arc<AtomicBool>,
}

impl Link {
    /// Starts connecting; what happens arrives on `tx`. Fails only on settings that can't
    /// work (no host).
    pub fn open(b: &Broker, tx: Sender<Event>) -> Result<Link, String> {
        let host = b.host.trim();
        if host.is_empty() {
            return Err("Say which broker: its host name or address.".into());
        }
        let id = if b.client_id.trim().is_empty() {
            format!(
                "perox-iot-{:x}",
                std::process::id() as u64 ^ now_ms() as u64
            )
        } else {
            b.client_id.trim().to_owned()
        };
        let mut o = MqttOptions::new(id, host, b.port);
        o.set_keep_alive(Duration::from_secs(30));
        o.set_clean_session(true);
        o.set_max_packet_size(1024 * 1024, 1024 * 1024);
        if !b.user.trim().is_empty() {
            o.set_credentials(b.user.trim(), b.password.clone());
        }
        if b.tls {
            match &b.ca_file {
                Some(f) => {
                    let ca = std::fs::read(f).map_err(|e| {
                        format!("Couldn't read the certificate {}: {e}", f.display())
                    })?;
                    if !ca.starts_with(b"-----BEGIN") {
                        return Err("The certificate must be a PEM file (it starts -----BEGIN CERTIFICATE-----).".into());
                    }
                    o.set_transport(Transport::tls(ca, None, None));
                }
                None => {
                    o.set_transport(Transport::tls_with_default_config());
                }
            }
        }
        let (client, mut connection) = Client::new(o, 64);
        let stop = Arc::new(AtomicBool::new(false));
        let (stop2, sub_client, subs) = (stop.clone(), client.clone(), b.subscribe.clone());
        std::thread::spawn(move || {
            let mut wait = 1u64;
            for ev in connection.iter() {
                if stop2.load(Ordering::Relaxed) {
                    break;
                }
                match ev {
                    Ok(MqttEvent::Incoming(Packet::ConnAck(_))) => {
                        wait = 1;
                        for s in &subs {
                            let _ = sub_client.subscribe(s.as_str(), QoS::AtMostOnce);
                        }
                        if tx.send(Event::Connected).is_err() {
                            break;
                        }
                    }
                    Ok(MqttEvent::Incoming(Packet::Publish(p))) => {
                        let msg = Event::Message {
                            topic: p.topic.clone(),
                            payload: p.payload.to_vec(),
                            retain: p.retain,
                            qos: p.qos as u8,
                        };
                        if tx.send(msg).is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        if stop2.load(Ordering::Relaxed)
                            || tx.send(Event::Retrying(explain(&e.to_string()))).is_err()
                        {
                            break;
                        }
                        // The iterator connects again when asked for the next event; wait
                        // longer each time, up to half a minute.
                        for _ in 0..wait * 10 {
                            if stop2.load(Ordering::Relaxed) {
                                return;
                            }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        wait = (wait * 2).min(30);
                    }
                }
            }
        });
        Ok(Link { client, stop })
    }

    pub fn publish(&self, topic: &str, payload: &str, retain: bool) -> Result<(), String> {
        self.client
            .try_publish(topic, QoS::AtLeastOnce, retain, payload.as_bytes().to_vec())
            .map_err(|e| format!("Couldn't send it: {e}"))
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.client.try_disconnect();
    }
}

/// What a connection error means, in words.
pub fn explain(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("unsupportedcertversion") {
        "the broker's certificate is an old kind (X.509 v1) that secure connections refuse".into()
    } else if l.contains("unknownissuer") {
        "the broker's certificate isn't signed by an authority this system trusts: choose its CA file".into()
    } else if l.contains("notvalidforname") {
        "the broker's certificate is for a different name".into()
    } else if l.contains("expired") {
        "the broker's certificate has expired".into()
    } else if l.contains("connection refused") {
        "nothing answers at that address and port".into()
    } else if l.contains("not authorized")
        || l.contains("bad user name")
        || l.contains("badusername")
        || l.contains("notauthorized")
    {
        "the broker refused the user name or password".into()
    } else if l.contains("failed to lookup")
        || l.contains("nodename nor servname")
        || l.contains("no such host")
    {
        "that host name isn't known".into()
    } else {
        e.chars().take(100).collect()
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `test.mosquitto.org:8883`, `mqtts://host`, `host` → host, port, TLS.
pub fn parse_address(s: &str, port: &str, tls: bool) -> (String, u16, bool) {
    let mut t = s.trim();
    let mut tls = tls;
    for (scheme, secure) in [
        ("mqtts://", true),
        ("ssl://", true),
        ("mqtt://", false),
        ("tcp://", false),
    ] {
        if let Some(rest) = t.strip_prefix(scheme) {
            t = rest;
            tls = secure;
        }
    }
    let t = t.trim_end_matches('/');
    let (host, from_host) = match t.rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => (h, p.parse().ok()),
        _ => (t, None),
    };
    let port = from_host
        .or_else(|| port.trim().parse().ok())
        .unwrap_or(if tls { 8883 } else { 1883 });
    (host.to_owned(), port, tls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(
            parse_address("mqtts://broker.example.com", "", false),
            ("broker.example.com".into(), 8883, true)
        );
        assert_eq!(
            parse_address("10.0.0.5:1884", "1883", false),
            ("10.0.0.5".into(), 1884, false)
        );
        assert_eq!(
            parse_address(" localhost ", "1883", false),
            ("localhost".into(), 1883, false)
        );
        assert_eq!(
            parse_address("host", "x", true),
            ("host".into(), 8883, true)
        );
        assert!(explain("TLS: I/O: invalid peer certificate: UnknownIssuer").contains("CA file"));
        let (tx, _rx) = std::sync::mpsc::channel();
        assert!(Link::open(&Broker::default(), tx).is_err());
    }
}
