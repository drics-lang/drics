//! `std.random` (RFC 0011, 9.5; release 0.9.14): the Rust half of `src/std/random.drc`.
//!
//! Two sources, one set of draws (`Draw`):
//!
//! - **The operating system** (since 0.9.16): an unseeded run draws every number from the OS
//!   CSPRNG through ring (`ring::rand::SystemRandom`, the `getrandom` system call), the audited
//!   generator RFC 0011 (2.5 and 9.5) asks for, so the obvious call is the safe one.
//! - **A seed**: `--seed N`, the default seed 1 of `drics test`, or `random.seeded(N)` give the
//!   ChaCha20 stream of RFC 8439 (20 rounds, a 256-bit key, a 64-bit block counter and a zero
//!   nonce), written here with `std` only and keyed by SplitMix64 of the seed, so `--seed 7`
//!   and `random.seeded(7)` give the same draws on every machine and engine. **A seeded stream
//!   is not for secrets**: it is the seed's to repeat, and this code has had no cryptographic
//!   review.
//!
//! **Secrets are never seeded** (0.9.16): `random.token` and the salt of
//! `crypto.password_hash` draw from the OS even under `--seed`. Only `drics test`, which is
//! hermetic (RFC 0011, 3.5) and makes no secret anyone keeps, draws them from its seed.
//!
//! The draws are exact: `int` takes a u64 per try and rejects the few values that would bias
//! it (no modulo bias), `float` takes the top 53 bits of a u64, `bytes` takes words
//! little-endian, `shuffle` is Fisher-Yates from the last item down.

use std::sync::Arc;

use crate::interp::{Text, Value};

/// The most bytes one call of `random.bytes` or `random.token` makes (16 MiB).
pub const MAX_BYTES: i64 = 1 << 24;

const SIGMA: [u32; 4] = [0x6170_7865, 0x3320_646e, 0x7962_2d32, 0x6b20_6574];

fn quarter(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    s[a] = s[a].wrapping_add(s[b]);
    s[d] = (s[d] ^ s[a]).rotate_left(16);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_left(12);
    s[a] = s[a].wrapping_add(s[b]);
    s[d] = (s[d] ^ s[a]).rotate_left(8);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_left(7);
}

/// The ChaCha20 block function of RFC 8439, 2.3: 16 words of key stream for `key`, the block
/// `counter` and the `nonce` (three words).
pub fn block(key: &[u32; 8], counter: u32, nonce: &[u32; 3]) -> [u32; 16] {
    let mut init = [0u32; 16];
    init[..4].copy_from_slice(&SIGMA);
    init[4..12].copy_from_slice(key);
    init[12] = counter;
    init[13..].copy_from_slice(nonce);
    let mut s = init;
    for _ in 0..10 {
        quarter(&mut s, 0, 4, 8, 12);
        quarter(&mut s, 1, 5, 9, 13);
        quarter(&mut s, 2, 6, 10, 14);
        quarter(&mut s, 3, 7, 11, 15);
        quarter(&mut s, 0, 5, 10, 15);
        quarter(&mut s, 1, 6, 11, 12);
        quarter(&mut s, 2, 7, 8, 13);
        quarter(&mut s, 3, 4, 9, 14);
    }
    for (w, i) in s.iter_mut().zip(init) {
        *w = w.wrapping_add(i);
    }
    s
}

/// A ChaCha20 key stream, read a 32-bit word at a time. The 64-bit block counter takes words
/// 12 and 13 of the state, as in the original ChaCha, and the nonce word 14 and 15 are zero.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    key: [u32; 8],
    counter: u64,
    buf: [u32; 16],
    used: usize,
}

impl Stream {
    pub fn from_key(key: [u32; 8]) -> Stream {
        Stream {
            key,
            counter: 0,
            buf: [0; 16],
            used: 16,
        }
    }

    /// The stream of a seed: the key is four SplitMix64 outputs of the seed, low word first.
    pub fn seeded(seed: u64) -> Stream {
        let mut st = seed;
        let mut key = [0u32; 8];
        for k in 0..4 {
            st = st.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = st;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            key[2 * k] = z as u32;
            key[2 * k + 1] = (z >> 32) as u32;
        }
        Stream::from_key(key)
    }

    pub fn next_u32(&mut self) -> u32 {
        if self.used == 16 {
            let c = self.counter;
            self.buf = block(&self.key, c as u32, &[(c >> 32) as u32, 0, 0]);
            self.counter = c.wrapping_add(1);
            self.used = 0;
        }
        let w = self.buf[self.used];
        self.used += 1;
        w
    }
}

impl Draw for Stream {
    fn next_u32(&mut self) -> u32 {
        Stream::next_u32(self)
    }
}

/// The draws, from a source of 32-bit words.
pub trait Draw {
    fn next_u32(&mut self) -> u32;

    fn next_u64(&mut self) -> u64 {
        let lo = self.next_u32() as u64;
        let hi = self.next_u32() as u64;
        (hi << 32) | lo
    }

    /// A uniform Int with `lo <= n < hi` (and `lo < hi`), with no modulo bias: a draw below
    /// `2^64 mod span` is thrown away and another taken.
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        let span = (hi as i128 - lo as i128) as u64;
        let threshold = span.wrapping_neg() % span;
        loop {
            let x = self.next_u64();
            if x >= threshold {
                return (lo as i128 + (x % span) as i128) as i64;
            }
        }
    }

    /// A uniform Float in [0, 1): the top 53 bits of a u64.
    fn float(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// `n` bytes, four from each word, low byte first.
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n);
        while out.len() < n {
            let w = self.next_u32().to_le_bytes();
            let take = (n - out.len()).min(4);
            out.extend_from_slice(&w[..take]);
        }
        out
    }

    /// A permutation of `0..n` by Fisher-Yates: for `i` from `n - 1` down to 1, swap item `i`
    /// with a uniform item `j <= i`.
    fn permutation(&mut self, n: usize) -> Vec<i64> {
        let mut p: Vec<i64> = (0..n as i64).collect();
        for i in (1..n).rev() {
            let j = self.int(0, i as i64 + 1) as usize;
            p.swap(i, j);
        }
        p
    }

    /// A version-4 UUID (RFC 9562, 5.4) from 16 bytes, in lower-case hex with hyphens.
    fn uuid(&mut self) -> String {
        let mut b = self.bytes(16);
        b[6] = (b[6] & 0x0f) | 0x40;
        b[8] = (b[8] & 0x3f) | 0x80;
        let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
        format!(
            "{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        )
    }
}

/// Words from the operating system's CSPRNG through ring, read 256 bytes at a time. If the
/// OS fails, `failed` is set and the words are zero; `call` then stops with R006.
#[derive(Debug, Clone)]
pub struct Os {
    buf: [u8; 256],
    used: usize,
    pub failed: bool,
}

impl Default for Os {
    fn default() -> Self {
        Os {
            buf: [0; 256],
            used: 256,
            failed: false,
        }
    }
}

impl Draw for Os {
    fn next_u32(&mut self) -> u32 {
        if self.used == self.buf.len() {
            if crate::stdcrypto::os_fill(&mut self.buf).is_err() {
                self.failed = true;
                self.buf = [0; 256];
            }
            self.used = 0;
        }
        let w = &self.buf[self.used..self.used + 4];
        self.used += 4;
        u32::from_le_bytes([w[0], w[1], w[2], w[3]])
    }
}

/// URL-safe base64 without `=` padding (RFC 4648, 5).
pub fn base64_url(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        let chars = c.len() + 1;
        for k in 0..chars {
            out.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
        }
    }
    out
}

/// Where a run's `Random` draws come from.
#[derive(Debug, Clone)]
pub enum Source {
    /// The operating system's CSPRNG (ring), as an unseeded run draws.
    Os(Os),
    /// `--seed N` (or `drics test`'s default seed 1): the seed and its stream.
    Seeded(u64, Stream),
}

impl Default for Source {
    fn default() -> Self {
        Source::Os(Os::default())
    }
}

impl Source {
    pub fn seeded(seed: u64) -> Source {
        Source::Seeded(seed, Stream::seeded(seed))
    }

    /// The seed in force, for the trace header and the warning of `random.token`.
    pub fn seed(&self) -> Option<u64> {
        match self {
            Source::Seeded(s, _) => Some(*s),
            Source::Os(_) => None,
        }
    }

    /// The same seed again, from its first draw (each test of `drics test` starts so).
    pub fn restart(&mut self) {
        if let Source::Seeded(s, _) = self {
            *self = Source::seeded(*s);
        }
    }

    fn draw(&mut self) -> &mut dyn Draw {
        match self {
            Source::Os(o) => o,
            Source::Seeded(_, s) => s,
        }
    }

    /// Whether the OS failed to give bytes since the last check, which it then clears.
    fn os_failed(&mut self) -> bool {
        match self {
            Source::Os(o) => std::mem::take(&mut o.failed),
            Source::Seeded(..) => false,
        }
    }
}

/// `n` bytes for a secret (`random.token`, the salt of `crypto.password_hash`): from the OS,
/// even under `--seed`, unless `seed_secrets` (only `drics test`, which is hermetic) and the
/// source is seeded.
pub fn secret_bytes(src: &mut Source, n: usize, seed_secrets: bool) -> Result<Vec<u8>, String> {
    match src {
        Source::Seeded(_, s) if seed_secrets => Ok(s.bytes(n)),
        _ => {
            let mut out = vec![0u8; n];
            crate::stdcrypto::os_fill(&mut out)?;
            Ok(out)
        }
    }
}

fn int_arg(args: &[Value], k: usize) -> Option<i64> {
    match args.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

/// A count of bytes for `random.bytes` and `random.token`, or why it is not one.
fn byte_count(name: &str, n: i64) -> Result<usize, String> {
    if !(0..=MAX_BYTES).contains(&n) {
        return Err(format!(
            "`{name}` needs a number of bytes from 0 to {MAX_BYTES}, not {n}"
        ));
    }
    Ok(n as usize)
}

/// Performs the effectful intrinsic `name` (`__random_int` and the others) on `src`. The
/// error is R006's message, for arguments the Drics wrapper's `requires` should have stopped.
///
/// `random.token` is a secret: see `secret_bytes` for `seed_secrets`.
pub fn call(
    name: &str,
    args: &[Value],
    src: &mut Source,
    seed_secrets: bool,
) -> Result<Value, String> {
    let shown = crate::builtins::public_name(name);
    let bad = || format!("`{shown}` got arguments of other types than its signature's");
    let v = match name {
        "__random_int" => {
            let (lo, hi) = (
                int_arg(args, 0).ok_or_else(bad)?,
                int_arg(args, 1).ok_or_else(bad)?,
            );
            if lo >= hi {
                return Err(format!(
                    "`random.int` needs `lo < hi`, and got {lo} and {hi}"
                ));
            }
            Value::Int(src.draw().int(lo, hi))
        }
        "__random_float" => Value::Float(src.draw().float()),
        "__random_bytes" => {
            let n = byte_count("random.bytes", int_arg(args, 0).ok_or_else(bad)?)?;
            Value::Bytes(src.draw().bytes(n).into())
        }
        "__random_shuffle" => {
            let n = int_arg(args, 0).ok_or_else(bad)?;
            if n < 0 {
                return Err(bad());
            }
            let p = src.draw().permutation(n as usize);
            Value::List(Arc::new(p.into_iter().map(Value::Int).collect()))
        }
        "__random_pick" => {
            let n = int_arg(args, 0).ok_or_else(bad)?;
            if n < 1 {
                return Err(bad());
            }
            Value::Int(src.draw().int(0, n))
        }
        "__random_uuid" => Value::Str(Text::from(src.draw().uuid())),
        "__random_token" => {
            let n = byte_count("random.token", int_arg(args, 0).ok_or_else(bad)?)?;
            Value::Str(Text::from(base64_url(&secret_bytes(src, n, seed_secrets)?)))
        }
        _ => return Err(format!("unknown function `{name}`")),
    };
    if src.os_failed() {
        return Err(crate::stdcrypto::OS_FAILED.to_string());
    }
    Ok(v)
}

/// The pure intrinsics of `random.Rng` (`__random_seeded`, `__random_next_int`,
/// `__random_next_float`): a generator is a value, so each draw gives the next one back.
/// None for arguments of other types; `Err` for R006's message.
pub fn call_pure(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    Some(match (name, args) {
        ("__random_seeded", [Value::Int(seed)]) => {
            Ok(Value::Rng(Arc::new(Stream::seeded(*seed as u64))))
        }
        ("__random_next_int", [Value::Rng(g), Value::Int(lo), Value::Int(hi)]) => {
            if lo >= hi {
                return Some(Err(format!(
                    "`random.next_int` needs `lo < hi`, and got {lo} and {hi}"
                )));
            }
            let mut s = (**g).clone();
            let n = s.int(*lo, *hi);
            Ok(Value::Tuple(vec![Value::Int(n), Value::Rng(Arc::new(s))]))
        }
        ("__random_next_float", [Value::Rng(g)]) => {
            let mut s = (**g).clone();
            let x = s.float();
            Ok(Value::Tuple(vec![Value::Float(x), Value::Rng(Arc::new(s))]))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 8439, 2.3.2: the block function's test vector.
    #[test]
    fn the_block_function_matches_rfc_8439() {
        let key: [u32; 8] = std::array::from_fn(|k| {
            let b = 4 * k as u32;
            u32::from_le_bytes([b as u8, (b + 1) as u8, (b + 2) as u8, (b + 3) as u8])
        });
        let nonce = [0x0900_0000, 0x4a00_0000, 0];
        let out = block(&key, 1, &nonce);
        assert_eq!(
            out,
            [
                0xe4e7f110, 0x15593bd1, 0x1fdd0f50, 0xc47120a3, 0xc7f4d1c7, 0x0368c033, 0x9aaa2204,
                0x4e6cd4c3, 0x466482d2, 0x09aa9f07, 0x05d7c214, 0xa2028bd9, 0xd19c12b5, 0xb94e16de,
                0xe883d0cb, 0x4e3c50a2,
            ]
        );
    }

    #[test]
    fn int_covers_the_whole_range_without_overflow() {
        let mut s = Stream::seeded(1);
        for _ in 0..100 {
            let n = s.int(i64::MIN, i64::MAX);
            assert!(n < i64::MAX);
            let m = s.int(-3, 4);
            assert!((-3..4).contains(&m));
        }
        // Each of 6 faces about a sixth of 60,000 rolls, and every place of a shuffle of 4
        // about a quarter of the time (within 5%).
        let mut faces = [0u32; 6];
        for _ in 0..60_000 {
            faces[s.int(0, 6) as usize] += 1;
        }
        assert!(
            faces.iter().all(|n| (9_500..10_500).contains(n)),
            "{faces:?}"
        );
        let mut first = [0u32; 4];
        for _ in 0..40_000 {
            first[s.permutation(4)[0] as usize] += 1;
        }
        assert!(
            first.iter().all(|n| (9_500..10_500).contains(n)),
            "{first:?}"
        );
        let x = s.float();
        assert!((0.0..1.0).contains(&x));
        assert_eq!(Stream::seeded(7), Stream::seeded(7));
        assert_ne!(Stream::seeded(7).next_u64(), Stream::seeded(8).next_u64());
        assert_eq!(base64_url(&[0xfb, 0xff]), "-_8");
        assert_eq!(base64_url(b"foobar"), "Zm9vYmFy");
    }
}
