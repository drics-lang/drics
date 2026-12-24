// The standard library has no regex engine: each pattern is matched by hand, with the same result as
// leftmost, greedy, backtracking matching of the given regular expression.

fn local_ch(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn domain_ch(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'.' || b == b'-'
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// `[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}` at `s`: the end of the match, if any.
fn email_at(t: &[u8], s: usize) -> Option<usize> {
    let mut e = s;
    while e < t.len() && local_ch(t[e]) {
        e += 1;
    }
    if e == s || e >= t.len() || t[e] != b'@' {
        return None;
    }
    let p = e + 1;
    let mut q = p;
    while q < t.len() && domain_ch(t[q]) {
        q += 1;
    }
    let mut k = q;
    while k > p {
        // the domain part is t[p..k]; then `\.` and two or more letters (greedy)
        if k < t.len() && t[k] == b'.' {
            let mut m = k + 1;
            while m < t.len() && t[m].is_ascii_alphabetic() {
                m += 1;
            }
            if m - (k + 1) >= 2 {
                return Some(m);
            }
        }
        k -= 1;
    }
    None
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_default();
    let t = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{}: {}", path, e);
            std::process::exit(1);
        }
    };
    let mut emails: Vec<String> = Vec::new();
    let mut s = 0;
    while s < t.len() {
        match email_at(&t, s) {
            Some(e) => {
                emails.push(String::from_utf8_lossy(&t[s..e]).to_ascii_lowercase());
                s = e;
            }
            None => s += 1,
        }
    }
    emails.sort();
    emails.dedup();
    let mut orders: Vec<String> = Vec::new();
    let pat = |i: usize| -> bool {
        // ORD-dddd-dddddd with word boundaries
        if i + 15 > t.len() || &t[i..i + 4] != b"ORD-" || t[i + 8] != b'-' {
            return false;
        }
        if !t[i + 4..i + 8].iter().all(|b| b.is_ascii_digit()) || !t[i + 9..i + 15].iter().all(|b| b.is_ascii_digit()) {
            return false;
        }
        (i == 0 || !word(t[i - 1])) && (i + 15 == t.len() || !word(t[i + 15]))
    };
    let mut i = 0;
    while i < t.len() {
        if pat(i) {
            let o = String::from_utf8_lossy(&t[i..i + 15]).into_owned();
            if !orders.contains(&o) {
                orders.push(o);
            }
            i += 15;
        } else {
            i += 1;
        }
    }
    let mut cents: i128 = 0;
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'$' && i + 1 < t.len() && t[i + 1].is_ascii_digit() {
            let mut j = i + 1;
            let mut whole: i128 = 0;
            while j < t.len() && t[j].is_ascii_digit() {
                whole = whole * 10 + (t[j] - b'0') as i128;
                j += 1;
            }
            let mut frac = 0;
            if j + 2 < t.len() && t[j] == b'.' && t[j + 1].is_ascii_digit() && t[j + 2].is_ascii_digit() {
                frac = ((t[j + 1] - b'0') * 10 + (t[j + 2] - b'0')) as i128;
                j += 3;
            }
            cents += whole * 100 + frac;
            i = j;
        } else {
            i += 1;
        }
    }
    let mut out = format!("emails: {}\n", emails.len());
    for e in &emails {
        out.push_str(e);
        out.push('\n');
    }
    out.push_str(&format!("orders: {}\n", orders.len()));
    for o in &orders {
        out.push_str(o);
        out.push('\n');
    }
    out.push_str(&format!("total: ${}.{:02}\n", cents / 100, cents % 100));
    print!("{}", out);
}
