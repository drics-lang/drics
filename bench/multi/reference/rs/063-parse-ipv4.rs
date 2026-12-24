fn parse_ipv4(text: &str) -> Result<i64, String> {
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() != 4 {
        return Err("expected 4 parts".to_string());
    }
    let mut total: i64 = 0;
    for (i, p) in parts.iter().enumerate() {
        let k = i + 1;
        if p.is_empty() {
            return Err(format!("empty part {}", k));
        }
        if !p.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("bad character in part {}", k));
        }
        if p.len() > 1 && p.starts_with('0') {
            return Err(format!("leading zero in part {}", k));
        }
        if p.len() > 3 {
            return Err(format!("part {} out of range", k));
        }
        let v: i64 = p.parse().unwrap();
        if v > 255 {
            return Err(format!("part {} out of range", k));
        }
        total = total * 256 + v;
    }
    Ok(total)
}
