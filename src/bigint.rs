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
            let mut out = Vec::with_capacity(long.len() + 1);
            let mut carry = 0u64;
            for &a in long {
                let t = a as u64 * k as u64 + carry;
                out.push(t as u32);
                carry = t >> 32;
            }
            out.push(carry as u32);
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
        let mut parts = vec![];
        let mut m = self.mag.clone();
        while !m.is_empty() {
            parts.push(div_billion(&mut m));
        }
        let mut s = String::new();
        if self.neg {
            s.push('-');
        }
        let mut it = parts.iter().rev();
        if let Some(top) = it.next() {
            s += &top.to_string();
        }
        for p in it {
            s += &format!("{p:09}");
        }
        f.write_str(&s)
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
}
