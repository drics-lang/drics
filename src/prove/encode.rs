//! The translation of a Drics function and its contracts to SMT-LIB 2 (RFC 0008,
//! part C, tier 1).
//!
//! The body is evaluated symbolically: every expression becomes an SMT term, and each
//! `if` and `match` splits the path condition. What every normally finishing run
//! satisfies is collected as *facts*, each guarded by the path it holds on: a divisor
//! is not zero, a callee's `requires` held (or the call would have stopped with R001),
//! and so did the callee's `ensures` (R002). What has to be shown is collected as
//! *obligations*: each callee `requires` at each call site, and, with `--prove=safety`,
//! each divisor. Anything outside the fragment stops the translation with `Unsup`,
//! and the clauses that depend on it stay run-time checks.

use std::collections::BTreeMap;

use super::smt::str_lit;
use crate::ast::*;

/// The SMT sort of a Drics value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sort {
    Int,
    Bool,
    Str,
    /// `()`, written as the Bool `true`: it has one value.
    Unit,
    Opt(Box<Sort>),
    Res(Box<Sort>, Box<Sort>),
    List(Box<Sort>),
    /// A record or an enum of the program, by name.
    Data(String),
    /// A value the translation lost, and why: a variable whose `let` could not be
    /// translated, or a parameter of a type outside the fragment. Using it makes the
    /// code that uses it unsupported; it never reaches a query.
    Lost(Box<Unsup>),
}

impl Sort {
    pub fn smt(&self) -> String {
        match self {
            Sort::Int => "Int".into(),
            Sort::Bool | Sort::Unit => "Bool".into(),
            Sort::Str => "String".into(),
            Sort::Opt(_) | Sort::Res(..) => self.mangle(),
            Sort::List(t) => format!("(Seq {})", t.smt()),
            Sort::Data(n) => format!("D_{n}"),
            Sort::Lost(_) => "Lost".into(),
        }
    }

    /// A name for the sort that is one SMT symbol: `Opt<Int>`, `Res<Int.Str>`. Each
    /// `Option` and `Result` type is its own datatype, with its own constructors
    /// (`Opt<Int>.Some`), because z3 cannot always tell which instance of a generic
    /// datatype a tester such as `(_ is Some)` means.
    pub fn mangle(&self) -> String {
        match self {
            Sort::Int => "Int".into(),
            Sort::Bool => "Bool".into(),
            Sort::Str => "Str".into(),
            Sort::Unit => "Unit".into(),
            Sort::Opt(t) => format!("Opt<{}>", t.mangle()),
            Sort::Res(t, e) => format!("Res<{}.{}>", t.mangle(), e.mangle()),
            Sort::List(t) => format!("List<{}>", t.mangle()),
            Sort::Data(n) => n.clone(),
            Sort::Lost(_) => "Lost".into(),
        }
    }

    /// The Drics name, for messages.
    pub fn show(&self) -> String {
        match self {
            Sort::Int => "Int".into(),
            Sort::Bool => "Bool".into(),
            Sort::Str => "Str".into(),
            Sort::Unit => "Unit".into(),
            Sort::Opt(t) => format!("Option<{}>", t.show()),
            Sort::Res(t, e) => format!("Result<{}, {}>", t.show(), e.show()),
            Sort::List(t) => format!("List<{}>", t.show()),
            Sort::Data(n) => n.clone(),
            Sort::Lost(_) => "a value --prove lost".into(),
        }
    }
}

pub enum DataKind {
    Record(Vec<(String, Sort)>),
    Enum(Vec<(String, Vec<Sort>)>),
}

/// What the translation knows about the whole program.
pub struct Ctx<'p> {
    pub prog: &'p Program,
    pub src: &'p str,
    pub fns: BTreeMap<&'p str, &'p FnDecl>,
    /// The records and enums the fragment handles, in declaration order.
    pub data: BTreeMap<String, DataKind>,
    pub data_order: Vec<String>,
    /// Why a record or enum is not handled.
    pub data_unsup: BTreeMap<String, String>,
    /// A variant's enum, for the enums the fragment handles.
    pub variants: BTreeMap<String, String>,
    /// Every variant name of the program, handled or not.
    pub all_variants: BTreeMap<String, String>,
    /// With `--prove=safety`: divisors are obligations too.
    pub safety: bool,
}

impl<'p> Ctx<'p> {
    pub fn new(prog: &'p Program, src: &'p str, safety: bool) -> Self {
        let mut cx = Ctx {
            prog,
            src,
            fns: prog.fns.iter().map(|f| (f.name.as_str(), f)).collect(),
            data: BTreeMap::new(),
            data_order: vec![],
            data_unsup: BTreeMap::new(),
            variants: BTreeMap::new(),
            all_variants: BTreeMap::new(),
            safety,
        };
        for en in &prog.enums {
            for v in &en.variants {
                cx.all_variants.insert(v.name.clone(), en.name.clone());
            }
        }
        // Start from every non-generic record and enum, then drop those with a field the
        // fragment does not handle, until nothing changes.
        let mut ok: Vec<String> = vec![];
        for t in &prog.types {
            if t.type_params.is_empty() {
                ok.push(t.name.clone());
            } else {
                cx.data_unsup
                    .insert(t.name.clone(), format!("`{}` (a generic type)", t.name));
            }
        }
        for e in &prog.enums {
            if e.type_params.is_empty() {
                ok.push(e.name.clone());
            } else {
                cx.data_unsup
                    .insert(e.name.clone(), format!("`{}` (a generic type)", e.name));
            }
        }
        loop {
            let mut dropped = false;
            for t in &prog.types {
                if !ok.contains(&t.name) {
                    continue;
                }
                for (f, ty) in &t.fields {
                    if let Err(why) = sort_in(ty, &ok, &cx.data_unsup) {
                        cx.data_unsup.insert(
                            t.name.clone(),
                            format!("`{}` (its field `{f}` is {why})", t.name),
                        );
                        ok.retain(|n| *n != t.name);
                        dropped = true;
                        break;
                    }
                }
            }
            for e in &prog.enums {
                if !ok.contains(&e.name) {
                    continue;
                }
                'v: for v in &e.variants {
                    for ty in &v.fields {
                        if let Err(why) = sort_in(ty, &ok, &cx.data_unsup) {
                            cx.data_unsup.insert(
                                e.name.clone(),
                                format!("`{}` (its variant `{}` holds {why})", e.name, v.name),
                            );
                            ok.retain(|n| *n != e.name);
                            dropped = true;
                            break 'v;
                        }
                    }
                }
            }
            if !dropped {
                break;
            }
        }
        for t in &prog.types {
            if ok.contains(&t.name) {
                let fields = t
                    .fields
                    .iter()
                    .map(|(n, ty)| (n.clone(), sort_in(ty, &ok, &cx.data_unsup).unwrap()))
                    .collect();
                cx.data.insert(t.name.clone(), DataKind::Record(fields));
                cx.data_order.push(t.name.clone());
            }
        }
        for e in &prog.enums {
            if ok.contains(&e.name) {
                let vars = e
                    .variants
                    .iter()
                    .map(|v| {
                        let sorts = v
                            .fields
                            .iter()
                            .map(|ty| sort_in(ty, &ok, &cx.data_unsup).unwrap())
                            .collect();
                        (v.name.clone(), sorts)
                    })
                    .collect();
                for v in &e.variants {
                    cx.variants.insert(v.name.clone(), e.name.clone());
                }
                cx.data.insert(e.name.clone(), DataKind::Enum(vars));
                cx.data_order.push(e.name.clone());
            }
        }
        cx
    }

    pub fn sort(&self, t: &TypeRef) -> Result<Sort, String> {
        sort_in(t, &self.data_order, &self.data_unsup)
    }

    /// One `declare-datatypes` for the program's records and enums and for the
    /// `Option` and `Result` sorts in `generic`, or nothing.
    pub fn data_decls(&self, generic: &[Sort]) -> String {
        if self.data_order.is_empty() && generic.is_empty() {
            return String::new();
        }
        let mut heads: Vec<String> = self
            .data_order
            .iter()
            .map(|n| format!("(D_{n} 0)"))
            .collect();
        heads.extend(generic.iter().map(|g| format!("({} 0)", g.smt())));
        let mut bodies: Vec<String> = self
            .data_order
            .iter()
            .map(|n| match &self.data[n] {
                DataKind::Record(fields) => {
                    let fs: Vec<String> = fields
                        .iter()
                        .map(|(f, s)| format!(" (R_{n}_{f} {})", s.smt()))
                        .collect();
                    format!("((R_{n}{}))", fs.concat())
                }
                DataKind::Enum(vars) => {
                    let vs: Vec<String> = vars
                        .iter()
                        .map(|(v, sorts)| {
                            let fs: Vec<String> = sorts
                                .iter()
                                .enumerate()
                                .map(|(i, s)| format!(" (V_{n}_{v}_{i} {})", s.smt()))
                                .collect();
                            format!("(V_{n}_{v}{})", fs.concat())
                        })
                        .collect();
                    format!("({})", vs.join(" "))
                }
            })
            .collect();
        for g in generic {
            let m = g.smt();
            bodies.push(match g {
                Sort::Opt(x) => format!("(({m}.None) ({m}.Some ({m}.Some_0 {})))", x.smt()),
                Sort::Res(x, y) => format!(
                    "(({m}.Ok ({m}.Ok_0 {})) ({m}.Err ({m}.Err_0 {})))",
                    x.smt(),
                    y.smt()
                ),
                _ => continue,
            });
        }
        format!(
            "(declare-datatypes ({}) ({}))\n",
            heads.join(" "),
            bodies.join(" ")
        )
    }

    fn text(&self, start: usize, end: usize) -> String {
        let end = end.min(self.src.len());
        let start = start.min(end);
        let t = self.src.get(start..end).unwrap_or("");
        crate::ast::one_line(t)
    }
}

fn sort_in(t: &TypeRef, ok: &[String], unsup: &BTreeMap<String, String>) -> Result<Sort, String> {
    let arg = |i: usize| sort_in(&t.args[i], ok, unsup);
    match (t.name.as_str(), t.args.len()) {
        ("Int", 0) => Ok(Sort::Int),
        ("Bool", 0) => Ok(Sort::Bool),
        ("Str", 0) => Ok(Sort::Str),
        ("Unit", 0) => Ok(Sort::Unit),
        ("Option", 1) => Ok(Sort::Opt(Box::new(arg(0)?))),
        ("Result", 2) => Ok(Sort::Res(Box::new(arg(0)?), Box::new(arg(1)?))),
        ("List", 1) => Ok(Sort::List(Box::new(arg(0)?))),
        (n, 0) if ok.iter().any(|o| o == n) => Ok(Sort::Data(n.to_string())),
        (n, _) if unsup.contains_key(n) => Err(unsup[n].clone()),
        _ => Err(format!("`{t}`")),
    }
}

/// Why a construct is outside the fragment, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsup {
    pub reason: String,
    pub at: Span,
}

type R<T> = Result<T, Unsup>;

fn unsup<T>(reason: impl Into<String>, at: Span) -> R<T> {
    Err(Unsup {
        reason: reason.into(),
        at,
    })
}

/// A term and its sort.
#[derive(Debug, Clone, PartialEq)]
pub struct T {
    pub s: String,
    pub sort: Sort,
}

fn t(s: impl Into<String>, sort: Sort) -> T {
    T { s: s.into(), sort }
}

fn unit() -> T {
    t("true", Sort::Unit)
}

/// A value the translation lost (`Sort::Lost`).
fn lost(u: Unsup) -> T {
    t("", Sort::Lost(Box::new(u)))
}

/// What a statement does, found by syntax, for when it cannot be translated: the
/// calls it makes, the variables it assigns, and whether it can leave the function
/// (`return` or `?`, outside a function literal).
#[derive(Default)]
struct Scan {
    calls: Vec<(Span, String)>,
    assigned: Vec<String>,
    exits: bool,
}

impl Scan {
    fn of(s: &Stmt) -> Scan {
        let mut out = Scan::default();
        out.stmt(s, false);
        out
    }

    fn of_expr(e: &Expr) -> Scan {
        let mut out = Scan::default();
        out.expr(e, false);
        out
    }

    fn stmt(&mut self, s: &Stmt, lam: bool) {
        match s {
            Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => self.expr(value, lam),
            Stmt::Assign { target, value, .. } => {
                if !lam && let Some(r) = root_var(target) {
                    self.assigned.push(r.to_string());
                }
                self.expr(target, lam);
                self.expr(value, lam);
            }
            Stmt::Return { value, .. } => {
                if !lam {
                    self.exits = true;
                }
                if let Some(v) = value {
                    self.expr(v, lam);
                }
            }
            Stmt::While { cond, body } => {
                self.expr(cond, lam);
                body.iter().for_each(|s| self.stmt(s, lam));
            }
            Stmt::For { iter, body, .. } => {
                self.expr(iter, lam);
                body.iter().for_each(|s| self.stmt(s, lam));
            }
            Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => {
                self.expr(expr, lam)
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }

    fn expr(&mut self, e: &Expr, lam: bool) {
        match &e.kind {
            ExprKind::If { cond, then, els } => {
                self.expr(cond, lam);
                then.iter().for_each(|s| self.stmt(s, lam));
                if let Some(b) = els {
                    b.iter().for_each(|s| self.stmt(s, lam));
                }
                return;
            }
            ExprKind::Block(b) => {
                b.iter().for_each(|s| self.stmt(s, lam));
                return;
            }
            ExprKind::Lambda(l) => {
                l.body.iter().for_each(|s| self.stmt(s, true));
                return;
            }
            ExprKind::Call { name, .. } => self.calls.push((e.at, name.clone())),
            ExprKind::Try(_) if !lam => self.exits = true,
            // `xs.push(x)` changes `xs`.
            ExprKind::Method { recv, name, .. }
                if !lam && crate::builtins::MUTATING_METHODS.contains(&name.as_str()) =>
            {
                if let Some(r) = root_var(recv) {
                    self.assigned.push(r.to_string());
                }
            }
            _ => {}
        }
        crate::sandbox::walk_children(e, &mut |c| self.expr(c, lam));
    }
}

/// The variable an assignment target changes: `x` in `x`, `x.f` and `x[i].f`.
fn root_var(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Var(n) => Some(n),
        ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } => root_var(recv),
        _ => None,
    }
}

/// The names a pattern binds.
fn pat_names(p: &Pat, out: &mut Vec<String>) {
    match p {
        Pat::Bind(n) => out.push(n.clone()),
        Pat::Ok(q) | Pat::Err(q) | Pat::Some(q) => pat_names(q, out),
        Pat::Variant(_, qs, _) | Pat::Tuple(qs, _) => qs.iter().for_each(|q| pat_names(q, out)),
        Pat::Or(qs, _) => qs.iter().for_each(|q| pat_names(q, out)),
        _ => {}
    }
}

/// The symbols of an SMT term.
fn symbols(term: &str) -> impl Iterator<Item = &str> {
    term.split(|c: char| c.is_whitespace() || c == '(' || c == ')')
        .filter(|w| !w.is_empty())
}

/// `((_ is Opt<Int>.Some) x)`: whether `x`, of the `Option` or `Result` sort `sort`, was
/// made with `ctor`.
pub fn is(sort: &Sort, ctor: &str, x: &str) -> String {
    format!("((_ is {}.{ctor}) {x})", sort.smt())
}

/// `(Opt<Int>.Some_0 x)`: the value inside.
pub fn get(sort: &Sort, ctor: &str, x: &str) -> String {
    format!("({}.{ctor}_0 {x})", sort.smt())
}

/// `Opt<Int>.None`, `(Opt<Int>.Some x)`.
pub fn mk(sort: &Sort, ctor: &str, x: Option<&str>) -> String {
    match x {
        None => format!("{}.{ctor}", sort.smt()),
        Some(x) => format!("({}.{ctor} {x})", sort.smt()),
    }
}

/// Every `Option` and `Result` sort a query names, read back from its text, with the
/// sorts inside them.
pub fn generic_sorts(text: &str) -> Vec<Sort> {
    fn parse(c: &[u8], i: &mut usize) -> Option<Sort> {
        let start = *i;
        while *i < c.len() && (c[*i].is_ascii_alphanumeric() || c[*i] == b'_') {
            *i += 1;
        }
        let word = std::str::from_utf8(&c[start..*i]).ok()?;
        let inner = |i: &mut usize| -> Option<Sort> {
            if c.get(*i) != Some(&b'<') {
                return None;
            }
            *i += 1;
            parse(c, i)
        };
        Some(match word {
            "Int" => Sort::Int,
            "Bool" => Sort::Bool,
            "Str" => Sort::Str,
            "Unit" => Sort::Unit,
            "Opt" | "List" => {
                let x = inner(i)?;
                if c.get(*i) != Some(&b'>') {
                    return None;
                }
                *i += 1;
                if word == "Opt" {
                    Sort::Opt(Box::new(x))
                } else {
                    Sort::List(Box::new(x))
                }
            }
            "Res" => {
                let x = inner(i)?;
                if c.get(*i) != Some(&b'.') {
                    return None;
                }
                *i += 1;
                let y = parse(c, i)?;
                if c.get(*i) != Some(&b'>') {
                    return None;
                }
                *i += 1;
                Sort::Res(Box::new(x), Box::new(y))
            }
            "" => return None,
            n => Sort::Data(n.to_string()),
        })
    }
    fn collect(s: &Sort, out: &mut Vec<Sort>) {
        match s {
            Sort::Opt(x) | Sort::List(x) => collect(x, out),
            Sort::Res(x, y) => {
                collect(x, out);
                collect(y, out);
            }
            _ => {}
        }
        if matches!(s, Sort::Opt(_) | Sort::Res(..)) && !out.contains(s) {
            out.push(s.clone());
        }
    }
    let c = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i + 4 < c.len() {
        let boundary = i == 0
            || !(c[i - 1].is_ascii_alphanumeric()
                || c[i - 1] == b'_'
                || c[i - 1] == b'<'
                || c[i - 1] == b'.');
        if boundary && (c[i..].starts_with(b"Opt<") || c[i..].starts_with(b"Res<")) {
            let mut j = i;
            if let Some(s) = parse(c, &mut j) {
                collect(&s, &mut out);
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

pub fn int_lit(n: i64) -> String {
    if n < 0 {
        format!("(- {})", -(n as i128))
    } else {
        n.to_string()
    }
}

pub fn and(a: &str, b: &str) -> String {
    match (a, b) {
        ("true", x) | (x, "true") => x.to_string(),
        ("false", _) | (_, "false") => "false".into(),
        _ => format!("(and {a} {b})"),
    }
}

pub fn not(a: &str) -> String {
    match a {
        "true" => "false".into(),
        "false" => "true".into(),
        _ => format!("(not {a})"),
    }
}

fn ite(c: &str, a: &str, b: &str) -> String {
    if a == b {
        return a.to_string();
    }
    match c {
        "true" => a.to_string(),
        "false" => b.to_string(),
        _ => format!("(ite {c} {a} {b})"),
    }
}

/// A branch, for the `path` of a counterexample.
#[derive(Debug, Clone)]
pub struct Branch {
    pub at: Span,
    /// `n < lo` for an `if`, the pattern for a `match` arm.
    pub text: String,
    pub is_arm: bool,
    /// When the branch is reached, and its condition.
    pub path: String,
    pub cond: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ObKind {
    /// The `index`th `requires` of `callee`.
    Call { callee: String, index: usize },
    /// A divisor that may be zero (`--prove=safety`).
    Division,
}

/// Something the body must satisfy where it runs.
#[derive(Debug, Clone)]
pub struct Site {
    pub kind: ObKind,
    pub at: Span,
    /// The clause as written, for messages.
    pub text: String,
    /// The goal, or why it cannot be stated.
    pub goal: Result<String, Unsup>,
    pub path: String,
    /// For a call: each parameter of the callee and the argument's source text.
    pub args: Vec<(String, String)>,
    /// How many facts and branches come before it.
    pub nfacts: usize,
    pub nbranches: usize,
}

/// One translated contract clause: the facts evaluating it needs, and the term.
#[derive(Debug, Clone)]
pub struct Clause {
    pub facts: Vec<String>,
    pub term: String,
}

/// A whole function, translated.
pub struct Encoded {
    /// Declarations and definitions, in order; every query includes them all.
    pub lines: Vec<String>,
    /// The parameters: Drics name, SMT constant, sort.
    pub params: Vec<(String, String, Sort)>,
    /// That every Int parameter fits in 64 bits.
    pub bounds: Vec<String>,
    pub requires: Vec<R<Clause>>,
    pub body: Body,
    pub ensures: Vec<R<Clause>>,
    /// The parameters of a type outside the fragment: a counterexample cannot be
    /// replayed without a value for them.
    pub lost_params: Vec<(String, Unsup)>,
    /// The constants that stand for what the translation could not follow, such as a
    /// variable after a loop that changes it, and why.
    pub taint: BTreeMap<String, Unsup>,
    /// Each named term's definition, to see which constants a term depends on.
    pub defs: BTreeMap<String, String>,
}

impl Encoded {
    /// Why `term` depends on something the translation could not follow, if it does.
    pub fn depends(&self, term: &str) -> Option<Unsup> {
        let mut seen = std::collections::BTreeSet::new();
        let mut todo: Vec<String> = symbols(term).map(str::to_string).collect();
        while let Some(w) = todo.pop() {
            if !seen.insert(w.clone()) {
                continue;
            }
            if let Some(u) = self.taint.get(&w) {
                return Some(u.clone());
            }
            if let Some(d) = self.defs.get(&w) {
                todo.extend(symbols(d).map(str::to_string));
            }
        }
        None
    }
}

pub struct Body {
    pub facts: Vec<String>,
    pub sites: Vec<Site>,
    pub branches: Vec<Branch>,
}

/// The symbolic state: the variables in scope and the path condition.
#[derive(Debug, Clone)]
struct St {
    scopes: Vec<Vec<(String, T)>>,
    path: String,
    /// False after a `return` on every path through the code so far.
    live: bool,
}

impl St {
    fn new(vars: Vec<(String, T)>, path: &str) -> Self {
        St {
            scopes: vec![vars],
            path: path.to_string(),
            live: true,
        }
    }

    fn get(&self, name: &str) -> Option<&T> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v))
    }

    fn set(&mut self, name: &str, v: T) -> bool {
        for s in self.scopes.iter_mut().rev() {
            if let Some(slot) = s.iter_mut().rev().find(|(n, _)| n == name) {
                slot.1 = v;
                return true;
            }
        }
        false
    }
}

/// A call's arguments: each parameter of the callee with its term, and with the
/// argument's source text.
type CallArgs = (Vec<(String, T)>, Vec<(String, String)>);

/// How deep contracts of callees are followed from a contract (a contract calling a
/// function whose contract calls another ...). Deeper calls are opaque, which is sound.
const MAX_CONTRACT_DEPTH: usize = 3;

struct Enc<'c, 'p> {
    cx: &'c Ctx<'p>,
    f: &'p FnDecl,
    ret: Sort,
    lines: Vec<String>,
    facts: Vec<String>,
    sites: Vec<Site>,
    branches: Vec<Branch>,
    returns: Vec<(String, T)>,
    n: usize,
    /// Inside a contract: calls create no obligations, and `return` and `?` are refused.
    contract: usize,
    /// Inside a callee's contract, whose branches are not part of this function's path.
    foreign: usize,
    /// Why the function's result is not known, when some code that can return could
    /// not be translated.
    result_lost: Option<Unsup>,
    taint: BTreeMap<String, Unsup>,
    defs: BTreeMap<String, String>,
}

/// Translates `f`. A function whose signature is outside the fragment gives `Err`.
pub fn encode(cx: &Ctx, f: &FnDecl) -> Result<Encoded, Unsup> {
    if !f.type_params.is_empty() {
        return unsup("a generic function".to_string(), f.at);
    }
    // A function with effects is translated too: each effectful call is a value the
    // solver may choose (`call`), and nothing runs. A return type outside the fragment
    // leaves the result unknown, so only the `ensures` clauses are unsupported.
    let ret = match &f.ret {
        None => Sort::Unit,
        Some(r) => match cx.sort(r) {
            Ok(s) => s,
            Err(why) => Sort::Lost(Box::new(Unsup {
                reason: format!("the return type {why}"),
                at: r.at,
            })),
        },
    };
    let mut e = Enc {
        cx,
        f,
        ret: ret.clone(),
        lines: vec![],
        facts: vec![],
        sites: vec![],
        branches: vec![],
        returns: vec![],
        n: 0,
        contract: 0,
        foreign: 0,
        result_lost: None,
        taint: BTreeMap::new(),
        defs: BTreeMap::new(),
    };
    let mut params = vec![];
    let mut vars = vec![];
    let mut bounds = vec![];
    let mut lost_params = vec![];
    for p in &f.params {
        let sort = match cx.sort(&p.ty) {
            Ok(s) => s,
            Err(why) => {
                // The parameter is lost: code that uses it is unsupported, and the rest
                // is still translated.
                let u = Unsup {
                    reason: format!("the type {why} of parameter `{}`", p.name),
                    at: p.at,
                };
                lost_params.push((p.name.clone(), u.clone()));
                vars.push((p.name.clone(), lost(u)));
                continue;
            }
        };
        let name = format!("p_{}", p.name);
        e.lines
            .push(format!("(declare-const {name} {})", sort.smt()));
        bounds.extend(e.bounds(&name, &sort, 0));
        params.push((p.name.clone(), name.clone(), sort.clone()));
        vars.push((p.name.clone(), t(name, sort)));
    }

    let mut requires = vec![];
    for c in &f.requires {
        requires.push(e.clause(c, vars.clone(), "true"));
    }

    let body = e.body(vars.clone());
    let body = match (body, e.result_lost.take()) {
        (Ok(_), Some(u)) => Err(u),
        (b, _) => b,
    };
    let mut result_vars = vars;
    let mut ensures = vec![];
    match &body {
        Ok(res) => {
            let name = "result_".to_string();
            e.lines
                .push(format!("(define-fun {name} () {} {})", ret.smt(), res.s));
            e.defs.insert(name.clone(), res.s.clone());
            result_vars.push(("result".into(), t(name, ret)));
            for c in &f.ensures {
                ensures.push(e.clause(c, result_vars.clone(), "true"));
            }
        }
        Err(u) => {
            for _ in &f.ensures {
                ensures.push(Err(u.clone()));
            }
        }
    }
    let body = Body {
        facts: std::mem::take(&mut e.facts),
        sites: std::mem::take(&mut e.sites),
        branches: std::mem::take(&mut e.branches),
    };
    // The facts of the body were taken above; those of the ensures clauses are kept in
    // each clause.
    Ok(Encoded {
        lines: e.lines,
        params,
        bounds,
        requires,
        body,
        ensures,
        lost_params,
        taint: e.taint,
        defs: e.defs,
    })
}

impl<'c, 'p> Enc<'c, 'p> {
    fn fresh(&mut self, prefix: &str) -> String {
        self.n += 1;
        format!("{prefix}{}", self.n)
    }

    /// Names a term, so it is written once however often it is used.
    fn name(&mut self, prefix: &str, v: T) -> T {
        let simple = !v.s.contains(' ');
        if simple {
            return v;
        }
        let n = self.fresh(prefix);
        self.lines
            .push(format!("(define-fun {n} () {} {})", v.sort.smt(), v.s));
        self.defs.insert(n.clone(), v.s);
        t(n, v.sort)
    }

    /// A fresh value of `sort`, within the bounds of its Ints, for what the solver may
    /// choose: the result of an effectful call, or of a pure built-in that is not
    /// modelled.
    fn opaque(&mut self, prefix: &str, sort: &Sort, st: &St) -> T {
        if *sort == Sort::Unit {
            return unit();
        }
        let v = self.declare(prefix, sort);
        let path = st.path.clone();
        for b in self.bounds(&v.s, sort, 0) {
            self.assume(&path, &b);
        }
        v
    }

    /// After a statement that could not be translated (`why`), or a loop, which is not
    /// followed: its calls' `requires` stay run-time checks, the variables it assigns
    /// become fresh values that depend on `why`, a variable it declares is lost, and if
    /// it can return, so is the function's result. `st` is the state before it.
    fn skip(&mut self, s: &Stmt, st: &mut St, why: &Unsup) {
        let scan = Scan::of(s);
        self.unproved_calls(&scan, st, why);
        if scan.exits && self.result_lost.is_none() {
            self.result_lost = Some(why.clone());
        }
        for name in &scan.assigned {
            let Some(old) = st.get(name).cloned() else {
                continue;
            };
            if matches!(old.sort, Sort::Lost(_) | Sort::Unit) {
                continue;
            }
            let v = self.opaque(&format!("w_{name}_"), &old.sort, st);
            self.taint.insert(v.s.clone(), why.clone());
            st.set(name, v);
        }
        let mut names = vec![];
        match s {
            Stmt::Let { name, .. } => names.push(name.clone()),
            Stmt::LetPat { pat, .. } => pat_names(pat, &mut names),
            _ => {}
        }
        for n in names {
            st.scopes
                .last_mut()
                .expect("a block's scope")
                .push((n, lost(why.clone())));
        }
    }

    /// The `requires` of the calls in `scan` that were not translated stay run-time
    /// checks, for `why`.
    fn unproved_calls(&mut self, scan: &Scan, st: &St, why: &Unsup) {
        for (at, name) in &scan.calls {
            let Some(g) = self.cx.fns.get(name.as_str()).copied() else {
                continue;
            };
            for (i, c) in g.requires.iter().enumerate() {
                let kind = ObKind::Call {
                    callee: g.name.clone(),
                    index: i,
                };
                if self.sites.iter().any(|x| x.at == *at && x.kind == kind) {
                    continue;
                }
                self.sites.push(Site {
                    kind,
                    at: *at,
                    text: c.text.clone(),
                    goal: Err(why.clone()),
                    path: st.path.clone(),
                    args: vec![],
                    nfacts: self.facts.len(),
                    nbranches: self.branches.len(),
                });
            }
        }
    }

    fn declare(&mut self, prefix: &str, sort: &Sort) -> T {
        let n = self.fresh(prefix);
        self.lines
            .push(format!("(declare-const {n} {})", sort.smt()));
        t(n, sort.clone())
    }

    fn branch(&mut self, b: Branch) {
        if self.foreign == 0 {
            self.branches.push(b);
        }
    }

    fn assume(&mut self, path: &str, fact: &str) {
        if fact == "true" || path == "false" {
            return;
        }
        self.facts.push(if path == "true" {
            fact.to_string()
        } else {
            format!("(=> {path} {fact})")
        });
    }

    /// That every Int in a value of sort `sort` fits in 64 bits.
    fn bounds(&self, term: &str, sort: &Sort, depth: usize) -> Vec<String> {
        if depth > 3 {
            return vec![];
        }
        match sort {
            Sort::Int => vec![format!(
                "(and (<= (- 9223372036854775808) {term}) (<= {term} 9223372036854775807))"
            )],
            Sort::Opt(x) => self
                .bounds(&get(sort, "Some", term), x, depth + 1)
                .into_iter()
                .map(|b| format!("(=> {} {b})", is(sort, "Some", term)))
                .collect(),
            Sort::Res(x, y) => {
                let mut out: Vec<String> = self
                    .bounds(&get(sort, "Ok", term), x, depth + 1)
                    .into_iter()
                    .map(|b| format!("(=> {} {b})", is(sort, "Ok", term)))
                    .collect();
                out.extend(
                    self.bounds(&get(sort, "Err", term), y, depth + 1)
                        .into_iter()
                        .map(|b| format!("(=> {} {b})", is(sort, "Err", term))),
                );
                out
            }
            Sort::Data(n) => match self.cx.data.get(n) {
                Some(DataKind::Record(fields)) => fields
                    .iter()
                    .flat_map(|(f, s)| self.bounds(&format!("(R_{n}_{f} {term})"), s, depth + 1))
                    .collect(),
                Some(DataKind::Enum(vars)) => {
                    let mut out = vec![];
                    for (v, sorts) in vars {
                        for (i, s) in sorts.iter().enumerate() {
                            for b in self.bounds(&format!("(V_{n}_{v}_{i} {term})"), s, depth + 1) {
                                out.push(format!("(=> ((_ is V_{n}_{v}) {term}) {b})"));
                            }
                        }
                    }
                    out
                }
                None => vec![],
            },
            // Elements of lists are not bounded: a quantifier would slow every query. A
            // counterexample with an element that does not fit is not replayed.
            _ => vec![],
        }
    }

    /// A contract clause, with `vars` in scope, on `path`.
    fn clause(&mut self, c: &Contract, vars: Vec<(String, T)>, path: &str) -> R<Clause> {
        let mark = self.facts.len();
        self.contract += 1;
        let mut st = St::new(vars, path);
        let out = self.expr(&c.expr, &mut st, Some(&Sort::Bool));
        self.contract -= 1;
        let facts = self.facts.split_off(mark);
        let v = out?;
        if v.sort != Sort::Bool {
            return unsup("the clause is not a Bool", c.expr.at);
        }
        Ok(Clause { facts, term: v.s })
    }

    fn body(&mut self, vars: Vec<(String, T)>) -> R<T> {
        let mut st = St::new(vars, "true");
        let ret = self.ret.clone();
        if let Sort::Lost(u) = &ret {
            // The body is still translated, for its calls; the result is not known.
            self.block(&self.f.body, &mut st, None)?;
            return Err((**u).clone());
        }
        let v = self.block(&self.f.body, &mut st, Some(&ret))?;
        if let Sort::Lost(u) = &v.sort
            && st.live
        {
            return Err((**u).clone());
        }
        if let Some((_, v)) = self
            .returns
            .iter()
            .find(|(_, v)| matches!(v.sort, Sort::Lost(_)))
            && let Sort::Lost(u) = &v.sort
        {
            return Err((**u).clone());
        }
        if st.live {
            if v.sort != ret && ret != Sort::Unit {
                return unsup(
                    format!(
                        "the body's value has type {}, not {}",
                        v.sort.show(),
                        ret.show()
                    ),
                    self.f.at,
                );
            }
            let v = if ret == Sort::Unit { unit() } else { v };
            self.returns.push((st.path.clone(), v));
        }
        let returns = std::mem::take(&mut self.returns);
        let Some((_, last)) = returns.last() else {
            // No run finishes normally.
            return Ok(self.declare("noreturn", &ret));
        };
        let mut acc = last.s.clone();
        for (p, v) in returns.iter().rev().skip(1) {
            acc = ite(p, &v.s, &acc);
        }
        Ok(t(acc, ret))
    }

    fn block(&mut self, b: &[Stmt], st: &mut St, want: Option<&Sort>) -> R<T> {
        st.scopes.push(vec![]);
        let mut last = unit();
        for (i, s) in b.iter().enumerate() {
            let is_last = i + 1 == b.len();
            if !st.live {
                // Code after a `return`: still translated, on a path that never holds,
                // so its calls are obligations that hold trivially.
                let mut dead = st.clone();
                dead.live = true;
                dead.path = "false".into();
                let before = dead.clone();
                if let Err(u) = self.stmt(s, &mut dead, None, false) {
                    let mut dead = before;
                    self.skip(s, &mut dead, &u);
                }
                continue;
            }
            // A statement that cannot be translated does not stop the translation: the
            // state goes back to what it was before it, and `skip` says what it may
            // have done.
            let before = st.clone();
            let nreturns = self.returns.len();
            match self.stmt(s, st, if is_last { want } else { None }, is_last) {
                Ok(v) => last = v,
                Err(u) => {
                    *st = before;
                    self.returns.truncate(nreturns);
                    self.skip(s, st, &u);
                    last = if is_last { lost(u) } else { unit() };
                }
            }
        }
        st.scopes.pop();
        if !st.live {
            return Ok(match want {
                Some(w) if *w != Sort::Unit => t(self.declare("dead", w).s, w.clone()),
                _ => unit(),
            });
        }
        Ok(last)
    }

    fn stmt(&mut self, s: &Stmt, st: &mut St, want: Option<&Sort>, is_last: bool) -> R<T> {
        match s {
            Stmt::Let {
                name, ty, value, ..
            } => {
                let want = match ty {
                    Some(t) => Some(self.cx.sort(t).map_err(|why| Unsup {
                        reason: format!("`{name}` has {why}"),
                        at: t.at,
                    })?),
                    None => None,
                };
                let v = self.expr_v(value, st, want.as_ref())?;
                let v = self.name(&format!("l_{name}_"), v);
                st.scopes.last_mut().unwrap().push((name.clone(), v));
                Ok(unit())
            }
            Stmt::Assign { target, value, at } => {
                match &target.kind {
                    ExprKind::Var(n) => {
                        let Some(old) = st.get(n).cloned() else {
                            return unsup(format!("assignment to `{n}`"), *at);
                        };
                        let want = match &old.sort {
                            Sort::Lost(_) => None,
                            s => Some(s.clone()),
                        };
                        let v = self.expr(value, st, want.as_ref())?;
                        let v = self.name(&format!("l_{n}_"), v);
                        st.set(n, v);
                    }
                    ExprKind::Field { recv, name, .. } => {
                        let ExprKind::Var(n) = &recv.kind else {
                            return unsup("assignment to a nested field", *at);
                        };
                        let Some(old) = st.get(n).cloned() else {
                            return unsup(format!("assignment to `{n}`"), *at);
                        };
                        let Sort::Data(tn) = &old.sort else {
                            return unsup("assignment to a field", *at);
                        };
                        let Some(DataKind::Record(fields)) = self.cx.data.get(tn) else {
                            return unsup("assignment to a field", *at);
                        };
                        let fields = fields.clone();
                        let Some((_, fsort)) = fields.iter().find(|(f, _)| f == name) else {
                            return unsup(format!("the field `{name}`"), *at);
                        };
                        let v = self.expr(value, st, Some(fsort))?;
                        let parts: Vec<String> = fields
                            .iter()
                            .map(|(f, _)| {
                                if f == name {
                                    v.s.clone()
                                } else {
                                    format!("(R_{tn}_{f} {})", old.s)
                                }
                            })
                            .collect();
                        let new = t(format!("(R_{tn} {})", parts.join(" ")), old.sort.clone());
                        let new = self.name(&format!("l_{n}_"), new);
                        st.set(n, new);
                    }
                    _ => return unsup("this assignment", *at),
                }
                Ok(unit())
            }
            Stmt::Return { value, at } => {
                if self.contract > 0 {
                    return unsup("`return` in a contract", *at);
                }
                let ret = self.ret.clone();
                if let Sort::Lost(_) = &ret {
                    // The result is not known; the value's calls are still translated.
                    if let Some(v) = value {
                        self.expr(v, st, None)?;
                    }
                    self.returns.push((st.path.clone(), t("", ret)));
                    st.live = false;
                    return Ok(unit());
                }
                let v = match value {
                    Some(v) => self.expr(v, st, Some(&ret))?,
                    None => unit(),
                };
                if v.sort != ret {
                    return unsup("a `return` of another type", *at);
                }
                self.returns.push((st.path.clone(), v));
                st.live = false;
                Ok(unit())
            }
            // A loop is not followed: what runs inside it stays a run-time check, and the
            // variables it changes are fresh values afterwards (`skip`). What comes before
            // it, and what does not depend on it, is still proved.
            Stmt::While { cond, .. } => {
                let why = Unsup {
                    reason: "a `while` loop (no loop is proved yet, and the bounded search of RFC 0008 is not built)".into(),
                    at: cond.at,
                };
                self.skip(s, st, &why);
                Ok(unit())
            }
            Stmt::For { at, iter, .. } => {
                // The list is computed once, before the loop.
                self.expr(iter, st, None)?;
                let why = Unsup {
                    reason: "a `for` loop (no loop is proved yet, and the bounded search of RFC 0008 is not built)".into(),
                    at: *at,
                };
                self.skip(s, st, &why);
                Ok(unit())
            }
            Stmt::Expr(e) => {
                if is_last {
                    return self.expr_v(e, st, want);
                }
                self.expr(e, st, want)?;
                Ok(unit())
            }
            Stmt::Discard(e) => {
                self.expr(e, st, None)?;
                Ok(unit())
            }
            Stmt::LetPat { at, .. } => unsup("a `let` with a pattern", *at),
            Stmt::Expect { at, .. } => unsup("`expect`", *at),
            Stmt::Break { at } | Stmt::Continue { at } => unsup("`break` or `continue`", *at),
        }
    }

    fn want_err(&self, what: &str, at: Span) -> Unsup {
        Unsup {
            reason: format!("`{what}` where --prove cannot tell its type"),
            at,
        }
    }

    /// An expression's value, which must not be lost.
    fn expr(&mut self, e: &Expr, st: &mut St, want: Option<&Sort>) -> R<T> {
        let v = self.expr_v(e, st, want)?;
        if let Sort::Lost(u) = &v.sort {
            return Err(Unsup {
                reason: u.reason.clone(),
                at: u.at,
            });
        }
        Ok(v)
    }

    /// An expression's value, which may be lost (a block whose last statement could not
    /// be translated, or a variable that was lost).
    fn expr_v(&mut self, e: &Expr, st: &mut St, want: Option<&Sort>) -> R<T> {
        let at = e.at;
        match &e.kind {
            ExprKind::Unit => Ok(unit()),
            ExprKind::Int(n) => Ok(t(int_lit(*n), Sort::Int)),
            ExprKind::Bool(b) => Ok(t(b.to_string(), Sort::Bool)),
            ExprKind::Str(pieces) => {
                let mut s = String::new();
                let mut interpolated = false;
                for p in pieces {
                    match p {
                        StrPiece::Lit(l) => s.push_str(l),
                        StrPiece::Expr(x) => {
                            // The pieces still run, so their calls are obligations; the
                            // text itself is not modelled.
                            self.expr(x, st, None)?;
                            interpolated = true;
                        }
                    }
                }
                if interpolated {
                    return Ok(self.declare("text", &Sort::Str));
                }
                Ok(t(str_lit(&s), Sort::Str))
            }
            ExprKind::Var(name) => {
                if let Some(v) = st.get(name) {
                    return Ok(v.clone());
                }
                if name == "None" {
                    return match want {
                        Some(w @ Sort::Opt(_)) => Ok(t(mk(w, "None", None), w.clone())),
                        _ => Err(self.want_err("None", at)),
                    };
                }
                if self.cx.fns.contains_key(name.as_str()) {
                    return unsup(format!("the function `{name}` used as a value"), at);
                }
                self.variant(name, &[], st, at)
            }
            ExprKind::Unary { op, expr } => {
                let v = self.expr(expr, st, None)?;
                match (op, &v.sort) {
                    (UnOp::Neg, Sort::Int) => Ok(t(format!("(- {})", v.s), Sort::Int)),
                    (UnOp::Not, Sort::Bool) => Ok(t(not(&v.s), Sort::Bool)),
                    _ => unsup(format!("this operator on {}", v.sort.show()), at),
                }
            }
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, st, at),
            ExprKind::If { cond, then, els } => {
                let c = self.expr(cond, st, Some(&Sort::Bool))?;
                if c.sort != Sort::Bool {
                    return unsup("a condition that is not a Bool", cond.at);
                }
                let c = self.name("c", c);
                self.branch(Branch {
                    at: cond.at,
                    text: self.cx.text(cond.at, cond.end),
                    is_arm: false,
                    path: st.path.clone(),
                    cond: c.s.clone(),
                });
                let want = match (want, els) {
                    (_, None) => None,
                    (w, _) => w,
                };
                let mut st_t = st.clone();
                st_t.path = and(&st.path, &c.s);
                let start_t = st_t.path.clone();
                let vt = self.block(then, &mut st_t, want)?;
                let mut st_e = st.clone();
                st_e.path = and(&st.path, &not(&c.s));
                let start_e = st_e.path.clone();
                let want_e = want.cloned().or_else(|| {
                    if st_t.live && vt.sort != Sort::Unit {
                        Some(vt.sort.clone())
                    } else {
                        None
                    }
                });
                let ve = match els {
                    Some(b) => self.block(b, &mut st_e, want_e.as_ref())?,
                    None => unit(),
                };
                if els.is_none() {
                    // The value of an `if` without `else` is `()`.
                    self.merge(
                        st,
                        vec![
                            (c.s.clone(), start_t, st_t, unit()),
                            ("true".into(), start_e, st_e, unit()),
                        ],
                        at,
                    )
                } else {
                    self.merge(
                        st,
                        vec![
                            (c.s.clone(), start_t, st_t, vt),
                            ("true".into(), start_e, st_e, ve),
                        ],
                        at,
                    )
                }
            }
            ExprKind::Block(b) => self.block(b, st, want),
            ExprKind::Match { scrut, arms } => self.matching(scrut, arms, st, want, at),
            ExprKind::Call { name, args } => self.call(name, args, st, want, at),
            ExprKind::Method {
                recv, name, args, ..
            } => self.method(recv, name, args, st, at),
            ExprKind::Field { recv, name, .. } => {
                let r = self.expr(recv, st, None)?;
                if let Sort::Data(tn) = &r.sort
                    && let Some(DataKind::Record(fields)) = self.cx.data.get(tn)
                    && let Some((_, s)) = fields.iter().find(|(f, _)| f == name)
                {
                    return Ok(t(format!("(R_{tn}_{name} {})", r.s), s.clone()));
                }
                unsup(format!("the field `.{name}` of {}", r.sort.show()), at)
            }
            ExprKind::Index { recv, index } => {
                let r = self.expr(recv, st, None)?;
                let Sort::List(elem) = r.sort.clone() else {
                    return unsup(format!("indexing {}", r.sort.show()), at);
                };
                let r = self.name("x", r);
                let i = self.expr(index, st, Some(&Sort::Int))?;
                if i.sort != Sort::Int {
                    return unsup("an index that is not an Int", index.at);
                }
                let i = self.name("i", i);
                let path = st.path.clone();
                // R005 stops every run whose index is out of bounds.
                self.assume(
                    &path,
                    &format!("(and (<= 0 {}) (< {} (seq.len {})))", i.s, i.s, r.s),
                );
                Ok(t(format!("(seq.nth {} {})", r.s, i.s), *elem))
            }
            ExprKind::StructLit { name, fields } => {
                let Some(DataKind::Record(decl)) = self.cx.data.get(name) else {
                    let why = self
                        .cx
                        .data_unsup
                        .get(name)
                        .cloned()
                        .unwrap_or_else(|| format!("the type `{name}`"));
                    return unsup(why, at);
                };
                let decl: Vec<(String, Sort)> = decl.clone();
                let mut given = BTreeMap::new();
                for (f, fe, _) in fields {
                    let fsort = decl.iter().find(|(n, _)| n == f).map(|(_, s)| s.clone());
                    let v = self.expr(fe, st, fsort.as_ref())?;
                    given.insert(f.clone(), v);
                }
                let mut parts = vec![];
                for (f, s) in &decl {
                    match given.get(f) {
                        Some(v) if v.sort == *s => parts.push(v.s.clone()),
                        _ => return unsup(format!("the field `{f}` of `{name}`"), at),
                    }
                }
                let s = if parts.is_empty() {
                    format!("R_{name}")
                } else {
                    format!("(R_{name} {})", parts.join(" "))
                };
                Ok(t(s, Sort::Data(name.clone())))
            }
            ExprKind::List(items) => {
                let elem_want = match want {
                    Some(Sort::List(x)) => Some((**x).clone()),
                    _ => None,
                };
                let mut vals = vec![];
                let mut elem = elem_want;
                for i in items {
                    let v = self.expr(i, st, elem.as_ref())?;
                    if elem.as_ref().is_some_and(|s| *s != v.sort) {
                        return unsup("a list of mixed types", i.at);
                    }
                    elem = Some(v.sort.clone());
                    vals.push(format!("(seq.unit {})", v.s));
                }
                let Some(elem) = elem else {
                    return Err(self.want_err("[]", at));
                };
                let sort = Sort::List(Box::new(elem));
                Ok(match vals.len() {
                    0 => t(format!("(as seq.empty {})", sort.smt()), sort),
                    1 => t(vals.pop().unwrap(), sort),
                    _ => t(format!("(seq.++ {})", vals.join(" ")), sort),
                })
            }
            ExprKind::Try(inner) => {
                if self.contract > 0 {
                    return unsup("`?` in a contract", at);
                }
                let v = self.expr(inner, st, None)?;
                let v = self.name("q", v);
                let ret = self.ret.clone();
                match (&v.sort, &ret) {
                    (Sort::Opt(x), Sort::Opt(_)) => {
                        let none = is(&v.sort, "None", &v.s);
                        self.returns
                            .push((and(&st.path, &none), t(mk(&ret, "None", None), ret.clone())));
                        st.path = and(&st.path, &not(&none));
                        Ok(t(get(&v.sort, "Some", &v.s), (**x).clone()))
                    }
                    (Sort::Res(x, err), Sort::Res(_, rerr)) if err == rerr => {
                        let is_err = is(&v.sort, "Err", &v.s);
                        self.returns.push((
                            and(&st.path, &is_err),
                            t(
                                mk(&ret, "Err", Some(&get(&v.sort, "Err", &v.s))),
                                ret.clone(),
                            ),
                        ));
                        st.path = and(&st.path, &not(&is_err));
                        Ok(t(get(&v.sort, "Ok", &v.s), (**x).clone()))
                    }
                    _ => unsup("`?` here", at),
                }
            }
            ExprKind::Float(_) => unsup("Float", at),
            ExprKind::Tuple(_) => unsup("a tuple", at),
            ExprKind::Lambda(_) => unsup("a function literal", at),
            ExprKind::Apply { .. } => unsup("calling a function value", at),
            _ => unsup("this expression", at),
        }
    }

    /// Joins the states of branches that ran on `cond`s: the value and every variable
    /// become `ite`s. The last branch's condition is not used: it runs when no earlier
    /// one did.
    ///
    /// Each branch comes with the path it started on. When every branch is live and
    /// none narrowed its path (by a `return` or `?` inside), the path after is the path
    /// before; otherwise it is the union of the paths the live branches end on, so no
    /// fact after the join is assumed of a run that already returned.
    fn merge(&mut self, st: &mut St, branches: Vec<(String, String, St, T)>, at: Span) -> R<T> {
        let narrowed = branches
            .iter()
            .any(|(_, start, s, _)| !s.live || s.path != *start);
        let live: Vec<(&String, &St, &T)> = branches
            .iter()
            .filter(|(_, _, s, _)| s.live)
            .map(|(c, _, s, v)| (c, s, v))
            .collect();
        let Some(((_, last_st, last_v), rest)) = live.split_last() else {
            st.live = false;
            st.path = "false".into();
            return Ok(unit());
        };
        let mut value = (*last_v).clone();
        let mut scopes = last_st.scopes.clone();
        let mut path = last_st.path.clone();
        for (c, bst, v) in rest.iter().rev() {
            if let Sort::Lost(_) = &value.sort {
            } else if let Sort::Lost(_) = &v.sort {
                value = (*v).clone();
            } else if v.sort != value.sort {
                if v.sort == Sort::Unit || value.sort == Sort::Unit {
                    value = unit();
                } else {
                    return unsup("branches with values of different types", at);
                }
            } else {
                value = t(ite(c, &v.s, &value.s), value.sort.clone());
            }
            for (si, scope) in scopes.iter_mut().enumerate() {
                for (vi, slot) in scope.iter_mut().enumerate() {
                    let other = &bst.scopes[si][vi].1;
                    if let Sort::Lost(_) = &slot.1.sort {
                    } else if let Sort::Lost(_) = &other.sort {
                        slot.1 = other.clone();
                    } else if *other != slot.1 {
                        let merged = t(ite(c, &other.s, &slot.1.s), slot.1.sort.clone());
                        slot.1 = self.name(&format!("m_{}_", slot.0), merged);
                    }
                }
            }
            path = format!("(or {} {path})", bst.path);
        }
        st.scopes = scopes;
        if narrowed {
            st.path = path;
        }
        Ok(value)
    }

    fn binary(&mut self, op: BinOp, left: &Expr, right: &Expr, st: &mut St, at: Span) -> R<T> {
        if matches!(op, BinOp::And | BinOp::Or) {
            let l = self.expr(left, st, Some(&Sort::Bool))?;
            if l.sort != Sort::Bool {
                return unsup("`and`/`or` on a value that is not a Bool", at);
            }
            let l = self.name("b", l);
            // The right side runs only when the left does not decide.
            let saved = st.path.clone();
            st.path = if op == BinOp::And {
                and(&saved, &l.s)
            } else {
                and(&saved, &not(&l.s))
            };
            let inner = st.path.clone();
            let r = self.expr(right, st, Some(&Sort::Bool));
            if r.is_ok() && (st.path != inner || !st.live) {
                return unsup("a `return` or `?` on the right of `and`/`or`", right.at);
            }
            st.path = saved;
            let r = r?;
            if r.sort != Sort::Bool {
                return unsup("`and`/`or` on a value that is not a Bool", at);
            }
            return Ok(t(
                if op == BinOp::And {
                    and(&l.s, &r.s)
                } else {
                    format!("(or {} {})", l.s, r.s)
                },
                Sort::Bool,
            ));
        }
        // `None` and `[]` take their type from the other side.
        let (l, r) = if matches!(&left.kind, ExprKind::Var(n) if n == "None" && st.get(n).is_none())
            || matches!(&left.kind, ExprKind::List(xs) if xs.is_empty())
        {
            let r = self.expr(right, st, None)?;
            let l = self.expr(left, st, Some(&r.sort))?;
            (l, r)
        } else {
            let l = self.expr(left, st, None)?;
            let r = self.expr(right, st, Some(&l.sort))?;
            (l, r)
        };
        if l.sort != r.sort {
            return unsup(
                format!(
                    "`{}` between {} and {}",
                    op.symbol(),
                    l.sort.show(),
                    r.sort.show()
                ),
                at,
            );
        }
        let (a, b) = (&l.s, &r.s);
        let s = &l.sort;
        let out = match (op, s) {
            (BinOp::Eq, _) if *s != Sort::Unit => t(format!("(= {a} {b})"), Sort::Bool),
            (BinOp::Ne, _) if *s != Sort::Unit => t(format!("(not (= {a} {b}))"), Sort::Bool),
            (BinOp::Lt, Sort::Int) => t(format!("(< {a} {b})"), Sort::Bool),
            (BinOp::Le, Sort::Int) => t(format!("(<= {a} {b})"), Sort::Bool),
            (BinOp::Gt, Sort::Int) => t(format!("(> {a} {b})"), Sort::Bool),
            (BinOp::Ge, Sort::Int) => t(format!("(>= {a} {b})"), Sort::Bool),
            (BinOp::Lt, Sort::Str) => t(format!("(str.< {a} {b})"), Sort::Bool),
            (BinOp::Le, Sort::Str) => t(format!("(str.<= {a} {b})"), Sort::Bool),
            (BinOp::Gt, Sort::Str) => t(format!("(str.< {b} {a})"), Sort::Bool),
            (BinOp::Ge, Sort::Str) => t(format!("(str.<= {b} {a})"), Sort::Bool),
            (BinOp::Add, Sort::Int) => t(format!("(+ {a} {b})"), Sort::Int),
            (BinOp::Sub, Sort::Int) => t(format!("(- {a} {b})"), Sort::Int),
            (BinOp::Mul, Sort::Int) => t(format!("(* {a} {b})"), Sort::Int),
            (BinOp::Add, Sort::Str) => t(format!("(str.++ {a} {b})"), Sort::Str),
            (BinOp::Add, Sort::List(_)) => t(format!("(seq.++ {a} {b})"), s.clone()),
            (BinOp::Div | BinOp::Rem, Sort::Int) => {
                let b = self.name("d", r.clone()).s;
                let path = st.path.clone();
                let nonzero = format!("(not (= {b} 0))");
                if self.cx.safety && self.contract == 0 {
                    self.sites.push(Site {
                        kind: ObKind::Division,
                        at,
                        text: self.cx.text(right.at, right.end),
                        goal: Ok(nonzero.clone()),
                        path: path.clone(),
                        args: vec![],
                        nfacts: self.facts.len(),
                        nbranches: self.branches.len(),
                    });
                }
                // R004 stops every run that divides by zero.
                self.assume(&path, &nonzero);
                let f = if op == BinOp::Div {
                    "drics_div"
                } else {
                    "drics_rem"
                };
                t(format!("({f} {a} {b})"), Sort::Int)
            }
            _ => {
                return unsup(format!("`{}` on {}", op.symbol(), s.show()), at);
            }
        };
        Ok(out)
    }

    fn matching(
        &mut self,
        scrut: &Expr,
        arms: &[Arm],
        st: &mut St,
        want: Option<&Sort>,
        at: Span,
    ) -> R<T> {
        let s = self.expr(scrut, st, None)?;
        let s = self.name("s", s);
        let mut branches = vec![];
        let mut none_before = "true".to_string();
        let mut tests = vec![];
        let mut want = want.cloned();
        for arm in arms {
            let mut binds = vec![];
            let test = self.pat(&arm.pat, &s, &mut binds, arm.at)?;
            let reach = and(&st.path, &and(&none_before, &test));
            self.branch(Branch {
                at: arm.at,
                text: self
                    .cx
                    .text(arm.at, arm.body.at)
                    .trim_end_matches("=>")
                    .trim()
                    .to_string(),
                is_arm: true,
                path: and(&st.path, &none_before),
                cond: test.clone(),
            });
            let mut ast = st.clone();
            ast.path = reach.clone();
            ast.scopes.push(binds);
            let v = self.expr_v(&arm.body, &mut ast, want.as_ref())?;
            ast.scopes.pop();
            if want.is_none() && ast.live && v.sort != Sort::Unit {
                want = Some(v.sort.clone());
            }
            tests.push(test.clone());
            none_before = and(&none_before, &not(&test));
            branches.push((test, reach, ast, v));
        }
        // A run in which no arm matches stops, so some arm matches.
        let path = st.path.clone();
        let any = if tests.is_empty() {
            "false".to_string()
        } else if tests.len() == 1 {
            tests[0].clone()
        } else {
            format!("(or {})", tests.join(" "))
        };
        self.assume(&path, &any);
        self.merge(st, branches, at)
    }

    /// The test that `pat` matches `v`, and the variables it binds.
    fn pat(&mut self, pat: &Pat, v: &T, binds: &mut Vec<(String, T)>, at: Span) -> R<String> {
        match (pat, &v.sort) {
            (Pat::Wild, _) => Ok("true".into()),
            (Pat::Bind(n), _) => {
                binds.push((n.clone(), v.clone()));
                Ok("true".into())
            }
            (Pat::Int(i), Sort::Int) => Ok(format!("(= {} {})", v.s, int_lit(*i))),
            (Pat::Bool(b), Sort::Bool) => Ok(if *b { v.s.clone() } else { not(&v.s) }),
            (Pat::Str(s), Sort::Str) => Ok(format!("(= {} {})", v.s, str_lit(s))),
            (Pat::None, Sort::Opt(_)) => Ok(is(&v.sort, "None", &v.s)),
            (Pat::Some(p), Sort::Opt(x)) => {
                let inner = t(get(&v.sort, "Some", &v.s), (**x).clone());
                let sub = self.pat(p, &inner, binds, at)?;
                Ok(and(&is(&v.sort, "Some", &v.s), &sub))
            }
            (Pat::Ok(p), Sort::Res(x, _)) => {
                let inner = t(get(&v.sort, "Ok", &v.s), (**x).clone());
                let sub = self.pat(p, &inner, binds, at)?;
                Ok(and(&is(&v.sort, "Ok", &v.s), &sub))
            }
            (Pat::Err(p), Sort::Res(_, e)) => {
                let inner = t(get(&v.sort, "Err", &v.s), (**e).clone());
                let sub = self.pat(p, &inner, binds, at)?;
                Ok(and(&is(&v.sort, "Err", &v.s), &sub))
            }
            (Pat::Variant(name, subs, vat), Sort::Data(tn)) => {
                let Some(DataKind::Enum(vars)) = self.cx.data.get(tn) else {
                    return unsup(format!("a pattern on `{tn}`"), *vat);
                };
                let Some((_, sorts)) = vars.iter().find(|(n, _)| n == name) else {
                    return unsup(format!("the pattern `{name}`"), *vat);
                };
                let sorts = sorts.clone();
                if sorts.len() != subs.len() {
                    return unsup(format!("the pattern `{name}`"), *vat);
                }
                let mut test = format!("((_ is V_{tn}_{name}) {})", v.s);
                for (i, (p, s)) in subs.iter().zip(&sorts).enumerate() {
                    let inner = t(format!("(V_{tn}_{name}_{i} {})", v.s), s.clone());
                    let sub = self.pat(p, &inner, binds, *vat)?;
                    test = and(&test, &sub);
                }
                Ok(test)
            }
            (Pat::Or(alts, oat), _) => {
                let mut parts = vec![];
                for a in alts {
                    let mut none = vec![];
                    parts.push(self.pat(a, v, &mut none, *oat)?);
                    if !none.is_empty() {
                        return unsup("an `|` pattern that binds a name", *oat);
                    }
                }
                Ok(format!("(or {})", parts.join(" ")))
            }
            (Pat::Tuple(_, tat), _) => unsup("a tuple pattern", *tat),
            _ => unsup(format!("this pattern on {}", v.sort.show()), at),
        }
    }

    fn variant(&mut self, name: &str, args: &[Expr], st: &mut St, at: Span) -> R<T> {
        let Some(en) = self.cx.variants.get(name).cloned() else {
            if let Some(en) = self.cx.all_variants.get(name) {
                let why = self
                    .cx
                    .data_unsup
                    .get(en)
                    .cloned()
                    .unwrap_or_else(|| format!("the enum `{en}`"));
                return unsup(why, at);
            }
            return unsup(format!("`{name}`"), at);
        };
        let Some(DataKind::Enum(vars)) = self.cx.data.get(&en) else {
            return unsup(format!("the enum `{en}`"), at);
        };
        let sorts = vars
            .iter()
            .find(|(v, _)| v == name)
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        if sorts.len() != args.len() {
            return unsup(format!("`{name}` with {} values", args.len()), at);
        }
        let mut parts = vec![];
        for (a, s) in args.iter().zip(&sorts) {
            let v = self.expr(a, st, Some(s))?;
            if v.sort != *s {
                return unsup(format!("a value of `{name}`"), a.at);
            }
            parts.push(v.s);
        }
        let s = if parts.is_empty() {
            format!("V_{en}_{name}")
        } else {
            format!("(V_{en}_{name} {})", parts.join(" "))
        };
        Ok(t(s, Sort::Data(en)))
    }

    fn call(
        &mut self,
        name: &str,
        args: &[Expr],
        st: &mut St,
        want: Option<&Sort>,
        at: Span,
    ) -> R<T> {
        if st.get(name).is_some() {
            return unsup(format!("calling the function value `{name}`"), at);
        }
        if let Some(g) = self.cx.fns.get(name).copied() {
            return self.user_call(g, args, st, at);
        }
        if self.cx.all_variants.contains_key(name) {
            return self.variant(name, args, st, at);
        }
        match (name, args) {
            ("Some", [x]) => {
                let inner = match want {
                    Some(Sort::Opt(i)) => Some((**i).clone()),
                    _ => None,
                };
                let v = self.expr(x, st, inner.as_ref())?;
                let sort = Sort::Opt(Box::new(v.sort.clone()));
                Ok(t(mk(&sort, "Some", Some(&v.s)), sort))
            }
            ("Ok" | "Err", [x]) => {
                let Some(w @ Sort::Res(ok, err)) = want else {
                    return Err(self.want_err(name, at));
                };
                let inner = if name == "Ok" { ok } else { err };
                let v = self.expr(x, st, Some(inner))?;
                if v.sort != **inner {
                    return unsup(format!("`{name}` of another type"), at);
                }
                Ok(t(mk(w, name, Some(&v.s)), w.clone()))
            }
            ("min" | "max", [a, b]) => {
                let a = self.expr(a, st, Some(&Sort::Int))?;
                let b = self.expr(b, st, Some(&Sort::Int))?;
                if a.sort != Sort::Int || b.sort != Sort::Int {
                    return unsup(format!("`{name}` on values that are not Ints"), at);
                }
                let a = self.name("a", a);
                let b = self.name("a", b);
                let op = if name == "min" { "<=" } else { ">=" };
                Ok(t(
                    format!("(ite ({op} {} {}) {} {})", a.s, b.s, a.s, b.s),
                    Sort::Int,
                ))
            }
            // The effectful built-ins, and the pure ones that are not modelled: the
            // arguments are translated, for their calls, and the result is any value of
            // its type. Nothing runs.
            ("print" | "eprint", [x]) => {
                self.expr(x, st, None)?;
                Ok(unit())
            }
            ("read_file", [p]) | ("env_var", [p]) | ("from_code", [p]) => {
                let want = if name == "from_code" {
                    Sort::Int
                } else {
                    Sort::Str
                };
                let v = self.expr(p, st, Some(&want))?;
                if v.sort != want {
                    return unsup(format!("an argument of `{name}`"), p.at);
                }
                let sort = match name {
                    "read_file" => Sort::Res(Box::new(Sort::Str), Box::new(Sort::Str)),
                    "env_var" => Sort::Opt(Box::new(Sort::Str)),
                    _ => Sort::Str,
                };
                Ok(self.opaque(&format!("e_{name}_"), &sort, st))
            }
            ("write_file", [p, x]) => {
                for a in [p, x] {
                    let v = self.expr(a, st, Some(&Sort::Str))?;
                    if v.sort != Sort::Str {
                        return unsup("an argument of `write_file`", a.at);
                    }
                }
                let sort = Sort::Res(Box::new(Sort::Unit), Box::new(Sort::Str));
                Ok(self.opaque("e_write_file_", &sort, st))
            }
            ("now_ms", []) => Ok(self.opaque("e_now_ms_", &Sort::Int, st)),
            ("range", [a, b]) => {
                for x in [a, b] {
                    let v = self.expr(x, st, Some(&Sort::Int))?;
                    if v.sort != Sort::Int {
                        return unsup("an argument of `range`", x.at);
                    }
                }
                let sort = Sort::List(Box::new(Sort::Int));
                Ok(self.opaque("e_range_", &sort, st))
            }
            _ => unsup(format!("the built-in function `{name}`"), at),
        }
    }

    /// A call of a function of the program, by its contract: its `requires` must hold
    /// here (an obligation, unless inside a contract), and afterwards its `ensures` is
    /// assumed of a fresh result.
    fn user_call(&mut self, g: &'p FnDecl, args: &[Expr], st: &mut St, at: Span) -> R<T> {
        if !g.type_params.is_empty() {
            return unsup(format!("calling the generic function `{}`", g.name), at);
        }
        // A function with effects is called by its contract too: its result is a fresh
        // value that satisfies its `ensures`, and its effects are not followed.
        if g.params.len() != args.len() {
            return unsup(format!("calling `{}`", g.name), at);
        }
        // A result of a type outside the fragment is lost, and so is a parameter: the
        // `requires` is still an obligation, and only what uses them is unsupported.
        let ret = match &g.ret {
            None => Sort::Unit,
            Some(r) => match self.cx.sort(r) {
                Ok(s) => s,
                Err(why) => Sort::Lost(Box::new(Unsup {
                    reason: format!("calling `{}`, which returns {why}", g.name),
                    at,
                })),
            },
        };
        let mut env = vec![];
        for (p, a) in g.params.iter().zip(args) {
            let s = match self.cx.sort(&p.ty) {
                Ok(s) => s,
                Err(why) => {
                    let u = Unsup {
                        reason: format!(
                            "calling `{}`, whose parameter `{}` has {why}",
                            g.name, p.name
                        ),
                        at,
                    };
                    // The argument still runs, and its calls are obligations. A function
                    // passed in is not followed: the calls in a function literal stay
                    // run-time checks.
                    match &a.kind {
                        ExprKind::Lambda(_) => {
                            let why = Unsup {
                                reason: "a function literal".into(),
                                at: a.at,
                            };
                            self.unproved_calls(&Scan::of_expr(a), st, &why);
                        }
                        ExprKind::Var(n)
                            if st.get(n).is_none() && self.cx.fns.contains_key(n.as_str()) => {}
                        _ => {
                            self.expr_v(a, st, None)?;
                        }
                    }
                    env.push((p.name.clone(), lost(u)));
                    continue;
                }
            };
            let v = self.expr(a, st, Some(&s))?;
            if v.sort != s {
                return unsup(format!("an argument of `{}`", g.name), a.at);
            }
            let v = self.name(&format!("a_{}_", p.name), v);
            env.push((p.name.clone(), v));
        }
        let path = st.path.clone();
        let texts: Vec<(String, String)> = g
            .params
            .iter()
            .zip(args)
            .map(|(p, a)| (p.name.clone(), self.cx.text(a.at, a.end)))
            .collect();
        self.foreign += 1;
        let out = self.callee_contracts(g, (env, texts), &path, ret, at);
        self.foreign -= 1;
        out
    }

    fn callee_contracts(
        &mut self,
        g: &'p FnDecl,
        (env, texts): CallArgs,
        path: &str,
        ret: Sort,
        at: Span,
    ) -> R<T> {
        let path = path.to_string();
        let follow = self.contract < MAX_CONTRACT_DEPTH;
        for (i, c) in g.requires.iter().enumerate() {
            let clause = if follow {
                self.clause(c, env.clone(), &path)
            } else {
                unsup("contracts nested too deeply", at)
            };
            if self.contract == 0 {
                // The clause's own facts hold where it is evaluated.
                let goal = match &clause {
                    Ok(cl) => {
                        for f in &cl.facts {
                            self.facts.push(f.clone());
                        }
                        Ok(cl.term.clone())
                    }
                    Err(u) => Err(u.clone()),
                };
                self.sites.push(Site {
                    kind: ObKind::Call {
                        callee: g.name.clone(),
                        index: i,
                    },
                    at,
                    text: c.text.clone(),
                    goal,
                    path: path.clone(),
                    args: texts.clone(),
                    nfacts: self.facts.len(),
                    nbranches: self.branches.len(),
                });
                if let Ok(cl) = clause {
                    // R001 stops every run that breaks it.
                    self.assume(&path, &cl.term);
                }
            } else if let Ok(cl) = clause {
                for f in &cl.facts {
                    self.facts.push(f.clone());
                }
                self.assume(&path, &cl.term);
            }
        }
        if let Sort::Lost(_) = &ret {
            return Ok(t("", ret));
        }
        let res = if ret == Sort::Unit {
            unit()
        } else {
            self.declare(&format!("r_{}_", g.name), &ret)
        };
        for b in self.bounds(&res.s, &ret, 0) {
            self.assume(&path, &b);
        }
        if follow {
            let mut renv = env.clone();
            renv.push(("result".into(), res.clone()));
            for c in &g.ensures {
                // A clause outside the fragment is simply not assumed.
                if let Ok(cl) = self.clause(c, renv.clone(), &path) {
                    for f in &cl.facts {
                        self.facts.push(f.clone());
                    }
                    self.assume(&path, &cl.term);
                }
            }
        }
        Ok(res)
    }

    /// A list method that takes a function, such as `xs.filter(f)`: the function is
    /// not followed, so the calls inside a function literal stay run-time checks, and
    /// the result is any value of its type. For `.map()`, whose element type is not
    /// known here, the result is lost, for the function's sake.
    fn fn_method(
        &mut self,
        r: &T,
        elem: &Sort,
        name: &str,
        args: &[Expr],
        k: usize,
        st: &mut St,
    ) -> R<T> {
        let f = &args[k];
        let why = Unsup {
            reason: if matches!(f.kind, ExprKind::Lambda(_)) {
                "a function literal".into()
            } else {
                "a function value".into()
            },
            at: f.at,
        };
        let mut others = vec![];
        for (i, a) in args.iter().enumerate() {
            if i == k {
                self.unproved_calls(&Scan::of_expr(a), st, &why);
            } else {
                others.push(self.expr(a, st, None)?);
            }
        }
        let sort = match (name, others.as_slice()) {
            ("filter" | "sort_by", []) => r.sort.clone(),
            ("any" | "all", []) => Sort::Bool,
            ("count", []) => Sort::Int,
            ("find", []) => Sort::Opt(Box::new(elem.clone())),
            ("fold", [init]) => init.sort.clone(),
            // The result of `.map()` depends on the function.
            _ => return Ok(lost(why)),
        };
        Ok(self.opaque(&format!("h_{name}_"), &sort, st))
    }

    fn method(&mut self, recv: &Expr, name: &str, args: &[Expr], st: &mut St, at: Span) -> R<T> {
        let r = self.expr(recv, st, None)?;
        let r = self.name("x", r);
        if let Sort::List(elem) = &r.sort
            && let Some(&(_, k)) = crate::builtins::FN_METHODS.iter().find(|(m, _)| *m == name)
            && k < args.len()
        {
            return self.fn_method(&r, elem, name, args, k, st);
        }
        let mut argv = vec![];
        for a in args {
            let want = match (&r.sort, name) {
                (Sort::Opt(x), "unwrap_or") => Some((**x).clone()),
                (Sort::List(x), "contains" | "index_of") => Some((**x).clone()),
                (Sort::Str, _) => Some(Sort::Str),
                _ => None,
            };
            let v = self.expr(a, st, want.as_ref())?;
            argv.push(self.name("y", v));
        }
        let x = &r.s;
        let opt = |e: &Sort| Sort::Opt(Box::new(e.clone()));
        // Pure built-in methods that are not modelled: the result is any value of its
        // type, which is sound (it can only make a proof fail, and a counterexample that
        // relies on it does not replay).
        let opaque = match (
            &r.sort,
            name,
            argv.iter().map(|a| &a.sort).collect::<Vec<_>>().as_slice(),
        ) {
            (Sort::Str, "code", []) => Some(Sort::Int),
            (Sort::Str, "is_digit" | "is_alpha" | "is_space", []) => Some(Sort::Bool),
            (Sort::Str, "upper" | "lower" | "trim" | "reverse", []) => Some(Sort::Str),
            (Sort::Str, "index_of", [Sort::Str]) => Some(opt(&Sort::Int)),
            (Sort::Str, "slice", [Sort::Int, Sort::Int]) => Some(Sort::Str),
            (Sort::Str, "replace", [Sort::Str, Sort::Str]) => Some(Sort::Str),
            (Sort::Str, "repeat", [Sort::Int]) => Some(Sort::Str),
            (Sort::Str, "split", [Sort::Str]) => Some(Sort::List(Box::new(Sort::Str))),
            (Sort::Str, "words" | "lines" | "chars", []) => Some(Sort::List(Box::new(Sort::Str))),
            (Sort::Str, "parse_int", []) => {
                Some(Sort::Res(Box::new(Sort::Int), Box::new(Sort::Str)))
            }
            (Sort::List(e), "index_of", [a]) if **a == **e => Some(opt(&Sort::Int)),
            (Sort::List(_), "slice", [Sort::Int, Sort::Int]) | (Sort::List(_), "reverse", []) => {
                Some(r.sort.clone())
            }
            (Sort::List(e), "join", [Sort::Str]) if **e == Sort::Str => Some(Sort::Str),
            (Sort::List(e), "sum", []) if **e == Sort::Int => Some(Sort::Int),
            (_, "to_str", []) => Some(Sort::Str),
            _ => None,
        };
        if let Some(sort) = opaque {
            let v = self.declare(&format!("h_{name}_"), &sort);
            let path = st.path.clone();
            for b in self.bounds(&v.s, &sort, 0) {
                self.assume(&path, &b);
            }
            return Ok(v);
        }
        let out = match (&r.sort, name, argv.as_slice()) {
            (Sort::List(e), "first", []) => t(
                format!(
                    "(ite (> (seq.len {x}) 0) {} {})",
                    mk(&opt(e), "Some", Some(&format!("(seq.nth {x} 0)"))),
                    mk(&opt(e), "None", None)
                ),
                opt(e),
            ),
            (Sort::List(e), "last", []) => t(
                format!(
                    "(ite (> (seq.len {x}) 0) {} {})",
                    mk(
                        &opt(e),
                        "Some",
                        Some(&format!("(seq.nth {x} (- (seq.len {x}) 1))"))
                    ),
                    mk(&opt(e), "None", None)
                ),
                opt(e),
            ),
            (Sort::List(e), "get", [i]) if i.sort == Sort::Int => t(
                format!(
                    "(ite (and (<= 0 {i}) (< {i} (seq.len {x}))) {} {})",
                    mk(&opt(e), "Some", Some(&format!("(seq.nth {x} {})", i.s))),
                    mk(&opt(e), "None", None),
                    i = i.s
                ),
                opt(e),
            ),
            (Sort::Int, "abs", []) => t(format!("(ite (< {x} 0) (- {x}) {x})"), Sort::Int),
            (Sort::Str, "len", []) => t(format!("(str.len {x})"), Sort::Int),
            (Sort::Str, "is_empty", []) => t(format!("(= {x} \"\")"), Sort::Bool),
            (Sort::Str, "contains", [a]) if a.sort == Sort::Str => {
                t(format!("(str.contains {x} {})", a.s), Sort::Bool)
            }
            (Sort::Str, "starts_with", [a]) if a.sort == Sort::Str => {
                t(format!("(str.prefixof {} {x})", a.s), Sort::Bool)
            }
            (Sort::Str, "ends_with", [a]) if a.sort == Sort::Str => {
                t(format!("(str.suffixof {} {x})", a.s), Sort::Bool)
            }
            (Sort::List(_), "len", []) => t(format!("(seq.len {x})"), Sort::Int),
            (Sort::List(_), "is_empty", []) => t(format!("(= (seq.len {x}) 0)"), Sort::Bool),
            (Sort::List(e), "contains", [a]) if a.sort == **e => {
                t(format!("(seq.contains {x} (seq.unit {}))", a.s), Sort::Bool)
            }
            (Sort::Opt(_), "is_some", []) => t(is(&r.sort, "Some", x), Sort::Bool),
            (Sort::Opt(_), "is_none", []) => t(is(&r.sort, "None", x), Sort::Bool),
            (Sort::Opt(e), "unwrap_or", [d]) if d.sort == **e => t(
                format!(
                    "(ite {} {} {})",
                    is(&r.sort, "Some", x),
                    get(&r.sort, "Some", x),
                    d.s
                ),
                (**e).clone(),
            ),
            (Sort::Res(..), "is_ok", []) => t(is(&r.sort, "Ok", x), Sort::Bool),
            (Sort::Res(..), "is_err", []) => t(is(&r.sort, "Err", x), Sort::Bool),
            _ => {
                return unsup(format!("the method `.{name}()` on {}", r.sort.show()), at);
            }
        };
        Ok(out)
    }
}
