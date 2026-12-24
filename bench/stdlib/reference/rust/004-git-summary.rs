// ---- calendar arithmetic (days since 1970-01-01, proleptic Gregorian) ----
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 },
    }
}

/// 0 = Monday ... 6 = Sunday
fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7)
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `YYYY-MM-DD`, a real date, as days since 1970.
fn parse_date(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !all_digits(&s[0..4]) || !all_digits(&s[5..7]) || !all_digits(&s[8..10]) {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (s[0..4].parse().ok()?, s[5..7].parse().ok()?, s[8..10].parse().ok()?);
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// RFC 3339 (`2026-11-20T09:00:00+01:00`, `...Z`, maybe a fraction) as whole UTC seconds since 1970.
fn parse_rfc3339(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 20 {
        return None;
    }
    let day = parse_date(&s[0..10])?;
    let b = s.as_bytes();
    if !(b[10] == b'T' || b[10] == b't' || b[10] == b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    if !all_digits(&s[11..13]) || !all_digits(&s[14..16]) || !all_digits(&s[17..19]) {
        return None;
    }
    let (hh, mm, ss): (i64, i64, i64) = (s[11..13].parse().ok()?, s[14..16].parse().ok()?, s[17..19].parse().ok()?);
    let mut i = 19;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let f0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == f0 {
            return None;
        }
    }
    let rest = &s[i..];
    let off = if rest == "Z" || rest == "z" {
        0
    } else {
        let r = rest.as_bytes();
        if r.len() != 6 || (r[0] != b'+' && r[0] != b'-') || r[3] != b':' || !all_digits(&rest[1..3]) || !all_digits(&rest[4..6]) {
            return None;
        }
        let v: i64 = rest[1..3].parse::<i64>().ok()? * 3600 + rest[4..6].parse::<i64>().ok()? * 60;
        if r[0] == b'-' { -v } else { v }
    };
    Some(day * 86400 + hh * 3600 + mm * 60 + ss - off)
}

use std::collections::{HashMap, HashSet};

struct Commit {
    author: String,
    day: i64,
    files: Vec<(i64, i64, String)>,
}

fn num(s: &str) -> Option<i64> {
    if s == "-" {
        Some(0)
    } else if all_digits(s) {
        s.parse().ok()
    } else {
        None
    }
}

fn ymd(d: i64) -> String {
    let (y, m, dd) = civil_from_days(d);
    format!("{:04}-{:02}-{:02}", y, m, dd)
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let since = if argv.len() == 3 && argv[1] == "--since" {
        match parse_date(&argv[2]) {
            Some(d) => Some(d),
            None => {
                eprintln!("bad date: {}", argv[2]);
                std::process::exit(1);
            }
        }
    } else if argv.len() == 1 {
        None
    } else {
        eprintln!("usage: PROG LOG [--since DATE]");
        std::process::exit(1);
    };
    let text = std::fs::read_to_string(&argv[0]).unwrap_or_else(|e| {
        eprintln!("{}: {}", argv[0], e);
        std::process::exit(1)
    });
    let mut commits: Vec<Commit> = Vec::new();
    for line in text.split('\n') {
        let is_commit = line.starts_with("commit ") && {
            let h = &line[7..];
            h.len() >= 40 && h.as_bytes()[..40].iter().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                && (h.len() == 40 || h.as_bytes()[40] == b' ')
        };
        if is_commit {
            commits.push(Commit { author: String::new(), day: 0, files: Vec::new() });
            continue;
        }
        let cur = match commits.last_mut() {
            Some(c) => c,
            None => continue,
        };
        if line.is_empty() || line.starts_with(' ') {
            continue;
        }
        if let Some(a) = line.strip_prefix("Author:") {
            cur.author = a.trim().to_string();
        } else if let Some(d) = line.strip_prefix("Date:") {
            match parse_rfc3339(d.trim()) {
                Some(t) => cur.day = t.div_euclid(86400),
                None => {
                    eprintln!("bad date line: {}", line);
                    std::process::exit(1);
                }
            }
        } else {
            let parts: Vec<&str> = line.splitn(3, '\t').collect();
            if parts.len() == 3 && !parts[2].is_empty() {
                if let (Some(a), Some(d)) = (num(parts[0]), num(parts[1])) {
                    cur.files.push((a, d, parts[2].to_string()));
                }
            }
        }
    }
    if let Some(s) = since {
        commits.retain(|c| c.day >= s);
    }
    println!("commits: {}", commits.len());
    if commits.is_empty() {
        return;
    }
    let mut authors: HashMap<&str, (i64, i64, i64)> = HashMap::new();
    let mut files: HashMap<&str, i64> = HashMap::new();
    for c in &commits {
        let a = authors.entry(&c.author).or_insert((0, 0, 0));
        a.0 += 1;
        for (ad, de, _) in &c.files {
            a.1 += ad;
            a.2 += de;
        }
        let uniq: HashSet<&str> = c.files.iter().map(|f| f.2.as_str()).collect();
        for p in uniq {
            *files.entry(p).or_insert(0) += 1;
        }
    }
    println!("authors: {}", authors.len());
    let mut av: Vec<_> = authors.into_iter().collect();
    av.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.0.cmp(b.0)));
    for (name, (n, ad, de)) in av {
        println!("{}: {} commits, +{} -{}", name, n, ad, de);
    }
    if !files.is_empty() {
        let mut fv: Vec<_> = files.into_iter().collect();
        fv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let top: Vec<String> = fv.iter().take(3).map(|(p, n)| format!("{} ({})", p, n)).collect();
        println!("top files: {}", top.join(", "));
    }
    let lo = commits.iter().map(|c| c.day).min().unwrap();
    let hi = commits.iter().map(|c| c.day).max().unwrap();
    println!("range: {} .. {}", ymd(lo), ymd(hi));
}
