fn parse_time12(text: &str) -> Option<i64> {
    let (head, rest) = text.split_once(':')?;
    if head.is_empty() || head.len() > 2 || !head.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hour: i64 = head.parse().ok()?;
    if !(1..=12).contains(&hour) {
        return None;
    }
    let r = rest.as_bytes();
    if r.len() != 5 || r[2] != b' ' || !r[0].is_ascii_digit() || !r[1].is_ascii_digit() {
        return None;
    }
    let minutes = ((r[0] - b'0') * 10 + (r[1] - b'0')) as i64;
    if minutes > 59 {
        return None;
    }
    let base = match rest[3..].to_ascii_uppercase().as_str() {
        "AM" => 0,
        "PM" => 12,
        _ => return None,
    };
    Some((hour % 12 + base) * 60 + minutes)
}
