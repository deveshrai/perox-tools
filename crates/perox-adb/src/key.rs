//! The RSA key PeroxIDE is known by to the devices it pairs with (adb's `adbkey`): made
//! once, kept as PKCS#8 PEM. Pairing hands adbd its public half in Android's own format;
//! connections prove it with a TLS client certificate.

use crate::Error;
use base64::Engine;
use num_bigint_dig::BigUint;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, LineEnding};
use rsa::traits::PublicKeyParts;
use std::path::Path;
use std::sync::Arc;

/// What adbd shows in its list of paired computers.
const NAME: &str = "PeroxIDE";

#[derive(Clone)]
pub struct Key {
    pem: String,
    public: String,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Key").finish_non_exhaustive()
    }
}

impl Key {
    /// The key at `path`, made (and saved, readable only by its owner) if there's none.
    pub fn load_or_create(path: &Path) -> Result<Key, Error> {
        if let Ok(pem) = std::fs::read_to_string(path) {
            return Key::from_pem(pem);
        }
        let key = rsa::PrivateKey::new(&mut rand::rngs::SysRng, 2048)
            .map_err(|e| Error::Key(e.to_string()))?;
        let pem = key
            .to_pkcs8_pem(LineEnding::LF)
            .map_err(|e| Error::Key(e.to_string()))?
            .to_string();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_private(path, &pem)?;
        Key::from_pem(pem)
    }

    pub fn from_pem(pem: String) -> Result<Key, Error> {
        let key = rsa::PrivateKey::from_pkcs8_pem(&pem).map_err(|e| Error::Key(e.to_string()))?;
        let public = android_public_key(&key.n_bytes(), &key.e_bytes())?;
        Ok(Key { pem, public })
    }

    /// `<base64 of Android's RSA public key struct> PeroxIDE`, as adbd keeps it.
    pub fn android_public(&self) -> &str {
        &self.public
    }

    /// A TLS client set up to show this key (adbd doesn't present a certificate a client
    /// could check: who it is was settled by pairing).
    pub(crate) fn tls_config(&self) -> Result<Arc<rustls::ClientConfig>, Error> {
        let pair = rcgen::KeyPair::from_pkcs8_pem_and_sign_algo(&self.pem, &rcgen::PKCS_RSA_SHA256)
            .map_err(|e| Error::Key(e.to_string()))?;
        let cert = rcgen::CertificateParams::new(Vec::<String>::new())
            .and_then(|p| p.self_signed(&pair))
            .map_err(|e| Error::Key(e.to_string()))?;
        let der = rustls::pki_types::PrivateKeyDer::Pkcs8(
            rustls::pki_types::PrivatePkcs8KeyDer::from(pair.serialize_der()),
        );
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| Error::Tls(e.to_string()))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyServer(provider)))
            .with_client_auth_cert(vec![cert.der().clone()], der)
            .map_err(|e| Error::Tls(e.to_string()))?;
        Ok(Arc::new(config))
    }
}

#[cfg(unix)]
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?
        .write_all(text.as_bytes())
}

#[cfg(not(unix))]
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(path, text)
}

/// Android's `RSAPublicKey` (libcrypto_utils/android_pubkey.cpp): modulus size in words,
/// n0inv, the modulus, R² mod n, the exponent, all little-endian, then base64.
fn android_public_key(n: &[u8], e: &[u8]) -> Result<String, Error> {
    const WORDS: usize = 64;
    let modulus = BigUint::from_bytes_be(n);
    if n.len() != WORDS * 4 {
        return Err(Error::Key(format!(
            "an RSA key of {} bits; adb wants 2048",
            n.len() * 8
        )));
    }
    // The modulus' lowest 32 bits (`n` is big-endian).
    let n0 = u32::from_be_bytes(n[n.len() - 4..].try_into().unwrap_or([0; 4]));
    // The inverse of n0 mod 2^32 by Newton's iteration (n is odd), negated.
    let mut inv: u32 = n0;
    for _ in 0..5 {
        inv = inv.wrapping_mul(2u32.wrapping_sub(n0.wrapping_mul(inv)));
    }
    let n0inv = inv.wrapping_neg();
    let rr = (BigUint::from(1u8) << (WORDS * 32 * 2)) % &modulus;
    let exponent = e.iter().fold(0u32, |acc, &b| (acc << 8) | b as u32);
    let mut out = Vec::with_capacity(4 + 4 + 256 + 256 + 4);
    out.extend_from_slice(&(WORDS as u32).to_le_bytes());
    out.extend_from_slice(&n0inv.to_le_bytes());
    out.extend_from_slice(&le_padded(&modulus, WORDS * 4));
    out.extend_from_slice(&le_padded(&rr, WORDS * 4));
    out.extend_from_slice(&exponent.to_le_bytes());
    Ok(format!(
        "{} {NAME}",
        base64::engine::general_purpose::STANDARD.encode(out)
    ))
}

fn le_padded(v: &BigUint, len: usize) -> Vec<u8> {
    let mut b = v.to_bytes_le();
    b.resize(len, 0);
    b
}

/// adbd's certificate is self-signed and nothing a client could check it against; the
/// handshake's signatures are still verified.
#[derive(Debug)]
struct AnyServer(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for AnyServer {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_made_once_and_read_back() {
        let dir = std::env::temp_dir().join(format!("perox-adb-key-{}", std::process::id()));
        let path = dir.join("adbkey");
        let a = Key::load_or_create(&path).unwrap();
        let b = Key::load_or_create(&path).unwrap();
        assert_eq!(a.android_public(), b.android_public());
        assert!(a.android_public().ends_with(" PeroxIDE"));
        // 4 + 4 + 256 + 256 + 4 bytes, base64.
        let b64 = a.android_public().split(' ').next().unwrap();
        let raw = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        assert_eq!(raw.len(), 524);
        assert_eq!(&raw[0..4], &64u32.to_le_bytes());
        // n0inv * n0 == -1 mod 2^32.
        let n0 = u32::from_le_bytes(raw[8..12].try_into().unwrap());
        let n0inv = u32::from_le_bytes(raw[4..8].try_into().unwrap());
        assert_eq!(n0.wrapping_mul(n0inv), u32::MAX);
        assert!(a.tls_config().is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }
}
