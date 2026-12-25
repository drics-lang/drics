//! The static types of `drics build` (RFC 0010; stage 2 in 0.9.6, and stage 3's function
//! values, maps, heaps, BigInt and generic instances in 0.9.7): every register write
//! of a lowered function (`lower.rs`) gets a full static type, `Str`, `List<T>`, records,
//! tuples, enums, `Option` and `Result` included, so that each register is a C variable of
//! one C type and nothing is tagged at run time (RFC 0010, Section 2.1).
//!
//! The types come from what the checker already guaranteed (RFC 0001), found again over the
//! lowered code: each write of a register (a *definition*) gets a type variable, each read
//! is joined with every definition that reaches it, and each instruction relates its operands
//! and its result (unification, with the signatures, record fields and variant fields as the
//! known types). An instruction whose result depends on its operand's type (a method, a
//! field, an index) waits until that type is known. What stays unknown, such as the items of
//! a `[]` that is only printed, is Unit, which every use of it accepts.
//!
//! The same pass finds, for each instruction, which registers are live after it, so that the
//! last read of a variable can move its value instead of counting one more reference
//! (RFC 0010, Section 2.2).

use std::collections::{BTreeMap, HashMap};

use crate::ast::*;

use super::Value;
use super::lower::{Chunk, Op, PathSeg, Reg};

/// A static type of the native subset.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ty {
    Unit,
    Int,
    Float,
    Bool,
    Str,
    List(Box<Ty>),
    Opt(Box<Ty>),
    Res(Box<Ty>, Box<Ty>),
    Tup(Vec<Ty>),
    /// A record of the program, by name.
    Rec(String),
    /// An enum of the program, by name.
    Enum(String),
    /// A function value: its parameters' types and its result's (0.9.7).
    Fn(Vec<Ty>, Box<Ty>),
    /// `Map<K, V>`: an ordered map (0.9.7); with `true`, `hashmap.HashMap<K, V>`, a hash map in
    /// insertion order (RFC 0013 stage 2). Both have the same helpers in C.
    Map(Box<Ty>, Box<Ty>, bool),
    /// `Heap<T>`: a min-heap (0.9.7).
    Heap(Box<Ty>),
    /// `BigInt` (0.9.7).
    Big,
}

impl std::fmt::Display for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ty::Unit => write!(f, "Unit"),
            Ty::Int => write!(f, "Int"),
            Ty::Float => write!(f, "Float"),
            Ty::Bool => write!(f, "Bool"),
            Ty::Str => write!(f, "Str"),
            Ty::List(t) => write!(f, "List<{t}>"),
            Ty::Opt(t) => write!(f, "Option<{t}>"),
            Ty::Res(t, e) => write!(f, "Result<{t}, {e}>"),
            Ty::Tup(ts) => {
                let ts: Vec<String> = ts.iter().map(|t| t.to_string()).collect();
                write!(f, "({})", ts.join(", "))
            }
            Ty::Rec(n) | Ty::Enum(n) => write!(f, "{n}"),
            Ty::Fn(ps, r) => {
                let ps: Vec<String> = ps.iter().map(|t| t.to_string()).collect();
                write!(f, "Fn({}) -> {r}", ps.join(", "))
            }
            Ty::Map(k, v, false) => write!(f, "Map<{k}, {v}>"),
            Ty::Map(k, v, true) => write!(f, "hashmap.HashMap<{k}, {v}>"),
            Ty::Heap(t) => write!(f, "Heap<{t}>"),
            Ty::Big => write!(f, "BigInt"),
        }
    }
}

impl Ty {
    pub fn scalar(&self) -> bool {
        matches!(self, Ty::Unit | Ty::Int | Ty::Float | Ty::Bool)
    }
}

/// The records and enums of the program that the native subset compiles: those without type
/// parameters whose fields have types of the subset.
#[derive(Debug, Default)]
pub struct Decls {
    pub recs: BTreeMap<String, Vec<(String, Ty)>>,
    pub enums: BTreeMap<String, Vec<(String, Vec<Ty>)>>,
    /// The enum of each variant.
    pub variant_of: HashMap<String, String>,
    /// Records and enums left out, with why.
    pub left_out: HashMap<String, String>,
}

impl Decls {
    pub fn new(prog: &Program) -> Decls {
        let mut d = Decls::default();
        let known: HashMap<&str, bool> = prog
            .types
            .iter()
            .map(|t| (t.name.as_str(), true))
            .chain(prog.enums.iter().map(|e| (e.name.as_str(), false)))
            .collect();
        for t in &prog.types {
            if !t.type_params.is_empty() {
                d.left_out
                    .insert(t.name.clone(), "a record type with type parameters".into());
            }
        }
        for e in &prog.enums {
            if !e.type_params.is_empty() {
                d.left_out
                    .insert(e.name.clone(), "an enum with type parameters".into());
            }
        }
        // A record or enum is in when every field's type is; repeat until nothing changes,
        // since one may name another.
        let conv = |d: &Decls, t: &TypeRef| -> Result<Ty, String> { to_ty(t, &known, d) };
        for t in &prog.types {
            if d.left_out.contains_key(&t.name) {
                continue;
            }
            let fields: Result<Vec<(String, Ty)>, String> = t
                .fields
                .iter()
                .map(|(n, ft)| conv(&d, ft).map(|ty| (n.clone(), ty)))
                .collect();
            match fields {
                Ok(fs) => {
                    d.recs.insert(t.name.clone(), fs);
                }
                Err(why) => {
                    d.left_out.insert(t.name.clone(), why);
                }
            }
        }
        for e in &prog.enums {
            if d.left_out.contains_key(&e.name) {
                continue;
            }
            let vs: Result<Vec<(String, Vec<Ty>)>, String> = e
                .variants
                .iter()
                .map(|v| {
                    v.fields
                        .iter()
                        .map(|ft| conv(&d, ft))
                        .collect::<Result<Vec<Ty>, String>>()
                        .map(|fs| (v.name.clone(), fs))
                })
                .collect();
            match vs {
                Ok(vs) => {
                    for (vn, _) in &vs {
                        d.variant_of.insert(vn.clone(), e.name.clone());
                    }
                    d.enums.insert(e.name.clone(), vs);
                }
                Err(why) => {
                    d.left_out.insert(e.name.clone(), why);
                }
            }
        }
        // A record whose field names an enum or record left out is left out too.
        loop {
            let bad: Vec<String> = d
                .recs
                .iter()
                .filter(|(_, fs)| fs.iter().any(|(_, t)| d.names_left_out(t)))
                .map(|(n, _)| n.clone())
                .chain(
                    d.enums
                        .iter()
                        .filter(|(_, vs)| {
                            vs.iter().flat_map(|(_, f)| f).any(|t| d.names_left_out(t))
                        })
                        .map(|(n, _)| n.clone()),
                )
                .collect();
            if bad.is_empty() {
                break;
            }
            for n in bad {
                d.recs.remove(&n);
                if let Some(vs) = d.enums.remove(&n) {
                    for (v, _) in vs {
                        d.variant_of.remove(&v);
                    }
                }
                d.left_out.insert(
                    n,
                    "a type whose fields name a type outside the subset".into(),
                );
            }
        }
        d
    }

    fn names_left_out(&self, t: &Ty) -> bool {
        match t {
            Ty::Rec(n) | Ty::Enum(n) => self.left_out.contains_key(n),
            Ty::List(t) | Ty::Opt(t) | Ty::Heap(t) => self.names_left_out(t),
            Ty::Res(a, b) | Ty::Map(a, b, _) => self.names_left_out(a) || self.names_left_out(b),
            Ty::Tup(ts) => ts.iter().any(|t| self.names_left_out(t)),
            Ty::Fn(ps, r) => ps.iter().any(|t| self.names_left_out(t)) || self.names_left_out(r),
            _ => false,
        }
    }

    /// The native type a declared type names, or why it has none.
    pub fn ty(&self, prog: &Program, t: &TypeRef) -> Result<Ty, String> {
        self.ty_in(prog, t, &HashMap::new())
    }

    /// `ty`, with the type parameters in `sub` standing for their types (an instance of a
    /// generic function, 0.9.7).
    pub fn ty_in(
        &self,
        prog: &Program,
        t: &TypeRef,
        sub: &HashMap<String, Ty>,
    ) -> Result<Ty, String> {
        let known: HashMap<&str, bool> = prog
            .types
            .iter()
            .map(|t| (t.name.as_str(), true))
            .chain(prog.enums.iter().map(|e| (e.name.as_str(), false)))
            .collect();
        let ty = to_ty_in(t, &known, self, sub)?;
        if self.names_left_out(&ty) {
            return Err(format!("the type `{t}`"));
        }
        Ok(ty)
    }

    /// The type of the field `name` of the record `rec`, and its position.
    pub fn field(&self, rec: &str, name: &str) -> Option<(usize, &Ty)> {
        let fs = self.recs.get(rec)?;
        fs.iter()
            .position(|(n, _)| n == name)
            .map(|i| (i, &fs[i].1))
    }

    /// The position and field types of the variant `name`, and its enum.
    pub fn variant(&self, name: &str) -> Option<(&str, usize, &[Ty])> {
        let en = self.variant_of.get(name)?;
        let vs = self.enums.get(en)?;
        let k = vs.iter().position(|(n, _)| n == name)?;
        Some((en.as_str(), k, &vs[k].1))
    }
}

/// A declared type as a native type; `known` maps the program's records (true) and enums.
fn to_ty(t: &TypeRef, known: &HashMap<&str, bool>, d: &Decls) -> Result<Ty, String> {
    to_ty_in(t, known, d, &HashMap::new())
}

fn to_ty_in(
    t: &TypeRef,
    known: &HashMap<&str, bool>,
    d: &Decls,
    sub: &HashMap<String, Ty>,
) -> Result<Ty, String> {
    let bad = || Err(format!("the type `{t}`"));
    let arg = |i: usize| -> Result<Ty, String> {
        match t.args.get(i) {
            Some(a) => to_ty_in(a, known, d, sub),
            None => Err(format!("the type `{t}`")),
        }
    };
    let n = t.args.len();
    if let Some(x) = sub.get(&t.name)
        && n == 0
    {
        return Ok(x.clone());
    }
    if t.is_fn() {
        let mut ps = (0..n).map(arg).collect::<Result<Vec<_>, _>>()?;
        let r = ps.pop().unwrap_or(Ty::Unit);
        return Ok(Ty::Fn(ps, Box::new(r)));
    }
    Ok(match (t.name.as_str(), n) {
        ("BigInt", 0) => Ty::Big,
        ("Map", 2) => Ty::Map(Box::new(arg(0)?), Box::new(arg(1)?), false),
        (crate::types::HASHMAP, 2) => Ty::Map(Box::new(arg(0)?), Box::new(arg(1)?), true),
        ("Heap", 1) => Ty::Heap(Box::new(arg(0)?)),
        ("Int", 0) => Ty::Int,
        ("Float", 0) => Ty::Float,
        ("Bool", 0) => Ty::Bool,
        ("Str", 0) => Ty::Str,
        ("Unit", 0) => Ty::Unit,
        ("List", 1) => Ty::List(Box::new(arg(0)?)),
        ("Option", 1) => Ty::Opt(Box::new(arg(0)?)),
        ("Result", 2) => Ty::Res(Box::new(arg(0)?), Box::new(arg(1)?)),
        ("Tuple", k) if k >= 2 => Ty::Tup((0..k).map(arg).collect::<Result<_, _>>()?),
        (name, 0) => match known.get(name) {
            Some(_) if d.left_out.contains_key(name) => return bad(),
            Some(true) => Ty::Rec(name.to_string()),
            Some(false) => Ty::Enum(name.to_string()),
            None => return bad(),
        },
        _ => return bad(),
    })
}

// ---------- unification ----------

#[derive(Debug, Clone, PartialEq)]
enum Head {
    Unit,
    Int,
    Float,
    Bool,
    Str,
    List,
    Opt,
    Res,
    Tup(usize),
    Rec(String),
    Enum(String),
    /// A function of so many parameters: its kids are the parameters, then the result.
    Fn(usize),
    /// A map; `true` for `hashmap.HashMap`.
    Map(bool),
    Heap,
    Big,
}

#[derive(Debug, Clone)]
enum Node {
    Link(usize),
    Free,
    Con(Head, Vec<usize>),
}

/// Type variables and what is known of them.
#[derive(Debug, Default)]
pub struct Uf {
    n: Vec<Node>,
    /// How many times two variables were joined: the solver stops when it stays the same.
    pub joins: usize,
}

/// What the head of a type is, when it is known.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Unit,
    Int,
    Float,
    Bool,
    Str,
    List(usize),
    Opt(usize),
    Res(usize, usize),
    Tup(Vec<usize>),
    Rec(String),
    Enum(String),
    /// The parameters, and the result.
    Fn(Vec<usize>, usize),
    Map(usize, usize, bool),
    Heap(usize),
    Big,
}

impl Uf {
    pub fn fresh(&mut self) -> usize {
        self.n.push(Node::Free);
        self.n.len() - 1
    }

    fn con(&mut self, h: Head, kids: Vec<usize>) -> usize {
        self.n.push(Node::Con(h, kids));
        self.n.len() - 1
    }

    pub fn find(&mut self, mut x: usize) -> usize {
        while let Node::Link(y) = self.n[x] {
            x = y;
        }
        x
    }

    /// Joins two types; false when they cannot be the same.
    pub fn unify(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return true;
        }
        match (self.n[a].clone(), self.n[b].clone()) {
            (Node::Free, _) => {
                self.n[a] = Node::Link(b);
                self.joins += 1;
                true
            }
            (_, Node::Free) => {
                self.n[b] = Node::Link(a);
                self.joins += 1;
                true
            }
            (Node::Con(h1, k1), Node::Con(h2, k2)) => {
                if h1 != h2 || k1.len() != k2.len() {
                    return false;
                }
                self.n[a] = Node::Link(b);
                self.joins += 1;
                k1.iter().zip(&k2).all(|(x, y)| self.unify(*x, *y))
            }
            _ => false,
        }
    }

    pub fn of(&mut self, t: &Ty) -> usize {
        match t {
            Ty::Unit => self.con(Head::Unit, vec![]),
            Ty::Int => self.con(Head::Int, vec![]),
            Ty::Float => self.con(Head::Float, vec![]),
            Ty::Bool => self.con(Head::Bool, vec![]),
            Ty::Str => self.con(Head::Str, vec![]),
            Ty::List(x) => {
                let k = self.of(x);
                self.con(Head::List, vec![k])
            }
            Ty::Opt(x) => {
                let k = self.of(x);
                self.con(Head::Opt, vec![k])
            }
            Ty::Res(x, y) => {
                let (k, l) = (self.of(x), self.of(y));
                self.con(Head::Res, vec![k, l])
            }
            Ty::Tup(ts) => {
                let ks = ts.iter().map(|t| self.of(t)).collect::<Vec<_>>();
                self.con(Head::Tup(ks.len()), ks)
            }
            Ty::Rec(n) => self.con(Head::Rec(n.clone()), vec![]),
            Ty::Enum(n) => self.con(Head::Enum(n.clone()), vec![]),
            Ty::Fn(ps, r) => {
                let mut ks: Vec<usize> = ps.iter().map(|t| self.of(t)).collect();
                ks.push(self.of(r));
                self.con(Head::Fn(ps.len()), ks)
            }
            Ty::Map(k, v, h) => {
                let (a, b) = (self.of(k), self.of(v));
                self.con(Head::Map(*h), vec![a, b])
            }
            Ty::Heap(x) => {
                let k = self.of(x);
                self.con(Head::Heap, vec![k])
            }
            Ty::Big => self.con(Head::Big, vec![]),
        }
    }

    pub fn func(&mut self, ps: Vec<usize>, r: usize) -> usize {
        let n = ps.len();
        let mut ks = ps;
        ks.push(r);
        self.con(Head::Fn(n), ks)
    }

    pub fn map(&mut self, k: usize, v: usize, hashed: bool) -> usize {
        self.con(Head::Map(hashed), vec![k, v])
    }

    pub fn heap(&mut self, x: usize) -> usize {
        self.con(Head::Heap, vec![x])
    }

    /// The type a declared type names, with the type parameters in `sub` standing for their
    /// type variables (a call of a generic function, 0.9.7).
    pub fn of_ref(
        &mut self,
        prog: &Program,
        d: &Decls,
        t: &TypeRef,
        sub: &HashMap<String, usize>,
    ) -> Result<usize, String> {
        if t.args.is_empty()
            && let Some(&x) = sub.get(&t.name)
        {
            return Ok(x);
        }
        let mut kids = vec![];
        for a in &t.args {
            kids.push(self.of_ref(prog, d, a, sub)?);
        }
        if t.is_fn() {
            let r = kids.pop().unwrap_or_else(|| self.of(&Ty::Unit));
            return Ok(self.func(kids, r));
        }
        Ok(match (t.name.as_str(), kids.len()) {
            ("List", 1) => self.list(kids[0]),
            ("Option", 1) => self.opt(kids[0]),
            ("Heap", 1) => self.heap(kids[0]),
            ("Result", 2) => self.res(kids[0], kids[1]),
            ("Map", 2) => self.map(kids[0], kids[1], false),
            (crate::types::HASHMAP, 2) => self.map(kids[0], kids[1], true),
            ("Tuple", k) if k >= 2 => self.tup(kids),
            _ => {
                let ty = d.ty(prog, t)?;
                self.of(&ty)
            }
        })
    }

    pub fn list(&mut self, x: usize) -> usize {
        self.con(Head::List, vec![x])
    }

    pub fn opt(&mut self, x: usize) -> usize {
        self.con(Head::Opt, vec![x])
    }

    pub fn res(&mut self, x: usize, y: usize) -> usize {
        self.con(Head::Res, vec![x, y])
    }

    pub fn tup(&mut self, xs: Vec<usize>) -> usize {
        self.con(Head::Tup(xs.len()), xs)
    }

    pub fn shape(&mut self, x: usize) -> Option<Shape> {
        let x = self.find(x);
        match &self.n[x] {
            Node::Con(h, k) => Some(match h {
                Head::Unit => Shape::Unit,
                Head::Int => Shape::Int,
                Head::Float => Shape::Float,
                Head::Bool => Shape::Bool,
                Head::Str => Shape::Str,
                Head::List => Shape::List(k[0]),
                Head::Opt => Shape::Opt(k[0]),
                Head::Res => Shape::Res(k[0], k[1]),
                Head::Tup(_) => Shape::Tup(k.clone()),
                Head::Rec(n) => Shape::Rec(n.clone()),
                Head::Enum(n) => Shape::Enum(n.clone()),
                Head::Fn(n) => Shape::Fn(k[..*n].to_vec(), k[*n]),
                Head::Map(h) => Shape::Map(k[0], k[1], *h),
                Head::Heap => Shape::Heap(k[0]),
                Head::Big => Shape::Big,
            }),
            _ => None,
        }
    }

    /// The type, with what is still unknown as Unit.
    pub fn resolve(&mut self, x: usize) -> Ty {
        self.resolve_in(x, 0)
    }

    fn resolve_in(&mut self, x: usize, depth: usize) -> Ty {
        if depth > 64 {
            return Ty::Unit;
        }
        match self.shape(x) {
            None | Some(Shape::Unit) => Ty::Unit,
            Some(Shape::Int) => Ty::Int,
            Some(Shape::Float) => Ty::Float,
            Some(Shape::Bool) => Ty::Bool,
            Some(Shape::Str) => Ty::Str,
            Some(Shape::List(k)) => Ty::List(Box::new(self.resolve_in(k, depth + 1))),
            Some(Shape::Opt(k)) => Ty::Opt(Box::new(self.resolve_in(k, depth + 1))),
            Some(Shape::Res(k, l)) => Ty::Res(
                Box::new(self.resolve_in(k, depth + 1)),
                Box::new(self.resolve_in(l, depth + 1)),
            ),
            Some(Shape::Tup(ks)) => {
                Ty::Tup(ks.iter().map(|k| self.resolve_in(*k, depth + 1)).collect())
            }
            Some(Shape::Rec(n)) => Ty::Rec(n),
            Some(Shape::Enum(n)) => Ty::Enum(n),
            Some(Shape::Fn(ps, r)) => Ty::Fn(
                ps.iter().map(|k| self.resolve_in(*k, depth + 1)).collect(),
                Box::new(self.resolve_in(r, depth + 1)),
            ),
            Some(Shape::Map(k, v, h)) => Ty::Map(
                Box::new(self.resolve_in(k, depth + 1)),
                Box::new(self.resolve_in(v, depth + 1)),
                h,
            ),
            Some(Shape::Heap(k)) => Ty::Heap(Box::new(self.resolve_in(k, depth + 1))),
            Some(Shape::Big) => Ty::Big,
        }
    }
}

// ---------- the flow of a chunk ----------

/// Which way control leaves an instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Fall,
    Jump,
}

/// Whether control goes on to the next instruction, and where else it may jump.
pub fn flow(op: &Op) -> (bool, Option<u32>) {
    match *op {
        Op::Jump { to } => (false, Some(to)),
        Op::Branch { to, .. }
        | Op::CmpBranch { to, .. }
        | Op::CmpBranchK { to, .. }
        | Op::Logic { to, .. }
        | Op::RangeNext { to, .. }
        | Op::Match { to, .. }
        | Op::MatchTake { to, .. }
        | Op::ForNext { to, .. } => (true, Some(to)),
        Op::Ret { .. } | Op::Fail { .. } | Op::NoMatch { .. } => (false, None),
        _ => (true, None),
    }
}

/// How many names a pattern binds.
pub fn bind_count(p: &Pat) -> u32 {
    match p {
        Pat::Bind(_) => 1,
        Pat::Ok(i) | Pat::Err(i) | Pat::Some(i) => bind_count(i),
        Pat::Variant(_, subs, _) | Pat::Tuple(subs, _) => subs.iter().map(bind_count).sum(),
        _ => 0,
    }
}

/// The registers an instruction reads.
pub fn reads(op: &Op, c: &Chunk) -> Vec<Reg> {
    let range = |a: Reg, n: u32| (a..a + n).collect::<Vec<_>>();
    let path = |p: u32| -> Vec<Reg> {
        let p = &c.paths[p as usize];
        let mut v = vec![p.root];
        for s in &p.segs {
            if let PathSeg::Index(r, _) = s {
                v.push(*r);
            }
        }
        v
    };
    match *op {
        Op::Copy { src, .. }
        | Op::Move { src, .. }
        | Op::Take { src, .. }
        | Op::MatchTake { src, .. }
        | Op::LetMatchTake { src, .. }
        | Op::Not { src, .. }
        | Op::Neg { src, .. }
        | Op::Logic { src, .. }
        | Op::LogicEnd { src, .. }
        | Op::Wrap { src, .. }
        | Op::Field { src, .. }
        | Op::Try { src, .. }
        | Op::Match { src, .. }
        | Op::LetMatch { src, .. }
        | Op::NoMatch { src, .. }
        | Op::TypeCheck { src, .. }
        | Op::AssignVar { src, .. }
        | Op::Ret { src }
        | Op::ForPrep { src, .. } => vec![src],
        Op::Bin { a, b, .. } | Op::CmpBranch { a, b, .. } => vec![a, b],
        Op::BinK { a, .. } | Op::CmpBranchK { a, .. } => vec![a],
        Op::Branch { cond, .. } => vec![cond],
        Op::Call { args, n, .. }
        | Op::CallBuiltin { args, n, .. }
        | Op::CallVariant { args, n, .. }
        | Op::Tuple { args, n, .. }
        | Op::List { args, n, .. } => range(args, n),
        Op::Record { rec, args, .. } => {
            let r = &c.records[rec as usize];
            r.fields
                .iter()
                .filter_map(|(_, g)| g.as_ref().map(|g| args + g.0))
                .collect()
        }
        Op::Method { recv, args, n, .. } => {
            let mut v = vec![recv];
            v.extend(range(args, n));
            v
        }
        Op::MethodMut {
            path: p, args, n, ..
        } => {
            let mut v = path(p);
            v.extend(range(args, n));
            v
        }
        Op::AssignPath { path: p, src, .. } => {
            let mut v = path(p);
            v.push(src);
            v
        }
        Op::Index { recv, idx, .. } => vec![recv, idx],
        Op::Str { s, .. } => c.strs[s as usize]
            .iter()
            .filter_map(|p| match p {
                super::lower::Part::Reg(r) => Some(*r),
                super::lower::Part::Lit(_) => None,
            })
            .collect(),
        Op::ForNext { state, .. } | Op::RangeNext { state, .. } => vec![state, state + 1],
        Op::RangePrep { a, b, .. } => vec![a, b],
        Op::CallLocal {
            callee, args, n, ..
        }
        | Op::Apply {
            callee, args, n, ..
        } => {
            let mut v = vec![callee];
            v.extend(range(args, n));
            v
        }
        Op::ExpectEq { a, b, .. } => vec![a, b],
        Op::ExpectBool { src, .. } => vec![src],
        Op::Closure { l, .. } => c.lambdas[l as usize].regs.clone(),
        Op::Unit { .. }
        | Op::Int { .. }
        | Op::Const { .. }
        | Op::Clear { .. }
        | Op::Jump { .. }
        | Op::NamedFn { .. }
        | Op::Fail { .. }
        | Op::Spend => vec![],
    }
}

/// The registers an instruction writes, as new values, when control leaves it by `edge`.
pub fn defs(op: &Op, edge: Edge) -> Vec<Reg> {
    let fall = edge == Edge::Fall;
    match *op {
        Op::Logic { dst, .. } => {
            if fall {
                vec![]
            } else {
                vec![dst]
            }
        }
        Op::ForNext { state, var, .. } => {
            if fall {
                vec![var, state + 1]
            } else {
                vec![]
            }
        }
        Op::RangeNext { state, var, .. } => {
            if fall {
                vec![var, state]
            } else {
                vec![]
            }
        }
        Op::RangePrep { state, .. } | Op::ForPrep { state, .. } => vec![state, state + 1],
        Op::Unit { dst }
        | Op::Int { dst, .. }
        | Op::Const { dst, .. }
        | Op::Copy { dst, .. }
        | Op::Move { dst, .. }
        | Op::Take { dst, .. }
        | Op::Bin { dst, .. }
        | Op::BinK { dst, .. }
        | Op::LogicEnd { dst, .. }
        | Op::Not { dst, .. }
        | Op::Neg { dst, .. }
        | Op::Call { dst, .. }
        | Op::CallBuiltin { dst, .. }
        | Op::CallVariant { dst, .. }
        | Op::CallLocal { dst, .. }
        | Op::Apply { dst, .. }
        | Op::Wrap { dst, .. }
        | Op::Method { dst, .. }
        | Op::MethodMut { dst, .. }
        | Op::Field { dst, .. }
        | Op::Index { dst, .. }
        | Op::Tuple { dst, .. }
        | Op::List { dst, .. }
        | Op::Record { dst, .. }
        | Op::Str { dst, .. }
        | Op::NamedFn { dst, .. }
        | Op::Closure { dst, .. }
        | Op::Try { dst, .. }
        | Op::AssignVar { dst, .. } => vec![dst],
        _ => vec![],
    }
}

/// All the registers a match or `let` pattern writes: `binds..binds + n`.
fn bind_defs(op: &Op, c: &Chunk, edge: Edge) -> Vec<Reg> {
    match *op {
        Op::Match { binds, pat, .. } if edge == Edge::Fall => {
            (binds..binds + bind_count(&c.pats[pat as usize])).collect()
        }
        Op::MatchTake { binds, pat, .. } if edge == Edge::Fall => {
            (binds..binds + bind_count(&c.pats[pat as usize])).collect()
        }
        Op::Match { .. } | Op::MatchTake { .. } => vec![],
        Op::LetMatch { binds, pat, .. } | Op::LetMatchTake { binds, pat, .. } => {
            (binds..binds + bind_count(&c.pats[pat as usize])).collect()
        }
        _ => defs(op, edge),
    }
}

/// The registers an instruction writes when control leaves it by `edge`.
pub fn writes(op: &Op, c: &Chunk, edge: Edge) -> Vec<Reg> {
    bind_defs(op, c, edge)
}

/// The registers whose values an instruction takes or forgets, leaving nothing.
pub fn kills(op: &Op, c: &Chunk) -> Vec<Reg> {
    match *op {
        Op::Move { src, .. }
        | Op::Take { src, .. }
        | Op::LetMatchTake { src, .. }
        | Op::Wrap { src, .. }
        | Op::AssignVar { src, .. } => vec![src],
        Op::AssignPath { src, .. } => vec![src],
        Op::Clear { from, to } => (from..to).collect(),
        Op::Call { args, n, .. }
        | Op::CallBuiltin { args, n, .. }
        | Op::CallVariant { args, n, .. }
        | Op::Tuple { args, n, .. }
        | Op::List { args, n, .. }
        | Op::Method { args, n, .. }
        | Op::MethodMut { args, n, .. } => (args..args + n).collect(),
        Op::Record { .. } => reads(op, c),
        _ => vec![],
    }
}

/// A definition: an instruction (or a parameter, as `usize::MAX - i`) writing a register.
pub type DefId = usize;

/// What the analysis of one chunk found.
pub struct Info {
    /// For each instruction and register it reads: the type variable of the value read.
    pub read: HashMap<(usize, Reg), usize>,
    /// For each instruction and register it writes: the type variable of the value written.
    pub write: HashMap<(usize, Reg), usize>,
    /// The parameters' type variables.
    pub params: Vec<usize>,
    /// For each instruction: the registers live after it (read later before written).
    pub live_out: Vec<Vec<bool>>,
    /// Whether each instruction is reached.
    pub reached: Vec<bool>,
    /// For each read: the instructions whose writes reach it (None for a parameter).
    pub reach: HashMap<(usize, Reg), Vec<Option<usize>>>,
}

/// The reaching definitions and the liveness of a chunk. With `discard_ret` (a function
/// without `-> T`, whose value is thrown away), what `Ret` reads may differ in type from
/// path to path, so its read is not tied to the definitions that reach it.
pub fn analyse(c: &Chunk, uf: &mut Uf, nparams: usize, discard_ret: bool) -> Result<Info, String> {
    let n = c.ops.len();
    let nregs = c.nregs.max(nparams) + 1;
    // Definitions: their type variables.
    let mut def_node: HashMap<(usize, Reg), usize> = HashMap::new();
    let mut params = vec![];
    for _ in 0..nparams {
        params.push(uf.fresh());
    }
    for (i, op) in c.ops.iter().enumerate() {
        for edge in [Edge::Fall, Edge::Jump] {
            for r in writes(op, c, edge) {
                def_node.entry((i, r)).or_insert_with(|| uf.fresh());
            }
        }
    }
    // Reaching definitions, as sets of def ids per register.
    type State = Vec<Vec<DefId>>;
    let param_def = |i: usize| usize::MAX - i;
    let mut start: State = vec![vec![]; nregs];
    for (i, s) in start.iter_mut().enumerate().take(nparams) {
        s.push(param_def(i));
    }
    let mut at: Vec<Option<State>> = vec![None; n];
    let mut todo = vec![(0usize, start)];
    while let Some((i, st)) = todo.pop() {
        if i >= n {
            continue;
        }
        let merged = match &at[i] {
            None => st,
            Some(old) => {
                let mut m = old.clone();
                let mut changed = false;
                for (r, ds) in st.into_iter().enumerate() {
                    for d in ds {
                        if !m[r].contains(&d) {
                            m[r].push(d);
                            changed = true;
                        }
                    }
                }
                if !changed {
                    continue;
                }
                m
            }
        };
        at[i] = Some(merged.clone());
        let op = &c.ops[i];
        let (next, jump) = flow(op);
        let mut base = merged;
        for r in kills(op, c) {
            if let Some(s) = base.get_mut(r as usize) {
                s.clear();
            }
        }
        for (edge, to) in [
            (Edge::Fall, next.then_some(i + 1)),
            (Edge::Jump, jump.map(|j| j as usize)),
        ] {
            let Some(to) = to else { continue };
            let mut out = base.clone();
            for r in writes(op, c, edge) {
                if let Some(s) = out.get_mut(r as usize) {
                    *s = vec![i * 2 + usize::from(edge == Edge::Jump)];
                }
            }
            todo.push((to, out));
        }
    }
    let mut read = HashMap::new();
    let mut reach = HashMap::new();
    for (i, op) in c.ops.iter().enumerate() {
        let Some(st) = &at[i] else { continue };
        for r in reads(op, c) {
            let ds = st.get(r as usize).cloned().unwrap_or_default();
            if ds.is_empty() {
                return Err(format!(
                    "instruction {i} reads register {r}, which holds no value there"
                ));
            }
            let x = uf.fresh();
            reach.insert(
                (i, r),
                ds.iter()
                    .map(|&d| (d <= usize::MAX - nparams).then_some(d / 2))
                    .collect::<Vec<_>>(),
            );
            if discard_ret && matches!(op, Op::Ret { .. }) {
                read.insert((i, r), x);
                continue;
            }
            for d in ds {
                let node = if d > usize::MAX - nparams {
                    params[usize::MAX - d]
                } else {
                    def_node[&(d / 2, r)]
                };
                uf.unify(x, node);
            }
            read.insert((i, r), x);
        }
    }
    let reached: Vec<bool> = at.iter().map(|s| s.is_some()).collect();
    // Liveness, backwards over the jumps.
    let mut live_in: Vec<Vec<bool>> = vec![vec![false; nregs]; n + 1];
    let mut live_out: Vec<Vec<bool>> = vec![vec![false; nregs]; n];
    let mut changed = true;
    while changed {
        changed = false;
        for i in (0..n).rev() {
            let op = &c.ops[i];
            let (next, jump) = flow(op);
            let mut out = vec![false; nregs];
            let mut inn = vec![false; nregs];
            for (edge, to) in [
                (Edge::Fall, next.then_some(i + 1)),
                (Edge::Jump, jump.map(|j| j as usize)),
            ] {
                let Some(to) = to else { continue };
                let succ = &live_in[to.min(n)];
                let w = writes(op, c, edge);
                for r in 0..nregs {
                    if succ[r] {
                        out[r] = true;
                        if !w.contains(&(r as Reg)) {
                            inn[r] = true;
                        }
                    }
                }
            }
            for r in kills(op, c) {
                if let Some(x) = inn.get_mut(r as usize) {
                    *x = false;
                }
            }
            for r in reads(op, c) {
                if let Some(x) = inn.get_mut(r as usize) {
                    *x = true;
                }
            }
            if inn != live_in[i] {
                live_in[i] = inn;
                changed = true;
            }
            live_out[i] = out;
        }
    }
    Ok(Info {
        read,
        write: def_node,
        params,
        live_out,
        reached,
        reach,
    })
}

/// The pattern's type joined with the scrutinee's (`node`), and the type variable of each
/// name it binds, in order.
pub fn pat_types(
    p: &Pat,
    node: usize,
    uf: &mut Uf,
    d: &Decls,
    binds: &mut Vec<usize>,
) -> Result<(), String> {
    let fit = |uf: &mut Uf, a: usize, b: usize| -> Result<(), String> {
        if uf.unify(a, b) {
            Ok(())
        } else {
            Err("a pattern of another type".into())
        }
    };
    match p {
        Pat::Wild => Ok(()),
        Pat::Bind(_) => {
            binds.push(node);
            Ok(())
        }
        Pat::Int(_) => {
            let t = uf.of(&Ty::Int);
            fit(uf, node, t)
        }
        Pat::Str(_) => {
            let t = uf.of(&Ty::Str);
            fit(uf, node, t)
        }
        Pat::Bool(_) => {
            let t = uf.of(&Ty::Bool);
            fit(uf, node, t)
        }
        Pat::Ok(i) | Pat::Err(i) => {
            let (a, b) = (uf.fresh(), uf.fresh());
            let r = uf.res(a, b);
            fit(uf, node, r)?;
            pat_types(i, if matches!(p, Pat::Ok(_)) { a } else { b }, uf, d, binds)
        }
        Pat::Some(i) => {
            let a = uf.fresh();
            let o = uf.opt(a);
            fit(uf, node, o)?;
            pat_types(i, a, uf, d, binds)
        }
        Pat::None => {
            let a = uf.fresh();
            let o = uf.opt(a);
            fit(uf, node, o)
        }
        Pat::Variant(name, subs, _) => {
            let Some((en, _, fields)) = d.variant(name) else {
                return Err(format!("the variant `{name}`"));
            };
            let fields = fields.to_vec();
            let e = uf.of(&Ty::Enum(en.to_string()));
            fit(uf, node, e)?;
            for (s, t) in subs.iter().zip(&fields) {
                let x = uf.of(t);
                pat_types(s, x, uf, d, binds)?;
            }
            Ok(())
        }
        Pat::Or(alts, _) => {
            for a in alts {
                let mut none = vec![];
                pat_types(a, node, uf, d, &mut none)?;
            }
            Ok(())
        }
        Pat::Tuple(subs, _) => {
            let ks: Vec<usize> = subs.iter().map(|_| uf.fresh()).collect();
            let t = uf.tup(ks.clone());
            fit(uf, node, t)?;
            for (s, k) in subs.iter().zip(ks) {
                pat_types(s, k, uf, d, binds)?;
            }
            Ok(())
        }
    }
}

/// The signature of a function of the program in native types: parameters and return
/// (Unit when `-> T` is left out).
pub fn signature(prog: &Program, d: &Decls, f: &FnDecl) -> Result<(Vec<Ty>, Ty), (String, Span)> {
    signature_in(prog, d, f, &HashMap::new())
}

/// `signature` of an instance of a generic function: its type parameters stand for `sub`.
pub fn signature_in(
    prog: &Program,
    d: &Decls,
    f: &FnDecl,
    sub: &HashMap<String, Ty>,
) -> Result<(Vec<Ty>, Ty), (String, Span)> {
    let mut ps = vec![];
    for p in &f.params {
        ps.push(
            d.ty_in(prog, &p.ty, sub)
                .map_err(|why| (format!("a parameter of {why}"), p.at))?,
        );
    }
    let ret = match &f.ret {
        Some(t) => d
            .ty_in(prog, t, sub)
            .map_err(|why| (format!("a return type of {why}"), t.at))?,
        None => Ty::Unit,
    };
    Ok((ps, ret))
}

/// The type of a constant of the chunk.
pub fn const_ty(v: &Value, uf: &mut Uf, d: &Decls) -> Option<usize> {
    Some(match v {
        Value::Unit => uf.of(&Ty::Unit),
        Value::Int(_) => uf.of(&Ty::Int),
        Value::Float(_) => uf.of(&Ty::Float),
        Value::Bool(_) => uf.of(&Ty::Bool),
        Value::Str(_) => uf.of(&Ty::Str),
        Value::None => {
            let a = uf.fresh();
            uf.opt(a)
        }
        Value::Variant(tag, vals) if vals.is_empty() => {
            d.variant(&tag.name)?;
            uf.of(&Ty::Enum(tag.enum_name.clone()))
        }
        _ => return None,
    })
}
