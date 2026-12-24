//! The solver side of `--prove`: the `Solver` trait, z3 as a subprocess, and reading
//! z3's answers (s-expressions) back into Drics values.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::encode::{Ctx, DataKind, Sort};
use crate::interp::Value;

/// Something that answers SMT-LIB 2 queries. `label` names the obligation, for
/// recordings; `query` is the whole script. The answer is the solver's standard output.
pub trait Solver {
    fn check(&mut self, label: &str, query: &str) -> Result<String, String>;
    /// What to print as the solver, such as its path.
    fn describe(&self) -> String;
}

/// z3, run once per query as `z3 -in -smt2 tactic.default_tactic=smt`.
pub struct Z3 {
    pub path: PathBuf,
    /// The per-query limit, used for a hard limit on the process as well.
    pub timeout_ms: u64,
}

impl Z3 {
    /// `DRICS_Z3`, else `z3` on `PATH`. The error says where it looked.
    pub fn find(timeout_ms: u64) -> Result<Z3, String> {
        if let Some(p) = std::env::var_os("DRICS_Z3") {
            let path = PathBuf::from(&p);
            if path.is_file() {
                return Ok(Z3 { path, timeout_ms });
            }
            return Err(format!(
                "`DRICS_Z3` is set to `{}`, which is not a file",
                path.display()
            ));
        }
        let paths = std::env::var_os("PATH").unwrap_or_default();
        for dir in std::env::split_paths(&paths) {
            for name in ["z3", "z3.exe"] {
                let p = dir.join(name);
                if p.is_file() {
                    return Ok(Z3 {
                        path: p,
                        timeout_ms,
                    });
                }
            }
        }
        Err("`DRICS_Z3` is not set and there is no `z3` on `PATH`".into())
    }
}

impl Solver for Z3 {
    fn check(&mut self, _label: &str, query: &str) -> Result<String, String> {
        // The query sets `:timeout`; the hard limit only guards against a solver that
        // ignores it.
        let hard = self.timeout_ms / 1000 + 10;
        let mut child = Command::new(&self.path)
            // The SMT core for every query: the tactic z3 4.8.12 picks by itself for
            // nonlinear integers never answers even `x * x >= 0`.
            .args(["-in", "-smt2", "tactic.default_tactic=smt"])
            .arg(format!("-T:{hard}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start `{}`: {e}", self.path.display()))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(query.as_bytes())
                .map_err(|e| format!("cannot write to the solver: {e}"))?;
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("the solver did not finish: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        if text.trim().is_empty() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!(
                "the solver gave no answer ({}){}",
                out.status,
                if err.trim().is_empty() {
                    String::new()
                } else {
                    format!(": {}", err.trim())
                }
            ));
        }
        Ok(text)
    }

    fn describe(&self) -> String {
        self.path.display().to_string()
    }
}

/// FNV-1a, 64 bits: names a query by its exact text, for recorded answers.
pub fn query_hash(text: &str) -> String {
    let h = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{h:016x}")
}

// ---------- s-expressions ----------

#[derive(Debug, Clone, PartialEq)]
pub enum Sexp {
    Atom(String),
    Str(String),
    List(Vec<Sexp>),
}

impl Sexp {
    fn atom(&self) -> Option<&str> {
        match self {
            Sexp::Atom(a) => Some(a),
            _ => None,
        }
    }
}

/// Reads every s-expression in `text`.
pub fn parse_all(text: &str) -> Result<Vec<Sexp>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut pos = 0;
    let mut out = vec![];
    loop {
        skip_space(&chars, &mut pos);
        if pos >= chars.len() {
            return Ok(out);
        }
        out.push(parse_one(&chars, &mut pos)?);
    }
}

fn skip_space(c: &[char], pos: &mut usize) {
    while *pos < c.len() {
        if c[*pos].is_whitespace() {
            *pos += 1;
        } else if c[*pos] == ';' {
            while *pos < c.len() && c[*pos] != '\n' {
                *pos += 1;
            }
        } else {
            break;
        }
    }
}

fn parse_one(c: &[char], pos: &mut usize) -> Result<Sexp, String> {
    skip_space(c, pos);
    match c.get(*pos) {
        None => Err("unexpected end of the solver's answer".into()),
        Some('(') => {
            *pos += 1;
            let mut items = vec![];
            loop {
                skip_space(c, pos);
                match c.get(*pos) {
                    None => return Err("unclosed `(` in the solver's answer".into()),
                    Some(')') => {
                        *pos += 1;
                        return Ok(Sexp::List(items));
                    }
                    _ => items.push(parse_one(c, pos)?),
                }
            }
        }
        Some(')') => Err("unexpected `)` in the solver's answer".into()),
        Some('"') => {
            *pos += 1;
            let mut s = String::new();
            loop {
                match c.get(*pos) {
                    None => return Err("unclosed string in the solver's answer".into()),
                    Some('"') if c.get(*pos + 1) == Some(&'"') => {
                        s.push('"');
                        *pos += 2;
                    }
                    Some('"') => {
                        *pos += 1;
                        return Ok(Sexp::Str(unescape(&s)?));
                    }
                    Some(ch) => {
                        s.push(*ch);
                        *pos += 1;
                    }
                }
            }
        }
        Some('|') => {
            *pos += 1;
            let mut s = String::new();
            while let Some(ch) = c.get(*pos) {
                *pos += 1;
                if *ch == '|' {
                    return Ok(Sexp::Atom(s));
                }
                s.push(*ch);
            }
            Err("unclosed `|` in the solver's answer".into())
        }
        Some(_) => {
            let mut s = String::new();
            while let Some(ch) = c.get(*pos) {
                if ch.is_whitespace() || *ch == '(' || *ch == ')' {
                    break;
                }
                s.push(*ch);
                *pos += 1;
            }
            Ok(Sexp::Atom(s))
        }
    }
}

/// z3's string escapes: `\u{XX}`, `\uXXXX`, and `\\`-free text otherwise.
fn unescape(s: &str) -> Result<String, String> {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\' && c.get(i + 1) == Some(&'u') {
            let (hex, next) = if c.get(i + 2) == Some(&'{') {
                let end = (i + 3..c.len())
                    .find(|&j| c[j] == '}')
                    .ok_or("bad `\\u{` escape")?;
                (c[i + 3..end].iter().collect::<String>(), end + 1)
            } else if i + 6 <= c.len() {
                (c[i + 2..i + 6].iter().collect::<String>(), i + 6)
            } else {
                out.push(c[i]);
                i += 1;
                continue;
            };
            match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                Some(ch) => out.push(ch),
                None => {
                    return Err(format!(
                        "the solver gave the character `\\u{{{hex}}}`, which is not valid"
                    ));
                }
            }
            i = next;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    Ok(out)
}

/// A Drics string as an SMT-LIB string literal: everything but printable ASCII is
/// escaped, so z3 counts characters as Drics does.
pub fn str_lit(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\"\""),
            ' '..='~' if ch != '\\' => out.push(ch),
            _ => out.push_str(&format!("\\u{{{:x}}}", ch as u32)),
        }
    }
    out.push('"');
    out
}

/// The solver's verdict and, for `sat`, the values asked for with `get-value`.
pub enum Answer {
    Sat(Vec<Sexp>),
    Unsat,
    Unknown(String),
}

/// Reads z3's output for a query that ends with `(check-sat)`, maybe `(get-value ...)`,
/// and `(get-info :reason-unknown)`.
pub fn read_answer(out: &str) -> Result<Answer, String> {
    let all = parse_all(out)?;
    // An error before the verdict means the query was wrong; after it, such as
    // `get-value` after `unsat`, it is expected.
    let verdict = all
        .iter()
        .position(|s| matches!(s.atom(), Some("sat" | "unsat" | "unknown")));
    for s in &all[..verdict.unwrap_or(all.len())] {
        if let Sexp::List(xs) = s
            && xs.first().and_then(|x| x.atom()) == Some("error")
        {
            let msg = match xs.get(1) {
                Some(Sexp::Str(m)) => m.clone(),
                _ => show(s),
            };
            return Err(format!("the solver rejected the query: {msg}"));
        }
    }
    let Some(v) = verdict else {
        let first = out.lines().next().unwrap_or("");
        return Err(format!("the solver answered `{first}`"));
    };
    let items = &all[v..];
    let first = &items[0];
    let reason = items.iter().find_map(|s| match s {
        Sexp::List(xs) if xs.len() == 2 && xs[0].atom() == Some(":reason-unknown") => {
            match &xs[1] {
                Sexp::Str(r) | Sexp::Atom(r) => Some(r.clone()),
                _ => None,
            }
        }
        _ => None,
    });
    match first.atom() {
        Some("unsat") => Ok(Answer::Unsat),
        Some("unknown") => Ok(Answer::Unknown(reason.unwrap_or_default())),
        Some("sat") => {
            // With nothing to ask the values of (a function without parameters or
            // branches), what follows `sat` is the `get-info` answer.
            let values = match items.get(1) {
                Some(Sexp::List(xs))
                    if xs
                        .first()
                        .and_then(|x| x.atom())
                        .is_some_and(|a| a.starts_with(':')) =>
                {
                    vec![]
                }
                Some(Sexp::List(pairs)) => pairs
                    .iter()
                    .map(|p| match p {
                        Sexp::List(kv) if kv.len() == 2 => Ok(kv[1].clone()),
                        _ => Err("the solver's values are not pairs".to_string()),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                _ => vec![],
            };
            Ok(Answer::Sat(values))
        }
        _ => Err("the solver gave no verdict".into()),
    }
}

// ---------- model values back to Drics values ----------

/// Converts a value from z3's model to a Drics value of sort `sort`.
pub fn to_value(cx: &Ctx, s: &Sexp, sort: &Sort) -> Result<Value, String> {
    let mut lets = vec![];
    value_in(cx, s, sort, &mut lets)
}

fn value_in(
    cx: &Ctx,
    s: &Sexp,
    sort: &Sort,
    lets: &mut Vec<(String, Sexp)>,
) -> Result<Value, String> {
    // `(let ((a!1 ...)) body)`, which z3 uses to share parts of a large value.
    if let Sexp::List(xs) = s
        && xs.len() == 3
        && xs[0].atom() == Some("let")
        && let Sexp::List(binds) = &xs[1]
    {
        let n = lets.len();
        for b in binds {
            if let Sexp::List(kv) = b
                && kv.len() == 2
                && let Some(name) = kv[0].atom()
            {
                lets.push((name.to_string(), kv[1].clone()));
            }
        }
        let v = value_in(cx, &xs[2], sort, lets);
        lets.truncate(n);
        return v;
    }
    if let Some(a) = s.atom()
        && let Some((_, bound)) = lets.iter().rev().find(|(n, _)| n == a)
    {
        let bound = bound.clone();
        return value_in(cx, &bound, sort, lets);
    }
    // `(as Opt<Int>.None Opt<Int>)` and other qualified constants.
    if let Sexp::List(xs) = s
        && xs.len() == 3
        && xs[0].atom() == Some("as")
    {
        return value_in(cx, &xs[1], sort, lets);
    }
    let bad = || {
        format!(
            "cannot read the solver's value `{}` as {}",
            show(s),
            sort.show()
        )
    };
    let (head, args): (&str, &[Sexp]) = match s {
        Sexp::Atom(a) => (a.as_str(), &[]),
        Sexp::List(xs) if !xs.is_empty() => match &xs[0] {
            Sexp::Atom(a) => (a.as_str(), &xs[1..]),
            // `((as Opt<Int>.Some Opt<Int>) 3)`
            Sexp::List(q) if q.len() == 3 && q[0].atom() == Some("as") => {
                (q[1].atom().ok_or_else(bad)?, &xs[1..])
            }
            _ => return Err(bad()),
        },
        Sexp::Str(text) => {
            return match sort {
                Sort::Str => Ok(Value::Str(crate::interp::Text::from(text.clone()))),
                _ => Err(bad()),
            };
        }
        _ => return Err(bad()),
    };
    match sort {
        Sort::Int => {
            let n: i128 = match (head, args) {
                (n, []) => n.parse().map_err(|_| bad())?,
                ("-", [x]) => -x
                    .atom()
                    .ok_or_else(bad)?
                    .parse::<i128>()
                    .map_err(|_| bad())?,
                _ => return Err(bad()),
            };
            i64::try_from(n)
                .map(Value::Int)
                .map_err(|_| format!("the solver's value {n} does not fit in Int"))
        }
        Sort::Bool => match head {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(bad()),
        },
        Sort::Unit => Ok(Value::Unit),
        Sort::Opt(t) => match (head.strip_prefix(&format!("{}.", sort.smt())), args) {
            (Some("None"), []) => Ok(Value::None),
            (Some("Some"), [x]) => Ok(Value::Some(Box::new(value_in(cx, x, t, lets)?))),
            _ => Err(bad()),
        },
        Sort::Res(t, e) => match (head.strip_prefix(&format!("{}.", sort.smt())), args) {
            (Some("Ok"), [x]) => Ok(Value::Ok(Box::new(value_in(cx, x, t, lets)?))),
            (Some("Err"), [x]) => Ok(Value::Err(Box::new(value_in(cx, x, e, lets)?))),
            _ => Err(bad()),
        },
        Sort::Str | Sort::Lost(_) => Err(bad()),
        Sort::List(t) => {
            let mut out = vec![];
            seq_items(cx, s, t, lets, &mut out)?;
            Ok(Value::List(out.into()))
        }
        Sort::Data(name) => match cx.data.get(name) {
            Some(DataKind::Record(fields)) => {
                if head != format!("R_{name}") || args.len() != fields.len() {
                    return Err(bad());
                }
                let mut out = vec![];
                for ((f, fs), a) in fields.iter().zip(args) {
                    out.push((f.clone(), value_in(cx, a, fs, lets)?));
                }
                Ok(Value::record(name, out))
            }
            Some(DataKind::Enum(vars)) => {
                let prefix = format!("V_{name}_");
                let vname = head.strip_prefix(&prefix).ok_or_else(bad)?;
                let (_, sorts) = vars.iter().find(|(v, _)| v == vname).ok_or_else(bad)?;
                if sorts.len() != args.len() {
                    return Err(bad());
                }
                let mut out = vec![];
                for (fs, a) in sorts.iter().zip(args) {
                    out.push(value_in(cx, a, fs, lets)?);
                }
                Ok(Value::variant(name, vname, out))
            }
            None => Err(bad()),
        },
    }
}

fn seq_items(
    cx: &Ctx,
    s: &Sexp,
    elem: &Sort,
    lets: &mut Vec<(String, Sexp)>,
    out: &mut Vec<Value>,
) -> Result<(), String> {
    if let Some(a) = s.atom()
        && let Some((_, bound)) = lets.iter().rev().find(|(n, _)| n == a)
    {
        let bound = bound.clone();
        return seq_items(cx, &bound, elem, lets, out);
    }
    match s {
        Sexp::Atom(a) if a == "seq.empty" => Ok(()),
        Sexp::List(xs) if xs.len() == 3 && xs[0].atom() == Some("as") => {
            seq_items(cx, &xs[1], elem, lets, out)
        }
        Sexp::List(xs) if xs.len() == 2 && xs[0].atom() == Some("seq.unit") => {
            out.push(value_in(cx, &xs[1], elem, lets)?);
            Ok(())
        }
        Sexp::List(xs) if !xs.is_empty() && xs[0].atom() == Some("seq.++") => {
            for x in &xs[1..] {
                seq_items(cx, x, elem, lets, out)?;
            }
            Ok(())
        }
        _ => Err(format!(
            "cannot read the solver's value `{}` as a list",
            show(s)
        )),
    }
}

pub fn show(s: &Sexp) -> String {
    match s {
        Sexp::Atom(a) => a.clone(),
        Sexp::Str(t) => str_lit(t),
        Sexp::List(xs) => format!("({})", xs.iter().map(show).collect::<Vec<_>>().join(" ")),
    }
}
