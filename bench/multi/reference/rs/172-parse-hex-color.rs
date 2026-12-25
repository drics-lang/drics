#[derive(Debug, Clone, PartialEq)]
struct Rgb {
    r: i64,
    g: i64,
    b: i64,
}

fn parse_hex_color(s: &str) -> Result<Rgb, String> {
    let t = s.trim_matches(' ');
    let rest = t.strip_prefix('#').ok_or("missing #".to_string())?;
    let cs: Vec<char> = rest.chars().collect();
    if cs.len() != 3 && cs.len() != 6 {
        return Err("bad length".to_string());
    }
    let mut v = Vec::new();
    for c in &cs {
        match c.to_digit(16) {
            Some(d) if c.is_ascii() => v.push(d as i64),
            _ => return Err(format!("bad digit {}", c)),
        }
    }
    if v.len() == 3 {
        return Ok(Rgb { r: v[0] * 17, g: v[1] * 17, b: v[2] * 17 });
    }
    Ok(Rgb { r: v[0] * 16 + v[1], g: v[2] * 16 + v[3], b: v[4] * 16 + v[5] })
}
