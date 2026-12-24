use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq)]
struct Version {
    major: i64,
    minor: i64,
    patch: i64,
    pre: String,
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn parse_version(text: &str) -> Result<Version, String> {
    let (core, pre) = match text.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (text, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return Err(format!("expected major.minor.patch in {}", text));
    }
    if !parts.iter().all(|p| all_digits(p)) {
        return Err(format!("bad number in {}", text));
    }
    if parts.iter().any(|p| p.len() > 1 && p.starts_with('0')) {
        return Err(format!("leading zero in {}", text));
    }
    if let Some(p) = pre {
        let bad_char = p.chars().any(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'));
        if p.split('.').any(|id| id.is_empty()) || bad_char {
            return Err(format!("bad pre-release in {}", text));
        }
    }
    Ok(Version {
        major: parts[0].parse().unwrap(),
        minor: parts[1].parse().unwrap(),
        patch: parts[2].parse().unwrap(),
        pre: pre.unwrap_or("").to_string(),
    })
}

fn cmp_ident(x: &str, y: &str) -> Ordering {
    match (all_digits(x), all_digits(y)) {
        (true, true) => x.parse::<i64>().unwrap().cmp(&y.parse::<i64>().unwrap()),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => x.cmp(y),
    }
}

fn precedence(a: &Version, b: &Version) -> Ordering {
    let core = (a.major, a.minor, a.patch).cmp(&(b.major, b.minor, b.patch));
    if core != Ordering::Equal {
        return core;
    }
    match (a.pre.is_empty(), b.pre.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let xs: Vec<&str> = a.pre.split('.').collect();
            let ys: Vec<&str> = b.pre.split('.').collect();
            for (x, y) in xs.iter().zip(ys.iter()) {
                let c = cmp_ident(x, y);
                if c != Ordering::Equal {
                    return c;
                }
            }
            xs.len().cmp(&ys.len())
        }
    }
}

fn sort_versions(texts: &[String]) -> Result<Vec<Version>, String> {
    let mut vs = texts.iter().map(|t| parse_version(t)).collect::<Result<Vec<_>, _>>()?;
    vs.sort_by(precedence);
    Ok(vs)
}
