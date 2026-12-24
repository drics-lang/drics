//! W008: a change to a copy that nothing reads afterwards.
//!
//! Drics values are copies (value semantics), so in
//!
//! ```drics
//! let mut t = out[0]
//! t.status = "closed"
//! out
//! ```
//!
//! the change to `t` is lost: `out[0]` still holds the old record. Code written with
//! Python's or JavaScript's reference semantics in mind does exactly this. The check is
//! a backward liveness analysis over each body: a change to a `let mut` variable that
//! was copied from another variable, field or element (the
//! whole variable, a field or an element, or a changing method such as `.push()` used
//! as a statement) is reported when no path from it reads the variable again before the
//! function returns or the variable goes out of scope. Loops are iterated to a fixed
//! point, so a change read by a later iteration is not reported; returning the
//! variable, or capturing it in a function literal, reads it.

use std::collections::{BTreeSet, HashMap};

use crate::ast::*;
use crate::builtins::MUTATING_METHODS;
use crate::diag::{Diag, Edit};

type Live = BTreeSet<String>;

/// A change that no path reads.
struct Lost {
    var: String,
    /// The statement that makes the change, and where it ends.
    at: Span,
    end: Span,
}

/// Where a `let mut` variable came from: `let mut t = <expr>`.
#[derive(Clone)]
struct Binding {
    mutable: bool,
    value: Option<Expr>,
}

#[derive(Default)]
struct Walk {
    lost: Vec<Lost>,
    /// The loop exits and heads, innermost last: what is live at `break` and `continue`.
    loops: Vec<(Live, Live)>,
    /// Report what is lost (false while a loop is iterated to its fixed point).
    emit: bool,
    /// Function literals found in the body, analysed separately.
    lambdas: Vec<std::sync::Arc<Lambda>>,
    /// While `emit` is off: what is live before a loop (by the statement's address), given
    /// what is live after it. Without it, a loop iterated to its fixed point iterated each
    /// loop inside it again at every round, which is exponential in the nesting (0.9.14:
    /// 16 nested `while` loops took 0.08 s, 30 never finished).
    memo: HashMap<(usize, Live), Live>,
}

fn pat_names(p: &Pat, out: &mut Vec<String>) {
    match p {
        Pat::Bind(n) => out.push(n.clone()),
        Pat::Ok(x) | Pat::Err(x) | Pat::Some(x) => pat_names(x, out),
        Pat::Variant(_, ps, _) | Pat::Tuple(ps, _) | Pat::Or(ps, _) => {
            ps.iter().for_each(|q| pat_names(q, out))
        }
        _ => {}
    }
}

/// Live before a scope that binds `names`, given `inner` live inside it and `out` live
/// after it: the names are new bindings, so inside they are not the outer ones.
fn unbind(mut inner: Live, names: &[String], out: &Live) -> Live {
    for n in names {
        inner.remove(n);
        if out.contains(n) {
            inner.insert(n.clone());
        }
    }
    inner
}

/// The variable a place such as `t`, `t.status` or `t.items[0]` belongs to.
fn root_of(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Var(n) => Some(n),
        ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } => root_of(recv),
        _ => None,
    }
}

impl Walk {
    fn block(&mut self, b: &Block, out: &Live) -> Live {
        // Names this block binds: after the block, a name means the outer variable.
        let mut lets: Vec<String> = vec![];
        for s in b {
            match s {
                Stmt::Let { name, .. } => lets.push(name.clone()),
                Stmt::LetPat { pat, .. } => pat_names(pat, &mut lets),
                _ => {}
            }
        }
        let mut live = out.clone();
        for n in &lets {
            live.remove(n);
        }
        for (i, s) in b.iter().enumerate().rev() {
            live = self.stmt(s, live);
            // Before the first `let name` of this block, `name` is the outer variable.
            let mut names = vec![];
            match s {
                Stmt::Let { name, .. } => names.push(name.clone()),
                Stmt::LetPat { pat, .. } => pat_names(pat, &mut names),
                _ => {}
            }
            for n in names {
                let earlier = b[..i].iter().any(|t| match t {
                    Stmt::Let { name, .. } => *name == n,
                    Stmt::LetPat { pat, .. } => {
                        let mut ns = vec![];
                        pat_names(pat, &mut ns);
                        ns.contains(&n)
                    }
                    _ => false,
                });
                if !earlier && out.contains(&n) {
                    live.insert(n);
                }
            }
        }
        live
    }

    /// Live before `s`, given `live` after it.
    fn stmt(&mut self, s: &Stmt, mut live: Live) -> Live {
        match s {
            Stmt::Let { name, value, .. } => {
                live.remove(name);
                self.expr(value, live)
            }
            Stmt::LetPat { pat, value, .. } => {
                let mut names = vec![];
                pat_names(pat, &mut names);
                for n in &names {
                    live.remove(n);
                }
                self.expr(value, live)
            }
            Stmt::Assign { target, value, at } => {
                let root = root_of(target).map(str::to_string);
                if let Some(r) = &root
                    && !live.contains(r)
                {
                    self.lose(r, *at, value.end);
                }
                if matches!(target.kind, ExprKind::Var(_))
                    && let Some(r) = &root
                {
                    live.remove(r);
                }
                // The indexes in the place are read.
                let mut cur = target;
                while let ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } = &cur.kind {
                    if let ExprKind::Index { index, .. } = &cur.kind {
                        live = self.expr(index, live);
                    }
                    cur = recv;
                }
                self.expr(value, live)
            }
            Stmt::Return { value, .. } => match value {
                Some(v) => self.expr(v, Live::new()),
                None => Live::new(),
            },
            Stmt::Break { .. } => self.loops.last().map(|l| l.0.clone()).unwrap_or_default(),
            Stmt::Continue { .. } => self.loops.last().map(|l| l.1.clone()).unwrap_or_default(),
            Stmt::While { .. } | Stmt::For { .. } if !self.emit => {
                let key = (std::ptr::from_ref(s) as usize, live);
                if let Some(l) = self.memo.get(&key) {
                    return l.clone();
                }
                let l = self.looping(s, key.1.clone());
                self.memo.insert(key, l.clone());
                l
            }
            Stmt::While { .. } | Stmt::For { .. } => self.looping(s, live),
            Stmt::Expect { expr, .. } => self.expr(expr, live),
            Stmt::Expr(e) | Stmt::Discard(e) => {
                // `t.push(x)` on its own changes `t`, and nothing else.
                if let ExprKind::Method {
                    recv, name, args, ..
                } = &e.kind
                    && MUTATING_METHODS.contains(&name.as_str())
                    && let Some(r) = root_of(recv)
                    && !live.contains(r)
                {
                    self.lose(r, e.at, e.end);
                    let mut l = live;
                    for a in args.iter().rev() {
                        l = self.expr(a, l);
                    }
                    return l;
                }
                self.expr(e, live)
            }
        }
    }

    /// Live before the loop `s`, given `live` after it.
    fn looping(&mut self, s: &Stmt, live: Live) -> Live {
        match s {
            Stmt::While { cond, body } => self.looped(&live, |w, head| {
                let after_body = w.block(body, head);
                // The condition runs before each iteration and before leaving.
                let mut h = head.clone();
                h.extend(after_body);
                w.expr(cond, h)
            }),
            Stmt::For {
                var, iter, body, ..
            } => {
                let names = vec![var.clone()];
                let head = self.looped(&live, |w, head| {
                    let inner = w.block(body, head);
                    let mut h = head.clone();
                    h.extend(unbind(inner, &names, head));
                    h
                });
                self.expr(iter, head)
            }
            _ => live,
        }
    }

    fn lose(&mut self, var: &str, at: Span, end: Span) {
        if self.emit {
            self.lost.push(Lost {
                var: var.to_string(),
                at,
                end,
            });
        }
    }

    /// Iterates a loop to its fixed point. `step(head)` gives what is live at the head
    /// of the loop, given a guess for it; the guess starts as what is live after.
    fn looped(&mut self, after: &Live, mut step: impl FnMut(&mut Self, &Live) -> Live) -> Live {
        let emit = self.emit;
        self.emit = false;
        let mut head = after.clone();
        for _ in 0..50 {
            self.loops.push((after.clone(), head.clone()));
            let next = step(self, &head);
            self.loops.pop();
            let mut merged = head.clone();
            merged.extend(next);
            if merged == head {
                break;
            }
            head = merged;
        }
        self.emit = emit;
        self.loops.push((after.clone(), head.clone()));
        let fin = step(self, &head);
        self.loops.pop();
        let mut out = head;
        out.extend(fin);
        out
    }

    /// Live before `e`, given `live` after it. Sub-expressions run left to right.
    fn expr(&mut self, e: &Expr, live: Live) -> Live {
        match &e.kind {
            ExprKind::Var(n) => {
                let mut l = live;
                l.insert(n.clone());
                l
            }
            ExprKind::If { cond, then, els } => {
                let mut l = self.block(then, &live);
                match els {
                    Some(b) => l.extend(self.block(b, &live)),
                    None => l.extend(live),
                }
                self.expr(cond, l)
            }
            ExprKind::Match { scrut, arms } => {
                let mut l = Live::new();
                for a in arms {
                    let mut names = vec![];
                    pat_names(&a.pat, &mut names);
                    let inner = self.expr(&a.body, live.clone());
                    l.extend(unbind(inner, &names, &live));
                }
                self.expr(scrut, l)
            }
            ExprKind::Block(b) => self.block(b, &live),
            ExprKind::Lambda(lam) => {
                // A literal captures, so reads, every variable it names.
                if self.emit {
                    self.lambdas.push(lam.clone());
                }
                let mut names = BTreeSet::new();
                crate::sandbox::walk_children(e, &mut |c| names_in(c, &mut names));
                let mut l = live;
                let params: Vec<&str> = lam.params.iter().map(|p| p.name.as_str()).collect();
                l.extend(names.into_iter().filter(|n| !params.contains(&n.as_str())));
                l
            }
            _ => {
                let mut kids: Vec<&Expr> = vec![];
                crate::sandbox::walk_children(e, &mut |c| kids.push(c));
                let mut l = live;
                for k in kids.into_iter().rev() {
                    l = self.expr(k, l);
                }
                l
            }
        }
    }
}

/// Every variable name used in `e`.
fn names_in(e: &Expr, out: &mut BTreeSet<String>) {
    if let ExprKind::Var(n) = &e.kind {
        out.insert(n.clone());
    }
    crate::sandbox::walk_children(e, &mut |c| names_in(c, out));
}

/// The `let` bindings of a body, by name (the last one wins: good enough for fixes).
fn bindings(b: &Block, out: &mut HashMap<String, Binding>) {
    fn expr(e: &Expr, out: &mut HashMap<String, Binding>) {
        match &e.kind {
            ExprKind::Lambda(_) => {}
            // `walk_children` of an `if` also gives the expressions of its blocks, which
            // `bindings` walks already: walking both doubled the work at each level, so
            // nested `if ... else` took time exponential in the depth (0.9.14, the ICE
            // clock: 28 levels over 30 s).
            ExprKind::If { cond, then, els } => {
                expr(cond, out);
                bindings(then, out);
                if let Some(b) = els {
                    bindings(b, out);
                }
            }
            ExprKind::Block(b) => bindings(b, out),
            _ => crate::sandbox::walk_children(e, &mut |c| expr(c, out)),
        }
    }
    for s in b {
        match s {
            Stmt::Let {
                name,
                mutable,
                value,
                ..
            } => {
                out.insert(
                    name.clone(),
                    Binding {
                        mutable: *mutable,
                        value: Some(value.clone()),
                    },
                );
                expr(value, out);
            }
            Stmt::While { body, cond } => {
                expr(cond, out);
                bindings(body, out);
            }
            Stmt::For { body, iter, .. } => {
                expr(iter, out);
                bindings(body, out);
            }
            Stmt::Assign { value, .. } | Stmt::Expect { expr: value, .. } => expr(value, out),
            Stmt::LetPat { value, .. } => expr(value, out),
            Stmt::Expr(e) | Stmt::Discard(e) => expr(e, out),
            Stmt::Return { value: Some(v), .. } => expr(v, out),
            _ => {}
        }
    }
}

/// Every variable assigned in a body, as a whole or in part.
fn assigned(b: &Block, out: &mut BTreeSet<String>) {
    fn expr(e: &Expr, out: &mut BTreeSet<String>) {
        // A block's statements, and an `if`'s, are walked once, by `assigned`: also
        // walking them as `walk_children` gives them doubled the work at each level.
        if let ExprKind::Block(b) = &e.kind {
            assigned(b, out);
            return;
        }
        if let ExprKind::If { cond, then, els } = &e.kind {
            expr(cond, out);
            assigned(then, out);
            if let Some(b) = els {
                assigned(b, out);
            }
            return;
        }
        if let ExprKind::Method { recv, name, .. } = &e.kind
            && MUTATING_METHODS.contains(&name.as_str())
            && let Some(r) = root_of(recv)
        {
            out.insert(r.to_string());
        }
        crate::sandbox::walk_children(e, &mut |c| expr(c, out));
    }
    for s in b {
        match s {
            Stmt::Assign { target, value, .. } => {
                if let Some(r) = root_of(target) {
                    out.insert(r.to_string());
                }
                expr(value, out);
            }
            Stmt::While { body, cond } => {
                expr(cond, out);
                assigned(body, out);
            }
            Stmt::For { body, iter, .. } => {
                expr(iter, out);
                assigned(body, out);
            }
            Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => expr(value, out),
            Stmt::Expect { expr: e, .. } | Stmt::Expr(e) | Stmt::Discard(e) => expr(e, out),
            Stmt::Return { value: Some(v), .. } => expr(v, out),
            _ => {}
        }
    }
}

/// A place that can be written back to with no effects and no surprises: a variable,
/// then fields and indexes that are variables or literals.
fn simple_place(e: &Expr, src: &str) -> Option<(String, Vec<String>)> {
    let mut vars = vec![];
    fn walk(e: &Expr, vars: &mut Vec<String>) -> bool {
        match &e.kind {
            ExprKind::Var(n) => {
                vars.push(n.clone());
                true
            }
            ExprKind::Field { recv, .. } => walk(recv, vars),
            ExprKind::Index { recv, index } => {
                let ok = match &index.kind {
                    ExprKind::Int(_) => true,
                    ExprKind::Str(p) => matches!(p.as_slice(), [StrPiece::Lit(_)] | []),
                    ExprKind::Var(n) => {
                        vars.push(n.clone());
                        true
                    }
                    _ => false,
                };
                ok && walk(recv, vars)
            }
            _ => false,
        }
    }
    if !matches!(e.kind, ExprKind::Field { .. } | ExprKind::Index { .. }) || !walk(e, &mut vars) {
        return None;
    }
    let text = src.get(e.at..e.end)?.trim().to_string();
    Some((text, vars))
}

fn line_of(src: &str, at: Span) -> usize {
    src[..at.min(src.len())].matches('\n').count() + 1
}

fn indent_at(src: &str, at: Span) -> String {
    let start = src[..at.min(src.len())].rfind('\n').map_or(0, |i| i + 1);
    src[start..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

/// W008 for one body.
fn body(b: &Block, src: &str, diags: &mut Vec<Diag>) {
    let mut w = Walk {
        emit: true,
        ..Walk::default()
    };
    w.block(b, &Live::new());
    let mut binds = HashMap::new();
    bindings(b, &mut binds);
    let mut changed = BTreeSet::new();
    assigned(b, &mut changed);
    // One warning per variable, at its last lost change (the first one found, going
    // backwards).
    let mut by_var: Vec<(String, Vec<&Lost>)> = vec![];
    for l in &w.lost {
        match by_var.iter_mut().find(|(v, _)| *v == l.var) {
            Some((_, ls)) => ls.push(l),
            None => by_var.push((l.var.clone(), vec![l])),
        }
    }
    for (var, sites) in by_var {
        let Some(b) = binds.get(&var) else { continue };
        // Only a copy of another value: `let mut t = out[0]`, `= r.field` or `= xs`.
        // A change to a fresh value nothing reads is dead code, not a lost update.
        let copy = b.value.as_ref().is_some_and(|v| root_of(v).is_some());
        if !b.mutable || !copy {
            continue;
        }
        let last = sites[0];
        let mut d = Diag::warning(
            "W008",
            format!(
                "`{var}` is changed at line {} but never used afterwards: Drics values are copies, so this change is lost",
                line_of(src, last.at)
            ),
            last.at,
        );
        let place = b.value.as_ref().and_then(|v| simple_place(v, src));
        match place {
            Some((text, vars)) => {
                d = d.with_fix(format!("write it back: `{text} = {var}`"));
                // The edit is certain only when it is the one lost change, the place's
                // variable is `let mut`, and nothing in the place changes meanwhile.
                let root_mut = binds.get(&vars[0]).is_some_and(|r| r.mutable);
                let steady = vars[1..].iter().all(|v| !changed.contains(v));
                if sites.len() == 1 && root_mut && steady {
                    let indent = indent_at(src, last.at);
                    d = d.with_edit(
                        "write-back",
                        vec![Edit::insert(last.end, format!("\n{indent}{text} = {var}"))],
                    );
                }
            }
            None => {
                d = d.with_fix(format!(
                    "use `{var}` after changing it, or change the original directly"
                ));
            }
        }
        diags.push(d);
    }
    for lam in w.lambdas {
        self::body(&lam.body, src, diags);
    }
}

/// W008 for every function, test and function literal in a checked program.
pub fn check(prog: &Program, src: &str) -> Vec<Diag> {
    let mut diags = vec![];
    for f in &prog.fns {
        body(&f.body, src, &mut diags);
    }
    for t in &prog.tests {
        body(&t.body, src, &mut diags);
    }
    diags.sort_by_key(|d| d.at);
    diags
}
