#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

fn leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn month_len(y: i64, m: i64) -> i64 {
    match m {
        2 => if leap(y) { 29 } else { 28 },
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn day_of_week(date: &str) -> Result<Weekday, String> {
    let b = date.as_bytes();
    let fmt = || "bad format".to_string();
    if b.len() != 10 {
        return Err(fmt());
    }
    for (i, &c) in b.iter().enumerate() {
        let ok = if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() };
        if !ok {
            return Err(fmt());
        }
    }
    let num = |a: usize, z: usize| b[a..z].iter().fold(0i64, |n, &c| n * 10 + (c - b'0') as i64);
    let (y, m, d) = (num(0, 4), num(5, 7), num(8, 10));
    if y < 1583 {
        return Err("bad year".to_string());
    }
    if !(1..=12).contains(&m) {
        return Err("bad month".to_string());
    }
    if d < 1 || d > month_len(y, m) {
        return Err("bad day".to_string());
    }
    // Sakamoto's method: 0 = Sunday.
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let w = (yy + yy / 4 - yy / 100 + yy / 400 + t[(m - 1) as usize] + d) % 7;
    use Weekday::*;
    Ok([Sunday, Monday, Tuesday, Wednesday, Thursday, Friday, Saturday][w as usize])
}
