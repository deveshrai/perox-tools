//! SPAKE2 over edwards25519 as BoringSSL does it (`crypto/curve25519/spake25519.c`), which
//! is what adbd pairs with. Other SPAKE2 crates pick different M and N points and hash
//! the transcript differently, so they can't talk to it.
//!
//! The client is "Alice" (masks with M), adbd "Bob" (masks with N). Both scalars are
//! multiples of eight, so the small-order parts M and N carry cancel out, as in BoringSSL.

use curve25519_dalek::constants::ED25519_BASEPOINT_POINT;
use curve25519_dalek::edwards::{CompressedEdwardsY, EdwardsPoint};
use curve25519_dalek::scalar::Scalar;
use curve25519_dalek::traits::Identity;
use sha2::{Digest, Sha256, Sha512};

/// The prime order of edwards25519's main subgroup, little-endian.
const ORDER: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
];

/// BoringSSL's point generation: SHA-256 of the seed, hashed again until it decodes.
fn gen_point(seed: &[u8]) -> EdwardsPoint {
    let mut v: [u8; 32] = Sha256::digest(seed).into();
    loop {
        if let Some(p) = CompressedEdwardsY(v).decompress() {
            return p;
        }
        v = Sha256::digest(v).into();
    }
}

fn point_m() -> EdwardsPoint {
    gen_point(b"edwards25519 point generation seed (M)")
}

fn point_n() -> EdwardsPoint {
    gen_point(b"edwards25519 point generation seed (N)")
}

/// `p` times a little-endian integer, all 256 bits of it (not reduced mod the order: the
/// points here may have small-order parts).
fn mul_int(p: &EdwardsPoint, k: &[u8; 32]) -> EdwardsPoint {
    let mut acc = EdwardsPoint::identity();
    for i in (0..256).rev() {
        acc = acc + acc;
        if k[i / 8] >> (i % 8) & 1 == 1 {
            acc += p;
        }
    }
    acc
}

/// Little-endian 256-bit addition (no overflow for the values here).
fn add(a: &mut [u8; 32], b: &[u8; 32]) {
    let mut carry = 0u16;
    for i in 0..32 {
        let s = a[i] as u16 + b[i] as u16 + carry;
        a[i] = s as u8;
        carry = s >> 8;
    }
}

fn shl3(a: &mut [u8; 32]) {
    let mut carry = 0u8;
    for b in a.iter_mut() {
        let next = *b >> 5;
        *b = (*b << 3) | carry;
        carry = next;
    }
}

/// The password's scalar: SHA-512 of it reduced mod the order, then made a multiple of
/// eight by adding the order, twice it and four times it as BoringSSL does.
fn password_scalar(hash: &[u8; 64]) -> [u8; 32] {
    let mut w = Scalar::from_bytes_mod_order_wide(hash).to_bytes();
    let mut order = ORDER;
    for bit in [1u8, 2, 4] {
        if w[0] & bit != 0 {
            add(&mut w, &order);
        }
        let o = order;
        add(&mut order, &o);
    }
    debug_assert_eq!(w[0] & 7, 0);
    w
}

fn length_prefixed(h: &mut Sha512, data: &[u8]) {
    h.update((data.len() as u64).to_le_bytes());
    h.update(data);
}

/// One side of an exchange, made with [`Spake2::start`].
pub struct Spake2 {
    private: [u8; 32],
    password_hash: [u8; 64],
    password_scalar: [u8; 32],
    my_name: Vec<u8>,
    their_name: Vec<u8>,
    my_msg: [u8; 32],
    alice: bool,
}

impl std::fmt::Debug for Spake2 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spake2")
            .field("alice", &self.alice)
            .finish_non_exhaustive()
    }
}

impl Spake2 {
    /// Starts as Alice (`alice`) or Bob with 64 random bytes; the message for the other
    /// side is [`Spake2::message`].
    pub fn start(
        alice: bool,
        my_name: &[u8],
        their_name: &[u8],
        password: &[u8],
        random: &[u8; 64],
    ) -> Self {
        let mut private = Scalar::from_bytes_mod_order_wide(random).to_bytes();
        shl3(&mut private);
        let password_hash: [u8; 64] = Sha512::digest(password).into();
        let password_scalar = password_scalar(&password_hash);
        let mask = mul_int(&if alice { point_m() } else { point_n() }, &password_scalar);
        let p = mul_int(&ED25519_BASEPOINT_POINT, &private) + mask;
        Spake2 {
            private,
            password_hash,
            password_scalar,
            my_name: my_name.to_vec(),
            their_name: their_name.to_vec(),
            my_msg: p.compress().to_bytes(),
            alice,
        }
    }

    pub fn message(&self) -> [u8; 32] {
        self.my_msg
    }

    /// The 64-byte shared key from the other side's message; `None` if it isn't a point.
    pub fn finish(&self, their_msg: &[u8]) -> Option<[u8; 64]> {
        let their: [u8; 32] = their_msg.try_into().ok()?;
        let q = CompressedEdwardsY(their).decompress()?;
        let their_mask = mul_int(
            &if self.alice { point_n() } else { point_m() },
            &self.password_scalar,
        );
        let shared = mul_int(&(q - their_mask), &self.private)
            .compress()
            .to_bytes();
        let mut h = Sha512::new();
        if self.alice {
            length_prefixed(&mut h, &self.my_name);
            length_prefixed(&mut h, &self.their_name);
            length_prefixed(&mut h, &self.my_msg);
            length_prefixed(&mut h, &their);
        } else {
            length_prefixed(&mut h, &self.their_name);
            length_prefixed(&mut h, &self.my_name);
            length_prefixed(&mut h, &their);
            length_prefixed(&mut h, &self.my_msg);
        }
        length_prefixed(&mut h, &shared);
        length_prefixed(&mut h, &self.password_hash);
        Some(h.finalize().into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    /// The encodings BoringSSL's spake25519.c lists for its M and N.
    #[test]
    fn m_and_n_are_boringssls() {
        assert_eq!(
            hex(point_m().compress().as_bytes()),
            "5ada7e4bf6ddd9adb6626d32131c6b5c51a1e347a3478f53cfcf441b88eed12e"
        );
        assert_eq!(
            hex(point_n().compress().as_bytes()),
            "10e3df0ae37d8e7a99b5fe74b44672103dbddcbd06af680d71329a11693bc778"
        );
    }

    #[test]
    fn both_sides_agree_and_a_wrong_password_does_not() {
        let a = Spake2::start(true, b"a", b"b", b"123456", &[7; 64]);
        let b = Spake2::start(false, b"b", b"a", b"123456", &[9; 64]);
        let ka = a.finish(&b.message()).unwrap();
        let kb = b.finish(&a.message()).unwrap();
        assert_eq!(ka, kb);
        let c = Spake2::start(false, b"b", b"a", b"654321", &[9; 64]);
        assert_ne!(
            a.finish(&c.message()).unwrap(),
            c.finish(&a.message()).unwrap()
        );
    }

    #[test]
    fn the_password_scalar_is_a_multiple_of_eight() {
        for p in [&b"1"[..], b"22", b"333", b"4444", b"55555"] {
            let h: [u8; 64] = Sha512::digest(p).into();
            assert_eq!(password_scalar(&h)[0] & 7, 0);
        }
    }
}
