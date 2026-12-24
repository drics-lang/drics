//! `std.regex` (RFC 0011, 5; release 0.9.13): the Rust half of `src/std/regex.drc`, on the
//! vendored `regex` crate, whose every search runs in time linear in the text ("worst case
//! O(m * n)"), so no pattern can make a run hang (ReDoS). The intrinsics are pure and
//! deterministic: the same pattern and text give the same answer on every machine.
//!
//! Positions are characters, as every Drics index is, converted from the crate's byte offsets
//! once per call. A pattern is at most [`MAX_PATTERN`] bytes and compiles to at most
//! [`SIZE_LIMIT`] bytes (RFC 0011, 5.2), so a server can compile a user's pattern safely.
//! `drics build` does not link the crate yet: native code refuses `std.regex` with E651.

use std::sync::Arc;

use crate::interp::{Text, Value};

/// A compiled pattern: the value of a `regex.Regex`, an opaque type (`builtins::OPAQUE`).
/// Two are equal when their patterns are, though Drics code cannot compare them.
#[derive(Debug)]
pub struct Handle(pub regex::Regex);

impl PartialEq for Handle {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_str() == other.0.as_str()
    }
}

/// The longest pattern `regex.new` takes, in bytes (4 KiB).
pub const MAX_PATTERN: usize = 4096;

/// The most memory a compiled pattern may take, in bytes (1 MiB).
pub const SIZE_LIMIT: usize = 1 << 20;

/// Why a pattern is not a Drics regex, and whether the reason is a feature that needs
/// backtracking (a backreference or look-around), which gets E700's linear-time fix.
pub struct Invalid {
    pub why: String,
    pub backtracking: bool,
}

/// The fix of E700, and the end of `regex.new`'s error, for a backreference or look-around.
pub const LINEAR_FIX: &str =
    "Drics regexes run in linear time; capture the part and compare it in code";

/// Compiles `pattern` with the limits of RFC 0011, 5.2.
pub fn compile(pattern: &str) -> Result<regex::Regex, Invalid> {
    if pattern.len() > MAX_PATTERN {
        return Err(Invalid {
            why: format!(
                "it is {} bytes long, and a pattern has at most {MAX_PATTERN}",
                pattern.len()
            ),
            backtracking: false,
        });
    }
    regex::RegexBuilder::new(pattern)
        .size_limit(SIZE_LIMIT)
        .dfa_size_limit(SIZE_LIMIT)
        .build()
        .map_err(|e| invalid(&e))
}

/// The engine's reason, in one line: the last `error: ...` line of its report, with the
/// part of the pattern it marks for a backreference or look-around.
fn invalid(e: &regex::Error) -> Invalid {
    match e {
        regex::Error::Syntax(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let why = lines
                .iter()
                .rev()
                .find_map(|l| l.strip_prefix("error: "))
                .unwrap_or("the pattern is not valid")
                .to_string();
            // A pattern of one line is shown indented by four spaces, and the line under it
            // marks the part with `^`.
            let marked = match (lines.get(1), lines.get(2)) {
                (Some(p), Some(m)) if p.starts_with("    ") && m.contains('^') => {
                    let pat: Vec<char> = p.chars().skip(4).collect();
                    let from = m.chars().position(|c| c == '^').unwrap_or(4);
                    let len = m.chars().skip(from).take_while(|c| *c == '^').count();
                    let from = from.saturating_sub(4);
                    pat.get(from..(from + len).min(pat.len()))
                        .map(|cs| cs.iter().collect::<String>())
                }
                _ => None,
            };
            let shown = |what: &str| match &marked {
                Some(m) if !m.is_empty() => format!("`{m}` ({what}) is not supported"),
                _ => format!("{what} is not supported"),
            };
            if why.starts_with("backreferences") {
                Invalid {
                    why: shown("a backreference"),
                    backtracking: true,
                }
            } else if why.starts_with("look-around") {
                Invalid {
                    why: shown("look-around"),
                    backtracking: true,
                }
            } else {
                Invalid {
                    why,
                    backtracking: false,
                }
            }
        }
        regex::Error::CompiledTooBig(n) => Invalid {
            why: format!("it compiles to more than {n} bytes (1 MiB)"),
            backtracking: false,
        },
        _ => Invalid {
            why: "the pattern is not valid".into(),
            backtracking: false,
        },
    }
}

/// A pattern as messages show it: whole up to 60 characters, else cut with `...`.
pub fn shown_pattern(p: &str) -> String {
    if p.chars().count() <= 60 {
        p.to_string()
    } else {
        p.chars().take(57).collect::<String>() + "..."
    }
}

/// The error text of `regex.new` for an invalid pattern.
pub fn new_error(pattern: &str, bad: &Invalid) -> String {
    let mut s = format!(
        "the regex `{}` is invalid: {}",
        shown_pattern(pattern),
        bad.why
    );
    if bad.backtracking {
        s.push_str(": ");
        s.push_str(LINEAR_FIX);
    }
    s
}

fn str_value(s: &str) -> Value {
    Value::Str(Text::from(s))
}

/// Byte offsets to character positions, for offsets visited left to right.
struct Chars<'t> {
    text: &'t str,
    byte: usize,
    chars: usize,
}

impl Chars<'_> {
    fn at(&mut self, byte: usize) -> i64 {
        if byte < self.byte {
            self.byte = 0;
            self.chars = 0;
        }
        self.chars += self.text[self.byte..byte].chars().count();
        self.byte = byte;
        self.chars as i64
    }
}

/// A match as the intrinsics give it: (text, start, end, groups, named groups).
fn match_value(re: &regex::Regex, caps: &regex::Captures, pos: &mut Chars) -> Value {
    let whole = caps.get(0);
    let (s, e, t) = match whole {
        Some(m) => (pos.at(m.start()), pos.at(m.end()), m.as_str()),
        None => (0, 0, ""),
    };
    let groups: Vec<Value> = (1..caps.len())
        .map(|i| match caps.get(i) {
            Some(m) => Value::Some(Box::new(str_value(m.as_str()))),
            None => Value::None,
        })
        .collect();
    let named: Vec<Value> = re
        .capture_names()
        .flatten()
        .filter_map(|n| {
            caps.name(n)
                .map(|m| Value::Tuple(vec![str_value(n), str_value(m.as_str())]))
        })
        .collect();
    Value::Tuple(vec![
        str_value(t),
        Value::Int(s),
        Value::Int(e),
        Value::List(Arc::new(groups)),
        Value::List(Arc::new(named)),
    ])
}

/// Performs the pure intrinsic `name` (`__regex_new` and the others); None if `name` is not
/// one of them or the arguments are not what its signature says.
pub fn call(name: &str, args: &[Value]) -> Option<Value> {
    use Value::Str;
    Some(match (name, args) {
        ("__regex_new", [Str(p)]) => match compile(p.as_str()) {
            Ok(re) => Value::Ok(Box::new(Value::Regex(Arc::new(Handle(re))))),
            Err(bad) => Value::Err(Box::new(str_value(&new_error(p.as_str(), &bad)))),
        },
        ("__regex_escape", [Str(t)]) => str_value(&regex::escape(t.as_str())),
        ("__regex_is_match", [Value::Regex(h), Str(t)]) => Value::Bool(h.0.is_match(t.as_str())),
        ("__regex_find", [Value::Regex(h), Str(t)]) => {
            let text = t.as_str();
            let mut pos = Chars {
                text,
                byte: 0,
                chars: 0,
            };
            match h.0.captures(text) {
                Some(c) => Value::Some(Box::new(match_value(&h.0, &c, &mut pos))),
                None => Value::None,
            }
        }
        ("__regex_find_all", [Value::Regex(h), Str(t)]) => {
            let text = t.as_str();
            let mut pos = Chars {
                text,
                byte: 0,
                chars: 0,
            };
            let all: Vec<Value> =
                h.0.captures_iter(text)
                    .map(|c| match_value(&h.0, &c, &mut pos))
                    .collect();
            Value::List(Arc::new(all))
        }
        ("__regex_replace_all", [Value::Regex(h), Str(t), Str(with)]) => {
            str_value(&h.0.replace_all(t.as_str(), with.as_str()))
        }
        ("__regex_split", [Value::Regex(h), Str(t)]) => Value::List(Arc::new(
            h.0.split(t.as_str()).map(str_value).collect::<Vec<_>>(),
        )),
        _ => return None,
    })
}
