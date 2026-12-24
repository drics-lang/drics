use std::cmp::Ordering;

/// A big integer: sign and decimal digits, least significant first, no trailing zeros.
#[derive(Clone)]
struct Big {
    neg: bool,
    digits: Vec<u8>,
}

fn trim(mut d: Vec<u8>) -> Vec<u8> {
    while d.last() == Some(&0) {
        d.pop();
    }
    d
}

fn make(neg: bool, digits: Vec<u8>) -> Big {
    let digits = trim(digits);
    Big { neg: neg && !digits.is_empty(), digits }
}

fn cmp_mag(a: &[u8], b: &[u8]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut carry = 0;
    for i in 0..a.len().max(b.len()) {
        let s = a.get(i).copied().unwrap_or(0) + b.get(i).copied().unwrap_or(0) + carry;
        out.push(s % 10);
        carry = s / 10;
    }
    if carry > 0 {
        out.push(carry);
    }
    out
}

/// a - b for |a| >= |b|.
fn sub_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i8;
    for i in 0..a.len() {
        let mut d = a[i] as i8 - b.get(i).copied().unwrap_or(0) as i8 - borrow;
        borrow = if d < 0 { 1 } else { 0 };
        if d < 0 {
            d += 10;
        }
        out.push(d as u8);
    }
    out
}

fn add(a: &Big, b: &Big) -> Big {
    if a.neg == b.neg {
        return make(a.neg, add_mag(&a.digits, &b.digits));
    }
    match cmp_mag(&a.digits, &b.digits) {
        Ordering::Less => make(b.neg, sub_mag(&b.digits, &a.digits)),
        _ => make(a.neg, sub_mag(&a.digits, &b.digits)),
    }
}

fn mul(a: &Big, b: &Big) -> Big {
    let mut acc = vec![0u32; a.digits.len() + b.digits.len() + 1];
    for (i, &x) in a.digits.iter().enumerate() {
        for (j, &y) in b.digits.iter().enumerate() {
            acc[i + j] += x as u32 * y as u32;
        }
    }
    let mut carry = 0;
    let mut out = Vec::with_capacity(acc.len());
    for v in acc {
        let s = v + carry;
        out.push((s % 10) as u8);
        carry = s / 10;
    }
    make(a.neg != b.neg, out)
}

fn parse(tok: &str) -> Option<Big> {
    let (neg, digits) = match tok.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, tok),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(make(neg, digits.bytes().rev().map(|b| b - b'0').collect()))
}

fn show(n: &Big) -> String {
    if n.digits.is_empty() {
        return "0".to_string();
    }
    let body: String = n.digits.iter().rev().map(|d| (b'0' + d) as char).collect();
    if n.neg { format!("-{body}") } else { body }
}

fn rpn_big(src: &str) -> Result<String, String> {
    let mut stack: Vec<Big> = Vec::new();
    for (i, tok) in src.split_whitespace().enumerate() {
        let n = i + 1;
        if let Some(v) = parse(tok) {
            stack.push(v);
            continue;
        }
        if !matches!(tok, "+" | "-" | "*") {
            return Err(format!("token {n}: bad token: {tok}"));
        }
        if stack.len() < 2 {
            return Err(format!("token {n}: stack underflow"));
        }
        let b = stack.pop().unwrap();
        let a = stack.pop().unwrap();
        stack.push(match tok {
            "+" => add(&a, &b),
            "-" => add(&a, &Big { neg: !b.neg && !b.digits.is_empty(), digits: b.digits }),
            _ => mul(&a, &b),
        });
    }
    match stack.len() {
        0 => Err("empty expression".to_string()),
        1 => Ok(show(&stack[0])),
        k => Err(format!("leftover values: {k}")),
    }
}
