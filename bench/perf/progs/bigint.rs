// Rust's standard library has no big integer: a minimal one, as Drics's own (src/bigint.rs):
// base-2^32 limbs, least significant first, and decimal text by repeated division by 10^9.
fn mul_small(m: &mut Vec<u32>, k: u32) {
    let mut carry: u64 = 0;
    for l in m.iter_mut() {
        let t = *l as u64 * k as u64 + carry;
        *l = t as u32;
        carry = t >> 32;
    }
    if carry > 0 {
        m.push(carry as u32);
    }
}

fn div_small(m: &mut Vec<u32>, d: u32) -> u32 {
    let mut r: u64 = 0;
    for l in m.iter_mut().rev() {
        let cur = (r << 32) | *l as u64;
        *l = (cur / d as u64) as u32;
        r = cur % d as u64;
    }
    while m.last() == Some(&0) {
        m.pop();
    }
    r as u32
}

fn to_decimal(m: &[u32]) -> String {
    let mut m = m.to_vec();
    let mut parts: Vec<u32> = Vec::new();
    while !m.is_empty() {
        parts.push(div_small(&mut m, 1_000_000_000));
    }
    let mut s = String::new();
    let mut it = parts.iter().rev();
    if let Some(top) = it.next() {
        s += &top.to_string();
    }
    for p in it {
        s += &format!("{:09}", p);
    }
    s
}

fn main() {
    let n: u32 = std::hint::black_box(20000);
    let mut f: Vec<u32> = vec![1];
    for i in 1..=n {
        mul_small(&mut f, i);
    }
    let digits = to_decimal(&f);
    let mut total: i64 = 0;
    for c in digits.bytes() {
        total += (c - b'0') as i64;
    }
    println!("{} {}", digits.len(), total);
}
