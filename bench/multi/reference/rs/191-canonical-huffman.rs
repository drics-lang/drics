use std::collections::HashMap;

fn canonical_codes(lengths: &HashMap<String, i64>) -> Result<HashMap<String, String>, String> {
    if lengths.is_empty() {
        return Err("no symbols".to_string());
    }
    let mut syms: Vec<&String> = lengths.keys().collect();
    syms.sort();
    for s in &syms {
        if s.chars().count() != 1 {
            return Err(format!("bad symbol {}", s));
        }
    }
    for s in &syms {
        let n = lengths[*s];
        if !(1..=30).contains(&n) {
            return Err(format!("bad length for {}", s));
        }
    }
    let kraft: i64 = syms.iter().map(|s| 1i64 << (30 - lengths[*s])).sum();
    if kraft > 1 << 30 {
        return Err("over-subscribed".to_string());
    }
    let mut order = syms.clone();
    order.sort_by(|a, b| (lengths[*a], *a).cmp(&(lengths[*b], *b)));
    let mut out = HashMap::new();
    let mut code = 0i64;
    let mut prev = lengths[order[0]];
    for (k, s) in order.iter().enumerate() {
        let n = lengths[*s];
        if k > 0 {
            code = (code + 1) << (n - prev);
        }
        prev = n;
        out.insert((*s).clone(), format!("{:0width$b}", code, width = n as usize));
    }
    Ok(out)
}

fn decode_canonical(bits: &str, lengths: &HashMap<String, i64>) -> Result<String, String> {
    let codes = canonical_codes(lengths)?;
    if let Some(i) = bits.chars().position(|c| c != '0' && c != '1') {
        return Err(format!("bad bit at {}", i));
    }
    let back: HashMap<&str, &str> = codes.iter().map(|(k, v)| (v.as_str(), k.as_str())).collect();
    let longest = codes.values().map(|v| v.len()).max().unwrap_or(0);
    let mut out = String::new();
    let mut cur = String::new();
    let mut start = 0;
    for (i, c) in bits.chars().enumerate() {
        if cur.is_empty() {
            start = i;
        }
        cur.push(c);
        if let Some(s) = back.get(cur.as_str()) {
            out.push_str(s);
            cur.clear();
        } else if cur.len() >= longest {
            return Err(format!("invalid code at {}", start));
        }
    }
    if !cur.is_empty() {
        return Err(format!("truncated at {}", start));
    }
    Ok(out)
}
