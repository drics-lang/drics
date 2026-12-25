#[derive(Debug, Clone, PartialEq)]
struct UnitInfo {
    dim: Dim,
    scale: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dim {
    Length,
    Mass,
    Time,
}

fn unit_info(name: &str) -> Option<UnitInfo> {
    let (dim, scale) = match name {
        "mm" => (Dim::Length, 1),
        "cm" => (Dim::Length, 10),
        "m" => (Dim::Length, 1000),
        "km" => (Dim::Length, 1_000_000),
        "mg" => (Dim::Mass, 1),
        "g" => (Dim::Mass, 1000),
        "kg" => (Dim::Mass, 1_000_000),
        "s" => (Dim::Time, 1),
        "min" => (Dim::Time, 60),
        "h" => (Dim::Time, 3600),
        "day" => (Dim::Time, 86400),
        _ => return None,
    };
    Some(UnitInfo { dim, scale })
}

fn gcd(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn format_ratio(num: i64, den: i64) -> String {
    let (mut p, mut q) = if den < 0 { (-num, -den) } else { (num, den) };
    let g = gcd(p.abs(), q);
    p /= g;
    q /= g;
    if q == 1 { p.to_string() } else { format!("{p}/{q}") }
}

fn check_unit<'a>(w: &'a str, first: &mut Option<(&'a str, Dim)>) -> Result<UnitInfo, String> {
    let u = unit_info(w).ok_or(format!("unknown unit {w}"))?;
    match first {
        None => *first = Some((w, u.dim)),
        Some((f, d)) => {
            if *d != u.dim {
                return Err(format!("incompatible units {f} and {w}"));
            }
        }
    }
    Ok(u)
}

fn convert(src: &str) -> Result<String, String> {
    let words: Vec<&str> = src.split(' ').filter(|w| !w.is_empty()).collect();
    let syntax = || "syntax error".to_string();
    let mut pos = 0;
    let mut first: Option<(&str, Dim)> = None;
    let mut total: i64 = 0;
    let mut sign = 1;
    loop {
        let amount = *words.get(pos).ok_or_else(syntax)?;
        pos += 1;
        if amount.is_empty() || amount.len() > 9 || !amount.bytes().all(|b| b.is_ascii_digit()) {
            return Err(syntax());
        }
        let uw = *words.get(pos).ok_or_else(syntax)?;
        pos += 1;
        let u = check_unit(uw, &mut first)?;
        total += sign * amount.parse::<i64>().unwrap() * u.scale;
        let op = *words.get(pos).ok_or_else(syntax)?;
        pos += 1;
        match op {
            "+" => sign = 1,
            "-" => sign = -1,
            "in" => break,
            _ => return Err(syntax()),
        }
    }
    let tw = *words.get(pos).ok_or_else(syntax)?;
    pos += 1;
    let target = check_unit(tw, &mut first)?;
    if pos != words.len() {
        return Err(syntax());
    }
    Ok(format!("{} {}", format_ratio(total, target.scale), tw))
}
