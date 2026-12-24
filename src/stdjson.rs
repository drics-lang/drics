//! The Rust fast path of `std.json` (0.9.13; Hardik's JSON decision 3, docs/APPROVALS.md):
//! the pure intrinsics `__json_parse` and `__json_write`, which the tree-walker and the VM
//! run in place of the Drics functions `parse_reference` and `write_text_reference` of
//! `src/std/json.drc`.
//!
//! The Drics code stays the reference. This file follows it step by step, with the same
//! positions (characters, not bytes), the same messages and the same choices, so that both
//! give the same value or the same error text for every input; `tests/json_diff.rs` checks
//! that on fuzzed texts, valid and invalid, at every release. Native code runs the reference
//! itself ([`use_reference`]), and so do the other engines when `DRICS_JSON=reference` is set.

use std::collections::HashSet;
use std::sync::Arc;

use crate::ast::Program;
use crate::interp::{Text, Value, VariantTag};

/// The functions of `std.json` that have a fast path, and the reference each one stands for.
pub const FAST_PATHS: &[(&str, &str)] = &[
    ("std.json.parse", "std.json.parse_reference"),
    ("std.json.write_text", "std.json.write_text_reference"),
];

/// True when `DRICS_JSON=reference` asks the tree-walker and the VM for the Drics code.
pub fn reference_requested() -> bool {
    std::env::var("DRICS_JSON").is_ok_and(|v| v == "reference")
}

/// Gives each fast function of `prog` the body of its reference, so that the Drics code runs
/// (native code, and `DRICS_JSON=reference`). The two have the same parameters.
pub fn use_reference(prog: &mut Program) {
    for (fast, reference) in FAST_PATHS {
        let Some(body) = prog
            .fns
            .iter()
            .find(|f| f.name == *reference)
            .map(|f| f.body.clone())
        else {
            continue;
        };
        if let Some(f) = prog.fns.iter_mut().find(|f| f.name == *fast) {
            f.body = body;
        }
    }
}

const MAX_DEPTH: usize = 128;

/// The variants of `json.Value`, made once for each call.
struct Tags {
    null: Arc<VariantTag>,
    bool_: Arc<VariantTag>,
    int: Arc<VariantTag>,
    big: Arc<VariantTag>,
    float: Arc<VariantTag>,
    str_: Arc<VariantTag>,
    arr: Arc<VariantTag>,
    obj: Arc<VariantTag>,
}

const ENUM: &str = "std.json.Value";

impl Tags {
    fn new() -> Tags {
        let t = |n: &str| {
            Arc::new(VariantTag {
                enum_name: ENUM.into(),
                name: format!("std.json.{n}"),
            })
        };
        Tags {
            null: t("Null"),
            bool_: t("Bool"),
            int: t("Int"),
            big: t("Big"),
            float: t("Float"),
            str_: t("Str"),
            arr: t("Arr"),
            obj: t("Obj"),
        }
    }

    fn make(&self, tag: &Arc<VariantTag>, vals: Vec<Value>) -> Value {
        Value::Variant(tag.clone(), vals.into())
    }
}

// ---------------------------------------------------------------- reading

/// `__json_parse(text)`: `Ok(value)` or `Err(message)`, exactly as `parse_reference` gives.
pub fn parse(text: &str) -> Value {
    let cs: Vec<char> = text.chars().collect();
    let tags = Tags::new();
    match parse_chars(&cs, &tags) {
        Ok(v) => Value::Ok(Box::new(v)),
        Err(e) => Value::Err(Box::new(Value::Str(Text::from(e)))),
    }
}

fn line_col(cs: &[char], at: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;
    for c in &cs[..at.min(cs.len())] {
        if *c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn fail_at(cs: &[char], i: usize, why: &str, at: &str) -> String {
    let (line, col) = line_col(cs, i);
    format!("at {at}: {why} (line {line}, column {col})")
}

fn shown(cs: &[char], i: usize) -> String {
    match cs.get(i) {
        None => "the end of the text".into(),
        Some(c) if (*c as u32) < 32 => format!("a control character (code {})", *c as u32),
        Some(c) => format!("`{c}`"),
    }
}

fn escape_segment(key: &str) -> String {
    if key.contains('~') || key.contains('/') {
        key.replace('~', "~0").replace('/', "~1")
    } else {
        key.to_string()
    }
}

/// The JSON Pointer of the place being read (`place` in json.drc).
fn place(kinds: &[bool], arrs: &[Vec<Value>], keys: &[String]) -> String {
    let mut out = String::new();
    let mut a = 0;
    let mut o = 0;
    for k in kinds {
        if *k {
            out.push_str(&format!("/{}", arrs[a].len()));
            a += 1;
        } else {
            if o < keys.len() {
                out.push('/');
                out.push_str(&escape_segment(&keys[o]));
            }
            o += 1;
        }
    }
    out
}

fn hex_value(c: char) -> i64 {
    match c {
        '0'..='9' => c as i64 - 48,
        'a'..='f' => c as i64 - 87,
        'A'..='F' => c as i64 - 55,
        _ => -1,
    }
}

fn hex4(cs: &[char], at: usize) -> i64 {
    if at + 4 > cs.len() {
        return -1;
    }
    let mut n = 0;
    for c in &cs[at..at + 4] {
        let d = hex_value(*c);
        if d < 0 {
            return -1;
        }
        n = n * 16 + d;
    }
    n
}

fn text_of(cs: &[char]) -> String {
    cs.iter().collect()
}

fn code_char(k: i64) -> char {
    char::from_u32(k as u32).unwrap_or('\u{fffd}')
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\r' | '\t')
}

fn is_digit_at(cs: &[char], i: usize) -> bool {
    cs.get(i).is_some_and(|c| c.is_ascii_digit())
}

type Fail = (usize, String);

fn read_string(cs: &[char], i: usize) -> Result<(String, usize), Fail> {
    let n = cs.len();
    let mut j = i + 1;
    while j < n {
        let c = cs[j];
        if c == '"' {
            return Ok((text_of(&cs[i + 1..j]), j + 1));
        }
        if c == '\\' || (c as u32) < 32 {
            break;
        }
        j += 1;
    }
    let mut out = text_of(&cs[i + 1..j.min(n)]);
    while j < n {
        let c = cs[j];
        if c == '"' {
            return Ok((out, j + 1));
        }
        if (c as u32) < 32 {
            return Err((
                j,
                format!(
                    "a control character (code {}) in a string: write it as an escape, such as `\\n`",
                    c as u32
                ),
            ));
        }
        if c != '\\' {
            let start = j;
            j += 1;
            while j < n && cs[j] != '"' && cs[j] != '\\' && (cs[j] as u32) >= 32 {
                j += 1;
            }
            out.extend(&cs[start..j]);
            continue;
        }
        if j + 1 >= n {
            break;
        }
        let e = cs[j + 1];
        if e == 'u' {
            let hi = hex4(cs, j + 2);
            if hi < 0 {
                return Err((j, "`\\u` needs four hex digits".into()));
            }
            if (55296..=56319).contains(&hi) {
                let lo = if j + 7 < n && cs[j + 6] == '\\' && cs[j + 7] == 'u' {
                    hex4(cs, j + 8)
                } else {
                    -1
                };
                if !(56320..=57343).contains(&lo) {
                    let code = text_of(&cs[j + 2..j + 6]);
                    return Err((
                        j,
                        format!(
                            "a lone surrogate `\\u{code}`: a high surrogate needs a low one after it"
                        ),
                    ));
                }
                out.push(code_char(65536 + (hi - 55296) * 1024 + (lo - 56320)));
                j += 12;
            } else if (56320..=57343).contains(&hi) {
                let code = text_of(&cs[j + 2..j + 6]);
                return Err((
                    j,
                    format!(
                        "a lone surrogate `\\u{code}`: a low surrogate needs a high one before it"
                    ),
                ));
            } else {
                out.push(code_char(hi));
                j += 6;
            }
            continue;
        }
        let ch = match e {
            '"' => '"',
            '\\' => '\\',
            '/' => '/',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            _ => {
                return Err((
                    j,
                    format!(
                        "unknown escape `\\{e}`: JSON has `\\\"`, `\\\\`, `\\/`, `\\b`, `\\f`, `\\n`, `\\r`, `\\t` and `\\u`"
                    ),
                ));
            }
        };
        out.push(ch);
        j += 2;
    }
    Err((i, "this string is never closed".into()))
}

fn read_number(cs: &[char], i: usize, tags: &Tags) -> Result<(Value, usize), Fail> {
    let n = cs.len();
    let mut j = i;
    if cs[j] == '-' {
        j += 1;
    }
    if !is_digit_at(cs, j) {
        return Err((
            i,
            format!("expected a digit after `-`, found {}", shown(cs, j)),
        ));
    }
    if cs[j] == '0' {
        j += 1;
        if is_digit_at(cs, j) {
            return Err((
                i,
                "a number cannot start with `0` followed by more digits".into(),
            ));
        }
    } else {
        while j < n && cs[j].is_ascii_digit() {
            j += 1;
        }
    }
    let mut whole = true;
    if j < n && cs[j] == '.' {
        whole = false;
        j += 1;
        if !is_digit_at(cs, j) {
            return Err((
                j,
                format!("expected a digit after `.`, found {}", shown(cs, j)),
            ));
        }
        while j < n && cs[j].is_ascii_digit() {
            j += 1;
        }
    }
    if j < n && (cs[j] == 'e' || cs[j] == 'E') {
        whole = false;
        j += 1;
        if j < n && (cs[j] == '+' || cs[j] == '-') {
            j += 1;
        }
        if !is_digit_at(cs, j) {
            return Err((
                j,
                format!("expected a digit in the exponent, found {}", shown(cs, j)),
            ));
        }
        while j < n && cs[j].is_ascii_digit() {
            j += 1;
        }
    }
    let s = text_of(&cs[i..j]);
    if whole {
        if let Some(k) = crate::text::parse_int(&s) {
            return Ok((tags.make(&tags.int, vec![Value::Int(k)]), j));
        }
        if let Some(b) = crate::bigint::BigInt::parse(&s) {
            return Ok((tags.make(&tags.big, vec![Value::Big(Arc::new(b))]), j));
        }
    }
    match crate::text::parse_float(&s) {
        Some(f) if f.is_finite() => Ok((tags.make(&tags.float, vec![Value::Float(f)]), j)),
        _ => Err((i, format!("`{s}` is too large for a Float"))),
    }
}

fn starts(cs: &[char], i: usize, word: &str) -> bool {
    let w: Vec<char> = word.chars().collect();
    i + w.len() <= cs.len() && cs[i..i + w.len()] == w[..]
}

fn skip_ws(cs: &[char], mut i: usize) -> usize {
    while i < cs.len() && is_space(cs[i]) {
        i += 1;
    }
    i
}

fn parse_chars(cs: &[char], tags: &Tags) -> Result<Value, String> {
    let n = cs.len();
    let mut kinds: Vec<bool> = vec![];
    let mut arrs: Vec<Vec<Value>> = vec![];
    let mut objs: Vec<Vec<Value>> = vec![];
    let mut seen: Vec<HashSet<String>> = vec![];
    let mut keys: Vec<String> = vec![];
    let mut i = 0;
    loop {
        i = skip_ws(cs, i);
        let want_key = kinds.last() == Some(&false) && keys.len() < objs.len();
        if i >= n {
            let what = if want_key {
                "a key in quotes"
            } else {
                "a value"
            };
            return Err(fail_at(
                cs,
                i,
                &format!("expected {what}, found the end of the text"),
                &place(&kinds, &arrs, &keys),
            ));
        }
        let c = cs[i];
        if want_key {
            if c != '"' {
                return Err(fail_at(
                    cs,
                    i,
                    &format!("expected a key in quotes, found {}", shown(cs, i)),
                    &place(&kinds, &arrs, &keys),
                ));
            }
            let (k, next) = match read_string(cs, i) {
                Ok(r) => r,
                Err((at, why)) => return Err(fail_at(cs, at, &why, &place(&kinds, &arrs, &keys))),
            };
            if seen.last().is_some_and(|s| s.contains(&k)) {
                let why = format!("the key \"{k}\" appears twice in this object");
                keys.push(k);
                return Err(fail_at(cs, i, &why, &place(&kinds, &arrs, &keys)));
            }
            i = skip_ws(cs, next);
            if i >= n || cs[i] != ':' {
                let why = format!("expected `:` after the key \"{k}\", found {}", shown(cs, i));
                keys.push(k);
                return Err(fail_at(cs, i, &why, &place(&kinds, &arrs, &keys)));
            }
            keys.push(k);
            i += 1;
            continue;
        }
        let mut v;
        if c == '"' {
            match read_string(cs, i) {
                Ok((s, next)) => {
                    v = tags.make(&tags.str_, vec![Value::Str(Text::from(s))]);
                    i = next;
                }
                Err((at, why)) => return Err(fail_at(cs, at, &why, &place(&kinds, &arrs, &keys))),
            }
        } else if c == '[' || c == '{' {
            if kinds.len() >= MAX_DEPTH {
                return Err(fail_at(
                    cs,
                    i,
                    &format!("nested deeper than {MAX_DEPTH} levels"),
                    &place(&kinds, &arrs, &keys),
                ));
            }
            let close = if c == '[' { ']' } else { '}' };
            let j = skip_ws(cs, i + 1);
            if j < n && cs[j] == close {
                v = if c == '[' {
                    tags.make(&tags.arr, vec![Value::List(Arc::new(vec![]))])
                } else {
                    tags.make(&tags.obj, vec![Value::List(Arc::new(vec![]))])
                };
                i = j + 1;
            } else {
                kinds.push(c == '[');
                if c == '[' {
                    arrs.push(vec![]);
                } else {
                    objs.push(vec![]);
                    seen.push(HashSet::new());
                }
                i += 1;
                continue;
            }
        } else if c == '-' || is_digit_at(cs, i) {
            match read_number(cs, i, tags) {
                Ok((x, next)) => {
                    v = x;
                    i = next;
                }
                Err((at, why)) => return Err(fail_at(cs, at, &why, &place(&kinds, &arrs, &keys))),
            }
        } else if c == 't' && starts(cs, i, "true") {
            v = tags.make(&tags.bool_, vec![Value::Bool(true)]);
            i += 4;
        } else if c == 'f' && starts(cs, i, "false") {
            v = tags.make(&tags.bool_, vec![Value::Bool(false)]);
            i += 5;
        } else if c == 'n' && starts(cs, i, "null") {
            v = tags.make(&tags.null, vec![]);
            i += 4;
        } else {
            return Err(fail_at(
                cs,
                i,
                &format!("expected a value, found {}", shown(cs, i)),
                &place(&kinds, &arrs, &keys),
            ));
        }
        // `v` is complete: add it to the innermost container, closing containers as they end.
        loop {
            i = skip_ws(cs, i);
            let Some(&in_array) = kinds.last() else {
                if i < n {
                    return Err(fail_at(
                        cs,
                        i,
                        &format!("text after the value: {}", shown(cs, i)),
                        "",
                    ));
                }
                return Ok(v);
            };
            if in_array {
                if let Some(a) = arrs.last_mut() {
                    a.push(v);
                }
            } else {
                let k = keys.pop().unwrap_or_default();
                if let Some(s) = seen.last_mut() {
                    s.insert(k.clone());
                }
                if let Some(o) = objs.last_mut() {
                    o.push(Value::Tuple(vec![Value::Str(Text::from(k)), v]));
                }
            }
            let close = if in_array { ']' } else { '}' };
            if i < n && cs[i] == ',' {
                i += 1;
                break;
            }
            if i < n && cs[i] == close {
                i += 1;
                kinds.pop();
                v = if in_array {
                    let xs = arrs.pop().unwrap_or_default();
                    tags.make(&tags.arr, vec![Value::List(Arc::new(xs))])
                } else {
                    seen.pop();
                    let ms = objs.pop().unwrap_or_default();
                    tags.make(&tags.obj, vec![Value::List(Arc::new(ms))])
                };
                continue;
            }
            let what = if in_array {
                "an item of the array"
            } else {
                "a member of the object"
            };
            let mut at = place(&kinds, &arrs, &keys);
            if in_array {
                // The array's own pointer: the index of the next item is not the place.
                let tail = format!("/{}", arrs.last().map_or(0, |a| a.len()));
                at.truncate(at.len().saturating_sub(tail.len()));
            }
            return Err(fail_at(
                cs,
                i,
                &format!(
                    "expected `,` or `{close}` after {what}, found {}",
                    shown(cs, i)
                ),
                &at,
            ));
        }
    }
}

// ---------------------------------------------------------------- writing

/// `__json_write(v, step)`: the text `write_text_reference` gives, or None if `v` holds a
/// Float that is NaN or an infinity (then the Drics side stops the run with R701).
pub fn write(v: &Value, step: i64) -> Option<String> {
    let mut out = String::new();
    write_into(v, step, 0, &mut out)?;
    Some(out)
}

fn pad(out: &mut String, step: i64, level: i64) {
    out.push('\n');
    for _ in 0..(step * level).max(0) {
        out.push(' ');
    }
}

fn write_into(v: &Value, step: i64, level: i64, out: &mut String) -> Option<()> {
    let Value::Variant(tag, vals) = v else {
        out.push_str("null");
        return Some(());
    };
    let name = tag.name.strip_prefix("std.json.").unwrap_or(&tag.name);
    match (name, vals.first()) {
        ("Bool", Some(Value::Bool(b))) => out.push_str(if *b { "true" } else { "false" }),
        ("Int", Some(Value::Int(n))) => out.push_str(&n.to_string()),
        ("Big", Some(Value::Big(n))) => out.push_str(&n.to_string()),
        ("Float", Some(Value::Float(x))) => {
            if !x.is_finite() {
                return None;
            }
            out.push_str(&number(*x));
        }
        ("Str", Some(Value::Str(s))) => quote(s.as_str(), out),
        ("Arr", Some(Value::List(xs))) => {
            if xs.is_empty() {
                out.push_str("[]");
                return Some(());
            }
            out.push('[');
            for (k, x) in xs.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                if step >= 0 {
                    pad(out, step, level + 1);
                }
                write_into(x, step, level + 1, out)?;
            }
            if step >= 0 {
                pad(out, step, level);
            }
            out.push(']');
        }
        ("Obj", Some(Value::List(ms))) => {
            if ms.is_empty() {
                out.push_str("{}");
                return Some(());
            }
            out.push('{');
            for (k, m) in ms.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                if step >= 0 {
                    pad(out, step, level + 1);
                }
                let Value::Tuple(kv) = m else {
                    continue;
                };
                if let (Some(Value::Str(key)), Some(x)) = (kv.first(), kv.get(1)) {
                    quote(key.as_str(), out);
                    out.push_str(if step < 0 { ":" } else { ": " });
                    write_into(x, step, level + 1, out)?;
                }
            }
            if step >= 0 {
                pad(out, step, level);
            }
            out.push('}');
        }
        _ => out.push_str("null"),
    }
    Some(())
}

/// A string in quotes, with `"`, `\` and the control characters escaped (`quote`).
fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        let k = c as u32;
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ if k >= 32 => out.push(c),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            _ => out.push_str(&format!("\\u00{k:02x}")),
        }
    }
    out.push('"');
}

/// A finite Float as a JSON number that reads back as the same Float (`number`).
fn number(x: f64) -> String {
    let s = crate::text::float_repr(x);
    if s.chars().count() <= 24 {
        return s;
    }
    let neg = s.starts_with('-');
    let body = if neg { &s[1..] } else { &s[..] };
    let (whole, frac) = body.split_once('.').unwrap_or((body, ""));
    let digits: Vec<u8> = whole.bytes().chain(frac.bytes()).collect();
    let mut first = 0;
    while first < digits.len() && digits[first] == b'0' {
        first += 1;
    }
    if first == digits.len() {
        return s;
    }
    let sign = if neg { "-" } else { "" };
    let mut out = s.clone();
    let exp = whole.len() as i64 - 1 - first as i64;
    for p in 1..18 {
        let text = format!("{sign}{}", rounded(&digits, first, p, exp));
        if crate::text::parse_float(&text) == Some(x) {
            return text;
        }
        out = text;
    }
    out
}

/// The digits from `first` rounded to `p` significant ones, as `d.ddde<exp>` (`rounded`).
fn rounded(digits: &[u8], first: usize, p: usize, exp: i64) -> String {
    let mut keep: Vec<u8> = digits[first..(first + p).min(digits.len())]
        .iter()
        .map(|d| d - b'0')
        .collect();
    let mut e = exp;
    if first + p < digits.len() && digits[first + p] >= b'5' {
        let mut k = keep.len() as i64 - 1;
        while k >= 0 {
            let ku = k as usize;
            if keep[ku] < 9 {
                keep[ku] += 1;
                break;
            }
            keep[ku] = 0;
            if k == 0 {
                keep.insert(0, 1);
                keep.pop();
                e += 1;
                break;
            }
            k -= 1;
        }
    }
    while keep.len() > 1 && keep.last() == Some(&0) {
        keep.pop();
    }
    let ds: Vec<String> = keep.iter().map(|d| d.to_string()).collect();
    let rest = if ds.len() > 1 {
        ds[1..].join("")
    } else {
        "0".into()
    };
    format!("{}.{rest}e{e}", ds[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_take_the_shortest_exponent_form() {
        assert_eq!(number(1e300), "1.0e300");
        assert_eq!(number(5e-324), "5.0e-324");
        assert_eq!(number(0.1), "0.1");
    }
}
