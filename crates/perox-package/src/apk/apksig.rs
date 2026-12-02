//! APK Signature Scheme v2 (Android 7+), with an ECDSA P-256 key and a self-signed
//! certificate, all written here (no apksigner, no Java), so it works on the device.
//!
//! The signature covers the zip's entries, central directory and end record, in 1 MiB
//! chunks; it sits in an "APK Signing Block" between the entries and the central
//! directory, whose offset in the end record moves past it.

use p256::ecdsa::{Signature, SigningKey, signature::Signer};
use sha2::{Digest, Sha256};

const ECDSA_SHA256: u32 = 0x0201;
const V2_ID: u32 = 0x7109_871a;
const CHUNK: usize = 1 << 20;

/// A signing identity: the key and its certificate.
pub struct Identity {
    pub key: SigningKey,
    pub cert: Vec<u8>,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the secret.
        f.debug_struct("Identity")
            .field("cert_bytes", &self.cert.len())
            .finish_non_exhaustive()
    }
}

impl Identity {
    /// The key from `bytes` (its 32-byte secret), with a certificate naming `name`.
    pub fn from_secret(bytes: &[u8], name: &str) -> Result<Self, String> {
        let key = SigningKey::from_slice(bytes).map_err(|e| format!("bad signing key: {e}"))?;
        let cert = certificate(&key, name);
        Ok(Identity { key, cert })
    }

    /// A new random key's 32-byte secret.
    pub fn new_secret() -> Vec<u8> {
        let mut seed = [0u8; 32];
        loop {
            getrandom::fill(&mut seed).expect("the OS gives random bytes");
            if SigningKey::from_slice(&seed).is_ok() {
                return seed.to_vec();
            }
        }
    }
}

// --- DER, just what a certificate needs ---

fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let n = body.len();
    if n < 0x80 {
        out.push(n as u8);
    } else if n < 0x100 {
        out.extend_from_slice(&[0x81, n as u8]);
    } else {
        out.extend_from_slice(&[0x82, (n >> 8) as u8, n as u8]);
    }
    out.extend_from_slice(body);
    out
}
fn seq(parts: &[&[u8]]) -> Vec<u8> {
    der(0x30, &parts.concat())
}

const OID_ECDSA_SHA256: &[u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const OID_EC_PUBLIC_KEY: &[u8] = &[0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const OID_P256: &[u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
const OID_CN: &[u8] = &[0x06, 0x03, 0x55, 0x04, 0x03];

/// The public key as SubjectPublicKeyInfo.
pub fn public_key_info(key: &SigningKey) -> Vec<u8> {
    let point = key.verifying_key().to_encoded_point(false);
    let mut bits = vec![0u8];
    bits.extend_from_slice(point.as_bytes());
    seq(&[&seq(&[OID_EC_PUBLIC_KEY, OID_P256]), &der(0x03, &bits)])
}

/// A self-signed X.509 v3 certificate for `key`, valid 2026–2076.
fn certificate(key: &SigningKey, name: &str) -> Vec<u8> {
    let alg = seq(&[OID_ECDSA_SHA256]);
    let cn = seq(&[&der(0x31, &seq(&[OID_CN, &der(0x0c, name.as_bytes())]))]);
    // A serial from the public key: stable for a key, positive.
    let mut serial =
        Sha256::digest(key.verifying_key().to_encoded_point(true).as_bytes())[..8].to_vec();
    serial[0] &= 0x7f;
    serial[0] |= 0x01;
    let validity = seq(&[&der(0x17, b"260101000000Z"), &der(0x18, b"20760101000000Z")]);
    let tbs = seq(&[
        &der(0xa0, &der(0x02, &[2])),
        &der(0x02, &serial),
        &alg,
        &cn,
        &validity,
        &cn,
        &public_key_info(key),
    ]);
    let sig: Signature = key.sign(&tbs);
    let mut bits = vec![0u8];
    bits.extend_from_slice(sig.to_der().as_bytes());
    seq(&[&tbs, &alg, &der(0x03, &bits)])
}

// --- The signature ---

fn lp(b: &[u8]) -> Vec<u8> {
    let mut out = (b.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(b);
    out
}

/// Where the zip's end record is, and its central directory's offset and size.
fn end_record(zip: &[u8]) -> Result<(usize, usize, usize), String> {
    let min = zip.len().saturating_sub(22 + 0xffff);
    (min..=zip.len().saturating_sub(22))
        .rev()
        .find(|&i| {
            zip[i..i + 4] == [0x50, 0x4b, 0x05, 0x06]
                && i + 22 + u16::from_le_bytes([zip[i + 20], zip[i + 21]]) as usize == zip.len()
        })
        .map(|i| {
            let u32at = |o: usize| u32::from_le_bytes(zip[o..o + 4].try_into().unwrap()) as usize;
            (i, u32at(i + 16), u32at(i + 12))
        })
        .ok_or_else(|| "not a zip (no end record)".into())
}

fn chunked_digest(sections: &[&[u8]]) -> Vec<u8> {
    let mut chunks: Vec<[u8; 32]> = Vec::new();
    for s in sections {
        for c in s.chunks(CHUNK) {
            let mut h = Sha256::new();
            h.update([0xa5]);
            h.update((c.len() as u32).to_le_bytes());
            h.update(c);
            chunks.push(h.finalize().into());
        }
    }
    let mut h = Sha256::new();
    h.update([0x5a]);
    h.update((chunks.len() as u32).to_le_bytes());
    for c in &chunks {
        h.update(c);
    }
    h.finalize().to_vec()
}

/// Signs a finished zip: returns the APK with its v2 signing block.
pub fn sign(zip: &[u8], id: &Identity) -> Result<Vec<u8>, String> {
    let (eocd, cd_offset, cd_size) = end_record(zip)?;
    if cd_offset + cd_size != eocd {
        return Err("the zip's central directory isn't right before its end record".into());
    }
    let digest = chunked_digest(&[&zip[..cd_offset], &zip[cd_offset..eocd], &zip[eocd..]]);

    let mut d = ECDSA_SHA256.to_le_bytes().to_vec();
    d.extend(lp(&digest));
    let signed_data = [lp(&lp(&d)), lp(&lp(&id.cert)), lp(&[])].concat();
    let sig: Signature = id.key.sign(&signed_data);
    let mut s = ECDSA_SHA256.to_le_bytes().to_vec();
    s.extend(lp(sig.to_der().as_bytes()));
    let signer = [lp(&signed_data), lp(&lp(&s)), lp(&public_key_info(&id.key))].concat();
    let value = lp(&lp(&signer));

    let mut pair = ((4 + value.len()) as u64).to_le_bytes().to_vec();
    pair.extend(V2_ID.to_le_bytes());
    pair.extend(&value);
    let size = (pair.len() + 8 + 16) as u64;
    let mut block = size.to_le_bytes().to_vec();
    block.extend(&pair);
    block.extend(size.to_le_bytes());
    block.extend(b"APK Sig Block 42");

    let mut out = Vec::with_capacity(zip.len() + block.len());
    out.extend_from_slice(&zip[..cd_offset]);
    out.extend_from_slice(&block);
    out.extend_from_slice(&zip[cd_offset..eocd]);
    let mut end = zip[eocd..].to_vec();
    end[16..20].copy_from_slice(&((cd_offset + block.len()) as u32).to_le_bytes());
    out.extend(end);
    Ok(out)
}
