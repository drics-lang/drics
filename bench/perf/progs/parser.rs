fn parse_field(s: &str) -> Result<i64, String> {
    let mut n: i64 = 0;
    if s.is_empty() {
        return Err("empty".to_string());
    }
    for c in s.chars() {
        if !c.is_ascii_digit() {
            return Err(format!("bad digit {c}"));
        }
        n = n * 10 + (c as i64 - 48);
    }
    Ok(n)
}

fn parse_line(line: &str) -> Result<i64, String> {
    let mut total = 0;
    for f in line.split(' ') {
        total += parse_field(f)?;
    }
    Ok(total)
}

fn main() {
    let mut lines: Vec<String> = Vec::new();
    for i in 0..1000i64 {
        if i % 10 == 0 {
            lines.push(format!("{i} 12 x{i}"));
        } else {
            lines.push(format!("{i} 345 6789 {}", i * 7));
        }
    }
    let (mut good, mut bad, mut total) = (0i64, 0i64, 0i64);
    for _ in 0..100 {
        for line in &lines {
            match parse_line(line) {
                Ok(n) => {
                    good += 1;
                    total += n;
                }
                Err(_) => bad += 1,
            }
        }
    }
    println!("{good} {bad} {total}");
}
