//! `BigInt`: arbitrary-precision integers, in std Rust with no crates.
//!
//! A value is a sign and a magnitude of base-2^32 limbs, least significant first. The
//! representation is normal: no zero limbs at the top, and zero is never negative, so
//! the derived `==` is equality of numbers. Multiplication is schoolbook and division
//! is long division (Knuth's algorithm D); `/` and `%` round toward zero, like `Int`.

use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigInt {
    neg: bool,
    mag: Vec<u32>,
}

impl BigInt {
    pub fn zero() -> Self {
        BigInt {
            neg: false,
            mag: vec![],
        }
    }

    fn make(neg: bool, mut mag: Vec<u32>) -> Self {
        while mag.last() == Some(&0) {
            mag.pop();
        }
        let neg = neg && !mag.is_empty();
        BigInt { neg, mag }
    }

    pub fn from_i64(n: i64) -> Self {
        let m = n.unsigned_abs();
        Self::make(n < 0, vec![m as u32, (m >> 32) as u32])
    }

    pub fn is_zero(&self) -> bool {
        self.mag.is_empty()
    }

    /// The value as an `Int`, if it fits.
    pub fn to_i64(&self) -> Option<i64> {
        if self.mag.len() > 2 {
            return None;
        }
        let m = self
            .mag
            .iter()
            .rev()
            .fold(0u64, |a, &l| (a << 32) | l as u64);
        if self.neg {
            if m <= 1u64 << 63 {
                Some((m as i64).wrapping_neg())
            } else {
                None
            }
        } else {
            i64::try_from(m).ok()
        }
    }

    /// Reads optional spaces, an optional `+` or `-`, and one or more ASCII digits.
    pub fn parse(s: &str) -> Option<Self> {
        let t = s.trim();
        let (neg, digits) = match t.as_bytes().first() {
            Some(b'-') => (true, &t[1..]),
            Some(b'+') => (false, &t[1..]),
            _ => (false, t),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut mag: Vec<u32> = vec![];
        // Nine digits at a time: 10^9 fits in a limb.
        let bytes = digits.as_bytes();
        let first = bytes.len() % 9;
        let mut chunks: Vec<&[u8]> = vec![];
        if first > 0 {
            chunks.push(&bytes[..first]);
        }
        chunks.extend(bytes[first..].chunks(9));
        for c in chunks {
            let v = c.iter().fold(0u32, |a, &b| a * 10 + (b - b'0') as u32);
            let scale = 10u32.pow(c.len() as u32);
            mul_small_add(&mut mag, scale, v);
        }
        Some(Self::make(neg, mag))
    }

    pub fn neg(&self) -> Self {
        Self::make(!self.neg, self.mag.clone())
    }

    pub fn add(&self, o: &Self) -> Self {
        if self.neg == o.neg {
            return Self::make(self.neg, add_mag(&self.mag, &o.mag));
        }
        match cmp_mag(&self.mag, &o.mag) {
            Ordering::Equal => Self::zero(),
            Ordering::Greater => Self::make(self.neg, sub_mag(&self.mag, &o.mag)),
            Ordering::Less => Self::make(o.neg, sub_mag(&o.mag, &self.mag)),
        }
    }

    pub fn sub(&self, o: &Self) -> Self {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &Self) -> Self {
        if self.is_zero() || o.is_zero() {
            return Self::zero();
        }
        // The shorter operand in the outer loop (0.9.26), and one pass when it has one limb,
        // as in `f * big(i)`: 0.9.25 ran the inner loop once per limb of the long one.
        let (long, short) = if self.mag.len() >= o.mag.len() {
            (&self.mag, &o.mag)
        } else {
            (&o.mag, &self.mag)
        };
        if let [k] = short[..] {
            // Two limbs a step, as one 64-bit word times `k` in 128 bits (0.9.26): half the
            // steps, about as many as a library with 64-bit limbs takes.
            let n = long.len();
            let mut out = vec![0u32; n + 1];
            let k = k as u128;
            let mut carry = 0u128;
            for (o, a) in out.chunks_exact_mut(2).zip(long.chunks_exact(2)) {
                let t = (a[0] as u128 | (a[1] as u128) << 32) * k + carry;
                o[0] = t as u32;
                o[1] = (t >> 32) as u32;
                carry = t >> 64;
            }
            if n % 2 == 1 {
                let t = long[n - 1] as u128 * k + carry;
                out[n - 1] = t as u32;
                carry = t >> 32;
            }
            out[n] = carry as u32;
            return Self::make(self.neg != o.neg, out);
        }
        let mut out = vec![0u32; long.len() + short.len()];
        for (i, &b) in short.iter().enumerate() {
            let mut carry = 0u64;
            for (o, &a) in out[i..i + long.len()].iter_mut().zip(long) {
                let t = a as u64 * b as u64 + *o as u64 + carry;
                *o = t as u32;
                carry = t >> 32;
            }
            out[i + long.len()] = carry as u32;
        }
        Self::make(self.neg != o.neg, out)
    }

    /// The quotient and remainder, rounding toward zero: the remainder has the sign of
    /// `self`, as for `Int`. None when `o` is zero.
    pub fn div_rem(&self, o: &Self) -> Option<(Self, Self)> {
        if o.is_zero() {
            return None;
        }
        let (q, r) = div_mag(&self.mag, &o.mag);
        Some((Self::make(self.neg != o.neg, q), Self::make(self.neg, r)))
    }
}

impl Ord for BigInt {
    fn cmp(&self, o: &Self) -> Ordering {
        match (self.neg, o.neg) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => cmp_mag(&self.mag, &o.mag),
            (true, true) => cmp_mag(&o.mag, &self.mag),
        }
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl std::fmt::Display for BigInt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_zero() {
            return f.write_str("0");
        }
        let groups = to_billions(&self.mag);
        let mut s = String::with_capacity(groups.len() * 9 + 2);
        if self.neg {
            s.push('-');
        }
        let mut it = groups.iter().rev();
        if let Some(top) = it.next() {
            s += &top.to_string();
        }
        for &p in it {
            let mut buf = [b'0'; 9];
            let mut p = p;
            for d in buf.iter_mut().rev() {
                *d = b'0' + (p % 10) as u8;
                p /= 10;
            }
            s.extend(buf.iter().map(|&d| d as char));
        }
        f.write_str(&s)
    }
}

/// Below this many limbs, `to_billions` divides by 10^9 repeatedly; above it, it splits.
const SPLIT_LIMBS: usize = 40;

/// The base-10^9 digits of a nonzero magnitude, least significant first, with no zero
/// group at the top. Divide and conquer (0.9.26): split by the power 10^(9*2^k) of about
/// half the size, so the repeated division by 10^9, which takes n²/2 dependent steps for
/// n limbs, runs only on pieces of `SPLIT_LIMBS` limbs, and the rest is long division,
/// whose inner loop is independent multiply-adds (20000! printed about 3 times faster).
fn to_billions(m: &[u32]) -> Vec<u32> {
    // pows[k] = 10^(9*2^k), up to about half the length of `m`.
    let mut pows = vec![vec![1_000_000_000u32]];
    while let Some(last) = pows.last() {
        if 4 * last.len() > m.len() {
            break;
        }
        let sq = BigInt::make(false, last.clone());
        pows.push(sq.mul(&sq).mag);
    }
    let mut out = Vec::with_capacity(m.len() * 32 / 29 + 2);
    top_into(m, &pows, &mut out);
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

/// Pushes all the base-10^9 digits of `m`: splits by the largest power in `pows` of at
/// most half its length, the low part to its exact width and the high part likewise.
fn top_into(m: &[u32], pows: &[Vec<u32>], out: &mut Vec<u32>) {
    if m.len() <= SPLIT_LIMBS {
        return billions_into(m, usize::MAX, out);
    }
    let k = pows
        .iter()
        .rposition(|p| 2 * p.len() <= m.len())
        .unwrap_or(0);
    let (q, r) = div_mag(m, &pows[k]);
    split_into(&r, pows, k, out);
    top_into(&q, pows, out);
}

/// Pushes exactly 2^k base-10^9 digits of `m`, which is below `pows[k]`.
fn split_into(m: &[u32], pows: &[Vec<u32>], k: usize, out: &mut Vec<u32>) {
    if m.len() <= SPLIT_LIMBS || k == 0 {
        return billions_into(m, 1 << k, out);
    }
    let (q, r) = div_mag(m, &pows[k - 1]);
    split_into(&r, pows, k - 1, out);
    split_into(&q, pows, k - 1, out);
}

/// Pushes `count` base-10^9 digits of `m` (zeros once it runs out), or, for `usize::MAX`,
/// all of them.
fn billions_into(m: &[u32], count: usize, out: &mut Vec<u32>) {
    let mut m = m.to_vec();
    trim(&mut m);
    let mut n = 0;
    while n < count && !m.is_empty() {
        out.push(div_billion(&mut m));
        n += 1;
    }
    if count != usize::MAX {
        out.resize(out.len() + (count - n), 0);
    }
}

fn trim(m: &mut Vec<u32>) {
    while m.last() == Some(&0) {
        m.pop();
    }
}

/// `m = m * k + add`.
fn mul_small_add(m: &mut Vec<u32>, k: u32, add: u32) {
    let mut carry = add as u64;
    for l in m.iter_mut() {
        let t = *l as u64 * k as u64 + carry;
        *l = t as u32;
        carry = t >> 32;
    }
    if carry > 0 {
        m.push(carry as u32);
    }
}

/// Divides `m` in place by `d` and returns the remainder.
fn div_small(m: &mut Vec<u32>, d: u32) -> u32 {
    let mut r = 0u64;
    for l in m.iter_mut().rev() {
        let cur = (r << 32) | *l as u64;
        *l = (cur / d as u64) as u32;
        r = cur % d as u64;
    }
    trim(m);
    r as u32
}

/// `div_small(m, 1_000_000_000)`, with the divisor a constant, so that each step is a multiply
/// and a shift instead of a 64-bit division: printing a number of n limbs takes about n²/2
/// of these steps (0.9.26; 20000! printed 4 times faster).
fn div_billion(m: &mut Vec<u32>) -> u32 {
    const D: u64 = 1_000_000_000;
    let mut r = 0u64;
    for l in m.iter_mut().rev() {
        let cur = (r << 32) | *l as u64;
        *l = (cur / D) as u32;
        r = cur % D;
    }
    trim(m);
    r as u32
}

fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = Vec::with_capacity(long.len() + 1);
    let mut carry = 0u64;
    for (i, &x) in long.iter().enumerate() {
        let t = x as u64 + *short.get(i).unwrap_or(&0) as u64 + carry;
        out.push(t as u32);
        carry = t >> 32;
    }
    if carry > 0 {
        out.push(carry as u32);
    }
    out
}

/// `a - b`, for `a >= b`.
fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i64;
    for (i, &x) in a.iter().enumerate() {
        let mut t = x as i64 - *b.get(i).unwrap_or(&0) as i64 - borrow;
        borrow = 0;
        if t < 0 {
            t += 1 << 32;
            borrow = 1;
        }
        out.push(t as u32);
    }
    trim(&mut out);
    out
}

/// Long division of magnitudes (Knuth, TAOCP vol. 2, 4.3.1, algorithm D). `b` is not zero.
fn div_mag(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if cmp_mag(a, b) == Ordering::Less {
        return (vec![], a.to_vec());
    }
    if b.len() == 1 {
        let mut q = a.to_vec();
        let r = div_small(&mut q, b[0]);
        let mut r = vec![r];
        trim(&mut r);
        return (q, r);
    }
    // D1: normalize so that the top limb of the divisor has its high bit set.
    let s = b[b.len() - 1].leading_zeros();
    let shl = |x: &[u32], extra: bool| -> Vec<u32> {
        let mut out = Vec::with_capacity(x.len() + 1);
        let mut carry = 0u32;
        for &l in x {
            out.push(if s == 0 { l } else { (l << s) | carry });
            carry = if s == 0 { 0 } else { l >> (32 - s) };
        }
        if extra {
            out.push(carry);
        }
        out
    };
    let v = shl(b, false);
    let mut u = shl(a, true);
    let n = v.len();
    let m = a.len() - n;
    let mut q = vec![0u32; m + 1];
    let base = 1u64 << 32;
    let (vt, vs) = (v[n - 1] as u64, v[n - 2] as u64);
    for j in (0..=m).rev() {
        // D3: estimate the quotient digit.
        let num = ((u[j + n] as u64) << 32) | u[j + n - 1] as u64;
        let mut qhat = num / vt;
        let mut rhat = num % vt;
        while qhat >= base || qhat * vs > ((rhat << 32) | u[j + n - 2] as u64) {
            qhat -= 1;
            rhat += vt;
            if rhat >= base {
                break;
            }
        }
        // D4: multiply and subtract.
        let mut borrow = 0i64;
        let mut carry = 0u64;
        for i in 0..n {
            let p = qhat * v[i] as u64 + carry;
            carry = p >> 32;
            let t = u[i + j] as i64 - (p & 0xffff_ffff) as i64 - borrow;
            u[i + j] = t as u32;
            borrow = if t < 0 { 1 } else { 0 };
        }
        let t = u[j + n] as i64 - carry as i64 - borrow;
        u[j + n] = t as u32;
        // D5, D6: if it went negative, add one divisor back.
        if t < 0 {
            qhat -= 1;
            let mut c = 0u64;
            for i in 0..n {
                let t = u[i + j] as u64 + v[i] as u64 + c;
                u[i + j] = t as u32;
                c = t >> 32;
            }
            u[j + n] = u[j + n].wrapping_add(c as u32);
        }
        q[j] = qhat as u32;
    }
    // D8: the remainder is u, shifted back.
    let mut r: Vec<u32> = (0..n)
        .map(|i| {
            if s == 0 {
                u[i]
            } else {
                (u[i] >> s) | (u[i + 1] << (32 - s))
            }
        })
        .collect();
    trim(&mut q);
    trim(&mut r);
    (q, r)
}

#[cfg(test)]
mod tests {
    use super::BigInt;

    fn b(s: &str) -> BigInt {
        BigInt::parse(s).unwrap()
    }

    #[test]
    fn matches_i128_on_many_values() {
        let vals: Vec<i128> = vec![
            0,
            1,
            -1,
            7,
            -7,
            255,
            4294967295,
            4294967296,
            -4294967296,
            18446744073709551615,
            18446744073709551616,
            -18446744073709551617,
            123456789012345678901234567,
            -98765432109876543210987654,
            i64::MAX as i128,
            i64::MIN as i128,
            79228162514264337593543950335,
            340282366920938463463374607431768211,
        ];
        for &x in &vals {
            for &y in &vals {
                let (bx, by) = (b(&x.to_string()), b(&y.to_string()));
                assert_eq!(bx.to_string(), x.to_string());
                if let Some(s) = x.checked_add(y) {
                    assert_eq!(bx.add(&by).to_string(), s.to_string(), "{x} + {y}");
                }
                if let Some(s) = x.checked_sub(y) {
                    assert_eq!(bx.sub(&by).to_string(), s.to_string(), "{x} - {y}");
                }
                if let Some(s) = x.checked_mul(y) {
                    assert_eq!(bx.mul(&by).to_string(), s.to_string(), "{x} * {y}");
                }
                if y != 0 {
                    let (q, r) = bx.div_rem(&by).unwrap();
                    assert_eq!(q.to_string(), (x / y).to_string(), "{x} / {y}");
                    assert_eq!(r.to_string(), (x % y).to_string(), "{x} % {y}");
                }
                assert_eq!(bx.cmp(&by), x.cmp(&y), "{x} cmp {y}");
            }
        }
    }

    /// 0.9.26: the one-limb multiply and the general one agree, in either order and with
    /// signs, and printing (by a constant divisor) round-trips through parsing, zero groups
    /// of nine digits included.
    #[test]
    fn large_products_and_their_digits_agree() {
        let mut by_small = BigInt::from_i64(1);
        for i in 1..=300 {
            by_small = BigInt::from_i64(i).mul(&by_small);
        }
        let mut lo = BigInt::from_i64(1);
        let mut hi = BigInt::from_i64(1);
        for i in 1..=150 {
            lo = lo.mul(&BigInt::from_i64(i));
            hi = hi.mul(&BigInt::from_i64(i + 150));
        }
        assert!(lo.mag.len() > 1 && hi.mag.len() > 1);
        assert_eq!(lo.mul(&hi), by_small);
        assert_eq!(hi.mul(&lo.neg()), by_small.neg());
        let text = by_small.to_string();
        assert_eq!(
            text,
            "306057512216440636035370461297268629388588804173576999416776741259476533176716867465515291422477573349939147888701726368864263907759003154226842927906974559841225476930271954604008012215776252176854255965356903506788725264321896264299365204576448830388909753943489625436053225980776521270822437639449120128678675368305712293681943649956460498166450227716500185176546469340112226034729724066333258583506870150169794168850353752137554910289126407157154830282284937952636580145235233156936482233436799254594095276820608062232812387383880817049600000000000000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(b(&text), by_small);
        let gaps = b("1000000000000000000000000000000000000000000000007");
        assert_eq!(
            gaps.to_string(),
            "1000000000000000000000000000000000000000000000007"
        );
        assert_eq!(
            gaps.neg().to_string(),
            "-1000000000000000000000000000000000000000000000007"
        );
    }

    /// The old printing: divide the whole magnitude by 10^9 until nothing is left.
    fn simple_string(x: &BigInt) -> String {
        if x.is_zero() {
            return "0".to_string();
        }
        let mut parts = vec![];
        let mut m = x.mag.clone();
        while !m.is_empty() {
            parts.push(super::div_small(&mut m, 1_000_000_000));
        }
        let mut s = String::from(if x.neg { "-" } else { "" });
        s += &parts.last().unwrap().to_string();
        for p in parts.iter().rev().skip(1) {
            s += &format!("{p:09}");
        }
        s
    }

    /// 0.9.26: divide-and-conquer printing gives the same text as the simple loop, around
    /// powers of 10^9, across long runs of zero groups, for large products and negatives,
    /// and parses back to the same number.
    #[test]
    fn split_printing_matches_the_simple_loop() {
        let ten = BigInt::from_i64(10);
        let pow10 = |e: usize| (0..e).fold(BigInt::from_i64(1), |a, _| a.mul(&ten));
        let one = BigInt::from_i64(1);
        let mut vals = vec![BigInt::zero(), one.clone(), BigInt::from_i64(i64::MAX)];
        for e in [9, 18, 27, 36, 72, 144, 288, 360, 369, 576, 1152, 2304, 4608] {
            let p = pow10(e);
            vals.push(p.sub(&one));
            vals.push(p.clone());
            vals.push(p.add(&one));
        }
        vals.push(pow10(500).add(&BigInt::from_i64(7)));
        vals.push(pow10(900));
        vals.push(pow10(3000).mul(&pow10(1000).add(&one)));
        // Products of several thousand digits, from a simple generator.
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        for len in [50, 120, 400, 700, 1300] {
            let mut x = BigInt::from_i64(1);
            for _ in 0..len {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                x = x.mul(&BigInt::from_i64((seed >> 2) as i64 | 1));
            }
            vals.push(x.add(&BigInt::from_i64((seed >> 40) as i64)));
        }
        let mut fact = BigInt::from_i64(1);
        for i in 1..=2000 {
            fact = fact.mul(&BigInt::from_i64(i));
        }
        vals.push(fact);
        for x in vals {
            for y in [x.clone(), x.neg()] {
                let text = y.to_string();
                assert_eq!(text, simple_string(&y));
                assert_eq!(BigInt::parse(&text), Some(y));
            }
        }
    }

    #[test]
    fn long_division_round_trips() {
        let a = b("123456789012345678901234567890123456789012345678901234567890");
        let d = b("98765432109876543210987654321");
        let (q, r) = a.div_rem(&d).unwrap();
        assert_eq!(q.mul(&d).add(&r), a);
        assert!(r.cmp(&d) == std::cmp::Ordering::Less);
        assert_eq!(b("-0"), BigInt::zero());
        assert_eq!(b("+42").to_i64(), Some(42));
        assert_eq!(b("-9223372036854775808").to_i64(), Some(i64::MIN));
        assert_eq!(b("9223372036854775808").to_i64(), None);
        assert!(BigInt::parse("1_000").is_none() && BigInt::parse("-").is_none());
    }

    /// The two-limbs-a-step multiply by one limb (0.9.26) against one limb a step, for odd and
    /// even lengths, all-ones limbs (the largest carries), and both signs.
    #[test]
    fn multiplying_by_one_limb_matches_one_limb_a_step() {
        fn simple(m: &[u32], k: u32) -> Vec<u32> {
            let mut out = vec![];
            let mut carry = 0u64;
            for &a in m {
                let t = a as u64 * k as u64 + carry;
                out.push(t as u32);
                carry = t >> 32;
            }
            out.push(carry as u32);
            while out.last() == Some(&0) {
                out.pop();
            }
            out
        }
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for len in 1..40 {
            for k in [1u32, 2, 7, 1_000_000_007, u32::MAX] {
                for fill in [None, Some(u32::MAX)] {
                    let m: Vec<u32> = (0..len)
                        .map(|_| {
                            seed ^= seed << 13;
                            seed ^= seed >> 7;
                            seed ^= seed << 17;
                            fill.unwrap_or(seed as u32 | 1)
                        })
                        .collect();
                    let x = BigInt::make(len % 3 == 0, m.clone());
                    let y = BigInt::make(false, vec![k]);
                    let p = x.mul(&y);
                    assert_eq!(p.mag, simple(&m, k), "len {len}, k {k}");
                    assert_eq!(p.neg, len % 3 == 0);
                    assert_eq!(y.mul(&x), p);
                }
            }
        }
    }
}
