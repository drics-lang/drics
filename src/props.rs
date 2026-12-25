//! Property tests from contracts: `drics test --props` (RFC 0008, part A).
//!
//! For every function with `requires` or `ensures` and no effects, generate arguments
//! from the parameter types, keep those that satisfy `requires`, call the function, and
//! check its `ensures` and every other run-time check. A failure is shrunk to a small
//! counterexample and reported with its usual code (R002, R003, ...). Everything comes
//! from one seed, so a failure reproduces exactly.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

use crate::ast::*;
use crate::diag::{Diag, json_str};
use crate::interp::{Interp, MapItems, Probe, SetItems, Value, compare};
use crate::json::value_to_json;

/// The fixed default seed, so that every run, and every failure, reproduces.
pub const DEFAULT_SEED: u64 = 1;
/// Inputs that satisfy `requires`, per function.
pub const DEFAULT_CASES: usize = 200;
/// Calls and loop iterations one case may take before R501.
pub const FUEL: u64 = 200_000;
/// How deep generated values nest (lists in lists, recursive enums).
const MAX_DEPTH: usize = 4;
const MAX_LEN: usize = 32;
const SHRINK_STEPS: usize = 2_000;

#[derive(Debug, Clone)]
pub struct Options {
    pub seed: u64,
    pub cases: usize,
    /// `--only NAME`: test only this function.
    pub only: Option<String>,
    /// `--props=extreme`: Ints include the extremes (`i64::MIN`, `i64::MAX` and their
    /// neighbours) and any 64-bit value. Without it, Ints are within `ORDINARY` of 0, so
    /// an overflow is reported only when ordinary inputs cause it.
    pub extreme: bool,
}

/// Without `--props=extreme`, generated Ints are within this distance of 0.
pub const ORDINARY: i64 = 1_000_000;

pub enum Outcome {
    Passed {
        /// The cases that met `requires` and passed.
        cases: usize,
        /// The inputs generated, including those that did not meet `requires`.
        tried: usize,
    },
    /// The error with its usual code, and the `counterexample` object as JSON.
    Failed(Box<Diag>, String),
    /// W500, W501 or W502.
    Skipped(Box<Diag>),
}

pub struct FnReport {
    pub name: String,
    /// Whether the function has a `requires`, so that some inputs may be discarded.
    pub requires: bool,
    pub outcome: Outcome,
}

impl FnReport {
    /// `200 cases`, or for a function with `requires`, `230 cases, 200 met `requires``:
    /// a property that few inputs reach is close to vacuous, and this says so
    /// (programs/DOGFOOD.md, F6).
    pub fn cases_text(&self) -> Option<String> {
        match self.outcome {
            Outcome::Passed { cases, tried } if self.requires => {
                Some(format!("{tried} cases, {cases} met `requires`"))
            }
            Outcome::Passed { cases, .. } => Some(format!("{cases} cases")),
            _ => None,
        }
    }
}

pub struct Report {
    pub functions: Vec<FnReport>,
}

impl Report {
    /// Passed, failed, skipped.
    pub fn counts(&self) -> (usize, usize, usize) {
        let mut c = (0, 0, 0);
        for f in &self.functions {
            match f.outcome {
                Outcome::Passed { .. } => c.0 += 1,
                Outcome::Failed(..) => c.1 += 1,
                Outcome::Skipped(_) => c.2 += 1,
            }
        }
        c
    }
}

/// splitmix64: small, fast, and the same on every platform.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }

    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

/// FNV-1a, to give each function its own stream from the seed, so `--only` reproduces.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What `requires` says about one parameter, read from simple clauses.
#[derive(Debug, Clone, Default)]
struct Hint {
    lo: Option<i64>,
    hi: Option<i64>,
    min_len: usize,
}

fn int_const(e: &Expr) -> Option<i64> {
    match &e.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Unary {
            op: UnOp::Neg,
            expr,
        } => int_const(expr).and_then(i64::checked_neg),
        _ => None,
    }
}

fn var(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Var(n) => Some(n),
        _ => None,
    }
}

/// `xs.len()`
fn len_of(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Method {
            recv, name, args, ..
        } if name == "len" && args.is_empty() => var(recv),
        _ => None,
    }
}

/// Reads `n >= c`, `n < c`, `a <= b`, `xs.len() > 0`, `not xs.is_empty()` and their
/// conjunctions. Anything else is left to generate-and-filter.
fn read_hints(f: &FnDecl) -> (HashMap<String, Hint>, Vec<(String, String)>) {
    fn walk(e: &Expr, h: &mut HashMap<String, Hint>, le: &mut Vec<(String, String)>) {
        match &e.kind {
            ExprKind::Binary {
                op: BinOp::And,
                left,
                right,
            } => {
                walk(left, h, le);
                walk(right, h, le);
            }
            ExprKind::Unary {
                op: UnOp::Not,
                expr,
            } => {
                if let ExprKind::Method { recv, name, .. } = &expr.kind
                    && name == "is_empty"
                    && let Some(p) = var(recv)
                {
                    let e = h.entry(p.to_string()).or_default();
                    e.min_len = e.min_len.max(1);
                }
            }
            ExprKind::Binary { op, left, right } => {
                // Put the parameter on the left: `c < n` is `n > c`.
                let flip = |op: BinOp| match op {
                    BinOp::Lt => BinOp::Gt,
                    BinOp::Le => BinOp::Ge,
                    BinOp::Gt => BinOp::Lt,
                    BinOp::Ge => BinOp::Le,
                    o => o,
                };
                let (op, l, r) = if int_const(left).is_some() {
                    (flip(*op), &**right, &**left)
                } else {
                    (*op, &**left, &**right)
                };
                if let (Some(p), Some(c)) = (var(l), int_const(r)) {
                    let e = h.entry(p.to_string()).or_default();
                    let mut lo = |v: i64| e.lo = Some(e.lo.map_or(v, |x| x.max(v)));
                    match op {
                        BinOp::Ge => lo(c),
                        BinOp::Gt => lo(c.saturating_add(1)),
                        BinOp::Eq => lo(c),
                        _ => {}
                    }
                    let mut hi = |v: i64| e.hi = Some(e.hi.map_or(v, |x| x.min(v)));
                    match op {
                        BinOp::Le => hi(c),
                        BinOp::Lt => hi(c.saturating_sub(1)),
                        BinOp::Eq => hi(c),
                        _ => {}
                    }
                } else if let (Some(p), Some(c)) = (len_of(l), int_const(r)) {
                    let need = match op {
                        BinOp::Gt => c.saturating_add(1),
                        BinOp::Ge | BinOp::Eq => c,
                        BinOp::Ne if c == 0 => 1,
                        _ => 0,
                    };
                    let e = h.entry(p.to_string()).or_default();
                    e.min_len = e.min_len.max(need.clamp(0, MAX_LEN as i64) as usize);
                } else if let (Some(a), Some(b)) = (var(l), var(r)) {
                    match op {
                        BinOp::Le | BinOp::Lt => le.push((a.to_string(), b.to_string())),
                        BinOp::Ge | BinOp::Gt => le.push((b.to_string(), a.to_string())),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let (mut h, mut le) = (HashMap::new(), vec![]);
    for c in &f.requires {
        walk(&c.expr, &mut h, &mut le);
    }
    (h, le)
}

fn named(name: &str) -> TypeRef {
    TypeRef {
        name: name.into(),
        args: vec![],
        uses: vec![],
        at: 0,
    }
}

/// `t` with the type parameters in `subst` replaced.
fn resolve(t: &TypeRef, subst: &HashMap<String, TypeRef>) -> TypeRef {
    if t.args.is_empty()
        && let Some(s) = subst.get(&t.name)
    {
        return s.clone();
    }
    TypeRef {
        name: t.name.clone(),
        args: t.args.iter().map(|a| resolve(a, subst)).collect(),
        uses: t.uses.clone(),
        at: t.at,
    }
}

struct Gen<'p> {
    types: HashMap<&'p str, &'p TypeDecl>,
    enums: HashMap<&'p str, &'p EnumDecl>,
    rng: Rng,
    /// `--props=extreme`.
    extreme: bool,
}

const INT_EDGES: &[i64] = &[
    0, 1, -1, 2, -2, 10, -10, 100, -100, 1_000, ORDINARY, -ORDINARY,
];
/// Only with `--props=extreme`.
const INT_EXTREMES: &[i64] = &[i64::MIN, i64::MAX, i64::MIN + 1, i64::MAX - 1];
const FLOAT_EDGES: &[f64] = &[0.0, -0.0, 1.0, -1.0, 0.5, -2.5, 1e9, -1e9, 1e-9];
const STR_EDGES: &[&str] = &[
    "", " ", "a", "0", "abc", "a b", "é", "日本", "-1", "42", "\"", "\\", "\n", "\r\n", "\t",
    "${x}", "a\"b\\c", "😀",
];
const CHARS: &[char] = &[
    'a', 'b', 'c', 'x', 'z', 'A', 'Z', '0', '1', '9', ' ', '-', ',', '.', ':', '_', 'é', '日',
];
/// The characters that break printers and parsers: quotes, backslashes, line ends, other
/// control characters, `$` and braces (interpolation), and characters outside ASCII and
/// outside the Basic Multilingual Plane (programs/DOGFOOD.md, F6). One generated
/// character in `1 / TEXT_ONE_IN` is one of these.
const TEXT_CHARS: &[char] = &[
    '"',
    '\\',
    '\n',
    '\r',
    '\t',
    '\0',
    '\u{1}',
    '\u{1b}',
    '\u{7f}',
    '$',
    '{',
    '}',
    '\'',
    '/',
    '\u{a0}',
    '\u{85}',
    '\u{200b}',
    '\u{2028}',
    '\u{feff}',
    '\u{fffd}',
    'ß',
    'Ω',
    '😀',
    '𝄞',
    '\u{10ffff}',
];
const TEXT_ONE_IN: usize = 6;

impl<'p> Gen<'p> {
    fn new(prog: &'p Program, seed: u64) -> Self {
        Gen {
            types: prog.types.iter().map(|t| (t.name.as_str(), t)).collect(),
            enums: prog.enums.iter().map(|e| (e.name.as_str(), e)).collect(),
            rng: Rng(seed),
            extreme: false,
        }
    }

    fn decl_subst(params: &[TypeParam], args: &[TypeRef]) -> HashMap<String, TypeRef> {
        params
            .iter()
            .zip(args)
            .map(|(p, a)| (p.name.clone(), a.clone()))
            .collect()
    }

    /// Why `t` (already resolved) has no generator, or `None` if it has one.
    fn missing(&self, t: &TypeRef, seen: &mut Vec<String>) -> Option<TypeRef> {
        if t.is_fn() || t.name == "Fn" {
            return Some(t.clone());
        }
        match t.name.as_str() {
            "Int" | "Float" | "Bool" | "Str" | "Unit" | "BigInt" | "Bytes" => None,
            "List"
            | "Option"
            | "Result"
            | "Map"
            | "Tuple"
            | "Heap"
            | "Set"
            | crate::types::HASHMAP => t.args.iter().find_map(|a| self.missing(a, seen)),
            // An opaque type (`regex.Regex`) has values only from its intrinsics.
            name if crate::builtins::opaque(name).is_some() => Some(t.clone()),
            name => {
                if seen.iter().any(|s| s == name) {
                    return None;
                }
                seen.push(name.to_string());
                let r = if let Some(d) = self.types.get(name) {
                    let s = Self::decl_subst(&d.type_params, &t.args);
                    d.fields
                        .iter()
                        .find_map(|(_, ft)| self.missing(&resolve(ft, &s), seen))
                } else if let Some(d) = self.enums.get(name) {
                    let s = Self::decl_subst(&d.type_params, &t.args);
                    d.variants
                        .iter()
                        .flat_map(|v| &v.fields)
                        .find_map(|ft| self.missing(&resolve(ft, &s), seen))
                } else {
                    Some(t.clone())
                };
                seen.pop();
                r
            }
        }
    }

    fn int(&mut self, size: usize, hint: &Hint) -> i64 {
        let r = self.rng.below(10);
        let mut v = if r < 3 {
            if self.extreme && self.rng.below(3) == 0 {
                *self.rng.pick(INT_EXTREMES)
            } else {
                *self.rng.pick(INT_EDGES)
            }
        } else if r < 8 {
            let span = 1i64 << (size.min(10) + 2);
            (self.rng.next() % (2 * span as u64 + 1)) as i64 - span
        } else if self.extreme {
            self.rng.next() as i64
        } else {
            (self.rng.next() % (2 * ORDINARY as u64 + 1)) as i64 - ORDINARY
        };
        let (lo, hi) = (hint.lo, hint.hi);
        if lo.is_some() || hi.is_some() {
            // The bounds themselves, and values just inside them, are the usual edges.
            if self.rng.below(4) == 0 {
                let mut edges = vec![];
                if let Some(l) = lo {
                    edges.extend([Some(l), l.checked_add(1)]);
                }
                if let Some(h) = hi {
                    edges.extend([Some(h), h.checked_sub(1)]);
                }
                let edges: Vec<i64> = edges.into_iter().flatten().collect();
                v = *self.rng.pick(&edges);
            }
            let (l, h) = (
                lo.unwrap_or(i64::MIN) as i128,
                hi.unwrap_or(i64::MAX) as i128,
            );
            let x = v as i128;
            if l <= h && (x < l || x > h) {
                let fold = |d: i128| d.rem_euclid(1000);
                let y = match (lo, hi) {
                    (Some(_), Some(_)) => l + (x - l).rem_euclid(h - l + 1),
                    (Some(_), None) => l + fold(l - x),
                    _ => h - fold(x - h),
                };
                v = y.clamp(l, h) as i64;
            }
        }
        v
    }

    fn string(&mut self, size: usize, min_len: usize) -> String {
        let mut s = if self.rng.below(4) == 0 {
            self.rng.pick(STR_EDGES).to_string()
        } else {
            let n = self.rng.below(2 * size + 2);
            (0..n).map(|_| self.char()).collect()
        };
        while s.chars().count() < min_len {
            s.push(*self.rng.pick(CHARS));
        }
        s
    }

    /// One generated character: mostly ordinary, sometimes one of `TEXT_CHARS`.
    fn char(&mut self) -> char {
        if self.rng.below(TEXT_ONE_IN) == 0 {
            *self.rng.pick(TEXT_CHARS)
        } else {
            *self.rng.pick(CHARS)
        }
    }

    fn len(&mut self, size: usize, depth: usize, min_len: usize) -> usize {
        let n = if depth >= MAX_DEPTH {
            0
        } else if self.rng.below(3) == 0 {
            self.rng.below(3)
        } else {
            self.rng.below((4 * size).clamp(1, MAX_LEN) + 1)
        };
        n.max(min_len).min(MAX_LEN)
    }

    /// A random value of the resolved type `t`. `None` only if the type cannot be built
    /// within the depth limit.
    fn value(&mut self, t: &TypeRef, size: usize, depth: usize, hint: &Hint) -> Option<Value> {
        if depth > 3 * MAX_DEPTH {
            return None;
        }
        let arg = |i: usize| t.args.get(i).cloned().unwrap_or_else(|| named("Int"));
        let none = Hint::default();
        Some(match t.name.as_str() {
            "Int" => Value::Int(self.int(size, hint)),
            "Float" => Value::Float(if self.rng.below(3) == 0 {
                *self.rng.pick(FLOAT_EDGES)
            } else {
                (self.rng.below(4001) as f64 - 2000.0) / 8.0
            }),
            "Bool" => Value::Bool(self.rng.below(2) == 1),
            "Unit" => Value::Unit,
            "BigInt" => Value::Big(Arc::new(crate::bigint::BigInt::from_i64(
                self.int(size, &none),
            ))),
            "Heap" => {
                let n = self.len(size, depth, 0);
                let et = arg(0);
                let mut h = crate::interp::HeapItems::default();
                for _ in 0..n {
                    h.push(self.value(&et, size, depth + 1, &none)?);
                }
                Value::Heap(Arc::new(h))
            }
            "Str" => Value::Str(crate::interp::Text::from(self.string(size, hint.min_len))),
            // Bytes: often text, so that `.utf8()` succeeds, sometimes any byte at all.
            "Bytes" => {
                if self.rng.below(2) == 0 {
                    Value::Bytes(self.string(size, 0).into_bytes().into())
                } else {
                    let n = self.len(size, depth, 0);
                    Value::Bytes((0..n).map(|_| self.rng.below(256) as u8).collect())
                }
            }
            "Set" => {
                let n = self.len(size, depth, 0);
                let et = arg(0);
                let mut items = SetItems::default();
                for _ in 0..n {
                    items.add(self.value(&et, size, depth + 1, &none)?);
                }
                Value::Set(Arc::new(items))
            }
            "List" => {
                let n = self.len(size, depth, hint.min_len);
                let et = arg(0);
                let mut items = Vec::with_capacity(n);
                for _ in 0..n {
                    items.push(self.value(&et, size, depth + 1, &none)?);
                }
                Value::List(Arc::new(items))
            }
            "Map" => {
                let n = self.len(size, depth, hint.min_len);
                let (kt, vt) = (arg(0), arg(1));
                let mut entries: Vec<(Value, Value)> = vec![];
                for _ in 0..n {
                    let k = self.value(&kt, size, depth + 1, &none)?;
                    let v = self.value(&vt, size, depth + 1, &none)?;
                    entries.push((k, v));
                }
                sort_entries(&mut entries);
                Value::Map(Arc::new(MapItems::from_entries(entries)))
            }
            crate::types::HASHMAP => {
                let n = self.len(size, depth, hint.min_len);
                let (kt, vt) = (arg(0), arg(1));
                let mut entries: Vec<(Value, Value)> = vec![];
                for _ in 0..n {
                    let k = self.value(&kt, size, depth + 1, &none)?;
                    let v = self.value(&vt, size, depth + 1, &none)?;
                    entries.push((k, v));
                }
                Value::HMap(Arc::new(crate::interp::HashItems::from_entries(entries)))
            }
            "Option" => {
                if self.rng.below(4) == 0 || depth >= MAX_DEPTH {
                    Value::None
                } else {
                    Value::Some(Box::new(self.value(&arg(0), size, depth + 1, &none)?))
                }
            }
            "Result" => {
                if self.rng.below(2) == 0 {
                    Value::Ok(Box::new(self.value(&arg(0), size, depth + 1, &none)?))
                } else {
                    Value::Err(Box::new(self.value(&arg(1), size, depth + 1, &none)?))
                }
            }
            "Tuple" => {
                let mut items = vec![];
                for a in &t.args {
                    items.push(self.value(a, size, depth + 1, &none)?);
                }
                Value::Tuple(items)
            }
            name => {
                if let Some(d) = self.types.get(name).copied() {
                    let s = Self::decl_subst(&d.type_params, &t.args);
                    let mut fields = vec![];
                    for (fname, ft) in &d.fields {
                        let v = self.value(&resolve(ft, &s), size, depth + 1, &none)?;
                        fields.push((fname.clone(), v));
                    }
                    Value::record(name, fields)
                } else {
                    let d = self.enums.get(name).copied()?;
                    let s = Self::decl_subst(&d.type_params, &t.args);
                    // Deep down, prefer variants that do not hold the enum again, so
                    // that recursive enums end.
                    let shallow: Vec<&Variant> = d
                        .variants
                        .iter()
                        .filter(|v| v.fields.iter().all(|f| !mentions(f, name)))
                        .collect();
                    let v = if depth >= MAX_DEPTH && !shallow.is_empty() {
                        *self.rng.pick(&shallow)
                    } else {
                        self.rng.pick(&d.variants)
                    };
                    let mut vals = vec![];
                    for ft in &v.fields {
                        vals.push(self.value(&resolve(ft, &s), size, depth + 1, &none)?);
                    }
                    Value::variant(name, &v.name, vals)
                }
            }
        })
    }

    /// The simplest value of `t`: 0, "", false, [], None, the first variant.
    fn simplest(&self, t: &TypeRef, depth: usize, hint: &Hint) -> Option<Value> {
        if depth > 3 * MAX_DEPTH {
            return None;
        }
        let none = Hint::default();
        let arg = |i: usize| t.args.get(i).cloned().unwrap_or_else(|| named("Int"));
        Some(match t.name.as_str() {
            "Int" => Value::Int(0i64.clamp(
                hint.lo.unwrap_or(i64::MIN),
                hint.hi.unwrap_or(i64::MAX).max(hint.lo.unwrap_or(i64::MIN)),
            )),
            "Float" => Value::Float(0.0),
            "Bool" => Value::Bool(false),
            "Unit" => Value::Unit,
            "Str" => Value::Str(crate::interp::Text::from("a".repeat(hint.min_len))),
            "List" => {
                let et = arg(0);
                let mut items = vec![];
                for _ in 0..hint.min_len {
                    items.push(self.simplest(&et, depth + 1, &none)?);
                }
                Value::List(Arc::new(items))
            }
            "Map" => Value::Map(Arc::new(MapItems::default())),
            crate::types::HASHMAP => Value::HMap(Arc::default()),
            "BigInt" => Value::Big(Arc::new(crate::bigint::BigInt::zero())),
            "Heap" => Value::Heap(Arc::new(crate::interp::HeapItems::default())),
            "Set" => Value::Set(Arc::default()),
            "Bytes" => Value::Bytes(Arc::from(Vec::new())),
            "Option" => Value::None,
            "Result" => Value::Ok(Box::new(self.simplest(&arg(0), depth + 1, &none)?)),
            "Tuple" => Value::Tuple(
                t.args
                    .iter()
                    .map(|a| self.simplest(a, depth + 1, &none))
                    .collect::<Option<Vec<_>>>()?,
            ),
            name => {
                if let Some(d) = self.types.get(name) {
                    let s = Self::decl_subst(&d.type_params, &t.args);
                    let mut fields = vec![];
                    for (fname, ft) in &d.fields {
                        fields.push((
                            fname.clone(),
                            self.simplest(&resolve(ft, &s), depth + 1, &none)?,
                        ));
                    }
                    Value::record(name, fields)
                } else {
                    let d = self.enums.get(name)?;
                    let s = Self::decl_subst(&d.type_params, &t.args);
                    let v = d
                        .variants
                        .iter()
                        .find(|v| v.fields.iter().all(|f| !mentions(f, name)))
                        .unwrap_or(&d.variants[0]);
                    let mut vals = vec![];
                    for ft in &v.fields {
                        vals.push(self.simplest(&resolve(ft, &s), depth + 1, &none)?);
                    }
                    Value::variant(name, &v.name, vals)
                }
            }
        })
    }
}

fn mentions(t: &TypeRef, name: &str) -> bool {
    t.name == name || t.args.iter().any(|a| mentions(a, name))
}

/// Map entries in key order, with no key twice, as the interpreter keeps them.
fn sort_entries(entries: &mut Vec<(Value, Value)>) {
    entries.sort_by(|a, b| compare(&a.0, &b.0).unwrap_or(Ordering::Equal));
    entries.dedup_by(|a, b| compare(&a.0, &b.0) == Some(Ordering::Equal));
}

/// Simpler values to try in place of `v` when shrinking a counterexample (also
/// `--prove`'s, in `prove.rs`).
pub(crate) fn shrinks(v: &Value) -> Vec<Value> {
    let mut out = vec![];
    match v {
        Value::Int(n) if *n != 0 => {
            // 0, then values ever closer to `n`: the first that still fails is kept.
            out.push(Value::Int(0));
            if *n < 0 && *n != i64::MIN {
                out.push(Value::Int(-n));
            }
            for k in 1..64 {
                let c = n - (n >> k);
                if c != *n && !out.contains(&Value::Int(c)) {
                    out.push(Value::Int(c));
                }
            }
            out.push(Value::Int(n - n.signum()));
        }
        Value::Float(x) if *x != 0.0 => {
            out.push(Value::Float(0.0));
            if x.trunc() != *x {
                out.push(Value::Float(x.trunc()));
            }
            if x.abs() > 1e-3 {
                out.push(Value::Float(x / 2.0));
            }
        }
        Value::Bool(true) => out.push(Value::Bool(false)),
        Value::Str(s) if !s.is_empty() => {
            let cs: Vec<char> = s.chars().collect();
            out.push(Value::Str(crate::interp::Text::from(String::new())));
            let half = cs.len() / 2;
            if half > 0 {
                out.push(Value::Str(cs[..half].iter().collect()));
                out.push(Value::Str(cs[half..].iter().collect()));
            }
            for i in 0..cs.len().min(12) {
                let mut c = cs.clone();
                c.remove(i);
                out.push(Value::Str(c.into_iter().collect()));
            }
            if let Some(i) = cs.iter().position(|c| *c != 'a') {
                let mut c = cs.clone();
                c[i] = 'a';
                out.push(Value::Str(c.into_iter().collect()));
            }
        }
        Value::List(xs) if !xs.is_empty() => {
            out.push(Value::List(Arc::new(vec![])));
            let half = xs.len() / 2;
            if half > 0 {
                out.push(Value::List(Arc::new(xs[..half].to_vec())));
                out.push(Value::List(Arc::new(xs[half..].to_vec())));
            }
            for i in 0..xs.len().min(16) {
                let mut c = xs.to_vec();
                c.remove(i);
                out.push(Value::List(Arc::new(c)));
            }
            for i in 0..xs.len().min(8) {
                for s in shrinks(&xs[i]) {
                    let mut c = xs.to_vec();
                    c[i] = s;
                    out.push(Value::List(Arc::new(c)));
                }
            }
        }
        Value::Bytes(bs) if !bs.is_empty() => {
            // As a List of Ints: shorter first, then each byte toward 0.
            out.push(Value::Bytes(Arc::from(&[][..])));
            let half = bs.len() / 2;
            if half > 0 {
                out.push(Value::Bytes(Arc::from(&bs[..half])));
                out.push(Value::Bytes(Arc::from(&bs[half..])));
            }
            for i in 0..bs.len().min(16) {
                let mut c = bs.to_vec();
                c.remove(i);
                out.push(Value::Bytes(Arc::from(c)));
            }
            for i in 0..bs.len().min(8) {
                for s in [0, bs[i] / 2] {
                    if s != bs[i] {
                        let mut c = bs.to_vec();
                        c[i] = s;
                        out.push(Value::Bytes(Arc::from(c)));
                    }
                }
            }
        }
        Value::Set(items) if !items.0.is_empty() => {
            let xs = items.to_vec();
            out.push(Value::Set(Arc::new(SetItems::default())));
            for i in 0..xs.len().min(16) {
                let mut c = xs.clone();
                c.remove(i);
                out.push(Value::Set(Arc::new(c.into_iter().collect())));
            }
        }
        Value::Map(es) if !es.is_empty() => {
            let es = es.to_vec();
            out.push(Value::Map(Arc::new(MapItems::default())));
            for i in 0..es.len().min(16) {
                let mut c = es.clone();
                c.remove(i);
                out.push(Value::Map(Arc::new(MapItems::from_entries(c))));
            }
            for i in 0..es.len().min(8) {
                for s in shrinks(&es[i].1) {
                    let mut c = es.clone();
                    c[i].1 = s;
                    out.push(Value::Map(Arc::new(MapItems::from_entries(c))));
                }
            }
        }
        Value::HMap(es) if !es.is_empty() => {
            let es: Vec<(Value, Value)> = es.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            let hmap = |c: Vec<(Value, Value)>| {
                Value::HMap(Arc::new(crate::interp::HashItems::from_entries(c)))
            };
            out.push(hmap(vec![]));
            for i in 0..es.len().min(16) {
                let mut c = es.clone();
                c.remove(i);
                out.push(hmap(c));
            }
            for i in 0..es.len().min(8) {
                for s in shrinks(&es[i].1) {
                    let mut c = es.clone();
                    c[i].1 = s;
                    out.push(hmap(c));
                }
            }
        }
        Value::Some(x) => {
            out.push(Value::None);
            out.extend(shrinks(x).into_iter().map(|s| Value::Some(Box::new(s))));
        }
        Value::Ok(x) => out.extend(shrinks(x).into_iter().map(|s| Value::Ok(Box::new(s)))),
        Value::Err(x) => out.extend(shrinks(x).into_iter().map(|s| Value::Err(Box::new(s)))),
        Value::Tuple(xs) => {
            for i in 0..xs.len() {
                for s in shrinks(&xs[i]) {
                    let mut c = xs.clone();
                    c[i] = s;
                    out.push(Value::Tuple(c));
                }
            }
        }
        Value::Struct(shape, fs) => {
            for i in 0..fs.len() {
                for s in shrinks(&fs[i]) {
                    let mut c = fs.to_vec();
                    c[i] = s;
                    out.push(Value::Struct(shape.clone(), c.into()));
                }
            }
        }
        Value::Variant(tag, xs) => {
            for i in 0..xs.len() {
                for s in shrinks(&xs[i]) {
                    let mut c = xs.to_vec();
                    c[i] = s;
                    out.push(Value::Variant(tag.clone(), c.into()));
                }
            }
        }
        _ => {}
    }
    out
}

fn show_args(f: &FnDecl, args: &[Value]) -> String {
    f.params
        .iter()
        .zip(args)
        .map(|(p, v)| format!("{} = {}", p.name, v.repr()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn args_json(f: &FnDecl, args: &[Value]) -> String {
    let parts: Vec<String> = f
        .params
        .iter()
        .zip(args)
        .map(|(p, v)| format!("{}:{}", json_str(&p.name), value_to_json(v)))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn call_text(f: &FnDecl, args: &[Value]) -> String {
    let parts: Vec<String> = args.iter().map(|v| v.repr()).collect();
    format!("{}({})", f.name, parts.join(", "))
}

/// Runs `--props` on every function with contracts.
pub fn run(prog: &Program, file_name: &str, opts: &Options) -> Report {
    let mut it = Interp::new(prog, false);
    let mut functions = vec![];
    it.on_big_stack(|it| {
        for f in &prog.fns {
            // The standard library's contracts are the toolchain's to test (`std.random.int`
            // has `requires lo < hi`), not the program's, as with its `test` blocks.
            if f.name == "main"
                || f.name.starts_with("std.")
                || (f.requires.is_empty() && f.ensures.is_empty())
            {
                continue;
            }
            if opts.only.as_ref().is_some_and(|o| *o != f.name) {
                continue;
            }
            let outcome = test_fn(it, prog, f, file_name, opts);
            functions.push(FnReport {
                name: f.name.clone(),
                requires: !f.requires.is_empty(),
                outcome,
            });
        }
    });
    Report { functions }
}

fn test_fn<'p>(
    it: &mut Interp<'p>,
    prog: &'p Program,
    f: &'p FnDecl,
    file_name: &str,
    opts: &Options,
) -> Outcome {
    let mut g = Gen::new(prog, opts.seed ^ fnv(&f.name));
    g.extreme = opts.extreme;
    // Type parameters are tried at Int for the first half of the cases, then at Str.
    let at = |ty: &str| -> HashMap<String, TypeRef> {
        f.type_params
            .iter()
            .map(|p| (p.name.clone(), named(ty)))
            .collect()
    };
    let (int_subst, str_subst) = (at("Int"), at("Str"));
    for p in &f.params {
        if let Some(t) = g.missing(&resolve(&p.ty, &int_subst), &mut vec![]) {
            return Outcome::Skipped(Box::new(
                Diag::warning(
                    "W500",
                    format!(
                        "`{}` was not property-tested: parameter `{}` has type `{t}`, which has no generator",
                        f.name, p.name
                    ),
                    p.at,
                )
                .with_fix(format!(
                    "give `{}` a test, or a wrapper without function parameters",
                    f.name
                )),
            ));
        }
    }
    if !f.uses.is_empty() {
        let effects: Vec<String> = f.uses.iter().map(|(u, _)| format!("`{u}`")).collect();
        return Outcome::Skipped(Box::new(
            Diag::warning(
                "W502",
                format!(
                    "`{}` was not property-tested: it uses {}, which `--props` does not fake yet",
                    f.name,
                    effects.join(", ")
                ),
                f.at,
            )
            .with_note("--props runs only functions without effects")
            .with_fix(
                "move the logic into a function without `uses`, or test the effectful part with `drics test --fakes <trace.json>`",
            ),
        ));
    }
    let (hints, le) = read_hints(f);
    let hint_of = |name: &str| hints.get(name).cloned().unwrap_or_default();
    let index_of = |name: &str| f.params.iter().position(|p| p.name == name);

    let cases = opts.cases;
    let max_attempts = (cases * 25).max(1_000);
    let (mut accepted, mut attempts) = (0usize, 0usize);
    while accepted < cases && attempts < max_attempts {
        attempts += 1;
        let subst = if accepted * 2 < cases {
            &int_subst
        } else {
            &str_subst
        };
        let size = 1 + accepted * 10 / cases.max(1);
        let mut args = vec![];
        for p in &f.params {
            let t = resolve(&p.ty, subst);
            let h = hint_of(&p.name);
            let v = if attempts == 1 {
                g.simplest(&t, 0, &h)
            } else {
                g.value(&t, size, 0, &h)
            };
            args.push(v);
        }
        let Some(mut args) = args.into_iter().collect::<Option<Vec<Value>>>() else {
            continue;
        };
        // `a <= b` between two Int parameters: put them in order.
        for (a, b) in &le {
            if let (Some(i), Some(j)) = (index_of(a), index_of(b))
                && let (Value::Int(x), Value::Int(y)) = (&args[i], &args[j])
                && x > y
            {
                args.swap(i, j);
            }
        }
        match it.probe(f, args.clone(), FUEL) {
            Probe::Discard => {}
            Probe::Pass(_) => accepted += 1,
            Probe::Fail(d, result) => {
                let found = Failure {
                    case: accepted + 1,
                    args,
                    diag: *d,
                    result,
                };
                let (d, cx) = counterexample(it, f, file_name, opts, found);
                return Outcome::Failed(Box::new(d), cx);
            }
        }
    }
    if accepted == 0 {
        return Outcome::Skipped(Box::new(
            Diag::warning(
                "W501",
                format!(
                    "no generated input satisfies the `requires` of `{}`",
                    f.name
                ),
                f.at,
            )
            .with_note(format!(
                "--props tried {attempts} inputs; none passed `requires`"
            ))
            .with_fix("check the precondition; it may be impossible"),
        ));
    }
    Outcome::Passed {
        cases: accepted,
        tried: attempts,
    }
}

/// A failing case, before shrinking.
struct Failure {
    /// Which accepted case it was, from 1.
    case: usize,
    args: Vec<Value>,
    diag: Diag,
    /// What the function returned, when its own `ensures` broke.
    result: Option<Value>,
}

/// Shrinks a failure and builds its diagnostic, with the `counterexample` object.
fn counterexample<'p>(
    it: &mut Interp<'p>,
    f: &'p FnDecl,
    file_name: &str,
    opts: &Options,
    found: Failure,
) -> (Diag, String) {
    let Failure {
        case,
        args: original,
        diag: d,
        result,
    } = found;
    let code = d.code;
    let (mut best, mut diag, mut res) = (original.clone(), d, result);
    // Running out of steps is slow to confirm, so it gets few shrink steps.
    let limit = if code == "R501" { 12 } else { SHRINK_STEPS };
    let mut steps = 0;
    'outer: loop {
        for i in 0..best.len() {
            for c in shrinks(&best[i]) {
                steps += 1;
                if steps > limit {
                    break 'outer;
                }
                let mut trial = best.clone();
                trial[i] = c;
                if let Probe::Fail(d2, r2) = it.probe(f, trial.clone(), FUEL)
                    && d2.code == code
                {
                    best = trial;
                    diag = *d2;
                    res = r2;
                    continue 'outer;
                }
            }
        }
        break;
    }

    let own_ensures = f
        .ensures
        .iter()
        .find(|c| code == "R002" && c.expr.at == diag.at);
    let mut out = diag.clone();
    if code == "R501" {
        out.msg = format!(
            "`{}` did not finish within {FUEL} steps (calls and loop iterations) for these arguments",
            f.name
        );
        out.at = f.at;
        out.fix = None;
        out.notes.clear();
        out.notes
            .push("it may loop forever for these arguments, or need a tighter `requires`".into());
    }
    if own_ensures.is_some() {
        out.notes.retain(|n| !n.starts_with("called with "));
    }
    let shrunk = best != original;
    out.notes.push(format!(
        "found by --props after {case} case(s) (seed {}){}",
        opts.seed,
        if shrunk {
            format!(", shrunk from {}", call_text(f, &original))
        } else {
            String::new()
        }
    ));
    let mut args_note = format!("arguments: {}", show_args(f, &best));
    if let Some(r) = &res {
        args_note.push_str(&format!("; result = {}", r.repr()));
    }
    out.notes.push(args_note);
    let cases_flag = if opts.cases == DEFAULT_CASES {
        String::new()
    } else {
        format!(" --cases {}", opts.cases)
    };
    let replay = format!(
        "drics test {file_name} --props{} --seed {}{cases_flag} --only {}",
        if opts.extreme { "=extreme" } else { "" },
        opts.seed,
        f.name
    );
    // The replay command is always the fix, so it is in the same place for every failure
    // (programs/DOGFOOD.md, F16); the error's own fix, if it has one, becomes a note.
    if let Some(own) = out.fix.take() {
        out.notes.push(format!("to fix it: {own}"));
    }
    out.fix = Some(format!("replay with `{replay}`"));
    let clause = match own_ensures {
        Some(c) => json_str(&c.text),
        None => "null".into(),
    };
    let result_json = res.as_ref().map_or("null".into(), value_to_json);
    let cx = format!(
        "{{\"source\":\"props\",\"function\":{},\"clause\":{clause},\"args\":{},\"result\":{result_json},\"shrunk_from\":{},\"seed\":{},\"cases\":{case},\"replayed\":true,\"replay\":{}}}",
        json_str(&f.name),
        args_json(f, &best),
        args_json(f, &original),
        opts.seed,
        json_str(&replay)
    );
    (out, cx)
}
