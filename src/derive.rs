//! The `Data` bound at run time (RFC 0011, 4.1): one copy of each function with a `Data` type
//! parameter for each type it is used at, and the derived intrinsics written in Drics.
//!
//! The RFC lets the VM pass "the static type as a hidden type descriptor argument", and has the
//! native backend "generate one decoder per type". This pass does the second for every engine:
//! after the program checks, it writes, for each type `T` that `json.decode`, `json.encode`,
//! `csv.decode` and the rest are used at, ordinary Drics functions that convert a `T` to a
//! `json.Value` and back (or to CSV cells and back), and a copy of each `Data`-generic function
//! with `T` replaced. So the tree-walker, the VM and native code run the same Drics code, and
//! agree by construction. Nothing is tagged at run time, and `drics build` compiles the copies
//! like any other function.
//!
//! The type arguments come from the type checker (`types::Facts::data`, by the span of each
//! call). A use inside a `Data`-generic function names that function's own type parameters,
//! which each copy replaces with its own arguments. The derived intrinsics are the six of
//! `builtins::DERIVED`; every function written here is pure and has no loop of its own: each
//! calls the helpers of `std/json.drc` and `std/csv.drc` (`__list`, `__obj`, `__in`, ...), or, for
//! `std.cli`'s `__fields`, is one list literal.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::ast::*;
use crate::diag::Diag;
use crate::types::{Type, is_data_generic};

const J: &str = "std.json";
const C: &str = "std.csv";

/// Rewrites `prog` so that no function with a `Data` type parameter and no derived intrinsic
/// is left: each use calls a copy for its types. Returns E704 for a CSV row type that is not
/// a record of cells.
pub fn derive(prog: &mut Program) -> Vec<Diag> {
    let Some(args) = prog.data_args.get().cloned() else {
        return vec![];
    };
    let generic: HashMap<String, FnDecl> = prog
        .fns
        .iter()
        .filter(|f| f.intrinsic || is_data_generic(f))
        .map(|f| (f.name.clone(), f.clone()))
        .collect();
    if generic.is_empty() {
        return vec![];
    }
    let mut d = Deriver {
        args,
        generic,
        records: prog
            .types
            .iter()
            .map(|t| (t.name.clone(), t.clone()))
            .collect(),
        enums: prog
            .enums
            .iter()
            .map(|e| (e.name.clone(), e.clone()))
            .collect(),
        done: HashSet::new(),
        queue: vec![],
        out: vec![],
        diags: vec![],
    };
    let mut fns = std::mem::take(&mut prog.fns);
    fns.retain(|f| !d.generic.contains_key(&f.name));
    let none = HashMap::new();
    for f in &mut fns {
        let at = f.at;
        d.function(f, &none, at);
    }
    for t in &mut prog.tests {
        let at = t.at;
        d.block(&mut t.body, &none, at);
    }
    while let Some((name, base, targs, origin)) = d.queue.pop() {
        d.instance(&name, &base, &targs, origin);
    }
    fns.extend(std::mem::take(&mut d.out));
    prog.fns = fns;
    d.diags
}

struct Deriver {
    args: DataArgs,
    generic: HashMap<String, FnDecl>,
    records: HashMap<String, TypeDecl>,
    enums: HashMap<String, EnumDecl>,
    /// The copies made or queued, by name.
    done: HashSet<String>,
    /// Copies to make: the name, the function copied, its type arguments, and where the use
    /// that needed it first is (for E704).
    queue: Vec<(String, String, Vec<Type>, Span)>,
    out: Vec<FnDecl>,
    diags: Vec<Diag>,
}

/// A type as it appears in the name of a copy: `std.json.decode<List<shop:Item>>` (a `.` in a
/// type name becomes `:`, so the name has one `.` before its last part).
fn mangle(t: &Type) -> String {
    let list = |ts: &[Type]| ts.iter().map(mangle).collect::<Vec<_>>().join(", ");
    match t {
        Type::Int => "Int".into(),
        Type::Float => "Float".into(),
        Type::Bool => "Bool".into(),
        Type::Str => "Str".into(),
        Type::Unit => "Unit".into(),
        Type::BigInt => "BigInt".into(),
        Type::Bytes => "Bytes".into(),
        Type::List(a) => format!("List<{}>", mangle(a)),
        Type::Set(a) => format!("Set<{}>", mangle(a)),
        Type::Heap(a) => format!("Heap<{}>", mangle(a)),
        Type::Option(a) => format!("Option<{}>", mangle(a)),
        Type::Map(k, v, false) => format!("Map<{}, {}>", mangle(k), mangle(v)),
        Type::Map(k, v, true) => format!("hashmap:HashMap<{}, {}>", mangle(k), mangle(v)),
        Type::Result(a, b) => format!("Result<{}, {}>", mangle(a), mangle(b)),
        Type::Tuple(ts) => format!("({})", list(ts)),
        Type::Record(n, a) | Type::Enum(n, a) if a.is_empty() => n.replace('.', ":"),
        Type::Record(n, a) | Type::Enum(n, a) => format!("{}<{}>", n.replace('.', ":"), list(a)),
        Type::Param(p) => p.clone(),
        _ => "_".into(),
    }
}

/// `t` with the type parameters in `subst` replaced.
fn subst_type(t: &Type, subst: &HashMap<String, Type>) -> Type {
    let s = |t: &Type| Box::new(subst_type(t, subst));
    let all = |ts: &[Type]| ts.iter().map(|t| subst_type(t, subst)).collect();
    match t {
        Type::Param(p) => subst.get(p).cloned().unwrap_or_else(|| t.clone()),
        Type::List(a) => Type::List(s(a)),
        Type::Set(a) => Type::Set(s(a)),
        Type::Heap(a) => Type::Heap(s(a)),
        Type::Option(a) => Type::Option(s(a)),
        Type::Map(k, v, h) => Type::Map(s(k), s(v), *h),
        Type::Result(a, b) => Type::Result(s(a), s(b)),
        Type::Tuple(ts) => Type::Tuple(all(ts)),
        Type::Record(n, a) => Type::Record(n.clone(), all(a)),
        Type::Enum(n, a) => Type::Enum(n.clone(), all(a)),
        other => other.clone(),
    }
}

/// A written type for `t`.
fn type_ref(t: &Type, at: Span) -> TypeRef {
    let r = |name: &str, args: Vec<TypeRef>| TypeRef {
        name: name.into(),
        args,
        uses: vec![],
        at,
    };
    let all = |ts: &[Type]| ts.iter().map(|t| type_ref(t, at)).collect();
    match t {
        Type::Int => r("Int", vec![]),
        Type::Float => r("Float", vec![]),
        Type::Bool => r("Bool", vec![]),
        Type::Str => r("Str", vec![]),
        Type::Unit => r("Unit", vec![]),
        Type::BigInt => r("BigInt", vec![]),
        Type::Bytes => r("Bytes", vec![]),
        Type::List(a) => r("List", vec![type_ref(a, at)]),
        Type::Set(a) => r("Set", vec![type_ref(a, at)]),
        Type::Heap(a) => r("Heap", vec![type_ref(a, at)]),
        Type::Option(a) => r("Option", vec![type_ref(a, at)]),
        Type::Map(k, v, h) => r(
            if *h { crate::types::HASHMAP } else { "Map" },
            vec![type_ref(k, at), type_ref(v, at)],
        ),
        Type::Result(a, b) => r("Result", vec![type_ref(a, at), type_ref(b, at)]),
        Type::Tuple(ts) => r("Tuple", all(ts)),
        Type::Record(n, a) | Type::Enum(n, a) => r(n, all(a)),
        Type::Param(p) => r(p, vec![]),
        _ => r("Unit", vec![]),
    }
}

/// A written type with the type parameters in `subst` replaced.
fn subst_ref(t: &TypeRef, subst: &HashMap<String, Type>) -> TypeRef {
    if t.args.is_empty()
        && let Some(s) = subst.get(&t.name)
    {
        return type_ref(s, t.at);
    }
    TypeRef {
        name: t.name.clone(),
        args: t.args.iter().map(|a| subst_ref(a, subst)).collect(),
        uses: t.uses.clone(),
        at: t.at,
    }
}

// ---------- building syntax ----------

fn ex(kind: ExprKind, at: Span) -> Expr {
    Expr {
        kind,
        at,
        end: at + 1,
    }
}

fn call(name: &str, args: Vec<Expr>, at: Span) -> Expr {
    ex(
        ExprKind::Call {
            name: name.into(),
            args,
        },
        at,
    )
}

fn var(name: &str, at: Span) -> Expr {
    ex(ExprKind::Var(name.into()), at)
}

fn lit(s: &str, at: Span) -> Expr {
    ex(ExprKind::Str(vec![StrPiece::Lit(s.into())]), at)
}

fn try_(e: Expr) -> Expr {
    let at = e.at;
    ex(ExprKind::Try(Box::new(e)), at)
}

fn field(recv: Expr, name: &str, at: Span) -> Expr {
    ex(
        ExprKind::Field {
            recv: Box::new(recv),
            name: name.into(),
            name_at: at,
        },
        at,
    )
}

fn method(recv: Expr, name: &str, args: Vec<Expr>, at: Span) -> Expr {
    ex(
        ExprKind::Method {
            recv: Box::new(recv),
            name: name.into(),
            args,
            name_at: at,
        },
        at,
    )
}

fn index(recv: Expr, i: usize, at: Span) -> Expr {
    ex(
        ExprKind::Index {
            recv: Box::new(recv),
            index: Box::new(ex(ExprKind::Int(i as i64), at)),
        },
        at,
    )
}

fn let_(name: &str, value: Expr, at: Span) -> Stmt {
    Stmt::Let {
        name: name.into(),
        mutable: false,
        ty: None,
        value,
        at,
        name_at: at,
    }
}

fn arm(pat: Pat, body: Expr, at: Span) -> Arm {
    Arm {
        pat,
        body,
        at,
        pat_at: at,
        pat_end: at,
    }
}

/// The JSON key of a record field: a trailing `_` is dropped, so `type_` is "type".
pub fn key_of(field: &str) -> &str {
    field.strip_suffix('_').unwrap_or(field)
}

impl Deriver {
    // ---------- finding the uses ----------

    fn function(&mut self, f: &mut FnDecl, subst: &HashMap<String, Type>, origin: Span) {
        for c in f.requires.iter_mut().chain(f.ensures.iter_mut()) {
            self.expr(&mut c.expr, subst, origin);
        }
        self.block(&mut f.body, subst, origin);
    }

    fn block(&mut self, b: &mut Block, subst: &HashMap<String, Type>, origin: Span) {
        for s in b {
            self.stmt(s, subst, origin);
        }
    }

    fn stmt(&mut self, s: &mut Stmt, subst: &HashMap<String, Type>, origin: Span) {
        match s {
            Stmt::Let { ty, value, .. } => {
                if let Some(t) = ty {
                    *t = subst_ref(t, subst);
                }
                self.expr(value, subst, origin);
            }
            Stmt::LetPat { value, .. } => self.expr(value, subst, origin),
            Stmt::Assign { target, value, .. } => {
                self.expr(target, subst, origin);
                self.expr(value, subst, origin);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.expr(v, subst, origin);
                }
            }
            Stmt::While { cond, body } => {
                self.expr(cond, subst, origin);
                self.block(body, subst, origin);
            }
            Stmt::For { iter, body, .. } => {
                self.expr(iter, subst, origin);
                self.block(body, subst, origin);
            }
            Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => {
                self.expr(expr, subst, origin)
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }

    /// The copy that the use at `key` of `name` needs, queued if new.
    fn target(
        &mut self,
        name: &str,
        key: (Span, Span),
        subst: &HashMap<String, Type>,
        origin: Span,
    ) -> Option<String> {
        if !self.generic.contains_key(name) {
            return None;
        }
        let targs: Vec<Type> = self
            .args
            .get(&key)?
            .iter()
            .map(|t| subst_type(t, subst))
            .collect();
        let shown: Vec<String> = targs.iter().map(mangle).collect();
        let copy = format!("{name}<{}>", shown.join(", "));
        if self.done.insert(copy.clone()) {
            self.queue
                .push((copy.clone(), name.to_string(), targs, origin));
        }
        Some(copy)
    }

    fn expr(&mut self, e: &mut Expr, subst: &HashMap<String, Type>, origin: Span) {
        let (at, end) = (e.at, e.end);
        match &mut e.kind {
            ExprKind::Call { name, args } => {
                // A use in a program function is its own origin; inside a copy, the use that
                // needed the copy is.
                let o = if subst.is_empty() { at } else { origin };
                if let Some(copy) = self.target(name, (at, end), subst, o) {
                    *name = copy;
                }
                for a in args {
                    self.expr(a, subst, origin);
                }
            }
            ExprKind::Var(name) => {
                let o = if subst.is_empty() { at } else { origin };
                if let Some(copy) = self.target(name, (at, 0), subst, o) {
                    *name = copy;
                }
            }
            ExprKind::Tuple(xs) | ExprKind::List(xs) => {
                for x in xs {
                    self.expr(x, subst, origin);
                }
            }
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPiece::Expr(x) = p {
                        self.expr(x, subst, origin);
                    }
                }
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, x, _) in fields {
                    self.expr(x, subst, origin);
                }
            }
            ExprKind::Method { recv, args, .. } => {
                self.expr(recv, subst, origin);
                for a in args {
                    self.expr(a, subst, origin);
                }
            }
            ExprKind::Field { recv, .. } => self.expr(recv, subst, origin),
            ExprKind::Index { recv, index } => {
                self.expr(recv, subst, origin);
                self.expr(index, subst, origin);
            }
            ExprKind::Unary { expr, .. } => self.expr(expr, subst, origin),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left, subst, origin);
                self.expr(right, subst, origin);
            }
            ExprKind::Try(x) => self.expr(x, subst, origin),
            ExprKind::If { cond, then, els } => {
                self.expr(cond, subst, origin);
                self.block(then, subst, origin);
                if let Some(b) = els {
                    self.block(b, subst, origin);
                }
            }
            ExprKind::Match { scrut, arms } => {
                self.expr(scrut, subst, origin);
                for a in arms {
                    self.expr(&mut a.body, subst, origin);
                }
            }
            ExprKind::Block(b) => self.block(b, subst, origin),
            ExprKind::Lambda(l) => {
                let l = Arc::make_mut(l);
                for p in &mut l.params {
                    if let Some(t) = &mut p.ty {
                        *t = subst_ref(t, subst);
                    }
                }
                if let Some(r) = &mut l.ret {
                    *r = subst_ref(r, subst);
                }
                self.block(&mut l.body, subst, origin);
            }
            ExprKind::Apply { callee, args } => {
                self.expr(callee, subst, origin);
                for a in args {
                    self.expr(a, subst, origin);
                }
            }
            ExprKind::Unit
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Hole(_) => {}
        }
    }

    // ---------- making the copies ----------

    fn instance(&mut self, name: &str, base: &str, targs: &[Type], origin: Span) {
        let Some(f) = self.generic.get(base).cloned() else {
            return;
        };
        let subst: HashMap<String, Type> = f
            .type_params
            .iter()
            .zip(targs)
            .map(|(p, t)| (p.name.clone(), t.clone()))
            .collect();
        let at = f.at;
        let mut g = f.clone();
        g.name = name.to_string();
        g.type_params.clear();
        g.intrinsic = false;
        for p in &mut g.params {
            p.ty = subst_ref(&p.ty, &subst);
        }
        g.ret = g.ret.as_ref().map(|r| subst_ref(r, &subst));
        if f.intrinsic {
            let t = targs.first().cloned().unwrap_or(Type::Unit);
            let short = base.rsplit('.').next().unwrap_or(base);
            g.body = match short {
                "__to_value" => self.gen_to_value(&t, at),
                "__from_value" => self.gen_from_value(&t, at),
                "__fields" => self.gen_fields(&t, at),
                "__from_row" | "__to_row" | "__header" => match self.row_fields(&t, origin, base) {
                    Some(fields) => self.csv(short, &t, &fields, at),
                    None => vec![],
                },
                _ => vec![],
            };
        } else {
            self.function(&mut g, &subst, origin);
        }
        self.out.push(g);
    }

    /// The name of the copy of the derived intrinsic `__name` of `module` for `t`, queued.
    fn derived(&mut self, module: &str, name: &str, t: &Type, origin: Span) -> String {
        let base = format!("{module}.{name}");
        let copy = format!("{base}<{}>", mangle(t));
        if self.done.insert(copy.clone()) {
            self.queue
                .push((copy.clone(), base, vec![t.clone()], origin));
        }
        copy
    }

    /// The fields of a record type, with their types (`T` replaced), or its variants.
    fn record_fields(&self, n: &str, args: &[Type]) -> Option<Vec<(String, Type)>> {
        let d = self.records.get(n)?;
        let subst = d
            .type_params
            .iter()
            .zip(args)
            .map(|(p, t)| (p.name.clone(), t.clone()))
            .collect();
        Some(
            d.fields
                .iter()
                .map(|(f, t)| (f.clone(), self.read(t, &subst)))
                .collect(),
        )
    }

    fn variants(&self, n: &str, args: &[Type]) -> Option<Vec<(String, Vec<Type>)>> {
        let d = self.enums.get(n)?;
        let subst = d
            .type_params
            .iter()
            .zip(args)
            .map(|(p, t)| (p.name.clone(), t.clone()))
            .collect();
        Some(
            d.variants
                .iter()
                .map(|v| {
                    let ts = v.fields.iter().map(|t| self.read(t, &subst)).collect();
                    (v.name.clone(), ts)
                })
                .collect(),
        )
    }

    /// A written type of the merged program as a `Type`.
    fn read(&self, t: &TypeRef, subst: &HashMap<String, Type>) -> Type {
        let a: Vec<Type> = t.args.iter().map(|x| self.read(x, subst)).collect();
        let one = |i: usize| Box::new(a.get(i).cloned().unwrap_or(Type::Unit));
        match (t.name.as_str(), a.len()) {
            ("Int", 0) => Type::Int,
            ("Float", 0) => Type::Float,
            ("Bool", 0) => Type::Bool,
            ("Str", 0) => Type::Str,
            ("Unit", 0) => Type::Unit,
            ("BigInt", 0) => Type::BigInt,
            ("Bytes", 0) => Type::Bytes,
            ("List", 1) => Type::List(one(0)),
            ("Set", 1) => Type::Set(one(0)),
            ("Heap", 1) => Type::Heap(one(0)),
            ("Option", 1) => Type::Option(one(0)),
            ("Map", 2) => Type::Map(one(0), one(1), false),
            (crate::types::HASHMAP, 2) if self.records.contains_key(crate::types::HASHMAP) => {
                Type::Map(one(0), one(1), true)
            }
            ("Result", 2) => Type::Result(one(0), one(1)),
            ("Tuple", _) => Type::Tuple(a),
            (n, 0) if subst.contains_key(n) => subst[n].clone(),
            (n, _) if self.records.contains_key(n) => Type::Record(n.into(), a),
            (n, _) if self.enums.contains_key(n) => Type::Enum(n.into(), a),
            _ => Type::Unknown,
        }
    }

    // ---------- std.json ----------

    /// The body of `__to_value` for `t`: `x` as a `json.Value`.
    fn gen_to_value(&mut self, t: &Type, at: Span) -> Block {
        let x = || var("x", at);
        let j = |n: &str| format!("{J}.{n}");
        let e = match t {
            Type::Int => call(&j("Int"), vec![x()], at),
            Type::Float => call(&j("Float"), vec![x()], at),
            Type::Bool => call(&j("Bool"), vec![x()], at),
            Type::Str => call(&j("Str"), vec![x()], at),
            Type::Unit => var(&j("Null"), at),
            Type::BigInt => call(&j("__of_big"), vec![x()], at),
            Type::Bytes => call(&j("__of_bytes"), vec![x()], at),
            Type::Enum(n, _) if n == &j("Value") => x(),
            Type::List(a) => {
                let f = self.derived(J, "__to_value", a, at);
                call(&j("__of_list"), vec![x(), var(&f, at)], at)
            }
            Type::Set(a) => {
                let f = self.derived(J, "__to_value", a, at);
                let xs = method(x(), "to_list", vec![], at);
                call(&j("__of_list"), vec![xs, var(&f, at)], at)
            }
            Type::Option(a) => {
                let f = self.derived(J, "__to_value", a, at);
                call(&j("__of_option"), vec![x(), var(&f, at)], at)
            }
            Type::Map(k, v, _) => {
                let f = self.derived(J, "__to_value", v, at);
                let h = if **k == Type::Int {
                    "__of_map_int"
                } else {
                    "__of_map_str"
                };
                call(&j(h), vec![x(), var(&f, at)], at)
            }
            Type::Tuple(ts) => {
                let items = ts
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let f = self.derived(J, "__to_value", t, at);
                        call(&f, vec![field(x(), &i.to_string(), at)], at)
                    })
                    .collect();
                call(&j("Arr"), vec![ex(ExprKind::List(items), at)], at)
            }
            Type::Record(n, args) => {
                let fields = self.record_fields(n, args).unwrap_or_default();
                let items = fields
                    .iter()
                    .map(|(f, t)| {
                        let g = self.derived(J, "__to_value", t, at);
                        let v = call(&g, vec![field(x(), f, at)], at);
                        ex(ExprKind::Tuple(vec![lit(key_of(f), at), v]), at)
                    })
                    .collect();
                call(&j("__of_record"), vec![ex(ExprKind::List(items), at)], at)
            }
            Type::Enum(n, args) => {
                let vs = self.variants(n, args).unwrap_or_default();
                let mut arms = vec![];
                for (v, ts) in vs {
                    let tag = crate::interp::short(&v).to_string();
                    let names: Vec<String> = (0..ts.len()).map(|i| format!("p{i}")).collect();
                    let pat = Pat::Variant(
                        v.clone(),
                        names.iter().map(|n| Pat::Bind(n.clone())).collect(),
                        at,
                    );
                    let vals: Vec<Expr> = ts
                        .iter()
                        .zip(&names)
                        .map(|(t, p)| {
                            let g = self.derived(J, "__to_value", t, at);
                            call(&g, vec![var(p, at)], at)
                        })
                        .collect();
                    let body = match vals.len() {
                        0 => call(&j("Str"), vec![lit(&tag, at)], at),
                        1 => call(
                            &j("__of_variant"),
                            vec![lit(&tag, at), vals.into_iter().next().unwrap()],
                            at,
                        ),
                        _ => call(
                            &j("__of_variant"),
                            vec![
                                lit(&tag, at),
                                call(&j("Arr"), vec![ex(ExprKind::List(vals), at)], at),
                            ],
                            at,
                        ),
                    };
                    arms.push(arm(pat, body, at));
                }
                ex(
                    ExprKind::Match {
                        scrut: Box::new(x()),
                        arms,
                    },
                    at,
                )
            }
            _ => var(&j("Null"), at),
        };
        vec![Stmt::Expr(e)]
    }

    /// The body of `__from_value` for `t`: `v` as a `t`, or a `fail` text.
    fn gen_from_value(&mut self, t: &Type, at: Span) -> Block {
        let v = || var("v", at);
        let j = |n: &str| format!("{J}.{n}");
        let ok = |e: Expr| call("Ok", vec![e], at);
        // `__in(f(x), seg)?`: a part, whose errors get `/seg` in front of their pointer.
        let inside = |f: &str, x: Expr, seg: &str| {
            try_(call(
                &format!("{J}.__in"),
                vec![call(f, vec![x], at), lit(seg, at)],
                at,
            ))
        };
        let e = match t {
            Type::Int => call(&j("__int"), vec![v()], at),
            Type::Float => call(&j("__float"), vec![v()], at),
            Type::Bool => call(&j("__bool"), vec![v()], at),
            Type::Str => call(&j("__str"), vec![v()], at),
            Type::Unit => call(&j("__unit"), vec![v()], at),
            Type::BigInt => call(&j("__big"), vec![v()], at),
            Type::Bytes => call(&j("__bytes"), vec![v()], at),
            Type::Enum(n, _) if n == &j("Value") => ok(v()),
            Type::List(a) => {
                let f = self.derived(J, "__from_value", a, at);
                call(&j("__list"), vec![v(), var(&f, at)], at)
            }
            Type::Set(a) => {
                let f = self.derived(J, "__from_value", a, at);
                let xs = try_(call(&j("__list"), vec![v(), var(&f, at)], at));
                ok(call(&j("__set"), vec![xs], at))
            }
            Type::Option(a) => {
                let f = self.derived(J, "__from_value", a, at);
                call(&j("__option"), vec![v(), var(&f, at)], at)
            }
            Type::Map(k, val, _) => {
                let f = self.derived(J, "__from_value", val, at);
                let h = if **k == Type::Int {
                    "__map_int"
                } else {
                    "__map_str"
                };
                call(&j(h), vec![v(), var(&f, at)], at)
            }
            Type::Tuple(ts) => {
                let n = ex(ExprKind::Int(ts.len() as i64), at);
                let get = let_("xs", try_(call(&j("__tuple"), vec![v(), n], at)), at);
                let items = ts
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let f = self.derived(J, "__from_value", t, at);
                        inside(&f, index(var("xs", at), i, at), &i.to_string())
                    })
                    .collect();
                return vec![get, Stmt::Expr(ok(ex(ExprKind::Tuple(items), at)))];
            }
            Type::Record(n, args) => {
                let fields = self.record_fields(n, args).unwrap_or_default();
                let what = lit(crate::interp::short(n), at);
                let get = let_("m", try_(call(&j("__obj"), vec![v(), what], at)), at);
                let mut inits = vec![];
                for (f, t) in fields {
                    let key = key_of(&f).to_string();
                    let g = self.derived(J, "__from_value", &t, at);
                    let raw = if matches!(t, Type::Option(_)) {
                        call(&j("__key"), vec![var("m", at), lit(&key, at)], at)
                    } else {
                        try_(call(
                            &j("__need"),
                            vec![
                                var("m", at),
                                lit(&key, at),
                                lit(crate::interp::short(n), at),
                            ],
                            at,
                        ))
                    };
                    inits.push((f.clone(), inside(&g, raw, &key), at));
                }
                let lit_ = ex(
                    ExprKind::StructLit {
                        name: n.clone(),
                        fields: inits,
                    },
                    at,
                );
                return vec![get, Stmt::Expr(ok(lit_))];
            }
            Type::Enum(n, args) => {
                let vs = self.variants(n, args).unwrap_or_default();
                let what = crate::interp::short(n).to_string();
                let get = Stmt::LetPat {
                    pat: Pat::Tuple(vec![Pat::Bind("tag".into()), Pat::Bind("p".into())], at),
                    value: try_(call(&j("__variant"), vec![v(), lit(&what, at)], at)),
                    at,
                };
                let mut arms = vec![];
                let mut tags = vec![];
                for (vname, ts) in vs {
                    let tag = crate::interp::short(&vname).to_string();
                    tags.push(format!("\"{tag}\""));
                    let body = match ts.len() {
                        0 => call(
                            &j("__nullary"),
                            vec![var("p", at), lit(&tag, at), var(&vname, at)],
                            at,
                        ),
                        1 => {
                            let g = self.derived(J, "__from_value", &ts[0], at);
                            let pv =
                                try_(call(&j("__payload"), vec![var("p", at), lit(&tag, at)], at));
                            ok(call(&vname, vec![inside(&g, pv, &tag)], at))
                        }
                        k => {
                            let pv =
                                try_(call(&j("__payload"), vec![var("p", at), lit(&tag, at)], at));
                            let n = ex(ExprKind::Int(k as i64), at);
                            let xs = try_(call(
                                &j("__in"),
                                vec![call(&j("__tuple"), vec![pv, n], at), lit(&tag, at)],
                                at,
                            ));
                            let mut vals = vec![];
                            for (i, t) in ts.iter().enumerate() {
                                let g = self.derived(J, "__from_value", t, at);
                                let item = call(
                                    &j("__in"),
                                    vec![
                                        call(&g, vec![index(var("xs", at), i, at)], at),
                                        lit(&i.to_string(), at),
                                    ],
                                    at,
                                );
                                vals.push(inside_tag(item, &tag, at));
                            }
                            ex(
                                ExprKind::Block(vec![
                                    let_("xs", xs, at),
                                    Stmt::Expr(ok(call(&vname, vals, at))),
                                ]),
                                at,
                            )
                        }
                    };
                    arms.push(arm(Pat::Str(tag), body, at));
                }
                let names = tags.join(", ");
                arms.push(arm(
                    Pat::Wild,
                    call(
                        &j("__no_variant"),
                        vec![var("tag", at), lit(&what, at), lit(&names, at)],
                        at,
                    ),
                    at,
                ));
                let m = ex(
                    ExprKind::Match {
                        scrut: Box::new(var("tag", at)),
                        arms,
                    },
                    at,
                );
                return vec![get, Stmt::Expr(m)];
            }
            _ => call("Err", vec![lit("this type has no JSON form", at)], at),
        };
        vec![Stmt::Expr(e)]
    }

    // ---------- std.cli ----------

    /// The body of `__fields` for `t`: the key and the written type of each field of a
    /// record, or `("", t)` for another type, which `cli.decode` refuses by name.
    fn gen_fields(&mut self, t: &Type, at: Span) -> Block {
        let shown = |t: &Type| mangle(t).replace(':', ".");
        let pair =
            |k: &str, t: &Type| ex(ExprKind::Tuple(vec![lit(k, at), lit(&shown(t), at)]), at);
        let items = match t {
            Type::Record(n, args) => self
                .record_fields(n, args)
                .unwrap_or_default()
                .iter()
                .map(|(f, ft)| pair(key_of(f), ft))
                .collect(),
            other => vec![pair("", other)],
        };
        vec![Stmt::Expr(ex(ExprKind::List(items), at))]
    }

    // ---------- std.csv ----------

    /// The fields of a CSV row type, each with its cell kind, or E704 at `origin`.
    fn row_fields(&mut self, t: &Type, origin: Span, base: &str) -> Option<Vec<(String, Cell)>> {
        let who = if base.ends_with("__from_row") {
            "`csv.decode`"
        } else {
            "`csv.encode`"
        };
        let shown = mangle(t).replace(':', ".");
        let Type::Record(n, args) = t else {
            self.diags.push(e704(
                format!("{who} needs a record type for its rows, not `{shown}`"),
                origin,
            ));
            return None;
        };
        let fields = self.record_fields(n, args)?;
        let mut out = vec![];
        for (f, ft) in fields {
            match Cell::of(&ft) {
                Some(c) => out.push((f, c)),
                None => {
                    self.diags.push(e704(
                        format!(
                            "{who} cannot put the field `{}.{f}` in a CSV cell: its type is `{}`",
                            crate::interp::short(n),
                            mangle(&ft).replace(':', ".")
                        ),
                        origin,
                    ));
                    return None;
                }
            }
        }
        Some(out)
    }

    fn csv(&mut self, short: &str, t: &Type, fields: &[(String, Cell)], at: Span) -> Block {
        let c = |n: &str| format!("{C}.{n}");
        let name = match t {
            Type::Record(n, _) => n.clone(),
            _ => String::new(),
        };
        let e = match short {
            "__header" => ex(
                ExprKind::List(fields.iter().map(|(f, _)| lit(key_of(f), at)).collect()),
                at,
            ),
            "__to_row" => {
                let cells = fields
                    .iter()
                    .map(|(f, cell)| {
                        let h = if cell.optional {
                            format!("__show_opt_{}", cell.kind)
                        } else {
                            format!("__show_{}", cell.kind)
                        };
                        call(&c(&h), vec![field(var("x", at), f, at)], at)
                    })
                    .collect();
                ex(ExprKind::List(cells), at)
            }
            _ => {
                let inits = fields
                    .iter()
                    .map(|(f, cell)| {
                        let h = if cell.optional {
                            format!("__opt_{}", cell.kind)
                        } else {
                            format!("__cell_{}", cell.kind)
                        };
                        let v = try_(call(&c(&h), vec![var("row", at), lit(key_of(f), at)], at));
                        (f.clone(), v, at)
                    })
                    .collect();
                call(
                    "Ok",
                    vec![ex(
                        ExprKind::StructLit {
                            name,
                            fields: inits,
                        },
                        at,
                    )],
                    at,
                )
            }
        };
        vec![Stmt::Expr(e)]
    }
}

/// `__in(item, tag)?`, for the parts of a variant's payload.
fn inside_tag(item: Expr, tag: &str, at: Span) -> Expr {
    try_(call(&format!("{J}.__in"), vec![item, lit(tag, at)], at))
}

/// What a CSV cell holds: `int`, `float`, `bool`, `str` or `big`, and whether it may be empty.
struct Cell {
    kind: &'static str,
    optional: bool,
}

impl Cell {
    fn of(t: &Type) -> Option<Cell> {
        let kind = |t: &Type| match t {
            Type::Int => Some("int"),
            Type::Float => Some("float"),
            Type::Bool => Some("bool"),
            Type::Str => Some("str"),
            Type::BigInt => Some("big"),
            _ => None,
        };
        match t {
            Type::Option(a) => kind(a).map(|kind| Cell {
                kind,
                optional: true,
            }),
            t => kind(t).map(|kind| Cell {
                kind,
                optional: false,
            }),
        }
    }
}

fn e704(msg: String, at: Span) -> Diag {
    Diag::error("E704", msg, at)
        .with_note(
            "a CSV row is a record whose fields are Int, Float, Bool, Str or BigInt, or an Option of one (an empty cell is None)",
        )
        .with_fix("read the rows with `csv.parse`, which gives every cell as a Str, or change the field's type")
}

/// The copies of a program, by name, for tests.
pub fn copies(prog: &Program) -> BTreeMap<String, usize> {
    prog.fns
        .iter()
        .filter(|f| f.name.contains('<'))
        .map(|f| (f.name.clone(), f.params.len()))
        .collect()
}
