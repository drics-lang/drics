fn parse_duration(text: &str) -> Result<i64, String> {
    if text.is_empty() {
        return Err("empty duration".to_string());
    }
    let mut total: i64 = 0;
    let mut digits = String::new();
    let mut last: i64 = -1;
    for c in text.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if let Some(k) = "hms".find(c) {
            if digits.is_empty() {
                return Err("bad duration".to_string());
            }
            let k = k as i64;
            if k <= last {
                return Err("unit out of order".to_string());
            }
            last = k;
            let unit = [3600, 60, 1][k as usize];
            total += digits.parse::<i64>().unwrap() * unit;
            digits.clear();
        } else {
            return Err("bad duration".to_string());
        }
    }
    if !digits.is_empty() {
        return Err("missing unit".to_string());
    }
    Ok(total)
}
