//! Completion (RFC 0012, B.1, `textDocument/completion`; G3 row 12e): the names that fit
//! at the cursor, locals first.
//!
//! What is in scope, and its type, is asked of the real type checker: a copy of the
//! buffer gets the typed hole `?lsp_probe` in place of the cursor's line, and E031 lists
//! every name in scope there with its type, and the effects allowed there. A buffer with
//! a syntax error after the cursor is cut at the cursor's line and its open brackets
//! closed, so the part before the cursor still checks. When neither copy parses, the
//! names come from the tokens before the cursor instead.
//!
//! The contexts: at a typed hole (`?name`), E031's suggestions for it first, then the
//! names of its expected type, then the rest, each replacing the whole hole; after `m.`
//! for an imported module `m`, its `pub` items, with their signatures and effects and
//! `///` docs; after `v.`, the fields of `v`'s record and the built-in methods of its type
//! (`types::method_signatures`); after a call or an index (`xs.get(0).`, `rows[1].`), the
//! same for the type the checker gives the receiver, bound to a probe variable in a copy
//! of the buffer; after `uses`, the effect
//! labels; after `:` or `->`, types; elsewhere the locals, the module's items, the
//! imported modules, the built-in functions and the keywords. A function whose effects
//! are not allowed at the cursor comes last, marked "needs `uses Net`". Nothing here
//! runs program code or writes a file.

use crate::ast::{FnDecl, Program, TypeDecl};
use crate::json::Json;
use crate::lexer::{Tok, Token, lex};

use super::analysis::{Analysis, Docs, analyze};
use super::nav::{self, Unit};

/// The hole put in a copy of the buffer at the cursor's line.
const PROBE: &str = "lsp_probe";
/// The variable that a receiver expression is bound to in that copy (`xs.get(0).`).
const RECV: &str = "lsp_probe_recv";

// LSP `CompletionItemKind`.
const METHOD: u8 = 2;
const FUNCTION: u8 = 3;
const FIELD: u8 = 5;
const VARIABLE: u8 = 6;
const MODULE: u8 = 9;
const ENUM: u8 = 13;
const KEYWORD: u8 = 14;
const VARIANT: u8 = 20;
const CONSTANT: u8 = 21;
const STRUCT: u8 = 22;

/// Ranks, best first: the order of the list.
const HOLE: u8 = 0;
const HOLE_TYPE: u8 = 1;
const LOCAL: u8 = 2;
const MEMBER: u8 = 3;
const ITEM: u8 = 4;
const BUILTIN: u8 = 5;
const NEEDS: u8 = 6;
const WORD: u8 = 7;

/// The keywords that start or continue a statement or an expression.
const BODY_KEYWORDS: &[&str] = &[
    "and", "break", "continue", "else", "expect", "false", "for", "if", "in", "let", "match",
    "mut", "not", "or", "return", "true", "while",
];

/// The keywords of a declaration, outside a body.
const TOP_KEYWORDS: &[&str] = &[
    "ensures", "enum", "fn", "import", "pub", "requires", "test", "type", "uses",
];

/// One completion item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub kind: u8,
    pub detail: Option<String>,
    /// Markdown.
    pub doc: Option<String>,
    /// "needs `uses Net`", for a function whose effects are not allowed here.
    pub note: Option<String>,
    /// At a hole: the bytes the item replaces (the whole `?name`), and the text an editor
    /// filters on, so that the hole's own name does not filter the list away.
    pub replace: Option<(usize, usize)>,
    pub filter: Option<String>,
    rank: u8,
}

impl Item {
    fn new(label: &str, kind: u8, rank: u8) -> Self {
        Item {
            label: label.to_string(),
            kind,
            detail: None,
            doc: None,
            note: None,
            replace: None,
            filter: None,
            rank,
        }
    }

    fn detail(mut self, d: impl Into<String>) -> Self {
        self.detail = Some(d.into());
        self
    }

    fn doc(mut self, d: String) -> Self {
        if !d.is_empty() {
            self.doc = Some(d);
        }
        self
    }

    /// The item as LSP JSON, `index` in the list: its `sortText`, so that an editor
    /// keeps the server's order. `range` turns the byte range of `replace` into an LSP
    /// range.
    pub fn to_json(&self, index: usize, range: &dyn Fn(usize, usize) -> Json) -> Json {
        let mut f = vec![
            ("label".to_string(), Json::Str(self.label.clone())),
            ("kind".to_string(), Json::Num(self.kind.to_string())),
            ("sortText".to_string(), Json::Str(format!("{index:04}"))),
        ];
        if let Some((a, b)) = self.replace {
            f.push((
                "textEdit".into(),
                Json::Obj(vec![
                    ("range".into(), range(a, b)),
                    ("newText".into(), Json::Str(self.label.clone())),
                ]),
            ));
        }
        if let Some(t) = &self.filter {
            f.push(("filterText".into(), Json::Str(t.clone())));
        }
        if let Some(d) = &self.detail {
            f.push(("detail".into(), Json::Str(d.clone())));
        }
        if let Some(n) = &self.note {
            f.push((
                "labelDetails".into(),
                Json::Obj(vec![("description".into(), Json::Str(n.clone()))]),
            ));
        }
        if let Some(d) = &self.doc {
            f.push((
                "documentation".into(),
                Json::Obj(vec![
                    ("kind".into(), Json::Str("markdown".into())),
                    ("value".into(), Json::Str(d.clone())),
                ]),
            ));
        }
        Json::Obj(f)
    }
}

/// What the type checker says at the probe.
#[derive(Default)]
struct Probe {
    /// (name, type) of each variable and parameter in scope.
    locals: Vec<(String, String)>,
    /// The effects allowed at the cursor.
    effects: Vec<String>,
}

/// Where the cursor is.
enum Context {
    /// After `recv.`: the names of the chain before the dot (`order.customer`), or a
    /// type for a literal (`"a".`).
    Dot(Vec<String>, Option<&'static str>),
    /// After a call or an index: the receiver's text (`xs.get(0)`).
    DotExpr(String),
    Uses(Vec<String>),
    Type,
    Names,
}

/// The completion items at byte `off` of the buffer `uri`, best first.
pub fn complete(docs: &Docs, uri: &str, off: usize) -> Vec<Item> {
    let Some(doc) = docs.get(uri) else {
        return vec![];
    };
    let text = doc.text.as_str();
    let mut off = off.min(text.len());
    while !text.is_char_boundary(off) {
        off -= 1;
    }
    let word_start = text[..off]
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_')
        .last()
        .map_or(off, |(i, _)| i);
    let prefix = &text[word_start..off];
    let before = &text[..word_start];
    // Inside a string or a comment: nothing.
    let Ok(toks) = lex(before, 0) else {
        return vec![];
    };
    let toks: Vec<Token> = toks.into_iter().filter(|t| t.tok != Tok::Eof).collect();
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let last_end = toks.last().map_or(0, |t| t.end);
    if let Some(c) = before[line_start..].find("//")
        && line_start + c >= last_end
    {
        return vec![];
    }
    let shape = Shape::of(&toks);
    // At a typed hole `?name`: the whole hole, and its name.
    let hole = (!prefix.is_empty()
        && before.ends_with('?')
        && toks
            .last()
            .is_some_and(|t| t.tok == Tok::Question && t.end == word_start))
    .then(|| {
        let end = off
            + text[off..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .map(char::len_utf8)
                .sum::<usize>();
        (word_start - 1, end, text[word_start..end].to_string())
    });
    let ctx = match &hole {
        Some(_) => Context::Names,
        None => context(&toks, before, word_start, &shape),
    };
    let mut items = match &ctx {
        Context::Uses(have) => effects(have),
        _ if hole.is_some() => {
            let (_, _, name) = hole.as_ref().unwrap();
            let (cx, fits) = Scope::at_hole(docs, uri, text, line_start, &shape, name);
            let mut out = fits;
            out.extend(names(&cx, &toks, &shape));
            out
        }
        _ => {
            let recv = match &ctx {
                Context::DotExpr(e) => Some(e.as_str()),
                _ => None,
            };
            let cx = Scope::at(docs, uri, text, line_start, &shape, recv);
            match &ctx {
                Context::Dot(chain, lit) => dot(&cx, &toks, chain, *lit),
                Context::DotExpr(_) => {
                    let ty = cx.probe.as_ref().and_then(|p| {
                        p.locals
                            .iter()
                            .rev()
                            .find(|(n, _)| n == RECV)
                            .map(|(_, t)| t.clone())
                    });
                    ty.map(|t| members(&cx, &t)).unwrap_or_default()
                }
                Context::Type => types(&cx),
                _ => names(&cx, &toks, &shape),
            }
        }
    };
    if let Some((a, b, name)) = &hole {
        for i in items.iter_mut() {
            i.replace = Some((*a, *b));
            i.filter = Some(format!("?{name}"));
        }
    } else {
        let low = prefix.to_lowercase();
        items.retain(|i| i.label.to_lowercase().starts_with(&low));
    }
    // A stable sort: E031's suggestions keep its order, best first.
    items.sort_by_key(|i| match i.rank {
        HOLE => (HOLE, String::new(), String::new()),
        r => (r, i.label.to_lowercase(), i.label.clone()),
    });
    // A name once, at its best rank: a local hides an item of the same name.
    let mut seen = std::collections::HashSet::new();
    items.retain(|i| seen.insert(i.label.clone()));
    items
}

// ---------- the shape of the text before the cursor ----------

/// The brackets open at the cursor, and the declaration it is in.
struct Shape {
    /// The open brackets, outermost first: `{`, `(` or `[`.
    open: Vec<char>,
    /// The index of the last `fn` or `test` token at depth 0, if the cursor is in its body.
    body: Option<usize>,
}

impl Shape {
    fn of(toks: &[Token]) -> Shape {
        let mut open = vec![];
        let mut decl: Option<(usize, bool)> = None;
        for (i, t) in toks.iter().enumerate() {
            match t.tok {
                Tok::LBrace => open.push('{'),
                Tok::LParen => open.push('('),
                Tok::LBracket => open.push('['),
                Tok::RBrace | Tok::RParen | Tok::RBracket => {
                    open.pop();
                }
                Tok::Fn | Tok::Test if open.is_empty() => decl = Some((i, true)),
                Tok::Type | Tok::Enum | Tok::Import if open.is_empty() => decl = Some((i, false)),
                _ => {}
            }
        }
        let body = match decl {
            Some((i, true)) if open.first() == Some(&'{') => Some(i),
            _ => None,
        };
        Shape { open, body }
    }

    fn closers(&self) -> String {
        self.open
            .iter()
            .rev()
            .map(|c| match c {
                '{' => "\n}",
                '(' => ")",
                _ => "]",
            })
            .collect()
    }
}

fn context(toks: &[Token], before: &str, word_start: usize, shape: &Shape) -> Context {
    let n = toks.len();
    let tok = |i: usize| toks.get(i).map(|t| &t.tok);
    // `call(..).` or `xs[i].`: the type checker types the receiver.
    if n > 1
        && toks[n - 1].tok == Tok::Dot
        && toks[n - 1].end == word_start
        && matches!(toks[n - 2].tok, Tok::RParen | Tok::RBracket)
        && toks[n - 2].end == toks[n - 1].start
        && shape.body.is_some()
    {
        return match receiver_start(toks, n - 1) {
            Some(i) => Context::DotExpr(before[toks[i].start..toks[n - 1].start].to_string()),
            None => Context::Dot(vec![], None),
        };
    }
    // `recv.`, with no space before the word.
    if n > 0 && toks[n - 1].tok == Tok::Dot && toks[n - 1].end == word_start {
        let mut chain = vec![];
        let mut i = n - 1;
        loop {
            match i.checked_sub(1).and_then(tok) {
                Some(Tok::Ident(s)) if toks[i - 1].end == toks[i].start => {
                    chain.push(s.clone());
                    i -= 1;
                    if i > 0 && toks[i - 1].tok == Tok::Dot && toks[i - 1].end == toks[i].start {
                        i -= 1;
                        continue;
                    }
                    break;
                }
                Some(Tok::Str(_)) if chain.is_empty() => return Context::Dot(chain, Some("Str")),
                _ => break,
            }
        }
        chain.reverse();
        return Context::Dot(chain, None);
    }
    // `uses A, B` before the body.
    let mut have = vec![];
    for t in toks.iter().rev() {
        match &t.tok {
            Tok::Ident(s) => have.push(s.clone()),
            Tok::Comma | Tok::Colon => {}
            Tok::Uses => return Context::Uses(have),
            _ => break,
        }
    }
    let last = n.checked_sub(1).and_then(tok);
    let is_let_type = n >= 3
        && last == Some(&Tok::Colon)
        && matches!(tok(n - 2), Some(Tok::Ident(_)))
        && matches!(tok(n - 3), Some(Tok::Let | Tok::Mut));
    if matches!(last, Some(Tok::Arrow))
        || is_let_type
        || (last == Some(&Tok::Colon) && shape.body.is_none())
    {
        return Context::Type;
    }
    Context::Names
}

/// The first token of the receiver that ends just before the dot at `dot`: a chain of
/// names, calls and indexes with no spaces (`order.lines.get(0)`, `rows[1]`), or `None`
/// when brackets do not match or a token does not belong to such a chain.
fn receiver_start(toks: &[Token], dot: usize) -> Option<usize> {
    let touch = |a: usize, b: usize| toks[a].end == toks[b].start;
    let mut i = dot;
    loop {
        let k = i.checked_sub(1)?;
        if !touch(k, i) {
            return None;
        }
        i = match toks[k].tok {
            Tok::RParen | Tok::RBracket => {
                let mut depth = 0i32;
                let mut j = k;
                loop {
                    match toks[j].tok {
                        Tok::RParen | Tok::RBracket => depth += 1,
                        Tok::LParen | Tok::LBracket => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    j = j.checked_sub(1)?;
                }
                // A call or an index: the name or the chain before it.
                match j.checked_sub(1).map(|p| &toks[p].tok) {
                    Some(Tok::Ident(_) | Tok::RParen | Tok::RBracket) if touch(j - 1, j) => {
                        if matches!(toks[j - 1].tok, Tok::Ident(_)) {
                            j - 1
                        } else {
                            // `f(x)(y)` or `xs[0][1]`: go on from the inner bracket.
                            i = j;
                            continue;
                        }
                    }
                    _ => j,
                }
            }
            Tok::Ident(_) | Tok::Str(_) => k,
            _ => return None,
        };
        // `a.b.c(..)`: go on through the dot before.
        if i > 0 && toks[i - 1].tok == Tok::Dot && touch(i - 1, i) {
            i -= 1;
            continue;
        }
        return Some(i);
    }
}

// ---------- the program around the cursor ----------

/// The program around the cursor.
struct Scope<'d> {
    docs: &'d Docs,
    uri: &'d str,
    /// The program, from the buffer or a copy of it that parses.
    an: Option<Analysis>,
    probe: Option<Probe>,
    /// The top-level names of the whole buffer, from its tokens: (name, kind).
    scanned: Vec<(String, u8)>,
}

impl<'d> Scope<'d> {
    /// At the hole `?name` of the buffer itself: the program, the hole's scope, and the
    /// items that fit it, best first: E031's suggestions, then the names of its expected
    /// type. When the buffer does not check as far as the hole, the scope of a probe
    /// instead, and no fits.
    fn at_hole(
        docs: &'d Docs,
        uri: &'d str,
        text: &str,
        line_start: usize,
        shape: &Shape,
        name: &str,
    ) -> (Self, Vec<Item>) {
        let Some(an) = analyze(docs, uri, None) else {
            return (Scope::at(docs, uri, text, line_start, shape, None), vec![]);
        };
        let Some(j) = hole_json(&an, name) else {
            return (Scope::at(docs, uri, text, line_start, shape, None), vec![]);
        };
        let want = j
            .get("expected_type")
            .and_then(|x| x.as_str())
            .unwrap_or("?")
            .to_string();
        let mut fits = vec![];
        if let Some(Json::Arr(ss)) = j.get("suggestions") {
            for s in ss.iter().filter_map(|s| s.as_str()) {
                let kind = if s.contains('(') { FUNCTION } else { VARIABLE };
                fits.push(Item::new(s, kind, HOLE).detail(format!("{want}, for `?{name}`")));
            }
        }
        if let Some(Json::Arr(names)) = j.get("in_scope") {
            for n in names {
                let exact = n.get("match").and_then(|x| x.as_str()) == Some("exact");
                if let (true, Some(label), Some(ty)) = (
                    exact,
                    n.get("name").and_then(|x| x.as_str()),
                    n.get("type").and_then(|x| x.as_str()),
                ) {
                    let kind = match n.get("kind").and_then(|x| x.as_str()) {
                        Some("function") => FUNCTION,
                        Some("variant") => VARIANT,
                        _ => VARIABLE,
                    };
                    fits.push(Item::new(label, kind, HOLE_TYPE).detail(ty.to_string()));
                }
            }
        }
        let cx = Scope {
            docs,
            uri,
            probe: Some(probe_of(&j)),
            an: Some(an),
            scanned: scan(text),
        };
        (cx, fits)
    }

    /// The program at the cursor's line, with the probe hole in place of that line in a
    /// function's body; `recv`, when given, is bound to `lsp_probe_recv` just before it.
    fn at(
        docs: &'d Docs,
        uri: &'d str,
        text: &str,
        line_start: usize,
        shape: &Shape,
        recv: Option<&str>,
    ) -> Self {
        let line_end = text[line_start..]
            .find('\n')
            .map_or(text.len(), |i| line_start + i);
        let head = &text[..line_start];
        // The open brackets at the start of the cursor's line.
        let head_shape = Shape::of(
            &lex(head, 0)
                .unwrap_or_default()
                .into_iter()
                .filter(|t| t.tok != Tok::Eof)
                .collect::<Vec<_>>(),
        );
        let mut cx = Scope {
            docs,
            uri,
            an: None,
            probe: None,
            scanned: scan(text),
        };
        let parses = |an: &Analysis| nav::units(an).iter().any(|u| u.entry);
        if shape.body.is_some() {
            let indent: String = text[line_start..line_end]
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let bind = recv.map_or(String::new(), |e| format!("let {RECV} = {e}\n{indent}"));
            let tries = [
                format!("{head}{indent}{bind}?{PROBE}{}", &text[line_end..]),
                format!("{head}{indent}{bind}?{PROBE}{}\n", head_shape.closers()),
            ];
            for t in &tries {
                let Some(an) = analyze(docs, uri, Some(t)) else {
                    continue;
                };
                if let Some(p) = probe(&an) {
                    cx.an = Some(an);
                    cx.probe = Some(p);
                    return cx;
                }
            }
        }
        let tries = [None, Some(format!("{head}{}\n", head_shape.closers()))];
        for t in &tries {
            if let Some(an) = analyze(docs, uri, t.as_deref())
                && parses(&an)
            {
                cx.an = Some(an);
                return cx;
            }
        }
        // Nothing parses: the imports, records and enums alone may, and the other
        // modules may still be read.
        let skel = skeleton(text);
        cx.an = analyze(docs, uri, Some(&skel))
            .filter(parses)
            .or_else(|| analyze(docs, uri, None));
        cx
    }

    fn units(&self) -> Vec<Unit<'_>> {
        self.an.as_ref().map(nav::units).unwrap_or_default()
    }

    /// The text that the offsets of the units index.
    fn all(&self) -> &str {
        self.an.as_ref().map_or("", |a| a.loaded.file.text.as_str())
    }

    /// The imports of the buffer: (name, dotted path).
    fn imports(&self) -> Vec<(String, String)> {
        let us = self.units();
        if let Some(u) = us.iter().find(|u| u.entry) {
            return u
                .ast
                .imports
                .iter()
                .map(|i| (i.name().to_string(), i.dotted()))
                .collect();
        }
        // From the tokens, when the buffer does not parse.
        let text = self.docs.get(self.uri).map_or("", |d| d.text.as_str());
        let toks = lex(text, 0).unwrap_or_default();
        let mut out = vec![];
        for (i, t) in toks.iter().enumerate() {
            if t.tok != Tok::Import {
                continue;
            }
            let mut path = vec![];
            let mut k = i + 1;
            while let Some(Tok::Ident(s)) = toks.get(k).map(|t| &t.tok) {
                path.push(s.clone());
                if toks.get(k + 1).map(|t| &t.tok) != Some(&Tok::Dot) {
                    break;
                }
                k += 2;
            }
            if let Some(last) = path.last() {
                out.push((last.clone(), path.join(".")));
            }
        }
        out
    }

    fn allowed(&self, uses: &[(String, usize)]) -> Option<String> {
        let p = self.probe.as_ref()?;
        let base = |e: &str| e.split(':').next().unwrap_or("").to_string();
        let needs: Vec<String> = uses
            .iter()
            .map(|(u, _)| u.clone())
            .filter(|u| !crate::builtins::is_effect_var(u))
            .filter(|u| !p.effects.iter().any(|a| base(a) == base(u)))
            .collect();
        (!needs.is_empty()).then(|| format!("needs `uses {}`", needs.join(", ")))
    }
}

/// The variables and the effects at the probe, from its E031.
fn probe(an: &Analysis) -> Option<Probe> {
    hole_json(an, PROBE).map(|j| probe_of(&j))
}

/// The `hole` object of the E031 of the hole `?name`.
fn hole_json(an: &Analysis, name: &str) -> Option<Json> {
    for d in &an.loaded.diags {
        let Some(("hole", json)) = d.extra().map(|(k, v)| (*k, v.as_str())) else {
            continue;
        };
        let Ok(j) = crate::json::parse(json) else {
            continue;
        };
        if j.get("name").and_then(|n| n.as_str()) == Some(name) {
            return Some(j);
        }
    }
    None
}

/// The variables and the effects in an E031 `hole` object.
fn probe_of(j: &Json) -> Probe {
    {
        let mut p = Probe::default();
        if let Some(Json::Arr(names)) = j.get("in_scope") {
            for n in names {
                let kind = n.get("kind").and_then(|x| x.as_str());
                if matches!(kind, Some("variable" | "parameter" | "result"))
                    && let (Some(name), Some(ty)) = (
                        n.get("name").and_then(|x| x.as_str()),
                        n.get("type").and_then(|x| x.as_str()),
                    )
                {
                    p.locals.push((name.to_string(), ty.to_string()));
                }
            }
        }
        if let Some(Json::Arr(es)) = j.get("effects") {
            p.effects = es
                .iter()
                .filter_map(|e| e.as_str().map(str::to_string))
                .collect();
        }
        p
    }
}

/// The `import` lines and the `type` and `enum` declarations of a text, each from its
/// first token to the end of its last, found by their tokens: what parses of a buffer
/// whose functions do not.
fn skeleton(text: &str) -> String {
    let toks = lex(text, 0).unwrap_or_default();
    let mut out = String::new();
    let mut depth = 0i32;
    let mut i = 0;
    while i < toks.len() {
        match toks[i].tok {
            Tok::LBrace | Tok::LParen | Tok::LBracket => depth += 1,
            Tok::RBrace | Tok::RParen | Tok::RBracket => depth -= 1,
            Tok::Import if depth == 0 => {
                let line = text[toks[i].start..]
                    .find('\n')
                    .map_or(text.len(), |k| toks[i].start + k);
                out.push_str(&text[toks[i].start..line]);
                out.push('\n');
            }
            Tok::Type | Tok::Enum if depth == 0 => {
                let start = match i.checked_sub(1).map(|k| &toks[k].tok) {
                    Some(Tok::Pub) => toks[i - 1].start,
                    _ => toks[i].start,
                };
                // To the `}` that closes the declaration's `{`.
                let mut d = 0;
                let mut k = i;
                while k < toks.len() {
                    match toks[k].tok {
                        Tok::LBrace => d += 1,
                        Tok::RBrace => {
                            d -= 1;
                            if d == 0 {
                                break;
                            }
                        }
                        Tok::Fn | Tok::Test if d == 0 => break,
                        _ => {}
                    }
                    k += 1;
                }
                if k < toks.len() && toks[k].tok == Tok::RBrace {
                    out.push_str(&text[start..toks[k].end]);
                    out.push('\n');
                    i = k + 1;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// The top-level `fn`, `type` and `enum` names of a text, from its tokens.
fn scan(text: &str) -> Vec<(String, u8)> {
    let toks = lex(text, 0).unwrap_or_default();
    let mut depth = 0i32;
    let mut out = vec![];
    for (i, t) in toks.iter().enumerate() {
        match t.tok {
            Tok::LBrace | Tok::LParen | Tok::LBracket => depth += 1,
            Tok::RBrace | Tok::RParen | Tok::RBracket => depth -= 1,
            Tok::Fn | Tok::Type | Tok::Enum if depth == 0 => {
                if let Some(Tok::Ident(n)) = toks.get(i + 1).map(|t| &t.tok) {
                    let kind = match t.tok {
                        Tok::Fn => FUNCTION,
                        Tok::Type => STRUCT,
                        _ => ENUM,
                    };
                    out.push((n.clone(), kind));
                }
            }
            _ => {}
        }
    }
    out
}

// ---------- the items ----------

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").to_string()
}

fn fn_item(f: &FnDecl, all: &str, rank: u8, cx: &Scope) -> Item {
    let mut it = Item::new(&f.name, FUNCTION, rank)
        .detail(first_line(&nav::signature(f)))
        .doc(nav::doc_comment(all, f.at));
    if let Some(n) = cx.allowed(&f.uses) {
        it.note = Some(n);
        it.rank = NEEDS;
    }
    it
}

/// The items of a module: all of them, or only the `pub` ones.
fn items_of(p: &Program, all: &str, only_pub: bool, rank: u8, cx: &Scope) -> Vec<Item> {
    let mut out = vec![];
    for f in p.fns.iter().chain(&p.intrinsics) {
        if (!only_pub || f.is_pub) && !f.name.starts_with("__") {
            out.push(fn_item(f, all, rank, cx));
        }
    }
    for t in p.types.iter().filter(|t| !only_pub || t.is_pub) {
        out.push(
            Item::new(&t.name, STRUCT, rank)
                .detail(format!("type {}", t.name))
                .doc(nav::doc_comment(all, t.at)),
        );
    }
    for e in p.enums.iter().filter(|e| !only_pub || e.is_pub) {
        out.push(
            Item::new(&e.name, ENUM, rank)
                .detail(format!("enum {}", e.name))
                .doc(nav::doc_comment(all, e.at)),
        );
        for v in &e.variants {
            out.push(Item::new(&v.name, VARIANT, rank).detail(format!(
                "{} (enum {})",
                nav::variant_text(v),
                e.name
            )));
        }
    }
    out
}

/// The names in scope at the cursor.
fn names(cx: &Scope, toks: &[Token], shape: &Shape) -> Vec<Item> {
    let mut out = vec![];
    let in_body = shape.body.is_some();
    // Locals: from the type checker, or from the tokens.
    if let Some(p) = &cx.probe {
        for (n, t) in &p.locals {
            out.push(Item::new(n, VARIABLE, LOCAL).detail(t.clone()));
        }
    } else if let Some(start) = shape.body {
        for (n, t) in token_locals(&toks[start..]) {
            let mut it = Item::new(&n, VARIABLE, LOCAL);
            if let Some(t) = t {
                it = it.detail(t);
            }
            out.push(it);
        }
    }
    // The module's own items.
    let us = cx.units();
    if let Some(u) = us.iter().find(|u| u.entry) {
        out.extend(items_of(u.ast, cx.all(), false, ITEM, cx));
    }
    for (n, k) in &cx.scanned {
        if !out.iter().any(|i| &i.label == n) {
            out.push(Item::new(n, *k, ITEM));
        }
    }
    for (name, path) in cx.imports() {
        out.push(Item::new(&name, MODULE, ITEM).detail(format!("import {path}")));
    }
    if in_body || !shape.open.is_empty() {
        for f in crate::builtins::FUNCTIONS {
            if crate::builtins::is_intrinsic(f.name) {
                continue;
            }
            let mut it = Item::new(f.name, FUNCTION, BUILTIN).detail(match f.effect {
                Some(e) => format!("{} uses {e}", f.signature),
                None => f.signature.to_string(),
            });
            if let Some(e) = f.effect
                && let Some(n) = cx.allowed(&[(e.to_string(), 0)])
            {
                it.note = Some(n);
                it.rank = NEEDS;
            }
            out.push(it);
        }
        // `None` is a value, not a function.
        out.push(Item::new("None", VARIANT, BUILTIN).detail("None (Option)"));
    }
    let words = if in_body || !shape.open.is_empty() {
        BODY_KEYWORDS
    } else {
        TOP_KEYWORDS
    };
    for w in words {
        out.push(Item::new(w, KEYWORD, WORD));
    }
    out
}

/// The parameters and `let`, `for` and lambda names in the tokens of a declaration up
/// to the cursor, with a type when it is written or plain from a literal.
fn token_locals(toks: &[Token]) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = vec![];
    let tok = |i: usize| toks.get(i).map(|t| &t.tok);
    let ident = |i: usize| match tok(i) {
        Some(Tok::Ident(s)) => Some(s.clone()),
        _ => None,
    };
    // The type written from token `i` to the next `,`, `)`, `=` or `{` at depth 0.
    let ty_from = |i: usize| -> Option<String> {
        let mut depth = 0;
        let mut parts = String::new();
        let mut k = i;
        while let Some(t) = tok(k) {
            match t {
                Tok::Lt | Tok::LParen => depth += 1,
                Tok::Gt | Tok::RParen if depth > 0 => depth -= 1,
                Tok::Comma | Tok::RParen | Tok::Eq | Tok::LBrace | Tok::Uses if depth == 0 => {
                    break;
                }
                _ => {}
            }
            parts.push_str(&match t {
                Tok::Ident(s) => s.clone(),
                Tok::Lt => "<".into(),
                Tok::Gt => ">".into(),
                Tok::Comma => ", ".into(),
                Tok::LParen => "(".into(),
                Tok::RParen => ")".into(),
                Tok::Dot => ".".into(),
                Tok::Arrow => " -> ".into(),
                _ => return None,
            });
            k += 1;
        }
        (!parts.is_empty()).then_some(parts)
    };
    let mut push = |n: String, t: Option<String>| {
        out.retain(|(x, _)| *x != n);
        out.push((n, t));
    };
    // The parameters: names before `:` in the first parentheses.
    let mut i = 0;
    while i < toks.len() && tok(i) != Some(&Tok::LParen) {
        i += 1;
    }
    let mut depth = 0;
    while i < toks.len() {
        match tok(i) {
            Some(Tok::LParen) => depth += 1,
            Some(Tok::RParen) => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Some(Tok::Colon) if depth == 1 => {
                if let Some(n) = i.checked_sub(1).and_then(ident) {
                    push(n, ty_from(i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    for k in i..toks.len() {
        match tok(k) {
            Some(Tok::Let) => {
                let at = if tok(k + 1) == Some(&Tok::Mut) {
                    k + 2
                } else {
                    k + 1
                };
                let Some(n) = ident(at) else { continue };
                let ty = if tok(at + 1) == Some(&Tok::Colon) {
                    ty_from(at + 2)
                } else if tok(at + 1) == Some(&Tok::Eq) {
                    match tok(at + 2) {
                        Some(Tok::Str(_)) => Some("Str".into()),
                        Some(Tok::Int(_)) => Some("Int".into()),
                        Some(Tok::Float(_)) => Some("Float".into()),
                        Some(Tok::True | Tok::False) => Some("Bool".into()),
                        Some(Tok::Ident(r))
                            if r.starts_with(char::is_uppercase)
                                && tok(at + 3) == Some(&Tok::LBrace) =>
                        {
                            Some(r.clone())
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                push(n, ty);
            }
            Some(Tok::For) => {
                let mut j = k + 1;
                while let Some(t) = tok(j) {
                    match t {
                        Tok::Ident(s) => push(s.clone(), None),
                        Tok::In => break,
                        _ => {}
                    }
                    j += 1;
                }
            }
            _ => {}
        }
    }
    out
}

/// The types: the program's records and enums, the imported modules (for
/// `json.Value`) and the built-in types.
fn types(cx: &Scope) -> Vec<Item> {
    let mut out = vec![];
    let us = cx.units();
    if let Some(u) = us.iter().find(|u| u.entry) {
        for i in items_of(u.ast, cx.all(), false, ITEM, cx) {
            if matches!(i.kind, STRUCT | ENUM) {
                out.push(i);
            }
        }
    }
    for (n, k) in &cx.scanned {
        if *k != FUNCTION && !out.iter().any(|i| &i.label == n) {
            out.push(Item::new(n, *k, ITEM));
        }
    }
    for (name, path) in cx.imports() {
        out.push(Item::new(&name, MODULE, ITEM).detail(format!("import {path}")));
    }
    for (t, _) in crate::builtins::TYPES {
        out.push(Item::new(t, STRUCT, BUILTIN).detail("built-in type"));
    }
    out
}

/// The effect labels a `uses` can name, but those already named.
fn effects(have: &[String]) -> Vec<Item> {
    crate::builtins::EFFECTS
        .iter()
        .filter(|(e, _)| !have.iter().any(|h| h == e))
        .map(|(e, what)| Item::new(e, CONSTANT, MEMBER).detail(*what))
        .collect()
}

/// After a dot: the members of a module, or the fields and methods of a value.
fn dot(cx: &Scope, toks: &[Token], chain: &[String], lit: Option<&str>) -> Vec<Item> {
    let local_type = |name: &str| -> Option<String> {
        if let Some(p) = &cx.probe {
            return p
                .locals
                .iter()
                .rev()
                .find(|(n, _)| n == name)
                .map(|(_, t)| t.clone());
        }
        let shape = Shape::of(toks);
        let start = shape.body?;
        token_locals(&toks[start..])
            .into_iter()
            .rev()
            .find(|(n, _)| n == name)
            .and_then(|(_, t)| t)
    };
    let is_local = |name: &str| match &cx.probe {
        Some(p) => p.locals.iter().any(|(n, _)| n == name),
        None => local_type(name).is_some(),
    };
    let ty = match (lit, chain.first()) {
        (Some(t), _) => Some(t.to_string()),
        (None, Some(first)) if chain.len() == 1 && !is_local(first) => {
            if let Some((_, path)) = cx.imports().into_iter().find(|(n, _)| n == first) {
                return module_members(cx, &path);
            }
            None
        }
        (None, Some(first)) => {
            let mut t = local_type(first);
            for f in &chain[1..] {
                t = t.and_then(|t| field_type(cx, &t, f));
            }
            t
        }
        (None, None) => None,
    };
    match ty {
        Some(ty) => members(cx, &ty),
        None => vec![],
    }
}

/// The fields of the record type `ty` and the built-in methods of its base type.
fn members(cx: &Scope, ty: &str) -> Vec<Item> {
    let base = ty.split('<').next().unwrap_or("").trim().to_string();
    let mut out = vec![];
    if let Some(t) = record(cx, &base) {
        for (f, ft) in &t.fields {
            out.push(Item::new(f, FIELD, LOCAL).detail(ft.to_string()));
        }
    }
    let mut seen: Vec<&str> = vec![];
    for (m, _) in crate::builtins::METHODS {
        if seen.contains(m) {
            continue;
        }
        seen.push(m);
        let sig = crate::types::method_signatures(m).into_iter().find(|s| {
            let recv = s.split('.').next().unwrap_or("");
            recv.split('<').next() == Some(base.as_str())
        });
        if let Some(s) = sig {
            out.push(Item::new(m, METHOD, MEMBER).detail(s));
        }
    }
    out
}

/// The record named `name` (`Line`, or `shop.cart.Line` as the checker shows it).
fn record<'u>(cx: &'u Scope, name: &str) -> Option<&'u TypeDecl> {
    for u in cx.units() {
        for t in &u.ast.types {
            if nav::qualified(&u, &t.name) == name || t.name == name {
                return Some(t);
            }
        }
    }
    None
}

/// The type of field `f` of the record type `ty`.
fn field_type(cx: &Scope, ty: &str, f: &str) -> Option<String> {
    let base = ty.split('<').next()?.trim();
    let t = record(cx, base)?;
    t.fields
        .iter()
        .find(|(n, _)| n == f)
        .map(|(_, ft)| ft.to_string())
}

/// The `pub` items of module `path`, with their docs.
fn module_members(cx: &Scope, path: &str) -> Vec<Item> {
    if let Some(name) = path.strip_prefix("std.") {
        let Some(src) = crate::modules::std_source(name) else {
            return vec![];
        };
        let Ok((p, _)) = crate::parser::parse_std_with_parens(src) else {
            return vec![];
        };
        return items_of(&p, src, true, MEMBER, cx);
    }
    let us = cx.units();
    let Some(u) = us.iter().find(|u| u.path == path) else {
        return vec![];
    };
    items_of(u.ast, cx.all(), true, MEMBER, cx)
}
