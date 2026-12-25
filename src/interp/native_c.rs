//! The C representation of each native type (RFC 0010, Section 2.1), and the helpers that
//! `drics build` emits once per type: copying (`dupN`: one more reference), dropping
//! (`dropN`), `==` (`eqN`), ordering (`cmpN`), printing (`reprN`, `showN`) and, for lists
//! and boxed values, copy-on-write (`uniqN`).
//!
//! - `Int`, `Float`, `Bool`, `Unit` are `I`, `F`, `B`, `U`, unboxed.
//! - `Str` is `S`, a counted UTF-8 buffer.
//! - `List<T>` is `LN *`, a counted header with typed items (`List<Int>` stores `int64_t`).
//! - `Option<T>` and `Result<T, E>` are flat structs, `{some, v}` and `{ok, o, e}`.
//! - A record or tuple is a flat struct of its fields, passed by value, when it takes at most
//!   eight words (four before 0.9.26); a larger one, or one that contains itself, is a counted
//!   box (`ANb *`) that is copied on write. An enum is a tag and a union of its variants' fields, boxed by the
//!   same rule.
//!
//! The zero bits of every type are its "no value": a register that holds nothing is zero, and
//! dropping zero does nothing.

use std::collections::HashMap;
use std::fmt::Write;

use super::native_ty::{Decls, Ty};

/// The most words a record, tuple or enum takes flat. 8 since 0.9.26 (was 4): nbody's 7-field
/// record went through a box on every copy, 1.9x slower; records and parser did not change.
const FLAT_WORDS: usize = 8;

pub struct Types<'d> {
    pub decls: &'d Decls,
    ids: HashMap<Ty, usize>,
    pub all: Vec<Ty>,
    /// Records and enums that are boxed.
    boxed: HashMap<String, bool>,
    /// `typedef struct X X;` for every struct.
    fwd: String,
    /// The struct bodies of each type id, with the ids of the structs it holds by value;
    /// `finish` writes each after the ones it holds (a recursive type can declare a part
    /// before its own body is known, as in `enum J { Node(List<(Str, J)>) }`).
    defs: Vec<(usize, String, Vec<usize>)>,
    protos: String,
    bodies: String,
}

impl<'d> Types<'d> {
    pub fn new(decls: &'d Decls) -> Types<'d> {
        let mut t = Types {
            decls,
            ids: HashMap::new(),
            all: vec![],
            boxed: HashMap::new(),
            fwd: String::new(),
            defs: vec![],
            protos: String::new(),
            bodies: String::new(),
        };
        t.decide_boxes();
        t
    }

    /// Which records and enums are boxed: those that hold themselves by value, through other
    /// records, enums, tuples, options and results (not lists, whose items are behind a
    /// pointer), and those that would take more than eight words.
    fn decide_boxes(&mut self) {
        let names: Vec<String> = self
            .decls
            .recs
            .keys()
            .chain(self.decls.enums.keys())
            .cloned()
            .collect();
        for n in &names {
            if self.reaches(n, n, &mut vec![]) {
                self.boxed.insert(n.clone(), true);
            }
        }
        // The others, leaves first, by size.
        let mut left: Vec<String> = names
            .iter()
            .filter(|n| !self.boxed.contains_key(*n))
            .cloned()
            .collect();
        while !left.is_empty() {
            let before = left.len();
            let mut i = 0;
            while i < left.len() {
                let n = left[i].clone();
                if let Some(w) = self.named_words(&n) {
                    self.boxed.insert(n, w > FLAT_WORDS);
                    left.remove(i);
                } else {
                    i += 1;
                }
            }
            if left.len() == before {
                for n in left.drain(..) {
                    self.boxed.insert(n, true);
                }
            }
        }
    }

    /// The by-value parts of a named type.
    fn parts(&self, n: &str) -> Vec<Ty> {
        if let Some(fs) = self.decls.recs.get(n) {
            return fs.iter().map(|(_, t)| t.clone()).collect();
        }
        if let Some(vs) = self.decls.enums.get(n) {
            return vs.iter().flat_map(|(_, f)| f.iter().cloned()).collect();
        }
        vec![]
    }

    fn reaches(&self, from: &str, to: &str, seen: &mut Vec<String>) -> bool {
        if seen.iter().any(|s| s == from) {
            return false;
        }
        seen.push(from.to_string());
        self.parts(from)
            .iter()
            .any(|t| self.ty_reaches(t, to, seen))
    }

    fn ty_reaches(&self, t: &Ty, to: &str, seen: &mut Vec<String>) -> bool {
        match t {
            Ty::Rec(n) | Ty::Enum(n) => n == to || self.reaches(n, to, seen),
            Ty::Opt(x) => self.ty_reaches(x, to, seen),
            Ty::Res(a, b) => self.ty_reaches(a, to, seen) || self.ty_reaches(b, to, seen),
            Ty::Tup(ts) => ts.iter().any(|t| self.ty_reaches(t, to, seen)),
            _ => false,
        }
    }

    /// The flat size of a named type in words, when the sizes it depends on are decided.
    fn named_words(&self, n: &str) -> Option<usize> {
        if let Some(fs) = self.decls.recs.get(n) {
            let mut w = 0;
            for (_, t) in fs {
                w += self.words(t)?;
            }
            return Some(w.max(1));
        }
        let vs = self.decls.enums.get(n)?;
        let mut most = 0;
        for (_, f) in vs {
            let mut w = 0;
            for t in f {
                w += self.words(t)?;
            }
            most = most.max(w);
        }
        Some(1 + most)
    }

    fn words(&self, t: &Ty) -> Option<usize> {
        Some(match t {
            Ty::Unit
            | Ty::Int
            | Ty::Float
            | Ty::Bool
            | Ty::Str
            | Ty::List(_)
            | Ty::Fn(..)
            | Ty::Map(..)
            | Ty::Heap(_)
            | Ty::Big => 1,
            Ty::Opt(x) => 1 + self.words(x)?,
            Ty::Res(a, b) => 1 + self.words(a)? + self.words(b)?,
            Ty::Tup(ts) => {
                let mut w = 0;
                for t in ts {
                    w += self.words(t)?;
                }
                w
            }
            Ty::Rec(n) | Ty::Enum(n) => match self.boxed.get(n) {
                Some(true) => 1,
                Some(false) => self.named_words(n)?,
                None => return None,
            },
        })
    }

    /// Whether values of `t` live in a counted box.
    pub fn is_boxed(&self, t: &Ty) -> bool {
        match t {
            Ty::Rec(n) | Ty::Enum(n) => self.boxed.get(n).copied().unwrap_or(true),
            Ty::Tup(_) => self.words(t).unwrap_or(FLAT_WORDS + 1) > FLAT_WORDS,
            _ => false,
        }
    }

    /// Whether a value of `t` holds counted references, which copying and dropping change.
    pub fn counted(&self, t: &Ty) -> bool {
        self.counted_in(t, &mut vec![])
    }

    fn counted_in(&self, t: &Ty, seen: &mut Vec<String>) -> bool {
        match t {
            Ty::Unit | Ty::Int | Ty::Float | Ty::Bool => false,
            Ty::Str | Ty::List(_) | Ty::Fn(..) | Ty::Map(..) | Ty::Heap(_) | Ty::Big => true,
            _ if self.is_boxed(t) => true,
            Ty::Opt(x) => self.counted_in(x, seen),
            Ty::Res(a, b) => self.counted_in(a, seen) || self.counted_in(b, seen),
            Ty::Tup(ts) => ts.iter().any(|t| self.counted_in(t, seen)),
            Ty::Rec(n) | Ty::Enum(n) => {
                if seen.contains(n) {
                    return false;
                }
                seen.push(n.clone());
                self.parts(n).iter().any(|t| self.counted_in(t, seen))
            }
        }
    }

    /// The id of `t`, with its C type and helpers emitted the first time.
    pub fn id(&mut self, t: &Ty) -> usize {
        if let Some(&n) = self.ids.get(t) {
            return n;
        }
        let n = self.all.len();
        self.all.push(t.clone());
        self.ids.insert(t.clone(), n);
        self.declare(n, t);
        n
    }

    /// The C type of `t`.
    pub fn c(&mut self, t: &Ty) -> String {
        match t {
            Ty::Unit => "U".into(),
            Ty::Int => "I".into(),
            Ty::Float => "F".into(),
            Ty::Bool => "B".into(),
            Ty::Str => "S".into(),
            Ty::Big => "G".into(),
            _ => {
                let n = self.id(t);
                match t {
                    Ty::List(_) => format!("L{n} *"),
                    Ty::Fn(..) => format!("Q{n} *"),
                    Ty::Map(..) => format!("M{n} *"),
                    Ty::Heap(_) => format!("H{n} *"),
                    Ty::Opt(_) => format!("O{n}"),
                    Ty::Res(..) => format!("X{n}"),
                    _ if self.is_boxed(t) => format!("A{n}b *"),
                    _ => format!("A{n}"),
                }
            }
        }
    }

    /// The zero ("no value") of `t`, as a C expression.
    pub fn zero(&mut self, t: &Ty) -> String {
        match t {
            Ty::Opt(_) | Ty::Res(..) => format!("(({}){{0}})", self.c(t)),
            Ty::Tup(_) | Ty::Rec(_) | Ty::Enum(_) if !self.is_boxed(t) => {
                format!("(({}){{0}})", self.c(t))
            }
            _ => "0".into(),
        }
    }

    /// The name of a helper of `t`: `dup`, `drop`, `eq`, `cmp`, `repr`, `show`.
    pub fn f(&mut self, what: &str, t: &Ty) -> String {
        match (what, t) {
            ("dup", Ty::Str) => "drc_str_dup".into(),
            ("drop", Ty::Str) => "drc_str_drop".into(),
            ("eq", Ty::Str) => "drc_str_eq".into(),
            ("cmp", Ty::Str) => "drc_str_cmp".into(),
            ("repr", Ty::Str) => "drc_buf_srepr".into(),
            ("show", Ty::Str) => "drc_buf_s".into(),
            ("dup", Ty::Big) => "drc_big_dup".into(),
            ("drop", Ty::Big) => "drc_big_drop".into(),
            ("eq", Ty::Big) => "drc_big_eq".into(),
            ("cmp", Ty::Big) => "drc_big_cmp".into(),
            ("repr" | "show", Ty::Big) => "drc_buf_big".into(),
            ("repr" | "show", Ty::Int) => "drc_buf_i".into(),
            ("repr" | "show", Ty::Float) => "drc_buf_f".into(),
            ("repr" | "show", Ty::Bool) => "drc_buf_b".into(),
            ("repr" | "show", Ty::Unit) => "drc_buf_u".into(),
            ("eq", Ty::Unit) => "drc_eq_u".into(),
            ("eq", Ty::Int | Ty::Bool) => "drc_eq_i".into(),
            ("eq", Ty::Float) => "drc_eq_f".into(),
            ("cmp", Ty::Int | Ty::Bool) => "drc_cmp_i".into(),
            ("cmp", Ty::Float) => "drc_total_cmp".into(),
            ("cmp", Ty::Unit) => "drc_cmp_u".into(),
            ("dup" | "drop", _) if t.scalar() => String::new(),
            _ => {
                let n = self.id(t);
                format!("{what}{n}")
            }
        }
    }

    /// `template` with each `$NAME(arg)` replaced by `f(arg)`: the C that copies or drops one
    /// value in the templates of maps and heaps.
    fn subst(
        &mut self,
        template: &str,
        name: &str,
        mut f: impl FnMut(&str, &mut Self) -> String,
    ) -> String {
        let pat = format!("${name}(");
        let mut out = String::new();
        let mut rest = template;
        while let Some(i) = rest.find(&pat) {
            out.push_str(&rest[..i]);
            let after = &rest[i + pat.len()..];
            let mut depth = 1;
            let mut j = 0;
            for (k, ch) in after.char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            j = k;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            out.push_str(&f(&after[..j], self));
            rest = &after[j + 1..];
        }
        out.push_str(rest);
        out
    }

    /// `x` with one more reference, as a C expression.
    pub fn dup(&mut self, t: &Ty, x: &str) -> String {
        if self.counted(t) {
            format!("{}({x})", self.f("dup", t))
        } else {
            x.to_string()
        }
    }

    /// A statement dropping `x`, or nothing.
    pub fn drop(&mut self, t: &Ty, x: &str) -> String {
        if self.counted(t) {
            format!("{}({x});", self.f("drop", t))
        } else {
            String::new()
        }
    }

    /// The field `i` of an aggregate `x` of type `t` (a record or tuple).
    pub fn field(&mut self, t: &Ty, x: &str, i: usize) -> String {
        if self.is_boxed(t) {
            format!("({x})->v.f{i}")
        } else {
            format!("({x}).f{i}")
        }
    }

    /// The tag of an enum value.
    pub fn tag(&mut self, t: &Ty, x: &str) -> String {
        if self.is_boxed(t) {
            format!("({x})->v.tag")
        } else {
            format!("({x}).tag")
        }
    }

    /// The field `j` of the variant `k` of an enum value.
    pub fn payload(&mut self, t: &Ty, x: &str, k: usize, j: usize) -> String {
        if self.is_boxed(t) {
            format!("({x})->v.u.v{k}.f{j}")
        } else {
            format!("({x}).u.v{k}.f{j}")
        }
    }

    /// The fields of a record or tuple type.
    pub fn fields_of(&self, t: &Ty) -> Vec<(String, Ty)> {
        match t {
            Ty::Tup(ts) => ts
                .iter()
                .enumerate()
                .map(|(i, t)| (i.to_string(), t.clone()))
                .collect(),
            Ty::Rec(n) => self.decls.recs.get(n).cloned().unwrap_or_default(),
            _ => vec![],
        }
    }

    /// The variants of an enum type.
    pub fn variants_of(&self, t: &Ty) -> Vec<(String, Vec<Ty>)> {
        match t {
            Ty::Enum(n) => self.decls.enums.get(n).cloned().unwrap_or_default(),
            _ => vec![],
        }
    }

    /// All the C that the types used so far need, in order.
    pub fn finish(&self) -> String {
        let by_id: HashMap<usize, (&str, &[usize])> = self
            .defs
            .iter()
            .map(|(n, d, deps)| (*n, (d.as_str(), deps.as_slice())))
            .collect();
        let mut done = vec![false; self.all.len()];
        let mut defs = String::new();
        for (n, _, _) in &self.defs {
            Self::emit_def(*n, &by_id, &mut done, &mut defs);
        }
        format!(
            "/* ---------- types ---------- */\n{}\n{}\n{}\n{}",
            self.fwd, defs, self.protos, self.bodies
        )
    }

    /// Writes the struct body of `n` after those of the structs it holds by value (depth first;
    /// boxing breaks every by-value cycle, so this ends).
    fn emit_def(
        n: usize,
        by_id: &HashMap<usize, (&str, &[usize])>,
        done: &mut Vec<bool>,
        out: &mut String,
    ) {
        if n >= done.len() || done[n] {
            return;
        }
        done[n] = true;
        if let Some((d, deps)) = by_id.get(&n) {
            for &k in deps.iter() {
                Self::emit_def(k, by_id, done, out);
            }
            out.push_str(d);
        }
    }

    /// The id of `t` if its C type is a struct held by value (not a pointer or a scalar).
    fn value_dep(&mut self, t: &Ty) -> Option<usize> {
        match t {
            Ty::Opt(_) | Ty::Res(..) => Some(self.id(t)),
            Ty::Tup(_) | Ty::Rec(_) | Ty::Enum(_) if !self.is_boxed(t) => Some(self.id(t)),
            _ => None,
        }
    }

    fn declare(&mut self, n: usize, t: &Ty) {
        // The types it holds come first, so their structs are complete.
        match t {
            Ty::List(x) | Ty::Opt(x) | Ty::Heap(x) => {
                self.c(x);
            }
            Ty::Res(a, b) | Ty::Map(a, b, _) => {
                self.c(a);
                self.c(b);
            }
            Ty::Fn(ps, r) => {
                for p in ps {
                    self.c(p);
                }
                self.c(r);
            }
            _ => {}
        }
        let boxed = self.is_boxed(t);
        match t {
            Ty::List(_) => {
                let _ = writeln!(self.fwd, "typedef struct L{n} L{n};");
            }
            Ty::Fn(..) => {
                let _ = writeln!(self.fwd, "typedef struct Q{n} Q{n};");
            }
            Ty::Map(..) => {
                let _ = writeln!(self.fwd, "typedef struct M{n} M{n};");
                let _ = writeln!(self.fwd, "typedef struct M{n}n M{n}n;");
            }
            Ty::Heap(_) => {
                let _ = writeln!(self.fwd, "typedef struct H{n} H{n};");
            }
            Ty::Opt(_) => {
                let _ = writeln!(self.fwd, "typedef struct O{n} O{n};");
            }
            Ty::Res(..) => {
                let _ = writeln!(self.fwd, "typedef struct X{n} X{n};");
            }
            _ => {
                let _ = writeln!(self.fwd, "typedef struct A{n} A{n};");
                if boxed {
                    let _ = writeln!(self.fwd, "typedef struct A{n}b A{n}b;");
                }
            }
        }
        // The by-value parts of records, tuples and enums: their structs come first too,
        // unless this one is boxed and they hold it (then they hold a pointer).
        let parts: Vec<Ty> = match t {
            Ty::Tup(ts) => ts.clone(),
            Ty::Rec(_) => self.fields_of(t).into_iter().map(|(_, t)| t).collect(),
            Ty::Enum(_) => self
                .variants_of(t)
                .into_iter()
                .flat_map(|(_, f)| f)
                .collect(),
            _ => vec![],
        };
        let part_c: Vec<String> = parts.iter().map(|p| self.c(p)).collect();
        let ct = self.c(t);
        let mut defs = String::new();
        match t {
            Ty::List(x) | Ty::Heap(x) => {
                let e = self.c(x);
                let l = if matches!(t, Ty::List(_)) { "L" } else { "H" };
                let _ = writeln!(defs, "struct {l}{n} {{ int64_t rc, len, cap; {e} *d; }};");
            }
            Ty::Fn(ps, r) => {
                let mut args = String::new();
                for p in ps {
                    let _ = write!(args, ", {}", self.c(p));
                }
                let r = self.c(r);
                let _ = writeln!(
                    defs,
                    "struct Q{n} {{ int64_t rc; {r} (*code)(uint32_t, uint8_t, const DSite *, Q{n} *{args}); void (*free)(Q{n} *); const char *name; uint8_t mask, inherit; }};"
                );
            }
            Ty::Map(k, v, false) => {
                let (k, v) = (self.c(k), self.c(v));
                let _ = writeln!(
                    defs,
                    "struct M{n}n {{ int32_t n, leaf; {k} k[DRC_BMAX]; {v} v[DRC_BMAX]; M{n}n *kid[DRC_BMAX + 1]; }};\nstruct M{n} {{ int64_t rc, len; M{n}n *root; }};"
                );
            }
            // `hashmap.HashMap`: the entries in insertion order (`h` is -1 for a removed one),
            // and an index of `mask + 1` places into them, -1 where empty (`HMAP_C`).
            Ty::Map(k, v, true) => {
                let (k, v) = (self.c(k), self.c(v));
                let _ = writeln!(
                    defs,
                    "struct M{n}n {{ int64_t h; {k} k; {v} v; }};\nstruct M{n} {{ int64_t rc, len, used, cap; uint64_t mask; int32_t *ix; M{n}n *e; }};"
                );
            }
            Ty::Opt(x) => {
                let e = self.c(x);
                let _ = writeln!(defs, "struct O{n} {{ B some; {e} v; }};");
            }
            Ty::Res(a, b) => {
                let (o, e) = (self.c(a), self.c(b));
                let _ = writeln!(defs, "struct X{n} {{ B ok; {o} o; {e} e; }};");
            }
            Ty::Tup(_) | Ty::Rec(_) => {
                let mut body = String::new();
                for (i, c) in part_c.iter().enumerate() {
                    let _ = write!(body, " {c} f{i};");
                }
                if part_c.is_empty() {
                    body.push_str(" char none_;");
                }
                let _ = writeln!(defs, "struct A{n} {{{body} }};");
            }
            Ty::Enum(_) => {
                let vs = self.variants_of(t);
                let mut u = String::new();
                let mut k = 0;
                for (vi, (_, fs)) in vs.iter().enumerate() {
                    if fs.is_empty() {
                        continue;
                    }
                    let mut s = String::new();
                    for (j, _) in fs.iter().enumerate() {
                        let _ = write!(s, " {} f{j};", part_c[k + j]);
                    }
                    k += fs.len();
                    let _ = write!(u, " struct {{{s} }} v{vi};");
                }
                if u.is_empty() {
                    let _ = writeln!(defs, "struct A{n} {{ int32_t tag; }};");
                } else {
                    let _ = writeln!(defs, "struct A{n} {{ int32_t tag; union {{{u} }} u; }};");
                }
            }
            _ => {}
        }
        if boxed {
            let _ = writeln!(defs, "struct A{n}b {{ int64_t rc; A{n} v; }};");
        }
        let held: Vec<Ty> = match t {
            Ty::Map(k, v, _) | Ty::Res(k, v) => vec![(**k).clone(), (**v).clone()],
            Ty::Opt(x) => vec![(**x).clone()],
            _ => parts,
        };
        let deps: Vec<usize> = held.iter().filter_map(|p| self.value_dep(p)).collect();
        self.defs.push((n, defs, deps));
        self.helpers(n, t, &ct);
    }

    /// dup, drop, eq, cmp, repr and show for the type `t` (id `n`, C type `ct`).
    fn helpers(&mut self, n: usize, t: &Ty, ct: &str) {
        let counted = self.counted(t);
        let boxed = self.is_boxed(t);
        let mut b = String::new();
        let p = &mut self.protos;
        let _ = writeln!(p, "static {ct} dup{n}({ct} x);");
        let _ = writeln!(p, "static void drop{n}({ct} x);");
        let _ = writeln!(p, "static int eq{n}({ct} a, {ct} b);");
        let _ = writeln!(p, "static int cmp{n}({ct} a, {ct} b);");
        let _ = writeln!(p, "static void repr{n}(DBuf *o, {ct} x);");
        let _ = writeln!(p, "static void show{n}(DBuf *o, {ct} x);");
        match t {
            Ty::List(x) => {
                let x = (**x).clone();
                let e = self.c(&x);
                let _ = writeln!(
                    self.protos,
                    "static L{n} *lnew{n}(int64_t cap);\nstatic void luniq{n}(L{n} **p);\nstatic void lpush{n}(L{n} **p, {e} v);\nstatic L{n} *lcat{n}(L{n} *a, L{n} *b);\nstatic L{n} *lslice{n}(L{n} *a, int64_t from, int64_t to);\nstatic void asort{n}({e} *a, int64_t n);\nstatic int icmp{n}(const void *c, int64_t i, int64_t j);"
                );
                let edup = self.dup(&x, "a->d[i]");
                let edup_b = self.dup(&x, "b->d[i]");
                let edrop = self.drop(&x, "x->d[i]");
                let eeq = self.f("eq", &x);
                let ecmp = self.f("cmp", &x);
                let erepr = self.f("repr", &x);
                let _ = write!(
                    b,
                    "static L{n} *lnew{n}(int64_t cap) {{ return (L{n} *)(void *)drc_list_new(cap, sizeof({e})); }}\n\
                static {ct} dup{n}({ct} x) {{ x->rc++; return x; }}\n\
                static void drop{n}({ct} x) {{\n    if (!x || --x->rc != 0) return;\n    {loop}drc_list_free((DList *)(void *)x);\n}}\n\
                static L{n} *lslice{n}(L{n} *a, int64_t from, int64_t to) {{\n    L{n} *r = lnew{n}(to - from);\n    for (int64_t i = from; i < to; i++) r->d[r->len++] = {edup};\n    return r;\n}}\n\
                static void luniq{n}(L{n} **p) {{\n    if ((*p)->rc == 1) return;\n    L{n} *r = lslice{n}(*p, 0, (*p)->len);\n    (*p)->rc--;\n    *p = r;\n}}\n\
                static void lpush{n}(L{n} **p, {e} v) {{\n    luniq{n}(p);\n    L{n} *l = *p;\n    if (l->len == l->cap) drc_list_grow((DList *)(void *)l, l->len + 1, sizeof({e}));\n    l->d[l->len++] = v;\n}}\n\
                static L{n} *lcat{n}(L{n} *a, L{n} *b) {{\n    L{n} *r = lnew{n}(a->len + b->len);\n    for (int64_t i = 0; i < a->len; i++) r->d[r->len++] = {edup};\n    for (int64_t i = 0; i < b->len; i++) r->d[r->len++] = {edup_b};\n    return r;\n}}\n\
                static void amerge{n}({e} *a, {e} *t, int64_t n) {{\n    if (n < 2) return;\n    if (n <= 12) {{\n        for (int64_t i = 1; i < n; i++) {{ {e} x = a[i]; int64_t j = i; while (j > 0 && {ecmp}(x, a[j - 1]) < 0) {{ a[j] = a[j - 1]; j--; }} a[j] = x; }}\n        return;\n    }}\n    int64_t h = n / 2;\n    amerge{n}(a, t, h);\n    amerge{n}(a + h, t, n - h);\n    if ({ecmp}(a[h - 1], a[h]) <= 0) return;\n    memcpy(t, a, sizeof({e}) * (size_t)h);\n    int64_t i = 0, j = h, k = 0;\n    while (i < h && j < n) a[k++] = {ecmp}(a[j], t[i]) < 0 ? a[j++] : t[i++];\n    while (i < h) a[k++] = t[i++];\n}}\n\
                static void asort{n}({e} *a, int64_t n) {{ if (n < 2) return; {e} *t = ({e} *)drc_realloc_raw(NULL, sizeof({e}) * (size_t)(n / 2 + 1)); amerge{n}(a, t, n); free(t); }}\n\
                static int icmp{n}(const void *c, int64_t i, int64_t j) {{ const L{n} *l = (const L{n} *)c; return {ecmp}(l->d[i], l->d[j]); }}\n\
                static int eq{n}({ct} a, {ct} b) {{\n    if (a->len != b->len) return 0;\n    for (int64_t i = 0; i < a->len; i++) if (!{eeq}(a->d[i], b->d[i])) return 0;\n    return 1;\n}}\n\
                static int cmp{n}({ct} a, {ct} b) {{\n    int64_t m = a->len < b->len ? a->len : b->len;\n    for (int64_t i = 0; i < m; i++) {{ int c = {ecmp}(a->d[i], b->d[i]); if (c) return c; }}\n    return (a->len > b->len) - (a->len < b->len);\n}}\n\
                static void repr{n}(DBuf *o, {ct} x) {{\n    drc_buf_c(o, \"[\");\n    for (int64_t i = 0; i < x->len; i++) {{ if (i) drc_buf_c(o, \", \"); {erepr}(o, x->d[i]); }}\n    drc_buf_c(o, \"]\");\n}}\n",
                    loop = if edrop.is_empty() {
                        String::new()
                    } else {
                        format!("for (int64_t i = 0; i < x->len; i++) {edrop}\n    ")
                    }
                );
            }
            Ty::Opt(x) => {
                let x = (**x).clone();
                let vdup = self.dup(&x, "x.v");
                let vdrop = self.drop(&x, "x.v");
                let (eeq, ecmp, erepr) = (self.f("eq", &x), self.f("cmp", &x), self.f("repr", &x));
                let _ = write!(
                    b,
                    "static {ct} dup{n}({ct} x) {{ if (x.some) x.v = {vdup}; return x; }}\n\
static void drop{n}({ct} x) {{ if (x.some) {{ {vdrop} }} }}\n\
static int eq{n}({ct} a, {ct} b) {{ return a.some == b.some && (!a.some || {eeq}(a.v, b.v)); }}\n\
static int cmp{n}({ct} a, {ct} b) {{ if (a.some != b.some) return a.some ? 1 : -1; return a.some ? {ecmp}(a.v, b.v) : 0; }}\n\
static void repr{n}(DBuf *o, {ct} x) {{ if (!x.some) {{ drc_buf_c(o, \"None\"); return; }} drc_buf_c(o, \"Some(\"); {erepr}(o, x.v); drc_buf_c(o, \")\"); }}\n"
                );
            }
            Ty::Res(a, e) => {
                let (a, e) = ((**a).clone(), (**e).clone());
                let odup = self.dup(&a, "x.o");
                let edup = self.dup(&e, "x.e");
                let odrop = self.drop(&a, "x.o");
                let edrop = self.drop(&e, "x.e");
                let (oeq, ocmp, orepr) = (self.f("eq", &a), self.f("cmp", &a), self.f("repr", &a));
                let (eeq, ecmp, erepr) = (self.f("eq", &e), self.f("cmp", &e), self.f("repr", &e));
                let _ = write!(
                    b,
                    "static {ct} dup{n}({ct} x) {{ if (x.ok) x.o = {odup}; else x.e = {edup}; return x; }}\n\
static void drop{n}({ct} x) {{ if (x.ok) {{ {odrop} }} else {{ {edrop} }} }}\n\
static int eq{n}({ct} a, {ct} b) {{ return a.ok == b.ok && (a.ok ? {oeq}(a.o, b.o) : {eeq}(a.e, b.e)); }}\n\
static int cmp{n}({ct} a, {ct} b) {{ if (a.ok != b.ok) return a.ok ? -1 : 1; return a.ok ? {ocmp}(a.o, b.o) : {ecmp}(a.e, b.e); }}\n\
static void repr{n}(DBuf *o, {ct} x) {{ drc_buf_c(o, x.ok ? \"Ok(\" : \"Err(\"); if (x.ok) {orepr}(o, x.o); else {erepr}(o, x.e); drc_buf_c(o, \")\"); }}\n"
                );
            }
            Ty::Tup(_) | Ty::Rec(_) => {
                let fs = self.fields_of(t);
                let v = if boxed { "x->v" } else { "x" };
                let mut dup = String::new();
                let mut drop = String::new();
                let mut eq = String::from("1");
                let mut cmp = String::new();
                let mut repr = String::new();
                let (av, bv) = if boxed { ("a->v", "b->v") } else { ("a", "b") };
                for (i, (name, ft)) in fs.iter().enumerate() {
                    let fd = self.dup(ft, &format!("{v}.f{i}"));
                    if self.counted(ft) {
                        let _ = write!(dup, " {v}.f{i} = {fd};");
                    }
                    let _ = write!(drop, " {}", self.drop(ft, &format!("{v}.f{i}")));
                    let _ = write!(eq, " && {}({av}.f{i}, {bv}.f{i})", self.f("eq", ft));
                    let _ = write!(
                        cmp,
                        " {{ int c = {}({av}.f{i}, {bv}.f{i}); if (c) return c; }}",
                        self.f("cmp", ft)
                    );
                    let r = self.f("repr", ft);
                    match t {
                        Ty::Tup(_) => {
                            if i > 0 {
                                repr.push_str(" drc_buf_c(o, \", \");");
                            }
                            let _ = write!(repr, " {r}(o, {v}.f{i});");
                        }
                        _ => {
                            let sep = if i == 0 { " " } else { ", " };
                            let _ = write!(
                                repr,
                                " drc_buf_c(o, {});  {r}(o, {v}.f{i});",
                                super::native::c_str(&format!("{sep}{name}: "))
                            );
                        }
                    }
                }
                let repr = match t {
                    Ty::Tup(_) => format!("drc_buf_c(o, \"(\");{repr} drc_buf_c(o, \")\");"),
                    Ty::Rec(name) => {
                        let short = super::short(name);
                        if fs.is_empty() {
                            format!(
                                "drc_buf_c(o, {});",
                                super::native::c_str(&format!("{short} {{}}"))
                            )
                        } else {
                            format!(
                                "drc_buf_c(o, {});{repr} drc_buf_c(o, \" }}\");",
                                super::native::c_str(&format!("{short} {{"))
                            )
                        }
                    }
                    _ => String::new(),
                };
                if boxed {
                    let _ = write!(
                        b,
                        "static {ct} dup{n}({ct} x) {{ x->rc++; return x; }}\n\
static void drop{n}({ct} x) {{ if (!x || --x->rc != 0) return;{drop} drc_box_release(x, sizeof(*x)); }}\n\
static void uniq{n}({ct} *p) {{ if ((*p)->rc == 1) return; {ct} x = ({ct})drc_box_alloc(sizeof(**p)); x->rc = 1; x->v = (*p)->v;{dup} (*p)->rc--; *p = x; }}\n"
                    );
                    let _ = writeln!(self.protos, "static void uniq{n}({ct} *p);");
                } else {
                    let _ = write!(
                        b,
                        "static {ct} dup{n}({ct} x) {{{dup} return x; }}\n\
static void drop{n}({ct} x) {{{drop} }}\n"
                    );
                }
                let _ = write!(
                    b,
                    "static int eq{n}({ct} a, {ct} b) {{ return {eq}; }}\n\
static int cmp{n}({ct} a, {ct} b) {{{cmp} return 0; }}\n\
static void repr{n}(DBuf *o, {ct} x) {{ {repr} }}\n"
                );
                // The constructor, from the fields' values (owned).
                let params: Vec<String> = fs
                    .iter()
                    .enumerate()
                    .map(|(i, (_, ft))| format!("{} a{i}", self.c(ft)))
                    .collect();
                let params = if params.is_empty() {
                    "void".to_string()
                } else {
                    params.join(", ")
                };
                let mut sets = String::new();
                for i in 0..fs.len() {
                    let _ = write!(sets, " {v}.f{i} = a{i};");
                }
                let _ = writeln!(self.protos, "static {ct} mk{n}({params});");
                if boxed {
                    let _ = writeln!(
                        b,
                        "static {ct} mk{n}({params}) {{ {ct} x = ({ct})drc_box_alloc(sizeof(*x)); x->rc = 1;{sets} return x; }}"
                    );
                    // Perceus reuse (RFC 0010, Section 2.2): `rtok` gives the memory of a
                    // value that is dropped, when nothing else holds it, and `mkr` builds the
                    // new value in it, or in new memory.
                    let rparams = if fs.is_empty() {
                        format!("{ct} o")
                    } else {
                        format!("{ct} o, {params}")
                    };
                    let _ = writeln!(
                        self.protos,
                        "static {ct} rtok{n}({ct} x);\nstatic {ct} mkr{n}({rparams});"
                    );
                    let _ = writeln!(
                        b,
                        "static {ct} rtok{n}({ct} x) {{ if (!x) return 0; if (x->rc != 1) {{ x->rc--; return 0; }}{drop} return x; }}\nstatic {ct} mkr{n}({rparams}) {{ {ct} x = o ? o : ({ct})drc_box_alloc(sizeof(*x)); x->rc = 1;{sets} return x; }}"
                    );
                } else {
                    let _ = writeln!(
                        b,
                        "static {ct} mk{n}({params}) {{ {ct} x = {{0}};{sets} return x; }}"
                    );
                }
            }
            Ty::Enum(_) => {
                let vs = self.variants_of(t);
                let v = if boxed { "x->v" } else { "x" };
                let (av, bv) = if boxed { ("a->v", "b->v") } else { ("a", "b") };
                let mut dup = String::new();
                let mut drop = String::new();
                let mut eq = String::new();
                let mut repr = String::new();
                for (k, (vn, fs)) in vs.iter().enumerate() {
                    let short = super::short(vn).to_string();
                    let mut d = String::new();
                    let mut dr = String::new();
                    let mut e = String::from("1");
                    let mut r = String::new();
                    for (j, ft) in fs.iter().enumerate() {
                        let fx = format!("{v}.u.v{k}.f{j}");
                        if self.counted(ft) {
                            let dd = self.dup(ft, &fx);
                            let _ = write!(d, " {fx} = {dd};");
                        }
                        let _ = write!(dr, " {}", self.drop(ft, &fx));
                        let _ = write!(
                            e,
                            " && {}({av}.u.v{k}.f{j}, {bv}.u.v{k}.f{j})",
                            self.f("eq", ft)
                        );
                        if j > 0 {
                            r.push_str(" drc_buf_c(o, \", \");");
                        }
                        let _ = write!(r, " {}(o, {fx});", self.f("repr", ft));
                    }
                    if !d.is_empty() {
                        let _ = write!(dup, " case {k}:{d} break;");
                    }
                    if !dr.trim().is_empty() {
                        let _ = write!(drop, " case {k}:{dr} break;");
                    }
                    let _ = write!(eq, " case {k}: return {e};");
                    if fs.is_empty() {
                        let _ = write!(
                            repr,
                            " case {k}: drc_buf_c(o, {}); break;",
                            super::native::c_str(&short)
                        );
                    } else {
                        let _ = write!(
                            repr,
                            " case {k}: drc_buf_c(o, {});{r} drc_buf_c(o, \")\"); break;",
                            super::native::c_str(&format!("{short}("))
                        );
                    }
                    let params: Vec<String> = fs
                        .iter()
                        .enumerate()
                        .map(|(j, ft)| format!("{} a{j}", self.c(ft)))
                        .collect();
                    let params = if params.is_empty() {
                        "void".to_string()
                    } else {
                        params.join(", ")
                    };
                    let mut sets = format!(" {v}.tag = {k};");
                    for j in 0..fs.len() {
                        let _ = write!(sets, " {v}.u.v{k}.f{j} = a{j};");
                    }
                    let _ = writeln!(self.protos, "static {ct} mk{n}_{k}({params});");
                    if boxed {
                        let _ = writeln!(
                            b,
                            "static {ct} mk{n}_{k}({params}) {{ {ct} x = ({ct})drc_box_alloc(sizeof(*x)); x->rc = 1;{sets} return x; }}"
                        );
                        let rparams = if fs.is_empty() {
                            format!("{ct} o")
                        } else {
                            format!("{ct} o, {params}")
                        };
                        let _ = writeln!(self.protos, "static {ct} mkr{n}_{k}({rparams});");
                        let _ = writeln!(
                            b,
                            "static {ct} mkr{n}_{k}({rparams}) {{ {ct} x = o ? o : ({ct})drc_box_alloc(sizeof(*x)); x->rc = 1;{sets} return x; }}"
                        );
                    } else {
                        let _ = writeln!(
                            b,
                            "static {ct} mk{n}_{k}({params}) {{ {ct} x = {{0}};{sets} return x; }}"
                        );
                    }
                }
                if boxed {
                    let _ = write!(
                        b,
                        "static {ct} dup{n}({ct} x) {{ x->rc++; return x; }}\n\
static void drop{n}({ct} x) {{ if (!x || --x->rc != 0) return; switch ({v}.tag) {{{drop} default: break; }} drc_box_release(x, sizeof(*x)); }}\n\
static void uniq{n}({ct} *p) {{ if ((*p)->rc == 1) return; {ct} x = ({ct})drc_box_alloc(sizeof(**p)); x->rc = 1; x->v = (*p)->v; switch ({v}.tag) {{{dup} default: break; }} (*p)->rc--; *p = x; }}\n"
                    );
                    let _ = writeln!(self.protos, "static void uniq{n}({ct} *p);");
                    let _ = writeln!(self.protos, "static {ct} rtok{n}({ct} x);");
                    let _ = writeln!(
                        b,
                        "static {ct} rtok{n}({ct} x) {{ if (!x) return 0; if (x->rc != 1) {{ x->rc--; return 0; }} switch ({v}.tag) {{{drop} default: break; }} return x; }}"
                    );
                } else {
                    let _ = write!(
                        b,
                        "static {ct} dup{n}({ct} x) {{ switch ({v}.tag) {{{dup} default: break; }} return x; }}\n\
static void drop{n}({ct} x) {{ switch ({v}.tag) {{{drop} default: break; }} }}\n"
                    );
                }
                let _ = write!(
                    b,
                    "static int eq{n}({ct} a, {ct} b) {{ if ({av}.tag != {bv}.tag) return 0; switch ({av}.tag) {{{eq} default: return 1; }} }}\n\
static int cmp{n}({ct} a, {ct} b) {{ (void)a; (void)b; return 0; }}\n\
static void repr{n}(DBuf *o, {ct} x) {{ switch ({v}.tag) {{{repr} default: break; }} }}\n"
                );
            }
            Ty::Big => {
                let _ = write!(
                    b,
                    "static G dup{n}(G x) {{ return drc_big_dup(x); }}\n\
static void drop{n}(G x) {{ drc_big_drop(x); }}\n\
static int eq{n}(G a, G b) {{ return drc_big_eq(a, b); }}\n\
static int cmp{n}(G a, G b) {{ return drc_big_cmp(a, b); }}\n\
static void repr{n}(DBuf *o, G x) {{ drc_buf_big(o, x); }}\n"
                );
            }
            Ty::Fn(..) => {
                let _ = writeln!(self.protos, "static void qfree{n}({ct} x);");
                let _ = write!(
                    b,
                    "{}",
                    "static $CT dup$N($CT x) { x->rc++; return x; }\n\
static void drop$N($CT x) { if (x && --x->rc == 0) x->free(x); }\n\
static int eq$N($CT a, $CT b) { return a == b; }\n\
static int cmp$N($CT a, $CT b) { (void)a; (void)b; return 0; }\n\
static void repr$N(DBuf *o, $CT x) { if (x->name) { drc_buf_c(o, \"<fn \"); drc_buf_c(o, x->name); drc_buf_c(o, \">\"); } else drc_buf_c(o, \"<fn>\"); }\n\
static void qfree$N($CT x) { drc_free(x); }\n"
                        .replace("$CT", ct)
                        .replace("$N", &n.to_string())
                );
            }
            Ty::Map(k, v, hashed) => {
                let hashed = *hashed;
                let (k, v) = ((**k).clone(), (**v).clone());
                let kc = self.c(&k);
                let vc = self.c(&v);
                let lk = Ty::List(Box::new(k.clone()));
                let lv = Ty::List(Box::new(v.clone()));
                let (lkc, lvc) = (self.c(&lk), self.c(&lv));
                let (lki, lvi) = (self.id(&lk), self.id(&lv));
                let ov = self.c(&Ty::Opt(Box::new(v.clone())));
                let _ = writeln!(
                    self.protos,
                    "static M{n} *mnew{n}(void);\nstatic {vc} *mfind{n}(const M{n} *m, {kc} k);\nstatic {vc} *mslot{n}(M{n} *m, {kc} k);\nstatic void muniq{n}(M{n} **p);\nstatic {lkc} mkeys{n}(const M{n} *m);\nstatic {lvc} mvals{n}(const M{n} *m);\nstatic {ov} mrem{n}(M{n} **p, {kc} k);"
                );
                let mut t = if hashed { HMAP_C } else { MAP_C }.to_string();
                for (name, ty) in [("KDUP", &k), ("VDUP", &v)] {
                    t = self.subst(&t, name, |x, s| s.dup(ty, x));
                }
                for (name, ty) in [("KDROP", &k), ("VDROP", &v)] {
                    t = self.subst(&t, name, |x, s| s.drop(ty, x));
                }
                let vzero = self.zero(&v);
                let khash = match &k {
                    Ty::Str => "drc_hash_s",
                    Ty::Big => "drc_hash_g",
                    _ => "drc_hash_i",
                };
                let reps = [
                    ("$VZERO", vzero),
                    ("$KHASH", khash.to_string()),
                    ("$KCMP", self.f("cmp", &k)),
                    ("$KEQ", self.f("eq", &k)),
                    ("$VEQ", self.f("eq", &v)),
                    ("$KREPR", self.f("repr", &k)),
                    ("$VREPR", self.f("repr", &v)),
                    ("$LKI", lki.to_string()),
                    ("$LVI", lvi.to_string()),
                    ("$OV", ov),
                    ("$K", kc),
                    ("$V", vc),
                    ("$N", n.to_string()),
                ];
                for (a, r) in reps {
                    t = t.replace(a, &r);
                }
                b.push_str(&t);
            }
            Ty::Heap(x) => {
                let x = (**x).clone();
                let e = self.c(&x);
                let lt = Ty::List(Box::new(x.clone()));
                let li = self.id(&lt);
                let oe = self.c(&Ty::Opt(Box::new(x.clone())));
                let _ = writeln!(
                    self.protos,
                    "static H{n} *hnew{n}(void);\nstatic void huniq{n}(H{n} **p);\nstatic void hpush{n}(H{n} **p, {e} v);\nstatic {oe} hpop{n}(H{n} **p);\nstatic {oe} hpeek{n}(H{n} *h);"
                );
                let mut t = HEAP_C.to_string();
                t = self.subst(&t, "EDUP", |a, s| s.dup(&x, a));
                t = self.subst(&t, "EDROP", |a, s| s.drop(&x, a));
                let reps = [
                    ("$ECMP", self.f("cmp", &x)),
                    ("$EREPR", self.f("repr", &x)),
                    ("$LI", li.to_string()),
                    ("$OE", oe),
                    ("$E", e),
                    ("$N", n.to_string()),
                ];
                for (a, r) in reps {
                    t = t.replace(a, &r);
                }
                b.push_str(&t);
            }
            _ => {}
        }
        let _ = writeln!(
            b,
            "static void show{n}(DBuf *o, {ct} x) {{ repr{n}(o, x); }}"
        );
        let _ = counted;
        self.bodies.push_str(&b);
    }
}

/// The helpers of `Map<K, V>`: an ordered B-tree (RFC 0010, Section 2.1) of at most
/// `DRC_BMAX` keys a node, split on the way down, and copied on write. `$K`, `$V` and the
/// `$KDUP(..)`-style forms are filled in per map type.
const MAP_C: &str = r#"static M$Nn *mnode$N(int leaf) { M$Nn *x = (M$Nn *)drc_box_alloc(sizeof(M$Nn)); x->n = 0; x->leaf = leaf; return x; }
static M$N *mnew$N(void) { M$N *m = (M$N *)drc_box_alloc(sizeof(M$N)); m->rc = 1; m->len = 0; m->root = 0; return m; }
static void mfreen$N(M$Nn *x) {
    for (int i = 0; i < x->n; i++) { $KDROP(x->k[i]) $VDROP(x->v[i]) }
    if (!x->leaf) for (int i = 0; i <= x->n; i++) mfreen$N(x->kid[i]);
    drc_box_release(x, sizeof(M$Nn));
}
static M$N *dup$N(M$N *x) { x->rc++; return x; }
static void drop$N(M$N *x) { if (!x || --x->rc != 0) return; if (x->root) mfreen$N(x->root); drc_box_release(x, sizeof(M$N)); }
static M$Nn *mcopyn$N(const M$Nn *x) {
    M$Nn *y = mnode$N(x->leaf);
    y->n = x->n;
    for (int i = 0; i < x->n; i++) { y->k[i] = $KDUP(x->k[i]); y->v[i] = $VDUP(x->v[i]); }
    if (!x->leaf) for (int i = 0; i <= x->n; i++) y->kid[i] = mcopyn$N(x->kid[i]);
    return y;
}
static void muniq$N(M$N **p) {
    if ((*p)->rc == 1) return;
    M$N *r = mnew$N();
    r->len = (*p)->len;
    r->root = (*p)->root ? mcopyn$N((*p)->root) : 0;
    (*p)->rc--;
    *p = r;
}
static $V *mfind$N(const M$N *m, $K k) {
    M$Nn *x = m->root;
    while (x) {
        int i = 0, c = 1;
        while (i < x->n && (c = $KCMP(k, x->k[i])) > 0) i++;
        if (i < x->n && c == 0) return &x->v[i];
        if (x->leaf) return 0;
        x = x->kid[i];
    }
    return 0;
}
static void msplit$N(M$Nn *x, int i) {
    M$Nn *y = x->kid[i];
    M$Nn *z = mnode$N(y->leaf);
    z->n = DRC_BT - 1;
    for (int j = 0; j < DRC_BT - 1; j++) { z->k[j] = y->k[j + DRC_BT]; z->v[j] = y->v[j + DRC_BT]; }
    if (!y->leaf) for (int j = 0; j < DRC_BT; j++) z->kid[j] = y->kid[j + DRC_BT];
    y->n = DRC_BT - 1;
    for (int j = x->n; j > i; j--) x->kid[j + 1] = x->kid[j];
    x->kid[i + 1] = z;
    for (int j = x->n - 1; j >= i; j--) { x->k[j + 1] = x->k[j]; x->v[j + 1] = x->v[j]; }
    x->k[i] = y->k[DRC_BT - 1];
    x->v[i] = y->v[DRC_BT - 1];
    x->n++;
}
/* The slot of the key `k` (borrowed), made with the zero value when it is new: one walk down,
 * which splits full nodes on the way (so a leaf always has room) and stops at the key if it is
 * there. 0.9.24 looked the key up first and then walked down again. */
static $V *mslot$N(M$N *m, $K k) {
    if (!m->root) m->root = mnode$N(1);
    if (m->root->n == DRC_BMAX) { M$Nn *s = mnode$N(0); s->kid[0] = m->root; m->root = s; msplit$N(s, 0); }
    M$Nn *x = m->root;
    for (;;) {
        int i = 0, c = 1;
        while (i < x->n && (c = $KCMP(k, x->k[i])) > 0) i++;
        if (i < x->n && c == 0) return &x->v[i];
        if (x->leaf) {
            for (int j = x->n; j > i; j--) { x->k[j] = x->k[j - 1]; x->v[j] = x->v[j - 1]; }
            x->k[i] = $KDUP(k);
            x->v[i] = $VZERO;
            x->n++;
            m->len++;
            return &x->v[i];
        }
        if (x->kid[i]->n == DRC_BMAX) {
            msplit$N(x, i);
            c = $KCMP(k, x->k[i]);
            if (c == 0) return &x->v[i];
            if (c > 0) i++;
        }
        x = x->kid[i];
    }
}
static void mwalk$N(const M$Nn *x, L$LKI *ks, L$LVI *vs) {
    for (int i = 0; i < x->n; i++) {
        if (!x->leaf) mwalk$N(x->kid[i], ks, vs);
        if (ks) ks->d[ks->len++] = $KDUP(x->k[i]);
        if (vs) vs->d[vs->len++] = $VDUP(x->v[i]);
    }
    if (!x->leaf) mwalk$N(x->kid[x->n], ks, vs);
}
static L$LKI *mkeys$N(const M$N *m) { L$LKI *r = lnew$LKI(m->len); if (m->root) mwalk$N(m->root, r, 0); return r; }
static L$LVI *mvals$N(const M$N *m) { L$LVI *r = lnew$LVI(m->len); if (m->root) mwalk$N(m->root, 0, r); return r; }
/* Removing a key: B-tree deletion (CLRS, Section 18.3), in O(log n). On the way down every node
 * but the root has at least DRC_BT keys, so a key leaves a leaf without the leaf underflowing.
 * (0.9.24 built the whole tree again without the key, O(n) for each removal.) */
static void mmerge$N(M$Nn *x, int i) {
    M$Nn *y = x->kid[i], *z = x->kid[i + 1];
    y->k[y->n] = x->k[i];
    y->v[y->n] = x->v[i];
    for (int j = 0; j < z->n; j++) { y->k[y->n + 1 + j] = z->k[j]; y->v[y->n + 1 + j] = z->v[j]; }
    if (!y->leaf) for (int j = 0; j <= z->n; j++) y->kid[y->n + 1 + j] = z->kid[j];
    y->n += z->n + 1;
    for (int j = i; j < x->n - 1; j++) { x->k[j] = x->k[j + 1]; x->v[j] = x->v[j + 1]; }
    for (int j = i + 1; j < x->n; j++) x->kid[j] = x->kid[j + 1];
    x->n--;
    drc_box_release(z, sizeof(M$Nn));
}
/* Gives the child `i` of `x` at least DRC_BT keys: a key from a sibling, or a merge with one. */
static void mfill$N(M$Nn *x, int i) {
    M$Nn *c = x->kid[i];
    if (i > 0 && x->kid[i - 1]->n >= DRC_BT) {
        M$Nn *l = x->kid[i - 1];
        for (int j = c->n; j > 0; j--) { c->k[j] = c->k[j - 1]; c->v[j] = c->v[j - 1]; }
        if (!c->leaf) for (int j = c->n + 1; j > 0; j--) c->kid[j] = c->kid[j - 1];
        c->k[0] = x->k[i - 1];
        c->v[0] = x->v[i - 1];
        if (!c->leaf) c->kid[0] = l->kid[l->n];
        x->k[i - 1] = l->k[l->n - 1];
        x->v[i - 1] = l->v[l->n - 1];
        l->n--;
        c->n++;
    } else if (i < x->n && x->kid[i + 1]->n >= DRC_BT) {
        M$Nn *r = x->kid[i + 1];
        c->k[c->n] = x->k[i];
        c->v[c->n] = x->v[i];
        if (!c->leaf) c->kid[c->n + 1] = r->kid[0];
        x->k[i] = r->k[0];
        x->v[i] = r->v[0];
        for (int j = 0; j < r->n - 1; j++) { r->k[j] = r->k[j + 1]; r->v[j] = r->v[j + 1]; }
        if (!r->leaf) for (int j = 0; j < r->n; j++) r->kid[j] = r->kid[j + 1];
        r->n--;
        c->n++;
    } else if (i < x->n) {
        mmerge$N(x, i);
    } else {
        mmerge$N(x, i - 1);
    }
}
/* Takes out the largest (`last`) or smallest entry of the subtree `x`, which has at least
 * DRC_BT keys. */
static void mtakeend$N(M$Nn *x, int last, $K *k, $V *v) {
    for (;;) {
        if (x->leaf) {
            if (last) { x->n--; *k = x->k[x->n]; *v = x->v[x->n]; return; }
            *k = x->k[0];
            *v = x->v[0];
            for (int j = 0; j < x->n - 1; j++) { x->k[j] = x->k[j + 1]; x->v[j] = x->v[j + 1]; }
            x->n--;
            return;
        }
        int i = last ? x->n : 0;
        if (x->kid[i]->n < DRC_BT) { mfill$N(x, i); continue; }
        x = x->kid[i];
    }
}
/* Takes the entry of `k` out of the subtree `x`, into `*ok` and `*ov`: 1 if it was there. */
static int mdel$N(M$Nn *x, $K k, $K *ok, $V *ov) {
    for (;;) {
        int i = 0, c = 1;
        while (i < x->n && (c = $KCMP(k, x->k[i])) > 0) i++;
        if (i < x->n && c == 0) {
            if (x->leaf) {
                *ok = x->k[i];
                *ov = x->v[i];
                for (int j = i; j < x->n - 1; j++) { x->k[j] = x->k[j + 1]; x->v[j] = x->v[j + 1]; }
                x->n--;
                return 1;
            }
            if (x->kid[i]->n >= DRC_BT || x->kid[i + 1]->n >= DRC_BT) {
                $K rk; $V rv;
                if (x->kid[i]->n >= DRC_BT) mtakeend$N(x->kid[i], 1, &rk, &rv);
                else mtakeend$N(x->kid[i + 1], 0, &rk, &rv);
                *ok = x->k[i];
                *ov = x->v[i];
                x->k[i] = rk;
                x->v[i] = rv;
                return 1;
            }
            mmerge$N(x, i);
            x = x->kid[i];
            continue;
        }
        if (x->leaf) return 0;
        if (x->kid[i]->n < DRC_BT) { mfill$N(x, i); continue; }
        x = x->kid[i];
    }
}
static $OV mrem$N(M$N **p, $K k) {
    $OV r = {0};
    if (!mfind$N(*p, k)) return r;
    muniq$N(p);
    M$N *m = *p;
    $K ok;
    if (mdel$N(m->root, k, &ok, &r.v)) {
        r.some = 1;
        $KDROP(ok)
        m->len--;
    }
    if (m->root->n == 0) {
        M$Nn *o = m->root;
        m->root = o->leaf ? 0 : o->kid[0];
        drc_box_release(o, sizeof(M$Nn));
    }
    return r;
}
static int eq$N(M$N *a, M$N *b) {
    if (a->len != b->len) return 0;
    L$LKI *ka = mkeys$N(a), *kb = mkeys$N(b);
    L$LVI *va = mvals$N(a), *vb = mvals$N(b);
    int r = eq$LKI(ka, kb) && eq$LVI(va, vb);
    drop$LKI(ka); drop$LKI(kb); drop$LVI(va); drop$LVI(vb);
    return r;
}
static int cmp$N(M$N *a, M$N *b) { (void)a; (void)b; return 0; }
static void mrepr$N(DBuf *o, const M$Nn *x, int *first) {
    for (int i = 0; i < x->n; i++) {
        if (!x->leaf) mrepr$N(o, x->kid[i], first);
        if (!*first) drc_buf_c(o, ", ");
        *first = 0;
        $KREPR(o, x->k[i]); drc_buf_c(o, ": "); $VREPR(o, x->v[i]);
    }
    if (!x->leaf) mrepr$N(o, x->kid[x->n], first);
}
static void repr$N(DBuf *o, M$N *x) { int first = 1; drc_buf_c(o, "{"); if (x->root) mrepr$N(o, x->root, &first); drc_buf_c(o, "}"); }
"#;

/// The helpers of `hashmap.HashMap<K, V>` (RFC 0013 stage 2), with the names and meaning of
/// `MAP_C`'s, so the code generator treats both maps alike: CPython's compact dict. The entries
/// sit in an array in insertion order (a removed one keeps its place with `h = -1` until the
/// array is next compacted); an index of a power-of-two size, at most half full, maps a hash to
/// an entry by linear probing, and a removal shifts the probe chain back (no index tombstones).
/// Every walk (`mkeys`, `mvals`, `repr`) follows the entries, so the hash is never visible.
const HMAP_C: &str = r#"static inline uint64_t mh$N($K k) { return $KHASH(k) >> 1; }
static M$N *mnew$N(void) { M$N *m = (M$N *)drc_box_alloc(sizeof(M$N)); m->rc = 1; m->len = 0; m->used = 0; m->cap = 0; m->mask = 0; m->ix = 0; m->e = 0; return m; }
static M$N *dup$N(M$N *x) { x->rc++; return x; }
static void drop$N(M$N *x) {
    if (!x || --x->rc != 0) return;
    for (int64_t i = 0; i < x->used; i++) if (x->e[i].h >= 0) { $KDROP(x->e[i].k) $VDROP(x->e[i].v) }
    free(x->e);
    free(x->ix);
    drc_box_release(x, sizeof(M$N));
}
/* The index of `size` places (a power of two) for the entries, which have no holes. */
static void mindex$N(M$N *m, int64_t size) {
    free(m->ix);
    m->ix = (int32_t *)drc_realloc_raw(NULL, sizeof(int32_t) * (size_t)size);
    memset(m->ix, 0xff, sizeof(int32_t) * (size_t)size);
    m->mask = (uint64_t)size - 1;
    for (int64_t i = 0; i < m->used; i++) {
        uint64_t j = (uint64_t)m->e[i].h & m->mask;
        while (m->ix[j] >= 0) j = (j + 1) & m->mask;
        m->ix[j] = (int32_t)i;
    }
}
/* Room for one more entry: holes closed up, and the array doubled unless that freed half of it. */
static void mgrow$N(M$N *m) {
    if (m->len < m->used) {
        int64_t j = 0;
        for (int64_t i = 0; i < m->used; i++) if (m->e[i].h >= 0) m->e[j++] = m->e[i];
        m->used = j;
    }
    int64_t cap = m->cap;
    if (cap == 0) cap = 8;
    else if (m->used > cap / 2) cap *= 2;
    if (cap > INT32_MAX) drc_oom();
    if (cap != m->cap) {
        m->e = (M$Nn *)drc_realloc_raw(m->e, sizeof(M$Nn) * (size_t)cap);
        m->cap = cap;
    }
    mindex$N(m, cap * 2);
}
/* The place in the index of the key `k` (hash `h`), or -1; `*free_` gets the empty place where
 * the probe stopped. */
static inline int64_t mpos$N(const M$N *m, $K k, uint64_t h, uint64_t *free_) {
    if (!m->ix) return -1;
    uint64_t j = h & m->mask;
    for (;;) {
        int32_t i = m->ix[j];
        if (i < 0) { *free_ = j; return -1; }
        if ((uint64_t)m->e[i].h == h && $KEQ(m->e[i].k, k)) return (int64_t)j;
        j = (j + 1) & m->mask;
    }
}
static $V *mfind$N(const M$N *m, $K k) {
    uint64_t f;
    int64_t j = mpos$N(m, k, mh$N(k), &f);
    return j < 0 ? 0 : &m->e[m->ix[j]].v;
}
/* The slot of the key `k` (borrowed), made with the zero value at the end when it is new. */
static $V *mslot$N(M$N *m, $K k) {
    uint64_t h = mh$N(k), f = 0;
    int64_t j = mpos$N(m, k, h, &f);
    if (j >= 0) return &m->e[m->ix[j]].v;
    if (m->used == m->cap) {
        mgrow$N(m);
        f = h & m->mask;
        while (m->ix[f] >= 0) f = (f + 1) & m->mask;
    }
    int64_t i = m->used++;
    m->ix[f] = (int32_t)i;
    m->e[i].h = (int64_t)h;
    m->e[i].k = $KDUP(k);
    m->e[i].v = $VZERO;
    m->len++;
    return &m->e[i].v;
}
static void muniq$N(M$N **p) {
    if ((*p)->rc == 1) return;
    M$N *a = *p, *r = mnew$N();
    if (a->len) {
        int64_t cap = 8;
        while (cap < a->len + 1) cap *= 2;
        r->e = (M$Nn *)drc_realloc_raw(NULL, sizeof(M$Nn) * (size_t)cap);
        r->cap = cap;
        for (int64_t i = 0; i < a->used; i++) {
            if (a->e[i].h < 0) continue;
            M$Nn *d = &r->e[r->used++];
            d->h = a->e[i].h;
            d->k = $KDUP(a->e[i].k);
            d->v = $VDUP(a->e[i].v);
        }
        r->len = r->used;
        mindex$N(r, cap * 2);
    }
    a->rc--;
    *p = r;
}
static L$LKI *mkeys$N(const M$N *m) {
    L$LKI *r = lnew$LKI(m->len);
    for (int64_t i = 0; i < m->used; i++) if (m->e[i].h >= 0) r->d[r->len++] = $KDUP(m->e[i].k);
    return r;
}
static L$LVI *mvals$N(const M$N *m) {
    L$LVI *r = lnew$LVI(m->len);
    for (int64_t i = 0; i < m->used; i++) if (m->e[i].h >= 0) r->d[r->len++] = $VDUP(m->e[i].v);
    return r;
}
static $OV mrem$N(M$N **p, $K k) {
    $OV r = {0};
    uint64_t h = mh$N(k), f;
    if (mpos$N(*p, k, h, &f) < 0) return r;
    muniq$N(p);
    M$N *m = *p;
    uint64_t hole = (uint64_t)mpos$N(m, k, h, &f);
    int32_t i = m->ix[hole];
    r.some = 1;
    r.v = m->e[i].v;
    $KDROP(m->e[i].k)
    m->e[i].h = -1;
    m->len--;
    /* Backward-shift deletion: each entry after the hole in its probe chain moves into the hole
     * if the hole lies between its home place and where it is. */
    for (uint64_t x = (hole + 1) & m->mask; m->ix[x] >= 0; x = (x + 1) & m->mask) {
        uint64_t home = (uint64_t)m->e[m->ix[x]].h & m->mask;
        if (((x - home) & m->mask) >= ((x - hole) & m->mask)) {
            m->ix[hole] = m->ix[x];
            hole = x;
        }
    }
    m->ix[hole] = -1;
    while (m->used > 0 && m->e[m->used - 1].h < 0) m->used--;
    return r;
}
/* Equal when they hold the same entries, in any order. */
static int eq$N(M$N *a, M$N *b) {
    if (a->len != b->len) return 0;
    for (int64_t i = 0; i < a->used; i++) {
        if (a->e[i].h < 0) continue;
        $V *v = mfind$N(b, a->e[i].k);
        if (!v || !$VEQ(*v, a->e[i].v)) return 0;
    }
    return 1;
}
static int cmp$N(M$N *a, M$N *b) { (void)a; (void)b; return 0; }
static void repr$N(DBuf *o, M$N *x) {
    int first = 1;
    drc_buf_c(o, "{");
    for (int64_t i = 0; i < x->used; i++) {
        if (x->e[i].h < 0) continue;
        if (!first) drc_buf_c(o, ", ");
        first = 0;
        $KREPR(o, x->e[i].k); drc_buf_c(o, ": "); $VREPR(o, x->e[i].v);
    }
    drc_buf_c(o, "}");
}
"#;

/// The helpers of `Heap<T>`: the binary min-heap of the VM (`HeapItems`), push and pop
/// sifting the same way, so equal items come out in the same order.
const HEAP_C: &str = r#"static H$N *hnew$N(void) { return (H$N *)(void *)drc_list_new(0, sizeof($E)); }
static H$N *dup$N(H$N *x) { x->rc++; return x; }
static void drop$N(H$N *x) {
    if (!x || --x->rc != 0) return;
    for (int64_t i = 0; i < x->len; i++) { $EDROP(x->d[i]) }
    drc_list_free((DList *)(void *)x);
}
static void huniq$N(H$N **p) {
    if ((*p)->rc == 1) return;
    H$N *a = *p;
    H$N *r = (H$N *)(void *)drc_list_new(a->len, sizeof($E));
    for (int64_t i = 0; i < a->len; i++) r->d[r->len++] = $EDUP(a->d[i]);
    a->rc--;
    *p = r;
}
static void hpush$N(H$N **p, $E v) {
    huniq$N(p);
    H$N *h = *p;
    if (h->len == h->cap) drc_list_grow((DList *)(void *)h, h->len + 1, sizeof($E));
    h->d[h->len++] = v;
    int64_t i = h->len - 1;
    while (i > 0) {
        int64_t q = (i - 1) / 2;
        if (!($ECMP(h->d[i], h->d[q]) < 0)) break;
        $E t = h->d[i]; h->d[i] = h->d[q]; h->d[q] = t;
        i = q;
    }
}
static $OE hpop$N(H$N **p) {
    $OE r = {0};
    if ((*p)->len == 0) return r;
    huniq$N(p);
    H$N *h = *p;
    r.some = 1;
    r.v = h->d[0];
    h->d[0] = h->d[h->len - 1];
    h->len--;
    int64_t n = h->len, i = 0;
    for (;;) {
        int64_t l = 2 * i + 1, rr = 2 * i + 2, m = i;
        if (l < n && $ECMP(h->d[l], h->d[m]) < 0) m = l;
        if (rr < n && $ECMP(h->d[rr], h->d[m]) < 0) m = rr;
        if (m == i) break;
        $E t = h->d[i]; h->d[i] = h->d[m]; h->d[m] = t;
        i = m;
    }
    return r;
}
static $OE hpeek$N(H$N *h) { $OE r = {0}; if (h->len) { r.some = 1; r.v = $EDUP(h->d[0]); } return r; }
static L$LI *hsorted$N(H$N *h) { L$LI *r = lslice$LI((L$LI *)(void *)h, 0, h->len); asort$LI(r->d, r->len); return r; }
static int eq$N(H$N *a, H$N *b) {
    L$LI *x = hsorted$N(a), *y = hsorted$N(b);
    int r = eq$LI(x, y);
    drop$LI(x); drop$LI(y);
    return r;
}
static int cmp$N(H$N *a, H$N *b) { (void)a; (void)b; return 0; }
static void repr$N(DBuf *o, H$N *x) { L$LI *s = hsorted$N(x); drc_buf_c(o, "Heap("); repr$LI(o, s); drc_buf_c(o, ")"); drop$LI(s); }
"#;
