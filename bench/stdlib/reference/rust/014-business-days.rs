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

use std::collections::HashSet;

const WD: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn fail(m: &str) -> ! {
    eprintln!("{}", m);
    std::process::exit(1)
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.len() != 3 {
        fail("usage: PROG FROM TO HOLIDAYS_FILE");
    }
    let a = parse_date(&argv[0]).unwrap_or_else(|| fail(&format!("bad date: {}", argv[0])));
    let b = parse_date(&argv[1]).unwrap_or_else(|| fail(&format!("bad date: {}", argv[1])));
    if a > b {
        fail("FROM is after TO");
    }
    let text = std::fs::read_to_string(&argv[2]).unwrap_or_else(|e| fail(&format!("{}: {}", argv[2], e)));
    let mut hol = HashSet::new();
    for (n, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let ok = line.len() >= 10 && line.is_char_boundary(10) && (line.len() == 10 || line.as_bytes()[10] == b' ');
        match if ok { parse_date(&line[..10]) } else { None } {
            Some(d) => {
                hol.insert(d);
            }
            None => fail(&format!("line {}: bad holiday", n + 1)),
        }
    }
    let business = |d: i64| weekday(d) < 5 && !hol.contains(&d);
    let mut months: Vec<(String, i64)> = Vec::new();
    for d in a..=b {
        let (y, m, _) = civil_from_days(d);
        let k = format!("{:04}-{:02}", y, m);
        if months.last().map_or(true, |x| x.0 != k) {
            months.push((k, 0));
        }
        if business(d) {
            months.last_mut().unwrap().1 += 1;
        }
    }
    let mut n = b + 1;
    while !business(n) {
        n += 1;
    }
    let mut out = String::new();
    for (k, v) in &months {
        out.push_str(&format!("{}: {}\n", k, v));
    }
    let (y, m, d) = civil_from_days(n);
    out.push_str(&format!("total: {}\nnext: {:04}-{:02}-{:02} {}\n", months.iter().map(|x| x.1).sum::<i64>(), y, m, d, WD[weekday(n) as usize]));
    print!("{}", out);
}
