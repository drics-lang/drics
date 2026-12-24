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

use std::collections::HashMap;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

struct Row {
    method: String,
    path: String,
    status: i64,
    ms: i64,
    hour: i64,
}

fn nonspace(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(|c| c.is_whitespace())
}

/// Splits off a run of non-space characters followed by one space.
fn token<'a>(s: &'a str) -> Option<(&'a str, &'a str)> {
    let end = s.find(|c: char| c.is_whitespace()).unwrap_or(s.len());
    if end == 0 || !s[end..].starts_with(' ') {
        return None;
    }
    Some((&s[..end], &s[end + 1..]))
}

fn digits(s: &str, n: usize) -> Option<i64> {
    if s.len() == n && s.bytes().all(|b| b.is_ascii_digit()) { s.parse().ok() } else { None }
}

fn parse(line: &str) -> Option<Row> {
    let (_, r) = token(line)?;
    let (_, r) = token(r)?;
    let (_, r) = token(r)?;
    let r = r.strip_prefix('[')?;
    if r.len() < 29 || !r.is_char_boundary(26) {
        return None;
    }
    let (ts, r) = r.split_at(26);
    let r = r.strip_prefix("] \"")?;
    let tb = ts.as_bytes();
    if tb[2] != b'/' || tb[6] != b'/' || tb[11] != b':' || tb[14] != b':' || tb[17] != b':' || tb[20] != b' ' {
        return None;
    }
    let day = digits(&ts[0..2], 2)?;
    let mon = MONTHS.iter().position(|m| *m == &ts[3..6])? as i64 + 1;
    let year = digits(&ts[7..11], 4)?;
    let (hh, mi, ss) = (digits(&ts[12..14], 2)?, digits(&ts[15..17], 2)?, digits(&ts[18..20], 2)?);
    let sign = match tb[21] { b'+' => 1, b'-' => -1, _ => return None };
    let off = sign * (digits(&ts[22..24], 2)? * 60 + digits(&ts[24..26], 2)?);
    let (method, r) = token(r)?;
    let (target, r) = token(r)?;
    let end = r.find(|c: char| c.is_whitespace()).unwrap_or(r.len());
    let proto_q = &r[..end];
    if !proto_q.ends_with('"') || proto_q.len() < 2 || !r[end..].starts_with(' ') {
        return None;
    }
    let rest = &r[end + 1..];
    let parts: Vec<&str> = rest.split(' ').collect();
    if parts.len() != 3 || !nonspace(parts[2]) {
        return None;
    }
    let status = digits(parts[0], 3)?;
    if parts[1] != "-" && !(parts[1].len() > 0 && parts[1].bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let (w, f) = match parts[2].split_once('.') {
        Some((w, f)) => (w, f),
        None => (parts[2], ""),
    };
    if w.is_empty() || !w.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if parts[2].contains('.') && (f.is_empty() || f.len() > 3 || !f.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let ms = w.parse::<i64>().ok()? * 1000 + format!("{:0<3}", f).parse::<i64>().unwrap_or(0);
    let mins = days_from_civil(year, mon, day) * 1440 + hh * 60 + mi - off;
    let _ = ss;
    Some(Row { method: method.into(), path: target.split('?').next().unwrap().into(), status, ms, hour: mins.div_euclid(60) })
}

fn f3(ms: i64) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_default();
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}: {}", path, e);
            std::process::exit(1);
        }
    };
    let (mut rows, mut bad) = (Vec::new(), 0);
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        match parse(line) {
            Some(r) => rows.push(r),
            None => bad += 1,
        }
    }
    if rows.is_empty() {
        println!("requests: 0\nmalformed: {}", bad);
        return;
    }
    let (mut st, mut paths, mut hours): (HashMap<i64, i64>, HashMap<&str, i64>, HashMap<i64, i64>) =
        (HashMap::new(), HashMap::new(), HashMap::new());
    for r in &rows {
        *st.entry(r.status).or_insert(0) += 1;
        *paths.entry(&r.path).or_insert(0) += 1;
        *hours.entry(r.hour).or_insert(0) += 1;
    }
    let mut sv: Vec<_> = st.into_iter().collect();
    sv.sort();
    let mut pv: Vec<_> = paths.into_iter().collect();
    pv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut slow = &rows[0];
    for r in &rows {
        if r.ms > slow.ms {
            slow = r;
        }
    }
    let mut times: Vec<i64> = rows.iter().map(|r| r.ms).collect();
    times.sort();
    let k = (95 * times.len() + 99) / 100;
    let mut hv: Vec<_> = hours.into_iter().collect();
    hv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let (h, hc) = hv[0];
    let (y, m, d) = civil_from_days(h.div_euclid(24));
    println!("requests: {}", rows.len());
    println!("status: {}", sv.iter().map(|(c, n)| format!("{}={}", c, n)).collect::<Vec<_>>().join(" "));
    println!("top paths: {}", pv.iter().take(3).map(|(p, n)| format!("{} ({})", p, n)).collect::<Vec<_>>().join(", "));
    println!("slowest: {} {} {}", slow.method, slow.path, f3(slow.ms));
    println!("p95: {}", f3(times[k - 1]));
    println!("busiest hour: {:04}-{:02}-{:02} {:02}:00 UTC ({})", y, m, d, h.rem_euclid(24), hc);
    println!("malformed: {}", bad);
}
