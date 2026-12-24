fn normalize_phone(text: &str) -> Result<String, String> {
    let mut d = String::new();
    for (i, c) in text.chars().enumerate() {
        match c {
            '0'..='9' => d.push(c),
            ' ' | '-' | '.' | '(' | ')' => {}
            '+' if i == 0 => {}
            _ => return Err("bad character".to_string()),
        }
    }
    let n = d.len();
    if text.starts_with('+') {
        if (8..=15).contains(&n) {
            return Ok(format!("+{}", d));
        }
    } else if n == 10 {
        return Ok(format!("+1{}", d));
    } else if n == 11 && d.starts_with('1') {
        return Ok(format!("+{}", d));
    }
    Err("bad length".to_string())
}
