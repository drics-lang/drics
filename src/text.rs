//! Text with exact Drics behavior, shared by the interpreter (`interp.rs`) and by `drics_rt`,
//! the run-time library that `drics build` links into every native binary (RFC 0010,
//! Section 5.2 and open question 4). Both are compiled from this one file, so a float or a
//! string prints the same and a `Str` method gives the same answer on every engine, and the
//! messages of the run-time errors they can raise are written once.
//!
//! This file uses only `std`: `build.rs` compiles it into the static library without the
//! rest of the crate.

/// A Float as Drics prints it: a whole finite number with one decimal, and every other
/// number in Rust's shortest round-trip form, never with an exponent.
pub fn float_repr(x: f64) -> String {
    if x.fract() == 0.0 && x.is_finite() {
        format!("{x:.1}")
    } else {
        x.to_string()
    }
}

/// A Str as it appears inside other values and in messages: quoted, with only the escapes
/// a Drics string literal accepts (`\"`, `\\`, `\n`, `\r`, `\t`, and `\$` before `{`), so
/// that the text reads back as the same Str. Every other character, a control character
/// or `\u{200b}` too, is written as itself, as a literal may hold it.
pub fn str_repr(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    let mut cs = s.chars().peekable();
    while let Some(c) = cs.next() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '$' if cs.peek() == Some(&'{') => o.push_str("\\$"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// `.trim_start()` and `.trim_end()`: where the text without the white space at one end is.
pub fn trim_side(s: &str, start: bool) -> (usize, usize) {
    if start {
        (s.len() - s.trim_start().len(), s.len())
    } else {
        (0, s.trim_end().len())
    }
}

/// `.parse_float()`: the Float that `s`, trimmed, spells: digits with an optional sign, an
/// optional fraction and an optional exponent, as in `-2.5`, `3`, `.5` or `1e-3`. Not
/// `inf`, `NaN` or a hexadecimal number.
pub fn parse_float(s: &str) -> Option<f64> {
    let t = s.trim();
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    let (mant, exp) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let (whole, frac) = match mant.split_once('.') {
        Some((a, b)) => (a, b),
        None => (mant, ""),
    };
    let digits = |x: &str| x.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty() && frac.is_empty() || !digits(whole) || !digits(frac) {
        return None;
    }
    if let Some(e) = exp {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if e.is_empty() || !digits(e) {
            return None;
        }
    }
    t.parse::<f64>().ok()
}

/// The error of `.parse_float()` when `s` spells no number.
pub fn not_a_float(s: &str) -> String {
    format!("not a number: {}", str_repr(s))
}

/// `.pad_start(n, ch)` and `.pad_end(n, ch)`: `s` with `ch` added at one end until it has
/// `n` characters. `ch` is one character (checked by the caller).
pub fn pad(s: &str, n: i64, ch: &str, start: bool) -> String {
    let len = char_count(s) as i64;
    if n <= len {
        return s.to_string();
    }
    let fill = ch.repeat((n - len) as usize);
    if start {
        fill + s
    } else {
        s.to_string() + &fill
    }
}

/// R006 from `.pad_start()` or `.pad_end()` with a fill that is not one character.
pub fn pad_needs_one_char(name: &str, ch: &str) -> String {
    format!(
        "`.{name}()` needs a fill Str of one character, not {}",
        str_repr(ch)
    )
}

/// `x.fixed(digits)`: `x` with exactly `digits` digits after the point, rounded to the
/// nearest (`3.14159.fixed(2)` is `"3.14"`), an exact tie to even as C's `printf` and
/// Python's `format` do (`2.5.fixed(0)` is `"2"`; `.round()` takes a tie away from zero). A
/// NaN or an infinity prints as `float_repr` does.
pub fn fixed(x: f64, digits: usize) -> String {
    if x.is_finite() {
        format!("{x:.digits$}")
    } else {
        float_repr(x)
    }
}

/// The most digits `.fixed()` takes.
pub const MAX_FIXED_DIGITS: i64 = 20;

/// R006 from `.fixed()` with a count of digits outside 0 to `MAX_FIXED_DIGITS`.
pub fn fixed_out_of_range(n: i64) -> String {
    format!("`.fixed()` needs 0 to {MAX_FIXED_DIGITS} digits, not {n}")
}

/// Bytes as Drics prints them: `b"68 69"`, two lowercase hex digits for each byte.
pub fn bytes_repr(b: &[u8]) -> String {
    let parts: Vec<String> = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("b\"{}\"", parts.join(" "))
}

/// `b.utf8()`: the text the bytes spell, or where they stop being UTF-8.
pub fn utf8(b: &[u8]) -> Result<String, String> {
    match std::str::from_utf8(b) {
        Ok(s) => Ok(s.to_string()),
        Err(e) => Err(format!("invalid UTF-8 at byte {}", e.valid_up_to())),
    }
}

/// The number of characters of `s`, which `.len()` counts.
pub fn char_count(s: &str) -> usize {
    s.chars().count()
}

/// `.parse_int()`: the Int that `s`, trimmed, spells.
pub fn parse_int(s: &str) -> Option<i64> {
    s.trim().parse::<i64>().ok()
}

/// The error of `.parse_int()` (and `.parse_big()`) when `s` spells no integer.
pub fn not_an_integer(s: &str) -> String {
    format!("not an integer: {}", str_repr(s))
}

/// `.code()`: the code point of a Str of one character.
pub fn one_char_code(s: &str) -> Option<i64> {
    let mut cs = s.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) => Some(c as i64),
        _ => None,
    }
}

/// R006 from `.code()` on a Str that is not one character.
pub fn code_needs_one_char(s: &str) -> String {
    format!(
        "`.code()` needs a Str of one character, not {}",
        str_repr(s)
    )
}

pub fn is_digit(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

pub fn is_alpha(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphabetic())
}

pub fn is_space(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_whitespace())
}

/// The byte range of the characters `from..to` of `s`, which must be in bounds.
pub fn char_range(s: &str, from: usize, to: usize) -> (usize, usize) {
    let mut start = s.len();
    let mut end = s.len();
    for (n, (b, _)) in s.char_indices().enumerate() {
        if n == from {
            start = b;
        }
        if n == to {
            end = b;
            break;
        }
    }
    (start.min(end), end)
}

/// The byte range of the character `i` of `s`, if it has one.
pub fn char_at(s: &str, i: i64) -> Option<(usize, usize)> {
    let i = usize::try_from(i).ok()?;
    let (b, c) = s.char_indices().nth(i)?;
    Some((b, b + c.len_utf8()))
}

/// `.index_of(sub)` on a Str: the index, in characters, where `sub` first starts.
pub fn index_of(s: &str, sub: &str) -> Option<i64> {
    s.find(sub).map(|b| s[..b].chars().count() as i64)
}

/// The pieces that `.split(sep)`, `.chars()`, `.words()` and `.lines()` cut `s` into, as
/// byte ranges of `s`.
pub fn pieces(kind: Pieces, s: &str, sep: &str) -> Vec<(usize, usize)> {
    let base = s.as_ptr() as usize;
    let at = |p: &str| {
        let b = p.as_ptr() as usize - base;
        (b, b + p.len())
    };
    match kind {
        Pieces::Split => s.split(sep).map(at).collect(),
        Pieces::Chars => s
            .char_indices()
            .map(|(b, c)| (b, b + c.len_utf8()))
            .collect(),
        Pieces::Words => s.split_whitespace().map(at).collect(),
        Pieces::Lines => s.lines().map(at).collect(),
    }
}

/// What [`pieces`] cuts by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pieces {
    Split,
    Chars,
    Words,
    Lines,
}

impl Pieces {
    pub fn from_code(k: u32) -> Pieces {
        match k {
            0 => Pieces::Split,
            1 => Pieces::Chars,
            2 => Pieces::Words,
            _ => Pieces::Lines,
        }
    }
}

/// `.trim()`: the byte range of `s` without the white space around it.
pub fn trim(s: &str) -> (usize, usize) {
    let t = s.trim();
    if t.is_empty() {
        return (0, 0);
    }
    let b = t.as_ptr() as usize - s.as_ptr() as usize;
    (b, b + t.len())
}

pub fn upper(s: &str) -> String {
    s.to_uppercase()
}

pub fn lower(s: &str) -> String {
    s.to_lowercase()
}

pub fn reverse(s: &str) -> String {
    s.chars().rev().collect()
}

pub fn replace(s: &str, from: &str, to: &str) -> String {
    s.replace(from, to)
}

/// `from_code(n)`: the character with code point `n`.
pub fn from_code(n: i64) -> Option<String> {
    u32::try_from(n)
        .ok()
        .and_then(char::from_u32)
        .map(|c| c.to_string())
}

/// R006 from `from_code(n)`.
pub fn not_a_code_point(n: i64) -> String {
    format!("{n} is not a Unicode code point")
}

/// R003 from `.to_int()` on a Float that does not fit, which prints the Float in Rust's
/// `Display` form (no `.0`).
pub fn float_does_not_fit(x: f64) -> String {
    format!("{x} does not fit in Int")
}

/// Whether `.to_int()` can convert the Float: finite and in Int's range (2^63 is the first
/// Float that does not fit).
pub fn float_fits_int(x: f64) -> bool {
    x.is_finite() && (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&x)
}

/// R005 from `xs[i]` on a list.
pub fn list_index_out_of_bounds(i: i64, len: usize) -> String {
    format!("index {i} is out of bounds for a list of length {len}")
}

/// R005 from `s[i]` on a string.
pub fn str_index_out_of_bounds(i: i64, len: usize) -> String {
    format!("index {i} is out of bounds for a string of length {len}")
}

/// R005 from `.slice(from, to)`.
pub fn slice_out_of_bounds(from: i64, to: i64, len: i64) -> String {
    format!("slice({from}, {to}) is out of bounds for length {len}")
}

/// R005 from `.slice_from(from)`.
pub fn slice_from_out_of_bounds(from: i64, len: i64) -> String {
    format!("slice_from({from}) is out of bounds for length {len}")
}

/// R005 from `.insert(i, v)` on a list.
pub fn insert_out_of_bounds(i: i64, len: usize) -> String {
    format!("cannot insert at {i} in a list of length {len}")
}

/// R010 from `.repeat(n)`.
pub fn repeat_out_of_range(n: i64, max: i64) -> String {
    format!("`.repeat({n})` must make between 0 and {max} bytes")
}

/// R006 from `.pow(e)` on an Int with `e < 0`.
pub fn int_pow_negative(e: i64) -> String {
    format!("`.pow()` on an Int needs an exponent of 0 or more, not {e}")
}

/// `n.pow(e)` on Ints, `e >= 0`: None when it does not fit in an Int (R003).
pub fn int_pow(n: i64, e: i64) -> Option<i64> {
    u32::try_from(e).ok().and_then(|e| n.checked_pow(e))
}

/// R003 from `.pow(e)` on an Int that overflows.
pub fn int_pow_overflow(n: i64, e: i64) -> String {
    format!("integer overflow: {n}.pow({e}) does not fit in Int")
}

/// R006 from `.clamp(lo, hi)` with `lo > hi`.
pub fn clamp_order(lo: i64, hi: i64) -> String {
    format!("`.clamp({lo}, {hi})` needs the lower bound first")
}

/// R006 from `exit(n)` with a status outside 0 to 255.
pub fn exit_out_of_range(n: i64) -> String {
    format!("`exit` needs a status from 0 to 255, not {n}")
}

/// R006 from `.take(n)`, `.drop(n)`, `.chunks(n)` or `.windows(n)` with `n < least`.
pub fn count_too_small(name: &str, least: i64, n: i64) -> String {
    format!("`.{name}()` needs a count of at least {least}, not {n}")
}

/// The error of `read_stdin()` when standard input is not UTF-8.
pub fn stdin_not_utf8(valid_up_to: usize) -> String {
    format!("standard input: invalid UTF-8 at byte {valid_up_to}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_are_byte_ranges() {
        let s = "a,bé,,c";
        let p: Vec<&str> = pieces(Pieces::Split, s, ",")
            .into_iter()
            .map(|(a, b)| &s[a..b])
            .collect();
        assert_eq!(p, ["a", "bé", "", "c"]);
        let c: Vec<&str> = pieces(Pieces::Chars, "hé!", "")
            .into_iter()
            .map(|(a, b)| &"hé!"[a..b])
            .collect();
        assert_eq!(c, ["h", "é", "!"]);
        assert_eq!(char_range("héllo", 1, 3), (1, 4));
        assert_eq!(char_range("héllo", 2, 5), (3, 6));
        assert_eq!(char_range("ab", 2, 2), (2, 2));
        assert_eq!(char_at("hé", 1), Some((1, 3)));
        assert_eq!(char_at("hé", 2), None);
        assert_eq!(trim("  a b "), (2, 5));
        assert_eq!(trim("   "), (0, 0));
        assert_eq!(float_repr(1.0), "1.0");
        assert_eq!(float_repr(0.1 + 0.2), "0.30000000000000004");
        assert!(!float_fits_int(9_223_372_036_854_775_808.0));
        assert!(float_fits_int(-9_223_372_036_854_775_808.0));
    }
}
