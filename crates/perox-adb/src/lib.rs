//! adb over the network without an adb server: pair with a device's Wireless debugging
//! code, then connect, install apps and run commands. PeroxIDE on Android uses it to
//! install the apps it builds (on its own device, or another one on the network)
//! without Android's installer screens, and for debugging.

mod key;
mod pair;
pub mod spake2;
mod wire;

pub use key::Key;
pub use pair::pair;
pub use wire::Device;

/// What went wrong, in words for the IDE to show.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Key(String),
    Tls(String),
    Pairing(String),
    NotPaired(String),
    Protocol(String),
    Install(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Key(s) => write!(f, "the adb key: {s}"),
            Error::Tls(s) => write!(f, "TLS: {s}"),
            Error::Pairing(s) | Error::NotPaired(s) | Error::Protocol(s) => f.write_str(s),
            Error::Install(s) => write!(f, "the install failed: {s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
