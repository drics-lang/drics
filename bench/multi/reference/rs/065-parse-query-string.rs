use std::collections::HashMap;

fn decode(s: &[u8], offset: usize) -> Result<String, String> {
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'+' => {
                out.push(' ');
                i += 1;
            }
            b'%' => {
                let code = if i + 3 <= s.len() {
                    match (char::from(s[i + 1]).to_digit(16), char::from(s[i + 2]).to_digit(16)) {
                        (Some(h), Some(l)) => Some(h * 16 + l),
                        _ => None,
                    }
                } else {
                    None
                };
                match code {
                    Some(c) if (32..=126).contains(&c) => out.push(char::from(c as u8)),
                    _ => return Err(format!("bad escape at {}", offset + i)),
                }
                i += 3;
            }
            b => {
                out.push(char::from(b));
                i += 1;
            }
        }
    }
    Ok(out)
}

fn parse_query(text: &str) -> Result<HashMap<String, String>, String> {
    let mut res = HashMap::new();
    let mut pos = 0;
    for piece in text.split('&') {
        let start = pos;
        pos += piece.len() + 1;
        if piece.is_empty() {
            continue;
        }
        let (key, val) = match piece.find('=') {
            Some(eq) => (
                decode(piece[..eq].as_bytes(), start)?,
                decode(piece[eq + 1..].as_bytes(), start + eq + 1)?,
            ),
            None => (decode(piece.as_bytes(), start)?, String::new()),
        };
        if key.is_empty() {
            return Err("empty key".to_string());
        }
        res.insert(key, val);
    }
    Ok(res)
}
