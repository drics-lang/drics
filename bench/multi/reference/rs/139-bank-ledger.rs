use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Account {
    balance: i64,
    limit: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct Report {
    results: Vec<String>,
    balances: Vec<String>,
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn parse_amount(s: &str) -> Result<i64, String> {
    let bad = || format!("bad amount {}", s);
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (s, None),
    };
    if !digits(whole) || whole.len() > 9 {
        return Err(bad());
    }
    let mut cents = whole.parse::<i64>().map_err(|_| bad())? * 100;
    if let Some(f) = frac {
        if f.len() != 2 || !digits(f) {
            return Err(bad());
        }
        cents += f.parse::<i64>().map_err(|_| bad())?;
    }
    Ok(cents)
}

fn apply_op(bank: &HashMap<String, Account>, op: &str) -> Result<HashMap<String, Account>, String> {
    let w: Vec<&str> = op.split(' ').filter(|x| !x.is_empty()).collect();
    let want = match w.first() {
        Some(&"open") | Some(&"deposit") | Some(&"withdraw") => 3,
        Some(&"transfer") => 4,
        Some(&"close") => 2,
        _ => 0,
    };
    if want == 0 || w.len() != want {
        return Err("bad command".to_string());
    }
    let verb = w[0];
    let mut amount = 0;
    if verb != "close" {
        let last = w[w.len() - 1];
        amount = parse_amount(last)?;
        if verb != "open" && amount == 0 {
            return Err(format!("bad amount {}", last));
        }
    }
    let mut b = bank.clone();
    let name = w[1].to_string();
    if verb == "open" {
        if b.contains_key(&name) {
            return Err(format!("account exists {}", name));
        }
        b.insert(name, Account { balance: 0, limit: amount });
        return Ok(b);
    }
    if !b.contains_key(&name) {
        return Err(format!("unknown account {}", name));
    }
    if verb == "transfer" {
        if !b.contains_key(w[2]) {
            return Err(format!("unknown account {}", w[2]));
        }
        if w[2] == name {
            return Err("same account".to_string());
        }
    }
    match verb {
        "close" => {
            if b[&name].balance != 0 {
                return Err(format!("balance not zero {}", name));
            }
            b.remove(&name);
        }
        "deposit" => b.get_mut(&name).unwrap().balance += amount,
        _ => {
            let a = b.get_mut(&name).unwrap();
            if a.balance - amount < -a.limit {
                return Err(format!("insufficient funds {}", name));
            }
            a.balance -= amount;
            if verb == "transfer" {
                b.get_mut(w[2]).unwrap().balance += amount;
            }
        }
    }
    Ok(b)
}

fn money(c: i64) -> String {
    let sign = if c < 0 { "-" } else { "" };
    let a = c.abs();
    format!("{}{}.{:02}", sign, a / 100, a % 100)
}

fn run_ledger(ops: &[String]) -> Report {
    let mut bank: HashMap<String, Account> = HashMap::new();
    let mut results = Vec::new();
    for op in ops {
        match apply_op(&bank, op) {
            Ok(nb) => {
                bank = nb;
                results.push("ok".to_string());
            }
            Err(e) => results.push(format!("error: {}", e)),
        }
    }
    let mut names: Vec<&String> = bank.keys().collect();
    names.sort();
    let balances = names.iter().map(|n| format!("{} {}", n, money(bank[*n].balance))).collect();
    Report { results, balances }
}
