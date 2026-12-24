//! `std.hash` and `std.crypto` (RFC 0011, 2.5 and 9.5; release 0.9.16): the Rust half of
//! `src/std/hash.drc` and `src/std/crypto.drc`.
//!
//! **Nothing here is written by the project** (RFC 0011, 9.5): each function is a thin call
//! into a vendored, audited crate, and its review covers only argument passing.
//!
//! - SHA-256, SHA-512 and SHA-1 (`legacy_sha1`): `ring::digest`.
//! - HMAC-SHA256: `ring::hmac`.
//! - `crypto.equal`: constant time, by ring's `hmac::verify`. ring's own slice comparison
//!   (`ring::constant_time`) is deprecated, so the two inputs are compared as HMAC tags under a
//!   key made once per process from the OS: `hmac::verify(k, a, HMAC(k, b))` succeeds exactly
//!   when `a == b` (but for an HMAC-SHA256 collision), and ring compares the tags in constant
//!   time. The time depends on the inputs' lengths only, never on where they differ.
//! - The password hash: Argon2id from the `argon2` crate (RustCrypto), version 0x13, with
//!   OWASP's parameters (m = 19 MiB, t = 2, p = 1; the crate's own defaults), a 16-byte salt
//!   (RFC 9106, 3.1: 128 bits) and a 32-byte tag, as a PHC string. `verify` compares the tag in
//!   constant time (the `password-hash` crate's `Output`).
//! - The OS CSPRNG: `ring::rand::SystemRandom` (the `getrandom` system call on Linux).
//!
//! `legacy_md5` (RFC 0011, 9.5) is left out: neither ring nor any vendored crate has MD5, and
//! no hash is written here.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use ring::rand::{SecureRandom, SystemRandom};
use ring::{digest, hmac};

/// The OWASP Password Storage Cheat Sheet's Argon2id parameters: 19 MiB of memory (in KiB),
/// 2 passes and 1 lane.
pub const PASSWORD_M_KIB: u32 = 19 * 1024;
pub const PASSWORD_T: u32 = 2;
pub const PASSWORD_P: u32 = 1;
/// The salt of `password_hash`, in bytes (RFC 9106, 3.1, recommends 128 bits).
pub const SALT_BYTES: usize = 16;
/// The tag of `password_hash`, in bytes.
pub const TAG_BYTES: usize = 32;
/// The most a hash string may ask `password_verify` to spend, so that a stored hash cannot
/// make one call take gigabytes or minutes: 256 MiB, 16 passes, 16 lanes. A string above them
/// does not verify.
pub const VERIFY_MAX_M_KIB: u32 = 256 * 1024;
pub const VERIFY_MAX_T: u32 = 16;
pub const VERIFY_MAX_P: u32 = 16;

/// R006's message when the operating system gives no random bytes.
pub const OS_FAILED: &str = "the operating system's random source failed";

/// Fills `buf` from the operating system's CSPRNG.
pub fn os_fill(buf: &mut [u8]) -> Result<(), String> {
    SystemRandom::new()
        .fill(buf)
        .map_err(|_| OS_FAILED.to_string())
}

pub fn sha256(data: &[u8]) -> Vec<u8> {
    digest::digest(&digest::SHA256, data).as_ref().to_vec()
}

pub fn sha512(data: &[u8]) -> Vec<u8> {
    digest::digest(&digest::SHA512, data).as_ref().to_vec()
}

/// SHA-1, for git and old protocols: broken for collisions, so not for security.
pub fn legacy_sha1(data: &[u8]) -> Vec<u8> {
    digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, data)
        .as_ref()
        .to_vec()
}

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), message)
        .as_ref()
        .to_vec()
}

/// The key `equal` compares under, made once per process from the OS. If the OS gives
/// nothing, a fixed key: the comparison stays constant-time, since that is ring's compare.
fn equal_key() -> &'static hmac::Key {
    static KEY: std::sync::OnceLock<hmac::Key> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        hmac::Key::generate(hmac::HMAC_SHA256, &SystemRandom::new())
            .unwrap_or_else(|_| hmac::Key::new(hmac::HMAC_SHA256, &[0x5c; 32]))
    })
}

/// True when `a` and `b` are the same bytes, in time that does not depend on where they
/// differ (see the module comment).
pub fn equal(a: &[u8], b: &[u8]) -> bool {
    let key = equal_key();
    let tag = hmac::sign(key, b);
    hmac::verify(key, a, tag.as_ref()).is_ok()
}

/// The Argon2id PHC string of `password` with this `salt` and OWASP's parameters:
/// `$argon2id$v=19$m=19456,t=2,p=1$<salt>$<tag>`.
pub fn password_hash(password: &str, salt: &[u8]) -> Result<String, String> {
    let params = Params::new(PASSWORD_M_KIB, PASSWORD_T, PASSWORD_P, Some(TAG_BYTES))
        .map_err(|e| format!("`crypto.password_hash`: {e}"))?;
    let salt = SaltString::encode_b64(salt).map_err(|e| format!("`crypto.password_hash`: {e}"))?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("`crypto.password_hash`: {e}"))
}

/// True when `hash` is an Argon2id PHC string of `password`. A string that is not one, that
/// uses another algorithm, or that asks for more than the `VERIFY_MAX_*` limits, is false.
pub fn password_verify(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    if parsed.algorithm != argon2::ARGON2ID_IDENT {
        return false;
    }
    let Ok(params) = Params::try_from(&parsed) else {
        return false;
    };
    if params.m_cost() > VERIFY_MAX_M_KIB
        || params.t_cost() > VERIFY_MAX_T
        || params.p_cost() > VERIFY_MAX_P
    {
        return false;
    }
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// The pure intrinsics of `std.hash` and `std.crypto`. None for arguments of other types.
pub fn call_pure(name: &str, args: &[crate::interp::Value]) -> Option<crate::interp::Value> {
    use crate::interp::Value::{Bool, Bytes, Str};
    let bytes = |v: Vec<u8>| Bytes(v.into());
    Some(match (name, args) {
        ("__hash_sha256", [Bytes(d)]) => bytes(sha256(d)),
        ("__hash_sha512", [Bytes(d)]) => bytes(sha512(d)),
        ("__hash_legacy_sha1", [Bytes(d)]) => bytes(legacy_sha1(d)),
        ("__crypto_hmac_sha256", [Bytes(k), Bytes(m)]) => bytes(hmac_sha256(k, m)),
        ("__crypto_equal", [Bytes(a), Bytes(b)]) => Bool(equal(a, b)),
        ("__crypto_password_verify", [Str(p), Str(h)]) => {
            Bool(password_verify(p.as_str(), h.as_str()))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// FIPS 180-4's examples (NIST CSRC "Examples with Intermediate Values": SHA-1, SHA-256
    /// and SHA-512, one and two blocks) and the empty and million-`a` messages of FIPS 180-2's
    /// appendices and NIST's SHAVS.
    #[test]
    fn sha_2_and_sha_1_match_fips_180_4() {
        let abc = b"abc";
        let two256 = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let two512 = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
        let million = vec![b'a'; 1_000_000];
        assert_eq!(
            hex(&sha256(abc)),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(two256)),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(&million)),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
        assert_eq!(
            hex(&sha512(abc)),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
        assert_eq!(
            hex(&sha512(two512)),
            "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909"
        );
        assert_eq!(
            hex(&sha512(b"")),
            "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
        );
        assert_eq!(
            hex(&sha512(&million)),
            "e718483d0ce769644e2e42c7bc15b4638e1f98b13b2044285632a803afa973ebde0ff244877ea60a4cb0432ce577c31beb009c5c2c49aa2e4eadb217ad8cc09b"
        );
        assert_eq!(
            hex(&legacy_sha1(abc)),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex(&legacy_sha1(two256)),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    /// RFC 4231, 4.2 to 4.8: the HMAC-SHA256 results of test cases 1 to 7 (case 5's output is
    /// truncated to 128 bits, so its first 16 bytes are compared).
    #[test]
    fn hmac_sha256_matches_rfc_4231() {
        let cases: [(Vec<u8>, Vec<u8>, &str); 7] = [
            (
                vec![0x0b; 20],
                b"Hi There".to_vec(),
                "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
            ),
            (
                b"Jefe".to_vec(),
                b"what do ya want for nothing?".to_vec(),
                "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
            ),
            (
                vec![0xaa; 20],
                vec![0xdd; 50],
                "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe",
            ),
            (
                (1..=25).collect(),
                vec![0xcd; 50],
                "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b",
            ),
            (
                vec![0x0c; 20],
                b"Test With Truncation".to_vec(),
                "a3b6167473100ee06e0c796c2955552b",
            ),
            (
                vec![0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First".to_vec(),
                "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
            ),
            (
                vec![0xaa; 131],
                b"This is a test using a larger than block-size key and a larger than block-size data. The key needs to be hashed before being used by the HMAC algorithm.".to_vec(),
                "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2",
            ),
        ];
        for (k, (key, data, want)) in cases.iter().enumerate() {
            let mac = hmac_sha256(key, data);
            assert_eq!(mac.len(), 32);
            assert_eq!(
                hex(&mac[..want.len() / 2]),
                *want,
                "RFC 4231 test case {}",
                k + 1
            );
        }
    }

    /// RFC 9106, 5.3: the Argon2id test vector (m = 32 KiB, t = 3, p = 4, a 32-byte tag, with
    /// a secret and associated data), through the crate's API with the RFC's parameters.
    #[test]
    fn argon2id_matches_rfc_9106() {
        let params = argon2::ParamsBuilder::new()
            .m_cost(32)
            .t_cost(3)
            .p_cost(4)
            .output_len(32)
            .data(argon2::AssociatedData::new(&[0x04; 12]).unwrap())
            .build()
            .unwrap();
        let ctx = Argon2::new_with_secret(&[0x03; 8], Algorithm::Argon2id, Version::V0x13, params)
            .unwrap();
        let mut tag = [0u8; 32];
        ctx.hash_password_into(&[0x01; 32], &[0x02; 16], &mut tag)
            .unwrap();
        assert_eq!(
            hex(&tag),
            "0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659"
        );
    }

    #[test]
    fn password_hash_is_a_phc_string_that_verifies() {
        let salt = unhex("000102030405060708090a0b0c0d0e0f");
        let h = password_hash("correct horse", &salt).unwrap();
        assert!(
            h.starts_with("$argon2id$v=19$m=19456,t=2,p=1$AAECAwQFBgcICQoLDA0ODw$"),
            "{h}"
        );
        assert_eq!(password_hash("correct horse", &salt).unwrap(), h);
        assert!(password_verify("correct horse", &h));
        assert!(!password_verify("correct horsf", &h));
        assert!(!password_verify("", &h));
        // The reference implementation's strings (the crate's tests, from phc-winner-argon2).
        let reference =
            "$argon2id$v=19$m=256,t=2,p=1$c29tZXNhbHQ$nf65EOgLrQMR/uIPnA4rEsF5h7TKyQwu9U1bMCHGi/4";
        assert!(password_verify("password", reference));
        assert!(!password_verify("passwore", reference));
        // Not Argon2id, not a PHC string, a changed tag, or too costly: false.
        assert!(!password_verify(
            "password",
            "$argon2i$v=19$m=65536,t=2,p=1$c29tZXNhbHQ$FK6NoBr+qHAMI1jc73xTWNkCEoK9iGY6RWL1n7dNIu4"
        ));
        assert!(!password_verify("password", "password"));
        assert!(!password_verify(
            "password",
            "$argon2id$v=19$m=256,t=2,p=1$c29tZXNhbHQ$nf65EOgLrQMR/uIPnA4rEsF5h7TKyQwu9U1bMCHGi/5"
        ));
        assert!(!password_verify(
            "password",
            "$argon2id$v=19$m=4194304,t=2,p=1$c29tZXNhbHQ$nf65EOgLrQMR/uIPnA4rEsF5h7TKyQwu9U1bMCHGi/4"
        ));
    }

    /// `equal` is right for equal, different and differently long inputs, and a MAC with one
    /// bit changed does not verify.
    #[test]
    fn equal_compares_macs() {
        let mac = hmac_sha256(b"key", b"message");
        let mut tampered = mac.clone();
        tampered[31] ^= 1;
        assert!(equal(&mac, &mac.clone()));
        assert!(!equal(&mac, &tampered));
        assert!(!equal(&mac, &mac[..31]));
        assert!(!equal(&mac[..31], &mac));
        assert!(equal(b"", b""));
        assert!(!equal(b"", b"\0"));
        let mut first = mac.clone();
        first[0] ^= 0x80;
        assert!(!equal(&mac, &first));
    }

    /// Constant time, where a test can see it: comparing two 1 MiB inputs that differ in the
    /// first byte takes as long as comparing two that differ in the last one (an early-exit
    /// comparison is hundreds of times faster on the first). The fastest of 15 tries is taken,
    /// and only a ratio over 3 fails, so a busy machine does not make the test flaky.
    #[test]
    fn equal_takes_the_same_time_wherever_the_inputs_differ() {
        let a = vec![7u8; 1 << 20];
        let mut early = a.clone();
        early[0] ^= 1;
        let mut late = a.clone();
        *late.last_mut().unwrap() ^= 1;
        let time = |b: &[u8]| {
            (0..15)
                .map(|_| {
                    let t = std::time::Instant::now();
                    assert!(!equal(&a, std::hint::black_box(b)));
                    t.elapsed().as_nanos()
                })
                .min()
                .unwrap()
                .max(1)
        };
        let (e, l) = (time(&early), time(&late));
        let ratio = e.max(l) as f64 / e.min(l) as f64;
        assert!(ratio < 3.0, "early {e} ns, late {l} ns");
    }

    #[test]
    fn the_os_gives_random_bytes() {
        let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
        os_fill(&mut a).unwrap();
        os_fill(&mut b).unwrap();
        assert_ne!(a, b);
    }
}
