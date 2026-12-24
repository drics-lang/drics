//! Hover and go to definition (RFC 0012, B.1): what the name under the cursor is,
//! found from the tokens around it and the syntax trees of the program's modules,
//! with the types of local variables asked of the real type checker through a typed
//! hole (E031 lists every name in scope with its type).

use crate::ast::*;
use crate::lexer::{StrPart, Tok, Token, lex};

use super::analysis::{Analysis, Docs, analyze};

/// The name of the hole put in a copy of the buffer to learn a variable's type.
const PROBE: &str = "lsp_probe";

/// One module of the program, with its own (not merged) names.
pub(super) struct Unit<'a> {
    /// The module path, such as `shop.cart`; empty for a program of one file.
    pub(super) path: &'a str,
    pub(super) file: usize,
    pub(super) ast: &'a Program,
    pub(super) entry: bool,
}

pub(super) fn units(an: &Analysis) -> Vec<Unit<'_>> {
    let l = &an.loaded;
    if l.is_single() {
        return l
            .prog
            .iter()
            .map(|p| Unit {
                path: "",
                file: 0,
                ast: p,
                entry: true,
            })
            .collect();
    }
    l.modules
        .iter()
        .filter_map(|m| {
            m.ast.as_ref().map(|ast| Unit {
                path: &m.path,
                file: m.index,
                ast,
                entry: m.entry,
            })
        })
        .collect()
}

/// A name bound inside a function or test.
#[derive(Debug, Clone)]
pub(super) struct Bind {
    pub(super) name: String,
    /// Where the name is written.
    pub(super) at: usize,
    ty: Option<String>,
    pub(super) kind: &'static str,
    mutable: bool,
    /// For `let`: the end of the value, where a probe can go after it.
    after: Option<usize>,
}

/// An item of a module.
#[derive(Clone, Copy)]
pub(super) enum Item<'a> {
    Fn(&'a FnDecl),
    Type(&'a TypeDecl),
    Enum(&'a EnumDecl),
    Variant(&'a EnumDecl, &'a Variant),
}

impl Item<'_> {
    pub(super) fn name(&self) -> &str {
        match self {
            Item::Fn(f) => &f.name,
            Item::Type(t) => &t.name,
            Item::Enum(e) => &e.name,
            Item::Variant(_, v) => &v.name,
        }
    }

    pub(super) fn at(&self) -> usize {
        match self {
            Item::Fn(f) => f.at,
            Item::Type(t) => t.at,
            Item::Enum(e) => e.at,
            Item::Variant(_, v) => v.at,
        }
    }
}

pub(super) fn item<'a>(p: &'a Program, name: &str) -> Option<Item<'a>> {
    if let Some(f) = p.fns.iter().find(|f| f.name == name) {
        return Some(Item::Fn(f));
    }
    if let Some(t) = p.types.iter().find(|t| t.name == name) {
        return Some(Item::Type(t));
    }
    if let Some(e) = p.enums.iter().find(|e| e.name == name) {
        return Some(Item::Enum(e));
    }
    for e in &p.enums {
        if let Some(v) = e.variants.iter().find(|v| v.name == name) {
            return Some(Item::Variant(e, v));
        }
    }
    None
}

/// What the cursor is on.
pub(super) enum Found<'a> {
    /// A module, by its index in `units`.
    Module(usize),
    Item(usize, Item<'a>),
    Local(Bind),
    /// A record field: the unit and record of each candidate.
    Field(String, Vec<(usize, &'a TypeDecl)>),
    Builtin(&'static crate::builtins::BuiltinFn),
}

/// The result of a lookup: what, and the global offsets of the word under the cursor.
pub(super) struct Lookup<'a> {
    pub(super) found: Found<'a>,
    pub(super) word: (usize, usize),
    /// The tokens around the word (those of a string interpolation, inside one).
    pub(super) toks: Vec<Token>,
    /// The function or test that holds the word.
    pub(super) decl: Option<(usize, usize)>,
}

/// The tokens of a file, with each string replaced by the tokens of its
/// interpolations (`"${total}"`), so that the names in them can be found too.
pub(super) fn tokens(text: &str, base: usize) -> Vec<Token> {
    let mut out = vec![];
    flatten(lex(text, base).unwrap_or_default(), &mut out, 0);
    out
}

fn flatten(toks: Vec<Token>, out: &mut Vec<Token>, depth: usize) {
    for t in toks {
        match &t.tok {
            Tok::Str(parts) => {
                for p in parts {
                    if let StrPart::Code(src, at) = p
                        && depth < 16
                    {
                        flatten(lex(src, *at).unwrap_or_default(), out, depth + 1);
                    }
                }
            }
            _ => out.push(t),
        }
    }
}

/// The index of the identifier at `off`.
fn locate(toks: &[Token], off: usize) -> Option<usize> {
    let hit = toks
        .iter()
        .position(|t| t.start <= off && off < t.end)
        .or_else(|| {
            toks.iter()
                .position(|t| t.end == off && matches!(t.tok, Tok::Ident(_)))
        })?;
    matches!(toks[hit].tok, Tok::Ident(_)).then_some(hit)
}

pub(super) fn ident(t: Option<&Token>) -> Option<&str> {
    match t.map(|t| &t.tok) {
        Some(Tok::Ident(s)) => Some(s),
        _ => None,
    }
}

pub(super) fn is(t: Option<&Token>, want: &Tok) -> bool {
    t.is_some_and(|t| &t.tok == want)
}

/// The global offset of the word `name` at or after `from` in the program text.
pub(super) fn word_from(all: &str, from: usize, name: &str) -> usize {
    let mut i = from.min(all.len());
    while let Some(k) = all.get(i..).and_then(|r| r.find(name)) {
        let s = i + k;
        let e = s + name.len();
        let before = all[..s].chars().next_back();
        let after = all[e..].chars().next();
        let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        if !part(before) && !part(after) {
            return s;
        }
        i = e;
    }
    from
}

// ---------- the names bound in a function or test ----------

fn pat_names(p: &Pat, out: &mut Vec<String>) {
    match p {
        Pat::Bind(n) => out.push(n.clone()),
        Pat::Ok(x) | Pat::Err(x) | Pat::Some(x) => pat_names(x, out),
        Pat::Variant(_, ps, _) | Pat::Or(ps, _) | Pat::Tuple(ps, _) => {
            ps.iter().for_each(|x| pat_names(x, out))
        }
        _ => {}
    }
}

struct Binder<'t> {
    toks: &'t [Token],
    out: Vec<Bind>,
}

impl Binder<'_> {
    /// The names of pattern `p`, where they are written in `start..end`.
    fn pattern(&mut self, p: &Pat, start: usize, end: usize, kind: &'static str) {
        let mut names = vec![];
        pat_names(p, &mut names);
        for t in self.toks {
            if t.start >= start
                && t.start < end
                && let Tok::Ident(n) = &t.tok
                && names.contains(n)
            {
                self.push(Bind {
                    name: n.clone(),
                    at: t.start,
                    ty: None,
                    kind,
                    mutable: false,
                    after: None,
                });
            }
        }
    }

    fn push(&mut self, b: Bind) {
        if !b.name.starts_with('$') && !self.out.iter().any(|x| x.at == b.at) {
            self.out.push(b);
        }
    }

    fn block(&mut self, b: &Block) {
        for s in b {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let {
                name,
                mutable,
                ty,
                value,
                name_at,
                ..
            } => {
                self.expr(value);
                self.push(Bind {
                    name: name.clone(),
                    at: *name_at,
                    ty: ty.as_ref().map(|t| t.to_string()),
                    kind: "variable",
                    mutable: *mutable,
                    after: Some(value.end),
                });
            }
            Stmt::LetPat { pat, value, at } => {
                self.expr(value);
                self.pattern(pat, *at, value.at, "variable");
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.expr(v);
                }
            }
            Stmt::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            Stmt::For {
                var,
                pat,
                iter,
                body,
                at,
            } => {
                self.expr(iter);
                match pat {
                    Some(p) => self.pattern(p, *at, iter.at, "loop variable"),
                    None => {
                        if let Some(t) = self.toks.iter().find(|t| {
                            t.start > *at && t.start < iter.at && ident(Some(t)) == Some(var)
                        }) {
                            self.push(Bind {
                                name: var.clone(),
                                at: t.start,
                                ty: None,
                                kind: "loop variable",
                                mutable: false,
                                after: None,
                            });
                        }
                    }
                }
                self.block(body);
            }
            Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => self.expr(expr),
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Unit
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Var(_)
            | ExprKind::Hole(_) => {}
            ExprKind::Str(pieces) => {
                for p in pieces {
                    if let StrPiece::Expr(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Tuple(xs) | ExprKind::List(xs) | ExprKind::Call { args: xs, .. } => {
                xs.iter().for_each(|x| self.expr(x))
            }
            ExprKind::StructLit { fields, .. } => fields.iter().for_each(|(_, x, _)| self.expr(x)),
            ExprKind::Method { recv, args, .. } | ExprKind::Apply { callee: recv, args } => {
                self.expr(recv);
                args.iter().for_each(|x| self.expr(x));
            }
            ExprKind::Field { recv: x, .. }
            | ExprKind::Unary { expr: x, .. }
            | ExprKind::Try(x) => self.expr(x),
            ExprKind::Index { recv, index } => {
                self.expr(recv);
                self.expr(index);
            }
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::If { cond, then, els } => {
                self.expr(cond);
                self.block(then);
                if let Some(b) = els {
                    self.block(b);
                }
            }
            ExprKind::Match { scrut, arms } => {
                self.expr(scrut);
                for a in arms {
                    if a.pat_end > a.pat_at {
                        self.pattern(&a.pat, a.pat_at, a.pat_end, "pattern variable");
                    }
                    self.expr(&a.body);
                }
            }
            ExprKind::Block(b) => self.block(b),
            ExprKind::Lambda(l) => {
                for p in &l.params {
                    self.push(Bind {
                        name: p.name.clone(),
                        at: p.at,
                        ty: p.ty.as_ref().map(|t| t.to_string()),
                        kind: "parameter",
                        mutable: false,
                        after: None,
                    });
                }
                self.block(&l.body);
            }
        }
    }
}

/// The function or test of `u` that holds `off`, as the range of offsets from its
/// start to the start of the next declaration, and the names bound in it.
pub(super) fn decl_binds(
    u: &Unit,
    all: &str,
    toks: &[Token],
    off: usize,
) -> Option<((usize, usize), Vec<Bind>)> {
    enum D<'a> {
        F(&'a FnDecl),
        T(&'a TestDecl),
    }
    let mut starts: Vec<usize> = u.ast.fns.iter().map(|f| f.at).collect();
    starts.extend(u.ast.tests.iter().map(|t| t.at));
    starts.extend(u.ast.types.iter().map(|t| t.at));
    starts.extend(u.ast.enums.iter().map(|e| e.at));
    starts.sort();
    let decls = u
        .ast
        .fns
        .iter()
        .map(|f| (f.at, D::F(f)))
        .chain(u.ast.tests.iter().map(|t| (t.at, D::T(t))));
    let (at, d) = decls
        .filter(|(at, _)| *at <= off)
        .max_by_key(|(at, _)| *at)?;
    let end = starts
        .iter()
        .copied()
        .find(|s| *s > at)
        .unwrap_or(usize::MAX);
    if off >= end {
        return None;
    }
    let mut b = Binder { toks, out: vec![] };
    match d {
        D::F(f) => {
            for p in &f.params {
                b.push(Bind {
                    name: p.name.clone(),
                    at: word_from(all, p.at, &p.name),
                    ty: Some(p.ty.to_string()),
                    kind: "parameter",
                    mutable: false,
                    after: None,
                });
            }
            for c in f.requires.iter().chain(&f.ensures) {
                b.expr(&c.expr);
            }
            b.block(&f.body);
        }
        D::T(t) => b.block(&t.body),
    }
    Some(((at, end), b.out))
}

/// The binding that a use of `name` at `off` refers to: the last one written before
/// it (block scopes are not tracked).
fn binding<'b>(binds: &'b [Bind], name: &str, off: usize) -> Option<&'b Bind> {
    binds
        .iter()
        .filter(|b| b.name == name && b.at <= off)
        .max_by_key(|b| b.at)
}

// ---------- the lookup ----------

/// What the word at the global offset `off` of file `file` is. The type of a
/// receiver, to tell fields of the same name apart, is asked only in the entry
/// buffer (file 0), the one a probe can be put in.
pub(super) fn lookup<'a>(
    an: &'a Analysis,
    docs: &Docs,
    us: &[Unit<'a>],
    file: usize,
    off: usize,
) -> Option<Lookup<'a>> {
    let cur = us.iter().position(|u| u.file == file)?;
    let u = &us[cur];
    let text = an.text(file);
    let all = &an.loaded.file.text;
    let toks = tokens(text, an.base(file));
    let k = locate(&toks, off)?;
    let w = ident(toks.get(k))?.to_string();
    let word = (toks[k].start, toks[k].end);
    let prev = k.checked_sub(1).and_then(|i| toks.get(i));
    let prev2 = k.checked_sub(2).and_then(|i| toks.get(i));
    let next = toks.get(k + 1);
    let module_of = |name: &str| module_named(u, us, name);
    let scope = decl_binds(u, all, &toks, off);
    let decl = scope.as_ref().map(|s| s.0);
    let done = |found| {
        Some(Lookup {
            found,
            word,
            toks: toks.clone(),
            decl,
        })
    };
    // An `import` line: the module it imports.
    if let Some(imp) = u.ast.imports.iter().find(|i| i.at <= off && off <= i.end) {
        let path = imp.dotted();
        return us
            .iter()
            .position(|x| x.path == path)
            .and_then(|m| done(Found::Module(m)));
    }
    let local = |name: &str, at: usize| {
        scope
            .as_ref()
            .and_then(|(_, bs)| binding(bs, name, at).cloned())
    };
    // `m.x`: an item of module `m`; `v.x`: a field.
    if is(prev, &Tok::Dot) {
        let q = ident(prev2);
        if let Some(q) = q
            && local(q, prev2.map_or(0, |t| t.start)).is_none()
            && let Some(m) = module_of(q)
        {
            return item(us[m].ast, &w).and_then(|it| done(Found::Item(m, it)));
        }
        if is(next, &Tok::LParen) {
            return None;
        }
        let mut cands = fields_named(us, &w);
        // Narrow by the receiver's type, when the receiver is a variable.
        if cands.len() > 1
            && file == 0
            && let Some(q) = q
            && let Some(b) = local(q, prev2.map_or(0, |t| t.start))
            && let Some(ty) = var_type(an, docs, &b, &toks, prev2.map(|t| (t.start, t.end)), decl)
        {
            let base = ty.split('<').next().unwrap_or("").to_string();
            let narrowed: Vec<(usize, &TypeDecl)> = cands
                .iter()
                .copied()
                .filter(|(ui, t)| qualified(&us[*ui], &t.name) == base)
                .collect();
            if !narrowed.is_empty() {
                cands = narrowed;
            }
        }
        if cands.is_empty() {
            return None;
        }
        return done(Found::Field(w, cands));
    }
    // `m.x` with the cursor on `m`: the module.
    if is(next, &Tok::Dot)
        && local(&w, word.0).is_none()
        && let Some(m) = module_of(&w)
    {
        return done(Found::Module(m));
    }
    // A field name in a record's declaration: `type Line { sku: Str }`.
    if is(next, &Tok::Colon)
        && scope.is_none()
        && let Some(t) = type_decl_at(u, off)
        && t.fields.iter().any(|(f, _)| *f == w)
    {
        return done(Found::Field(w, vec![(cur, t)]));
    }
    // A field name in a record literal: `Line { sku: s }`.
    if is(next, &Tok::Colon)
        && let Some(rec) = record_literal_name(&toks, k)
        && let Some(f) = literal_field(us, cur, &rec, &w)
    {
        return done(Found::Field(w, vec![f]));
    }
    if let Some(b) = local(&w, word.0) {
        return done(Found::Local(b));
    }
    if let Some(it) = item(u.ast, &w) {
        return done(Found::Item(cur, it));
    }
    if let Some(f) = crate::builtins::function(&w) {
        return done(Found::Builtin(f));
    }
    None
}

/// The module that the name `name` imports in unit `u`, by its index in `us`.
pub(super) fn module_named(u: &Unit, us: &[Unit], name: &str) -> Option<usize> {
    let imp = u.ast.imports.iter().find(|i| i.name() == name)?;
    let path = imp.dotted();
    us.iter().position(|x| x.path == path)
}

/// The record `rec` (`Line` or `m.Line`) of a literal written in unit `cur`, if it has
/// the field `w`.
pub(super) fn literal_field<'a>(
    us: &[Unit<'a>],
    cur: usize,
    rec: &str,
    w: &str,
) -> Option<(usize, &'a TypeDecl)> {
    let (m, name) = match rec.rsplit_once('.') {
        Some((q, n)) => (module_named(&us[cur], us, q)?, n),
        None => (cur, rec),
    };
    match item(us[m].ast, name)? {
        Item::Type(t) if t.fields.iter().any(|(f, _)| f == w) => Some((m, t)),
        _ => None,
    }
}

/// The record declaration of unit `u` whose text holds `off`: from its start to the
/// start of the next declaration.
fn type_decl_at<'a>(u: &Unit<'a>, off: usize) -> Option<&'a TypeDecl> {
    let a = u.ast;
    let mut starts: Vec<usize> = a.fns.iter().map(|f| f.at).collect();
    starts.extend(a.tests.iter().map(|t| t.at));
    starts.extend(a.types.iter().map(|t| t.at));
    starts.extend(a.enums.iter().map(|e| e.at));
    starts.sort();
    let t = a
        .types
        .iter()
        .filter(|t| t.at <= off)
        .max_by_key(|t| t.at)?;
    let end = starts.iter().copied().find(|s| *s > t.at);
    (end.is_none_or(|e| off < e)).then_some(t)
}

/// The record named before the `{` that holds token `k`, as in `Line { sku: s }`.
pub(super) fn record_literal_name(toks: &[Token], k: usize) -> Option<String> {
    let mut depth = 0i32;
    let mut i = k;
    while i > 0 {
        i -= 1;
        match toks[i].tok {
            Tok::RBrace | Tok::RParen | Tok::RBracket => depth += 1,
            Tok::LParen | Tok::LBracket => depth -= 1,
            Tok::LBrace if depth > 0 => depth -= 1,
            Tok::LBrace => {
                let name = ident(i.checked_sub(1).and_then(|j| toks.get(j)))?;
                if !name.starts_with(|c: char| c.is_uppercase()) {
                    return None;
                }
                if i >= 3 && is(toks.get(i - 2), &Tok::Dot) {
                    let q = ident(toks.get(i - 3))?;
                    return Some(format!("{q}.{name}"));
                }
                return Some(name.to_string());
            }
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    None
}

fn fields_named<'a>(us: &[Unit<'a>], w: &str) -> Vec<(usize, &'a TypeDecl)> {
    let mut out = vec![];
    for (i, u) in us.iter().enumerate() {
        for t in &u.ast.types {
            if t.fields.iter().any(|(f, _)| f == w) {
                out.push((i, t));
            }
        }
    }
    out
}

/// A name of unit `u` as the merged program, and so the type checker, shows it.
pub(super) fn qualified(u: &Unit, name: &str) -> String {
    if u.entry || u.path.is_empty() {
        name.to_string()
    } else {
        format!("{}.{name}", u.path)
    }
}

// ---------- the type of a local, from the type checker ----------

/// The type of the local `b`: as declared, or as the type checker infers it, asked
/// through a hole in a copy of the buffer at a use of the variable (`site`, or the
/// first use after the binding), or just after its `let`.
fn var_type(
    an: &Analysis,
    docs: &Docs,
    b: &Bind,
    toks: &[Token],
    site: Option<(usize, usize)>,
    decl: Option<(usize, usize)>,
) -> Option<String> {
    if let Some(t) = &b.ty {
        return Some(t.clone());
    }
    let text = an.text(0);
    let usable = |s: usize, e: usize| -> bool {
        let Some(i) = toks.iter().position(|t| t.start == s && t.end == e) else {
            return false;
        };
        let after = toks.get(i + 1).map(|t| &t.tok);
        let before = i.checked_sub(1).and_then(|j| toks.get(j)).map(|t| &t.tok);
        s != b.at
            && before != Some(&Tok::Dot)
            && !matches!(
                after,
                Some(
                    Tok::Eq
                        | Tok::PlusEq
                        | Tok::MinusEq
                        | Tok::StarEq
                        | Tok::SlashEq
                        | Tok::Colon
                        | Tok::LBracket
                )
            )
    };
    let probe_text = match site.filter(|(s, e)| usable(*s, *e)) {
        Some((s, e)) => format!("{}?{PROBE}{}", &text[..s], &text[e..]),
        None => {
            let (_, end) = decl.unwrap_or((0, usize::MAX));
            let first = toks.iter().find(|t| {
                t.start > b.at
                    && t.start < end
                    && ident(Some(t)) == Some(&b.name)
                    && usable(t.start, t.end)
            });
            match (first, b.after) {
                (Some(t), _) => format!("{}?{PROBE}{}", &text[..t.start], &text[t.end..]),
                (None, Some(a)) if a <= text.len() => {
                    format!("{}\n?{PROBE}\n{}", &text[..a], &text[a..])
                }
                _ => return None,
            }
        }
    };
    let probed = analyze(docs, &an.uris[0], Some(&probe_text))?;
    for d in &probed.loaded.diags {
        let Some(("hole", json)) = d.extra().map(|(k, v)| (*k, v.as_str())) else {
            continue;
        };
        let Ok(j) = crate::json::parse(json) else {
            continue;
        };
        if j.get("name").and_then(|n| n.as_str()) != Some(PROBE) {
            continue;
        }
        if let Some(crate::json::Json::Arr(names)) = j.get("in_scope") {
            for n in names {
                if n.get("name").and_then(|x| x.as_str()) == Some(&b.name)
                    && n.get("kind").and_then(|x| x.as_str()) != Some("function")
                {
                    return n.get("type").and_then(|x| x.as_str()).map(str::to_string);
                }
            }
        }
    }
    None
}

// ---------- hover ----------

fn code_block(s: &str) -> String {
    format!("```drics\n{s}\n```")
}

fn list(xs: &[String]) -> String {
    if xs.is_empty() {
        "pure".to_string()
    } else {
        xs.iter()
            .map(|x| format!("`{x}`"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The comment lines just above the line of `at`: a `///` doc comment (0.9.22), or plain
/// `//` lines as before; a module's `//!` lines are not an item's.
pub(super) fn doc_comment(all: &str, at: usize) -> String {
    let start = all[..at.min(all.len())].rfind('\n').map_or(0, |i| i + 1);
    let mut lines = vec![];
    for line in all[..start].lines().rev() {
        let t = line.trim();
        if t.starts_with("//!") {
            break;
        }
        let text = match t.strip_prefix("///") {
            Some(rest) if !rest.starts_with('/') => Some(rest),
            _ => t.strip_prefix("//"),
        };
        match text {
            Some(c) => lines.push(c.strip_prefix(' ').unwrap_or(c).to_string()),
            None => break,
        }
    }
    lines.reverse();
    lines.join("\n")
}

fn type_params(ps: &[TypeParam]) -> String {
    if ps.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = ps
        .iter()
        .map(|p| {
            if p.bounds.is_empty() {
                p.name.clone()
            } else {
                let bs: Vec<&str> = p.bounds.iter().map(|(b, _)| b.as_str()).collect();
                format!("{}: {}", p.name, bs.join(" + "))
            }
        })
        .collect();
    format!("<{}>", parts.join(", "))
}

pub(crate) fn signature(f: &FnDecl) -> String {
    let params: Vec<String> = f
        .params
        .iter()
        .map(|p| format!("{}: {}", p.name, p.ty))
        .collect();
    let mut s = format!(
        "{}fn {}{}({})",
        if f.is_pub { "pub " } else { "" },
        f.name,
        type_params(&f.type_params),
        params.join(", ")
    );
    if let Some(r) = &f.ret {
        s.push_str(&format!(" -> {r}"));
    }
    if !f.uses.is_empty() {
        let u: Vec<&str> = f.uses.iter().map(|(u, _)| u.as_str()).collect();
        s.push_str(&format!(" uses {}", u.join(", ")));
    }
    for c in &f.requires {
        s.push_str(&format!("\n    requires {}", c.text));
    }
    for c in &f.ensures {
        s.push_str(&format!("\n    ensures {}", c.text));
    }
    s
}

pub(crate) fn variant_text(v: &Variant) -> String {
    if v.fields.is_empty() {
        v.name.clone()
    } else {
        let fs: Vec<String> = v.fields.iter().map(|t| t.to_string()).collect();
        format!("{}({})", v.name, fs.join(", "))
    }
}

fn in_module(u: &Unit) -> String {
    if u.path.is_empty() {
        String::new()
    } else {
        format!("\n\nmodule `{}`", u.path)
    }
}

/// The hover text at `off` in the entry buffer, and the range of the word, as
/// global offsets.
pub fn hover(an: &Analysis, docs: &Docs, off: usize) -> Option<(String, (usize, usize))> {
    let us = units(an);
    let lk = lookup(an, docs, &us, 0, off)?;
    let all = &an.loaded.file.text;
    let text = match &lk.found {
        Found::Module(m) => module_hover(an, &us[*m]),
        Found::Item(ui, it) => {
            let u = &us[*ui];
            let mut s = match it {
                Item::Fn(f) => {
                    let mut s = code_block(&signature(f));
                    s.push_str(&in_module(u));
                    let declared: Vec<String> = f.uses.iter().map(|(x, _)| x.clone()).collect();
                    s.push_str(&format!("\n\n**Effects:** {}", list(&declared)));
                    if let Some(prog) = &an.loaded.prog
                        && let Some(needs) = crate::sandbox::needs_of(prog, &qualified(u, &f.name))
                    {
                        for n in needs {
                            let path = crate::sandbox::show_path(&n.path, |at| {
                                an.loaded.file.line_col(at).0
                            });
                            s.push_str(&format!("\n- `{}`: {path}", n.effect));
                        }
                    }
                    if !f.requires.is_empty() || !f.ensures.is_empty() {
                        s.push_str(&format!(
                            "\n\n**Contracts:** {} `requires`, {} `ensures`",
                            f.requires.len(),
                            f.ensures.len()
                        ));
                    }
                    s
                }
                Item::Type(t) => {
                    let fs: Vec<String> = t
                        .fields
                        .iter()
                        .map(|(n, ty)| format!("    {n}: {ty}"))
                        .collect();
                    let mut s = code_block(&format!(
                        "{}type {}{} {{\n{}\n}}",
                        if t.is_pub { "pub " } else { "" },
                        t.name,
                        type_params(&t.type_params),
                        fs.join("\n")
                    ));
                    s.push_str(&in_module(u));
                    s
                }
                Item::Enum(e) => {
                    let vs: Vec<String> = e.variants.iter().map(variant_text).collect();
                    let mut s = code_block(&format!(
                        "{}enum {}{} {{ {} }}",
                        if e.is_pub { "pub " } else { "" },
                        e.name,
                        type_params(&e.type_params),
                        vs.join(", ")
                    ));
                    s.push_str(&in_module(u));
                    s
                }
                Item::Variant(e, v) => {
                    let mut s = code_block(&variant_text(v));
                    s.push_str(&format!("\n\nvariant of enum `{}`", e.name));
                    s.push_str(&in_module(u));
                    s
                }
            };
            let doc = doc_comment(all, it.at());
            if !doc.is_empty() {
                s.push_str(&format!("\n\n---\n{doc}"));
            }
            s
        }
        Found::Local(b) => {
            let ty = var_type(an, docs, b, &lk.toks, Some(lk.word), lk.decl);
            let shown = match &ty {
                Some(t) => format!("{}: {t}", b.name),
                None => b.name.clone(),
            };
            let head = match b.kind {
                "variable" if b.mutable => format!("let mut {shown}"),
                "variable" => format!("let {shown}"),
                _ => shown,
            };
            let mut s = code_block(&head);
            s.push_str(&format!("\n\n{}", b.kind));
            if ty.is_none() {
                s.push_str(" (its type is not known yet)");
            }
            s
        }
        Found::Field(name, cands) => {
            let mut parts = vec![];
            for (ui, t) in cands {
                if let Some((_, ty)) = t.fields.iter().find(|(f, _)| f == name) {
                    parts.push(format!(
                        "{}\n\nfield of `{}`{}",
                        code_block(&format!("{name}: {ty}")),
                        t.name,
                        in_module(&us[*ui])
                    ));
                }
            }
            parts.join("\n\n---\n")
        }
        Found::Builtin(f) => {
            let mut s = code_block(f.signature);
            s.push_str(&format!(
                "\n\nbuilt-in function\n\n**Effects:** {}",
                match f.effect {
                    Some(e) => format!("`{e}`"),
                    None => "pure".into(),
                }
            ));
            s
        }
    };
    Some((text, lk.word))
}

fn module_hover(an: &Analysis, u: &Unit) -> String {
    let l = &an.loaded;
    let file = l.file.file(u.file).0;
    let mut s = code_block(&format!("module {}", u.path));
    s.push_str(&format!("\n\n`{file}`"));
    let caps = crate::modules::module_caps(l);
    let budget = match l
        .modules
        .iter()
        .find(|m| m.path == u.path)
        .and_then(|m| l.budget(m))
    {
        None => "none (no budget in `drics.toml`)".to_string(),
        Some(b) => {
            let src = match &l.manifest_file {
                Some(f) if b.package => format!("the package's `effects`, {f}:{}", b.line),
                Some(f) => format!("{f}:{}", b.line),
                None => format!("drics.toml:{}", b.line),
            };
            format!("{} ({src})", list(&b.effects))
        }
    };
    s.push_str(&format!("\n\n**Budget:** {budget}"));
    if let Some(c) = caps.iter().find(|c| c.path == u.path) {
        s.push_str(&format!("\n\n**Declares:** {}", list(&c.declares)));
    }
    s
}

// ---------- definition ----------

/// Where the name at `off` in the entry buffer is defined: a file and the range of
/// global offsets of its name.
pub fn definition(an: &Analysis, docs: &Docs, off: usize) -> Option<(usize, usize, usize)> {
    let us = units(an);
    let lk = lookup(an, docs, &us, 0, off)?;
    let all = &an.loaded.file.text;
    match lk.found {
        Found::Module(m) => {
            let f = us[m].file;
            let base = an.base(f);
            Some((f, base, base))
        }
        Found::Item(ui, it) => {
            let s = word_from(all, it.at(), it.name());
            Some((us[ui].file, s, s + it.name().len()))
        }
        Found::Local(b) => Some((0, b.at, b.at + b.name.len())),
        Found::Field(name, cands) => {
            let (ui, t) = cands.first()?;
            // The field's name after the record's `{`.
            let open = all[t.at..].find('{').map_or(t.at, |i| t.at + i);
            let s = word_from(all, open, &name);
            Some((us[*ui].file, s, s + name.len()))
        }
        Found::Builtin(_) => None,
    }
}
