use std::time::{SystemTime, UNIX_EPOCH};

fn expired_tokens(tokens: &[String]) -> Result<Vec<String>, String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let mut out = Vec::new();
    for (i, tok) in tokens.iter().enumerate() {
        let bad = || format!("bad token {}", i);
        let (name, expiry) = tok.split_once(':').ok_or_else(bad)?;
        if name.is_empty() || expiry.is_empty() || !expiry.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        let when: i64 = expiry.parse().map_err(|_| bad())?;
        if when <= now {
            out.push(name.to_string());
        }
    }
    Ok(out)
}
