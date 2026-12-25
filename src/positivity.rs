//! Strict positivity of record and enum types (E107; proofs/FINDINGS.md F-11, option 1,
//! approved by Hardik on December 24, 2026; docs/reference/types.md [types.positive]).
//!
//! A record or enum type may not occur inside a function **argument** within its own
//! definition: `type Loop { f: Fn(Loop) -> Bool }` lets `spin(x) = (x.f)(x)` loop forever
//! with no recursive call, so no `Div` would be inferred. "Its own definition" covers every
//! type of its recursion cycle (the strongly connected components of the graph of type
//! references), and a generic type passes the position on: `Wrap<Loop>` puts `Loop` in a
//! function argument when `type Wrap<T>` puts its `T` in one (each generic parameter's
//! polarity is computed to a fixpoint). Built-in containers (`List`, `Option`, `Map`, tuples
//! and the rest) are covariant and keep the position. Return positions are allowed, and so is
//! ordinary recursion; a type inside a function argument of a function argument (non-strictly
//! positive) is rejected too, for the simplest proof.
//!
//! The check runs on the whole program, after modules are merged, so types imported across
//! modules and from `std` are part of the graph.

use std::collections::{HashMap, VecDeque};

use crate::ast::{Program, Span, TypeRef};
use crate::diag::Diag;

/// The built-in type names: they pass their arguments' positions through unchanged.
/// `hashmap.HashMap` is one too (RFC 0013 stage 2): `std.hashmap` declares it as a record with
/// no fields, which would otherwise drop its arguments' positions.
const BUILTIN: &[&str] = &[
    "Int",
    "Float",
    "Bool",
    "Str",
    "Unit",
    "BigInt",
    "Bytes",
    "List",
    "Heap",
    "Set",
    "Option",
    "Result",
    "Map",
    "Tuple",
    crate::types::HASHMAP,
];

/// One field of a record, or one variant of an enum, with its written types.
struct Part<'p> {
    /// The field's or the variant's name.
    name: &'p str,
    /// True for an enum variant.
    variant: bool,
    types: Vec<&'p TypeRef>,
}

impl Part<'_> {
    /// As written: `f: Fn(Loop) -> Bool`, or `F(Fn(E) -> Bool)`.
    fn shown(&self) -> String {
        let types: Vec<String> = self.types.iter().map(|t| show(t)).collect();
        if self.variant {
            format!("{}({})", self.name, types.join(", "))
        } else {
            format!("{}: {}", self.name, types.join(", "))
        }
    }
}

/// A written type, as `TypeRef`'s `Display` shows it, but with tuples as `(A, B)`.
fn show(t: &TypeRef) -> String {
    let all = |ts: &[TypeRef]| ts.iter().map(show).collect::<Vec<_>>().join(", ");
    if t.is_fn() {
        let (ret, params) = t.args.split_last().unwrap();
        let mut s = format!("Fn({}) -> {}", all(params), show(ret));
        if !t.uses.is_empty() {
            s.push_str(&format!(" uses {}", t.uses.join(", ")));
        }
        s
    } else if t.name == "Tuple" {
        format!("({})", all(&t.args))
    } else if t.args.is_empty() {
        t.name.clone()
    } else {
        format!("{}<{}>", t.name, all(&t.args))
    }
}

struct Decl<'p> {
    name: &'p str,
    params: Vec<&'p str>,
    parts: Vec<Part<'p>>,
}

/// Something a walk over a written type meets.
enum Occ<'p> {
    /// The declaration's type parameter number `i`.
    Param(usize),
    /// A record or enum of the program, by index, where it is written.
    User(usize, &'p TypeRef),
}

/// Where an occurrence is: inside a function argument or not, and if it is there only
/// because a generic type puts its parameter in one, which type and parameter.
#[derive(Clone, Copy)]
struct Pos {
    neg: bool,
    via: Option<(usize, usize)>,
}

struct Graph<'p> {
    decls: Vec<Decl<'p>>,
    index: HashMap<&'p str, usize>,
    /// For each generic type, whether each of its parameters occurs inside a function
    /// argument (directly or through another generic type).
    bad: Vec<Vec<bool>>,
}

impl<'p> Graph<'p> {
    fn new(prog: &'p Program) -> Self {
        let mut decls = vec![];
        for d in &prog.types {
            decls.push(Decl {
                name: &d.name,
                params: d.type_params.iter().map(|p| p.name.as_str()).collect(),
                parts: d
                    .fields
                    .iter()
                    .map(|(n, t)| Part {
                        name: n,
                        variant: false,
                        types: vec![t],
                    })
                    .collect(),
            });
        }
        for e in &prog.enums {
            decls.push(Decl {
                name: &e.name,
                params: e.type_params.iter().map(|p| p.name.as_str()).collect(),
                parts: e
                    .variants
                    .iter()
                    .map(|v| Part {
                        name: &v.name,
                        variant: true,
                        types: v.fields.iter().collect(),
                    })
                    .collect(),
            });
        }
        let mut index = HashMap::new();
        for (i, d) in decls.iter().enumerate() {
            // A name declared twice is E011; the first declaration stands for it here.
            index.entry(d.name).or_insert(i);
        }
        let bad = decls.iter().map(|d| vec![false; d.params.len()]).collect();
        Graph { decls, index, bad }
    }

    /// Calls `out` for every type parameter and user type that `t`, written in the
    /// declaration `d`, mentions, with its position.
    fn walk(&self, d: usize, t: &'p TypeRef, pos: Pos, out: &mut impl FnMut(Occ<'p>, Pos)) {
        if t.is_fn() {
            let (ret, params) = t.args.split_last().unwrap();
            for p in params {
                self.walk(
                    d,
                    p,
                    Pos {
                        neg: true,
                        via: if pos.neg { pos.via } else { None },
                    },
                    out,
                );
            }
            self.walk(d, ret, pos, out);
            return;
        }
        let name = t.name.as_str();
        if t.args.is_empty()
            && let Some(i) = self.decls[d].params.iter().position(|p| *p == name)
        {
            out(Occ::Param(i), pos);
            return;
        }
        if BUILTIN.contains(&name) {
            for a in &t.args {
                self.walk(d, a, pos, out);
            }
            return;
        }
        match self.index.get(name) {
            Some(&k) => {
                out(Occ::User(k, t), pos);
                for (j, a) in t.args.iter().enumerate() {
                    let inner = if !pos.neg && self.bad[k].get(j).copied().unwrap_or(false) {
                        Pos {
                            neg: true,
                            via: Some((k, j)),
                        }
                    } else {
                        pos
                    };
                    self.walk(d, a, inner, out);
                }
            }
            // An unknown type is E005, reported elsewhere; its arguments keep the position.
            None => {
                for a in &t.args {
                    self.walk(d, a, pos, out);
                }
            }
        }
    }

    fn each(&self, d: usize, mut out: impl FnMut(usize, Occ<'p>, Pos)) {
        let top = Pos {
            neg: false,
            via: None,
        };
        for (pi, part) in self.decls[d].parts.iter().enumerate() {
            for t in &part.types {
                self.walk(d, t, top, &mut |o, p| out(pi, o, p));
            }
        }
    }

    /// Each generic parameter's polarity, to a fixpoint: a parameter is bad when it occurs
    /// inside a function argument, or in a bad parameter of another generic type.
    fn polarities(&mut self) {
        loop {
            let mut found = vec![];
            for d in 0..self.decls.len() {
                self.each(d, |_, o, p| {
                    if let Occ::Param(i) = o
                        && p.neg
                    {
                        found.push((d, i));
                    }
                });
            }
            let mut changed = false;
            for (d, i) in found {
                if !self.bad[d][i] {
                    self.bad[d][i] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// The types each declaration mentions, in any position.
    fn edges(&self) -> Vec<Vec<usize>> {
        (0..self.decls.len())
            .map(|d| {
                let mut to = vec![];
                self.each(d, |_, o, _| {
                    if let Occ::User(k, _) = o
                        && !to.contains(&k)
                    {
                        to.push(k);
                    }
                });
                to
            })
            .collect()
    }
}

/// The strongly connected components, as a component number for each node (Tarjan's
/// algorithm, without recursion).
fn components(edges: &[Vec<usize>]) -> Vec<usize> {
    let n = edges.len();
    let mut index = vec![usize::MAX; n];
    let mut low = vec![0; n];
    let mut on = vec![false; n];
    let mut comp = vec![usize::MAX; n];
    let mut stack = vec![];
    let mut next = 0;
    let mut ncomp = 0;
    for root in 0..n {
        if index[root] != usize::MAX {
            continue;
        }
        // (node, next edge to look at)
        let mut work = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on[root] = true;
        while let Some(top) = work.last_mut() {
            let (v, e) = *top;
            if e < edges[v].len() {
                let w = edges[v][e];
                top.1 += 1;
                if index[w] == usize::MAX {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on[w] = true;
                    work.push((w, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            work.pop();
            if let Some(&(u, _)) = work.last() {
                low[u] = low[u].min(low[v]);
            }
            if low[v] == index[v] {
                while let Some(w) = stack.pop() {
                    on[w] = false;
                    comp[w] = ncomp;
                    if w == v {
                        break;
                    }
                }
                ncomp += 1;
            }
        }
    }
    comp
}

/// The shortest chain of types from `from` to `to` inside one component, both included.
fn chain(edges: &[Vec<usize>], comp: &[usize], from: usize, to: usize) -> Vec<usize> {
    let mut prev: HashMap<usize, usize> = HashMap::new();
    let mut queue = VecDeque::from([from]);
    prev.insert(from, from);
    while let Some(v) = queue.pop_front() {
        if v == to {
            break;
        }
        for &w in &edges[v] {
            if comp[w] == comp[from] && !prev.contains_key(&w) {
                prev.insert(w, v);
                queue.push_back(w);
            }
        }
    }
    let mut path = vec![to];
    let mut v = to;
    while v != from {
        match prev.get(&v) {
            Some(&p) => v = p,
            None => break,
        }
        path.push(v);
    }
    path.reverse();
    path
}

/// E107 for every field or variant through which a type occurs inside a function argument
/// within its own definition.
pub fn check(prog: &Program) -> Vec<Diag> {
    let mut g = Graph::new(prog);
    if g.decls.is_empty() {
        return vec![];
    }
    g.polarities();
    let edges = g.edges();
    let comp = components(&edges);
    let mut diags = vec![];
    for d in 0..g.decls.len() {
        let mut hits: Vec<(usize, usize, Span, Pos)> = vec![];
        g.each(d, |pi, o, p| {
            if let Occ::User(k, t) = o
                && p.neg
                && comp[k] == comp[d]
                && !hits.iter().any(|h| h.0 == pi)
            {
                hits.push((pi, k, t.at, p));
            }
        });
        for hit in hits {
            diags.push(e107(&g, &edges, &comp, d, hit));
        }
    }
    diags
}

/// The diagnostic for `hit`: the part, the type met, where, and its position.
fn e107(
    g: &Graph,
    edges: &[Vec<usize>],
    comp: &[usize],
    d: usize,
    (pi, k, at, pos): (usize, usize, Span, Pos),
) -> Diag {
    let me = g.decls[d].name;
    let part = &g.decls[d].parts[pi];
    let mut how = vec![];
    if let Some((w, j)) = pos.via {
        let wd = &g.decls[w];
        how.push(format!(
            "and `{}` puts its parameter `{}` inside a function argument",
            wd.name, wd.params[j]
        ));
    }
    if k != d {
        let path = chain(edges, comp, k, d);
        let mut text = String::from("and ");
        for (i, pair) in path.windows(2).enumerate() {
            if i == 0 {
                text.push_str(&format!(
                    "`{}` holds `{}`",
                    g.decls[pair[0]].name, g.decls[pair[1]].name
                ));
            } else {
                text.push_str(&format!(", which holds `{}`", g.decls[pair[1]].name));
            }
        }
        how.push(text);
    }
    let extra = if how.is_empty() {
        String::new()
    } else {
        format!(", {}", how.join(", "))
    };
    let through = if part.variant {
        format!("the payload of `{}`", part.name)
    } else {
        format!("`{}`", part.name)
    };
    Diag::error(
        "E107",
        format!(
            "`{me}` refers to itself inside a function argument (`{}`{extra}), so a call through {through} could loop forever without `Div`",
            part.shown()
        ),
        at,
    )
    .with_note(format!(
        "a record or enum type may not occur inside a function argument within its own definition (strict positivity): a function held in a value of type `{me}` can be given that same value, or one that holds it, and so loop forever with no recursive call, which no `Div` marks; returning a `{me}` from a function is allowed"
    ))
    .with_fix(format!(
        "pass an id or a smaller type instead of `{me}`, or make it a generic parameter"
    ))
}
