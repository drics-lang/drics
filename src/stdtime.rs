//! `std.time` (RFC 0011, 6; release 0.9.14): the Rust half of `src/std/time.drc`.
//!
//! Only reading the clock is an effect (`Clock`), and learning the machine's zone (`Env`);
//! those intrinsics are performed by `Interp::perform`, through the journal. Everything here
//! is pure and the same on every machine: the calendar is proleptic Gregorian (the algorithms
//! of Howard Hinnant's "chrono-compatible low-level date algorithms"), and zone conversions
//! use only the IANA tz database that is embedded in the toolchain, through the vendored
//! `jiff` crate's bundled copy ([`TZDB_VERSION`]), never `/usr/share/zoneinfo`. So replay and
//! every engine give the same answers.
//!
//! An `Instant` is an Int of nanoseconds since 1970-01-01T00:00:00Z, so it covers
//! 1677-09-21T00:12:43.145224192Z to 2262-04-11T23:47:16.854775807Z. There are no leap seconds.
//! Dates have years -9999 to 9999, as in jiff and Temporal.

use jiff::tz::{TimeZone, TimeZoneDatabase};

use crate::interp::{Text, Value};

/// The version of the embedded tz database (the vendored `jiff-tzdb` 0.1.10). A test checks
/// it against `vendor/jiff-tzdb/tzname.rs`, so it cannot drift from the data.
pub const TZDB_VERSION: &str = "2026f";

pub const NS_PER_SEC: i64 = 1_000_000_000;
pub const NS_PER_DAY: i64 = 86_400 * NS_PER_SEC;
pub const MIN_YEAR: i64 = -9999;
pub const MAX_YEAR: i64 = 9999;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The day number of a date: days since 1970-01-01 (Hinnant's `days_from_civil`).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day number (Hinnant's `civil_from_days`).
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

pub fn is_leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A date as RFC 3339 writes it: `2026-02-30` (a year beyond four digits, or below zero,
/// with its sign).
fn show_date(y: i64, m: i64, d: i64) -> String {
    let year = if (0..=9999).contains(&y) {
        format!("{y:04}")
    } else if y < 0 {
        format!("-{:04}", -y)
    } else {
        format!("+{y}")
    };
    format!("{year}-{m:02}-{d:02}")
}

/// Why `y-m-d` is not a date, or nothing if it is one.
pub fn check_date(y: i64, m: i64, d: i64) -> Result<(), String> {
    if !(MIN_YEAR..=MAX_YEAR).contains(&y) {
        return Err(format!(
            "the year {y} is outside the years {MIN_YEAR} to {MAX_YEAR}"
        ));
    }
    if !(1..=12).contains(&m) {
        return Err(format!(
            "{} is not a date: the month must be 1 to 12",
            show_date(y, m.clamp(0, 99), d.clamp(0, 99))
        ));
    }
    let n = days_in_month(y, m);
    if !(1..=n).contains(&d) {
        return Err(format!(
            "{} is not a date: {} {y} has {n} days",
            show_date(y, m, d.clamp(0, 99)),
            MONTHS[(m - 1) as usize]
        ));
    }
    Ok(())
}

/// Why `h:mi:s.ns` is not a time of day, or nothing if it is one.
pub fn check_time(h: i64, mi: i64, s: i64, ns: i64) -> Result<(), String> {
    let what = if !(0..=23).contains(&h) {
        "the hour must be 0 to 23"
    } else if !(0..=59).contains(&mi) {
        "the minute must be 0 to 59"
    } else if !(0..=59).contains(&s) {
        "the second must be 0 to 59 (there are no leap seconds)"
    } else if !(0..NS_PER_SEC).contains(&ns) {
        "the nanosecond must be 0 to 999999999"
    } else {
        return Ok(());
    };
    Err(format!(
        "{:02}:{:02}:{:02} is not a time of day: {what}",
        h.clamp(-9, 99),
        mi.clamp(-9, 99),
        s.clamp(-9, 99)
    ))
}

/// The time zone `name` from the embedded database, or the error text, with the closest name.
pub fn zone(name: &str) -> Result<TimeZone, String> {
    let db = TimeZoneDatabase::bundled();
    match db.get(name) {
        Ok(tz) => Ok(tz),
        Err(_) => {
            let lower = name.to_lowercase();
            let best = db
                .available()
                .map(|n| n.as_str().to_string())
                .map(|n| (crate::diag::levenshtein(&lower, &n.to_lowercase()), n))
                .filter(|(d, n)| *d <= 3.max(n.len() / 4))
                .min();
            let hint = match best {
                Some((_, n)) => format!("; did you mean `{n}`?"),
                None => {
                    "; zones are IANA names such as `Europe/Berlin`, `America/New_York` or `UTC`"
                        .to_string()
                }
            };
            Err(format!(
                "the time zone `{}` is not in the tz database ({TZDB_VERSION}){hint}",
                cut(name)
            ))
        }
    }
}

/// Text from the program, shortened for a message.
fn cut(s: &str) -> String {
    if s.chars().count() > 60 {
        format!("{}...", s.chars().take(57).collect::<String>())
    } else {
        s.to_string()
    }
}

/// An instant's wall-clock fields in `tz`: year, month, day, hour, minute, second, ns.
pub fn split(ns: i64, tz: &TimeZone) -> [i64; 7] {
    let ts = jiff::Timestamp::from_nanosecond(ns as i128).expect("every i64 is a timestamp");
    let dt = tz.to_datetime(ts);
    [
        dt.year() as i64,
        dt.month() as i64,
        dt.day() as i64,
        dt.hour() as i64,
        dt.minute() as i64,
        dt.second() as i64,
        dt.subsec_nanosecond() as i64,
    ]
}

/// The instant of a wall time in `tz`; in a gap or a fold, the earlier of the two instants it
/// could be (jiff's and Temporal's `earlier`). The fields must be valid already.
pub fn join(f: [i64; 7], tz: &TimeZone) -> Result<i64, String> {
    let dt = jiff::civil::DateTime::new(
        f[0] as i16,
        f[1] as i8,
        f[2] as i8,
        f[3] as i8,
        f[4] as i8,
        f[5] as i8,
        f[6] as i32,
    )
    .map_err(|e| e.to_string())?;
    let out_of_range = || {
        format!(
            "{}T{:02}:{:02}:{:02} in {} is outside the range of an Instant (1677-09-21T00:12:43.145224192Z to 2262-04-11T23:47:16.854775807Z)",
            show_date(f[0], f[1], f[2]),
            f[3],
            f[4],
            f[5],
            tz.iana_name().unwrap_or("the zone")
        )
    };
    let ts = tz
        .to_ambiguous_timestamp(dt)
        .earlier()
        .map_err(|_| out_of_range())?;
    i64::try_from(ts.as_nanosecond()).map_err(|_| out_of_range())
}

/// RFC 3339 in UTC: `2026-12-23T09:30:00Z`, with as many fraction digits as the nanoseconds
/// need (none for a whole second), as jiff and Temporal print an instant.
pub fn format_rfc3339(ns: i64) -> String {
    let f = split(ns, &TimeZone::UTC);
    let mut s = format!(
        "{}T{:02}:{:02}:{:02}",
        show_date(f[0], f[1], f[2]),
        f[3],
        f[4],
        f[5]
    );
    if f[6] != 0 {
        let frac = format!("{:09}", f[6]);
        s.push('.');
        s.push_str(frac.trim_end_matches('0'));
    }
    s.push('Z');
    s
}

/// Reads an RFC 3339 timestamp (section 5.6): `YYYY-MM-DDTHH:MM:SS`, an optional fraction of
/// 1 to 9 digits, then `Z` or an offset `+HH:MM` / `-HH:MM`. `T` and `Z` may be lower case.
/// Nothing else is accepted: no leap second, no missing seconds, no space for the `T`.
pub fn parse_rfc3339(text: &str) -> Result<i64, String> {
    let fail = |why: &str| format!("`{}` is not an RFC 3339 timestamp: {why}", cut(text));
    let shape = "expected YYYY-MM-DDTHH:MM:SS, an optional fraction, then `Z` or an offset such as `+01:00`";
    let b = text.as_bytes();
    let digits = |from: usize, n: usize| -> Option<i64> {
        let part = b.get(from..from + n)?;
        if !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some(part.iter().fold(0i64, |a, d| a * 10 + i64::from(d - b'0')))
    };
    let at = |k: usize, c: u8| b.get(k).is_some_and(|x| x.eq_ignore_ascii_case(&c));
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) = (
        digits(0, 4),
        digits(5, 2),
        digits(8, 2),
        digits(11, 2),
        digits(14, 2),
        digits(17, 2),
    ) else {
        return Err(fail(shape));
    };
    if !(at(4, b'-') && at(7, b'-') && at(10, b'T') && at(13, b':') && at(16, b':')) {
        return Err(fail(shape));
    }
    let mut k = 19;
    let mut ns = 0i64;
    if b.get(k) == Some(&b'.') {
        let start = k + 1;
        let mut end = start;
        while b.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        let n = end - start;
        if n == 0 || n > 9 {
            return Err(fail("a fraction of a second has 1 to 9 digits"));
        }
        ns = digits(start, n).unwrap_or(0) * 10i64.pow((9 - n) as u32);
        k = end;
    }
    let offset_s = if at(k, b'Z') && k + 1 == b.len() {
        0
    } else if matches!(b.get(k), Some(b'+' | b'-')) && b.len() == k + 6 && at(k + 3, b':') {
        let (Some(oh), Some(om)) = (digits(k + 1, 2), digits(k + 4, 2)) else {
            return Err(fail(shape));
        };
        if oh > 23 || om > 59 {
            return Err(fail("an offset is at most +23:59"));
        }
        let sign = if b[k] == b'-' { -1 } else { 1 };
        sign * (oh * 3600 + om * 60)
    } else {
        return Err(fail(shape));
    };
    check_date(y, mo, d).map_err(|e| fail(&e))?;
    check_time(h, mi, s, 0).map_err(|e| fail(&e))?;
    let secs = days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + s - offset_s;
    i64::try_from(secs as i128 * NS_PER_SEC as i128 + ns as i128)
        .ok()
        .ok_or_else(|| {
            fail("it is outside the range of an Instant (1677-09-21T00:12:43.145224192Z to 2262-04-11T23:47:16.854775807Z)")
        })
}

/// A zone path cut after `zoneinfo/`: `/usr/share/zoneinfo/Asia/Tokyo` is `Asia/Tokyo`.
fn from_path(p: &str) -> String {
    match p.rfind("zoneinfo/") {
        Some(k) => p[k + "zoneinfo/".len()..].to_string(),
        None => p.to_string(),
    }
}

/// The zone `TZ` names, if it is set and not empty: all that `time.local_zone()` may read
/// under a narrow `Env:TZ` grant (the interpreter denies the call there when this is
/// `None`, since the system's files need the whole of `Env`).
pub fn zone_from_tz() -> Option<String> {
    let tz = std::env::var("TZ").ok()?;
    let tz = tz.trim().trim_start_matches(':');
    (!tz.is_empty()).then(|| from_path(tz))
}

/// The machine's zone, for `time.local_zone()` (`Env`): `TZ` if it is set (without a leading
/// `:`, and a path under `zoneinfo/` cut to the name), then the target of `/etc/localtime`,
/// then `/etc/timezone`, else `UTC`.
pub fn local_zone() -> String {
    if let Some(z) = zone_from_tz() {
        return z;
    }
    if let Ok(target) = std::fs::read_link("/etc/localtime") {
        let t = target.to_string_lossy();
        if t.contains("zoneinfo/") {
            return from_path(&t);
        }
    }
    if let Ok(text) = std::fs::read_to_string("/etc/timezone") {
        let t = text.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    "UTC".to_string()
}

fn ok(v: Value) -> Value {
    Value::Ok(Box::new(v))
}

fn err(text: String) -> Value {
    Value::Err(Box::new(Value::Str(Text::from(text))))
}

fn ints(xs: &[i64]) -> Value {
    Value::Tuple(xs.iter().map(|n| Value::Int(*n)).collect())
}

/// The pure intrinsics of `std.time` (`__time_days` and the others). None for arguments of
/// other types than the signature's; `Err` for R006's message, which stops the run: an
/// invalid date given to a function that returns no `Result` (RFC 0011, 6).
pub fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    use Value::{Int, Str};
    let ints_of = |xs: &[Value]| -> Option<Vec<i64>> {
        xs.iter()
            .map(|a| match a {
                Int(x) => Some(*x),
                _ => None,
            })
            .collect()
    };
    Some(Ok(match (name, args) {
        ("__time_days", [Int(y), Int(m), Int(d)]) => match check_date(*y, *m, *d) {
            Ok(()) => Int(days_from_civil(*y, *m, *d)),
            Err(e) => return Some(Err(format!("time: {e}"))),
        },
        ("__time_civil", [Int(n)]) => {
            // The day numbers of -9999-01-01 and 9999-12-31.
            let (lo, hi) = (
                days_from_civil(MIN_YEAR, 1, 1),
                days_from_civil(MAX_YEAR, 12, 31),
            );
            if !(lo..=hi).contains(n) {
                return Some(Err(format!(
                    "time: the day {n} after 1970-01-01 is outside the years {MIN_YEAR} to {MAX_YEAR}"
                )));
            }
            let (y, m, d) = civil_from_days(*n);
            ints(&[y, m, d])
        }
        ("__time_check", [_, _, _, _, _, _, _]) => {
            let f = ints_of(args)?;
            match check_date(f[0], f[1], f[2]).and_then(|()| check_time(f[3], f[4], f[5], f[6])) {
                Ok(()) => ok(Value::Unit),
                Err(e) => err(e),
            }
        }
        ("__time_split", [Int(ns), Str(z)]) => match zone(z.as_str()) {
            Ok(tz) => ok(ints(&split(*ns, &tz))),
            Err(e) => err(e),
        },
        ("__time_join", [_, _, _, _, _, _, _, Str(z)]) => {
            let f: [i64; 7] = ints_of(&args[..7])?.try_into().ok()?;
            match check_date(f[0], f[1], f[2])
                .and_then(|()| check_time(f[3], f[4], f[5], f[6]))
                .and_then(|()| zone(z.as_str()))
                .and_then(|tz| join(f, &tz))
            {
                Ok(ns) => ok(Int(ns)),
                Err(e) => err(e),
            }
        }
        ("__time_format_rfc3339", [Int(ns)]) => Str(Text::from(format_rfc3339(*ns))),
        ("__time_parse_rfc3339", [Str(s)]) => match parse_rfc3339(s.as_str()) {
            Ok(ns) => ok(Int(ns)),
            Err(e) => err(e),
        },
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_round_trips_over_every_year() {
        let lo = days_from_civil(MIN_YEAR, 1, 1);
        let hi = days_from_civil(MAX_YEAR, 12, 31);
        let mut z = lo;
        while z <= hi {
            let (y, m, d) = civil_from_days(z);
            assert!(check_date(y, m, d).is_ok(), "{y}-{m}-{d}");
            assert_eq!(days_from_civil(y, m, d), z);
            z += 37;
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(days_from_civil(2000, 3, 1), 11017);
    }
}
