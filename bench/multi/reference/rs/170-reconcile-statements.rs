use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq)]
struct Report {
    matched: i64,
    mismatched: Vec<String>,
    only_in_bank: Vec<String>,
    only_in_ledger: Vec<String>,
    difference: i64,
}

fn digits(s: &str, lo: usize, hi: usize) -> bool {
    s.len() >= lo && s.len() <= hi && s.bytes().all(|b| b.is_ascii_digit())
}

fn parse_amount(text: &str) -> Result<i64, String> {
    let (neg, t) = match text.strip_prefix('-') {
        Some(t) => (true, t),
        None => (false, text),
    };
    match t.split_once('.') {
        Some((w, f)) if digits(w, 1, 10) && digits(f, 2, 2) => {
            let v = w.parse::<i64>().unwrap() * 100 + f.parse::<i64>().unwrap();
            Ok(if neg { -v } else { v })
        }
        _ => Err(format!("bad amount {}", text)),
    }
}

fn format_cents(cents: i64) -> String {
    let a = cents.abs();
    format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, a / 100, a % 100)
}

fn load(path: &str) -> Result<HashMap<String, (String, i64)>, String> {
    let text = std::fs::read_to_string(path).map_err(|_| format!("cannot read {}", path))?;
    let lines: Vec<&str> = text.split('\n').collect();
    if lines[0] != "id,date,amount" {
        return Err(format!("{}:1: bad header", path));
    }
    let mut recs = HashMap::new();
    for (i, ln) in lines.iter().enumerate().skip(1) {
        let n = i + 1;
        if ln.is_empty() {
            continue;
        }
        let f: Vec<&str> = ln.split(',').collect();
        if f.len() != 3 {
            return Err(format!("{}:{}: expected 3 fields", path, n));
        }
        if f[0].is_empty() {
            return Err(format!("{}:{}: empty id", path, n));
        }
        let d = f[1].as_bytes();
        let date_ok = d.len() == 10
            && d.iter().enumerate().all(|(j, &c)| if j == 4 || j == 7 { c == b'-' } else { c.is_ascii_digit() });
        if !date_ok {
            return Err(format!("{}:{}: bad date {}", path, n, f[1]));
        }
        let cents = parse_amount(f[2]).map_err(|_| format!("{}:{}: bad amount {}", path, n, f[2]))?;
        if recs.contains_key(f[0]) {
            return Err(format!("{}:{}: duplicate id {}", path, n, f[0]));
        }
        recs.insert(f[0].to_string(), (f[1].to_string(), cents));
    }
    Ok(recs)
}

fn reconcile(bank_path: &str, ledger_path: &str) -> Result<Report, String> {
    let bank = load(bank_path)?;
    let ledger = load(ledger_path)?;
    let total = |m: &HashMap<String, (String, i64)>| m.values().map(|v| v.1).sum::<i64>();
    let mut rep = Report {
        matched: 0, mismatched: vec![], only_in_bank: vec![], only_in_ledger: vec![],
        difference: total(&bank) - total(&ledger),
    };
    let ids: BTreeSet<&String> = bank.keys().chain(ledger.keys()).collect();
    for id in ids {
        match (bank.get(id), ledger.get(id)) {
            (Some(b), Some(l)) => {
                if b == l {
                    rep.matched += 1;
                } else {
                    rep.mismatched.push(format!("{}: bank {} {}, ledger {} {}", id, b.0, format_cents(b.1), l.0, format_cents(l.1)));
                }
            }
            (Some(b), None) => rep.only_in_bank.push(format!("{} {} {}", id, b.0, format_cents(b.1))),
            (None, Some(l)) => rep.only_in_ledger.push(format!("{} {} {}", id, l.0, format_cents(l.1))),
            (None, None) => {}
        }
    }
    Ok(rep)
}
