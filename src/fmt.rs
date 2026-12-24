//! `drics fmt`: the canonical formatter. It has no options (docs/PLAN.md, Section 3,
//! "One way"; Phase 1).
//!
//! The formatter prints the syntax tree again, so the layout depends only on the code,
//! its comments and where it has blank lines, not on how it was laid out before. It
//! keeps what the tree does not: comments (found between the tokens), the parentheses
//! that were written, number and string literals exactly as written, `x += v` and the
//! field shorthand `R { a }`.
//!
//! The rules, in brief:
//! - Four spaces per level. Lines up to 100 characters.
//! - A construct goes on one line when it fits. Otherwise a list (arguments, list and
//!   tuple elements, record fields, parameters) puts each item on its own line with a
//!   trailing comma; a last argument that is a function literal stays on the line and
//!   only its body breaks. A method chain that does not fit puts each `.method()` on its
//!   own line. A long `and`, `or` or arithmetic expression breaks before each operator
//!   of the same strength, each further operand indented once; after a `-` it breaks
//!   after the operator, since a line that starts with `-` starts a new statement.
//! - A block with one simple statement may stay on one line; the bodies of functions,
//!   tests, `for` and `while` always break. An `if`/`else` stays on one line only if it
//!   fits in 80 characters (`SMALL_IF`), a `match` only in 60 (`SMALL_MATCH`).
//! - A comment at the end of a line stays at the end of the line of the code it
//!   followed, also when a bracket after that code moves to a line of its own.
//! - `match` arms each end with a comma. Record fields go one per line, without commas;
//!   an enum goes on one line only if no variant holds a value.
//! - `requires` and `ensures` go on their own lines, indented, with `{` alone below them.
//! - One blank line between top-level items. Inside blocks and lists, a run of blank
//!   lines becomes one, and blank lines at the start and end of a block go.
//!
//! Every result is checked before it is returned: it must parse to the same syntax tree
//! (ignoring positions) and keep every comment, in order.

use std::collections::HashMap;
use std::process::ExitCode;
use std::sync::Arc;

use crate::ast::*;
use crate::diag::{Diag, SourceFile, render_human};
use crate::lexer::{Tok, Token, lex};

/// The widest line the formatter aims for.
pub const WIDTH: usize = 100;
const INDENT: usize = 4;
/// An `if`/`else` goes on one line only up to this width.
const SMALL_IF: usize = 80;
/// A `match` goes on one line only up to this width.
const SMALL_MATCH: usize = 60;

/// Why a file was not formatted.
#[derive(Debug)]
pub enum FmtError {
    /// The file does not lex or parse: its L- or P-code.
    Syntax(Diag),
    /// The formatter would have changed the program or lost a comment: a bug in the
    /// formatter. The file is left as it is.
    Internal(String),
}

#[derive(Debug, Clone)]
struct Comment {
    start: usize,
    end: usize,
    text: String,
    /// Nothing but spaces before it on its line.
    own_line: bool,
    /// A blank line between it and the code or comment before it.
    blank_before: bool,
}

/// Formats a whole file.
pub fn format_source(src: &str) -> Result<String, FmtError> {
    format_in(src, false)
}

/// `format_source` for a module of the standard library, which may declare `intrinsic fn`s
/// (RFC 0011, 2.3).
pub fn format_std_source(src: &str) -> Result<String, FmtError> {
    format_in(src, true)
}

fn format_in(src: &str, std_lib: bool) -> Result<String, FmtError> {
    let parse = if std_lib {
        crate::parser::parse_std_with_parens
    } else {
        crate::parser::parse_with_parens
    };
    let (prog, parens) = parse(src).map_err(FmtError::Syntax)?;
    let toks = lex(src, 0).map_err(FmtError::Syntax)?;
    let mut p = Printer::new(src, toks, &parens);
    let out = p.program(&prog);
    verify(src, &prog, &out, std_lib)?;
    Ok(out)
}

/// The comments of a file that lexes, in order, with their text.
fn comments(src: &str, toks: &[Token]) -> Vec<Comment> {
    let mut out: Vec<Comment> = vec![];
    let mut prev = 0;
    for t in toks {
        let gap = &src[prev..t.start];
        let mut i = 0;
        let mut last = prev;
        while let Some(k) = gap[i..].find("//") {
            let start = prev + i + k;
            let line_end = src[start..].find('\n').map_or(src.len(), |n| start + n);
            let before = &src[last..start];
            let line_start = src[..start].rfind('\n').map_or(0, |n| n + 1);
            let own_line = src[line_start..start].trim().is_empty();
            let blank_before = (last != 0 || !out.is_empty())
                && before.matches('\n').count() >= 2
                && before.trim().is_empty();
            out.push(Comment {
                start,
                end: line_end,
                text: src[start..line_end].trim_end().to_string(),
                own_line,
                blank_before,
            });
            last = line_end;
            i = line_end - prev;
            if i >= gap.len() {
                break;
            }
        }
        prev = t.end;
    }
    out
}

struct Printer<'a> {
    src: &'a str,
    toks: Vec<Token>,
    /// For each opening bracket token, the index of the token that closes it.
    close: HashMap<usize, usize>,
    parens: HashMap<(usize, usize), usize>,
    comments: Vec<Comment>,
    used: Vec<bool>,
}

/// An item of a comma-separated list: where it starts and ends in the source, and
/// how to print it.
#[derive(Clone, Copy)]
enum Item<'e> {
    Expr(&'e Expr),
    Field(&'e str, &'e Expr, Span, bool),
}

impl<'e> Item<'e> {
    fn at(&self) -> usize {
        match self {
            Item::Expr(e) => e.at,
            Item::Field(_, _, at, _) => *at,
        }
    }
}

/// How tightly an expression binds, for parentheses.
fn prec(e: &Expr) -> u8 {
    match &e.kind {
        ExprKind::Binary { op, .. } => match op {
            BinOp::Or => 1,
            BinOp::And => 2,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 4,
            BinOp::Add | BinOp::Sub => 5,
            BinOp::Mul | BinOp::Div | BinOp::Rem => 6,
        },
        ExprKind::Unary { op: UnOp::Not, .. } => 3,
        ExprKind::Unary { op: UnOp::Neg, .. } => 7,
        ExprKind::Call { .. }
        | ExprKind::Method { .. }
        | ExprKind::Field { .. }
        | ExprKind::Index { .. }
        | ExprKind::Try(_)
        | ExprKind::Apply { .. } => 8,
        _ => 9,
    }
}

fn op_prec(op: BinOp) -> u8 {
    match op {
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 4,
        BinOp::Add | BinOp::Sub => 5,
        BinOp::Mul | BinOp::Div | BinOp::Rem => 6,
    }
}

fn width(s: &str) -> usize {
    s.chars().count()
}

/// The width of the first line of `s`.
fn first_width(s: &str) -> usize {
    width(s.split('\n').next().unwrap_or(""))
}

/// The width of the last line of `s`.
fn last_width(s: &str) -> usize {
    width(s.rsplit('\n').next().unwrap_or(""))
}

fn pad(n: usize) -> String {
    " ".repeat(n)
}

/// True if the last line of `out` ends in a `//` comment (outside any string).
fn ends_in_comment(out: &str) -> bool {
    let line = out.rsplit('\n').next().unwrap_or("");
    let mut in_str = false;
    let mut esc = false;
    let cs: Vec<char> = line.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if *c == '\\' {
                esc = true;
            } else if *c == '"' {
                in_str = false;
            }
        } else if *c == '"' {
            in_str = true;
        } else if *c == '/' && cs.get(i + 1) == Some(&'/') {
            return true;
        }
    }
    false
}

/// Lines up the comments at the ends of consecutive lines, one space after the longest
/// code among them. A single such comment gets one space. Lines inside a string on
/// several lines are left alone.
fn align_comments(text: &str) -> String {
    // For each line: where its trailing comment starts (in characters), if it has one
    // after code.
    let mut marks: Vec<Option<(usize, usize)>> = vec![];
    let mut in_str = false;
    for line in text.split('\n') {
        let starts_in_str = in_str;
        let cs: Vec<char> = line.chars().collect();
        let mut esc = false;
        let mut found = None;
        let mut i = 0;
        while i < cs.len() {
            let c = cs[i];
            if in_str {
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
            } else if c == '"' {
                in_str = true;
            } else if c == '/' && cs.get(i + 1) == Some(&'/') {
                found = Some(i);
                break;
            }
            i += 1;
        }
        let mark = found.and_then(|k| {
            let code: String = cs[..k].iter().collect();
            let code_w = width(code.trim_end());
            (!starts_in_str && !code.trim().is_empty()).then_some((code_w, k))
        });
        marks.push(mark);
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let mut i = 0;
    while i < lines.len() {
        if marks[i].is_none() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < lines.len() && marks[j].is_some() {
            j += 1;
        }
        let col = (i..j).map(|k| marks[k].unwrap().0).max().unwrap_or(0) + 1;
        for k in i..j {
            let (code_w, at) = marks[k].unwrap();
            let cs: Vec<char> = lines[k].chars().collect();
            let code: String = cs[..at].iter().collect();
            let comment: String = cs[at..].iter().collect();
            let code = code.trim_end();
            debug_assert_eq!(code_w, width(code));
            out[k] = format!("{code}{}{comment}", pad(col - width(code)));
        }
        i = j;
    }
    out.join("\n")
}

/// Whether the last line of `out` has code on it (so a trailing comment can follow).
fn last_line_has_code(out: &str) -> bool {
    !out.rsplit('\n').next().unwrap_or("").trim().is_empty()
}

/// The string literal for a pattern's text, with the escapes the lexer reads.
fn escape(s: &str) -> String {
    let mut out = String::from("\"");
    let cs: Vec<char> = s.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '$' if cs.get(i + 1) == Some(&'{') => out.push_str("\\$"),
            c => out.push(*c),
        }
    }
    out.push('"');
    out
}

fn is_numeric_field(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Field { name, .. } if name.starts_with(|c: char| c.is_ascii_digit()))
}

/// A statement that can stand in a one-line block.
fn simple_stmt(s: &Stmt) -> bool {
    matches!(
        s,
        Stmt::Expr(_)
            | Stmt::Discard(_)
            | Stmt::Return { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Assign { .. }
            | Stmt::Expect { .. }
    )
}

impl<'a> Printer<'a> {
    fn new(src: &'a str, toks: Vec<Token>, parens: &[(usize, usize)]) -> Self {
        let mut close = HashMap::new();
        let mut stack = vec![];
        for (i, t) in toks.iter().enumerate() {
            match t.tok {
                Tok::LParen | Tok::LBrace | Tok::LBracket => stack.push(i),
                Tok::RParen | Tok::RBrace | Tok::RBracket => {
                    if let Some(o) = stack.pop() {
                        close.insert(o, i);
                    }
                }
                _ => {}
            }
        }
        let mut counts = HashMap::new();
        for p in parens {
            *counts.entry(*p).or_insert(0) += 1;
        }
        let comments = comments(src, &toks);
        let used = vec![false; comments.len()];
        Printer {
            src,
            toks,
            close,
            parens: counts,
            comments,
            used,
        }
    }

    // ---------- tokens ----------

    /// The index of the first token that starts at or after `off`.
    fn tok_from(&self, off: usize) -> usize {
        self.toks.partition_point(|t| t.start < off)
    }

    /// The end of the last token that starts before `off`.
    fn end_before(&self, off: usize) -> usize {
        let i = self.tok_from(off);
        if i == 0 { 0 } else { self.toks[i - 1].end }
    }

    /// The first `{` at or after `off`, and where its `}` starts.
    fn brace_after(&self, off: usize) -> (usize, usize) {
        let mut i = self.tok_from(off);
        while i < self.toks.len() && self.toks[i].tok != Tok::LBrace {
            i += 1;
        }
        let open = self.toks.get(i).map_or(self.src.len(), |t| t.start);
        let close = self
            .close
            .get(&i)
            .map_or(self.src.len(), |c| self.toks[*c].start);
        (open, close)
    }

    fn tok_is(&self, off: usize, t: &Tok) -> bool {
        self.toks
            .get(self.tok_from(off))
            .is_some_and(|x| x.start == off && x.tok == *t)
    }

    /// The token after the one that starts at `off`.
    fn next_tok(&self, off: usize) -> Option<&Token> {
        self.toks.get(self.tok_from(off) + 1)
    }

    // ---------- comments ----------

    fn has_comment(&self, lo: usize, hi: usize) -> bool {
        self.comments.iter().any(|c| lo <= c.start && c.start < hi)
    }

    /// Prints the unused comments that start in `lo..hi`: a comment that followed code
    /// on its line goes at the end of the last line of `out`, and the others on their
    /// own lines, at `ind`. Blank lines before comments are kept when `blank` is set.
    /// Returns where the last of them ended, or `lo`.
    fn gap(&mut self, out: &mut String, lo: usize, hi: usize, ind: usize, blank: bool) -> usize {
        let mut last = lo;
        for k in 0..self.comments.len() {
            let c = &self.comments[k];
            if self.used[k] || c.start < lo || c.start >= hi {
                continue;
            }
            self.used[k] = true;
            let text = c.text.clone();
            if !c.own_line && last_line_has_code(out) && !ends_in_comment(out) {
                out.push(' ');
                out.push_str(&text);
            } else {
                if last_line_has_code(out) {
                    if blank && c.blank_before {
                        out.push('\n');
                    }
                    out.push('\n');
                }
                out.push_str(&pad(ind));
                out.push_str(&text);
            }
            last = c.end;
        }
        last
    }

    /// Keeps a trailing comment on the line of the code it followed when the formatter
    /// puts the closing bracket at `close` on a line of its own. In the source the
    /// bracket was on the same line as the code before it, and the comment came after
    /// it (and after any more closing brackets, `,` or `;` on that line), as in
    /// `fn tax(o: Order) -> Int { o.total / 10 } // 10 percent`: the comment goes at
    /// the end of `out`, after that code, instead of after the bracket.
    fn trailing_to_last_line(&mut self, out: &mut String, close: usize) {
        let i = self.tok_from(close);
        if i == 0 || self.toks.get(i).is_none_or(|t| t.start != close) {
            return;
        }
        let same_line = |a: usize, b: usize| !self.src[a.min(b)..b].contains('\n');
        let before = &self.toks[i - 1];
        if matches!(before.tok, Tok::LParen | Tok::LBrace | Tok::LBracket)
            || !same_line(before.end, close)
        {
            return;
        }
        let mut j = i;
        while let Some(n) = self.toks.get(j + 1)
            && matches!(
                n.tok,
                Tok::RParen | Tok::RBrace | Tok::RBracket | Tok::Comma | Tok::Semi
            )
            && same_line(self.toks[j].end, n.start)
        {
            j += 1;
        }
        let after = self.toks[j].end;
        let next = self.toks.get(j + 1).map_or(self.src.len(), |t| t.start);
        let Some(k) = (0..self.comments.len()).find(|&k| {
            let c = &self.comments[k];
            !self.used[k] && !c.own_line && after <= c.start && c.start < next
        }) else {
            return;
        };
        if !same_line(after, self.comments[k].start)
            || !last_line_has_code(out)
            || ends_in_comment(out)
        {
            return;
        }
        self.used[k] = true;
        out.push(' ');
        out.push_str(&self.comments[k].text);
    }

    /// True if the source has a blank line in `lo..hi` (which holds no code).
    fn blank_in(&self, lo: usize, hi: usize) -> bool {
        if lo >= hi {
            return false;
        }
        let gap = &self.src[lo..hi];
        // Only the space after the last comment counts.
        let tail = match gap.rfind("//") {
            Some(k) => {
                let from = gap[k..].find('\n').map_or(gap.len(), |n| k + n);
                &gap[from..]
            }
            None => gap,
        };
        tail.matches('\n').count() >= 2
    }

    /// Starts a new line at `ind`, with a blank line before it if `blank`.
    fn newline(out: &mut String, ind: usize, blank: bool) {
        if blank {
            out.push('\n');
        }
        out.push('\n');
        out.push_str(&pad(ind));
    }

    // ---------- the program ----------

    fn program(&mut self, prog: &Program) -> String {
        enum It<'p> {
            Type(&'p TypeDecl),
            Enum(&'p EnumDecl),
            Fn(&'p FnDecl),
            Test(&'p TestDecl),
            Intrinsic(&'p FnDecl),
        }
        // A `pub` item starts at `pub`, the token before the one its `at` names.
        let start = |at: usize, is_pub: bool| {
            let i = self.tok_from(at);
            if is_pub && i > 0 {
                self.toks[i - 1].start
            } else {
                at
            }
        };
        let mut items: Vec<(usize, It)> = vec![];
        items.extend(
            prog.types
                .iter()
                .map(|d| (start(d.at, d.is_pub), It::Type(d))),
        );
        items.extend(
            prog.enums
                .iter()
                .map(|d| (start(d.at, d.is_pub), It::Enum(d))),
        );
        items.extend(prog.fns.iter().map(|d| (start(d.at, d.is_pub), It::Fn(d))));
        items.extend(prog.tests.iter().map(|d| (d.at, It::Test(d))));
        items.extend(prog.intrinsics.iter().map(|d| (d.at, It::Intrinsic(d))));
        items.sort_by_key(|(at, _)| *at);
        let mut out = String::new();
        let mut prev = 0;
        // The imports come first, one per line, sorted by module path, then a blank
        // line (RFC 0009, 8.5). Comments among them follow the sorted lines.
        let after_imports = !prog.imports.is_empty();
        if let (Some(first), Some(last)) = (prog.imports.first(), prog.imports.last()) {
            let last_comment = self.gap(&mut out, 0, first.at, 0, true);
            if !out.is_empty() {
                Self::newline(&mut out, 0, self.blank_in(last_comment, first.at));
            }
            let mut sorted: Vec<&Import> = prog.imports.iter().collect();
            sorted.sort_by_key(|i| i.dotted());
            let mut lines: Vec<String> = vec![];
            for i in sorted {
                let mut line = match &i.alias {
                    Some(a) => format!("import {} as {a}", i.dotted()),
                    None => format!("import {}", i.dotted()),
                };
                // A comment after the import on its line stays with it.
                let eol = self.src[i.end..]
                    .find('\n')
                    .map_or(self.src.len(), |k| i.end + k);
                for k in 0..self.comments.len() {
                    let c = &self.comments[k];
                    if !self.used[k] && !c.own_line && i.end <= c.start && c.start < eol {
                        self.used[k] = true;
                        line.push(' ');
                        line.push_str(&c.text);
                    }
                }
                lines.push(line);
            }
            out.push_str(&lines.join("\n"));
            let end = last.end;
            self.gap(&mut out, first.at, end, 0, false);
            prev = end;
        }
        for (i, (at, item)) in items.iter().enumerate() {
            let next = items.get(i + 1).map_or(self.src.len(), |n| n.0);
            let end = self.end_before(next).max(*at);
            let before = out.len();
            let last = self.gap(&mut out, prev, *at, 0, true);
            if !out.is_empty() {
                // A comment on its own line above an item stays attached to it unless a
                // blank line separated them; otherwise items are a blank line apart.
                let own_comment = out[before..].contains('\n') || (i == 0 && out.len() > before);
                let blank = if own_comment {
                    self.blank_in(last, *at) || (i == 0 && after_imports && last == prev)
                } else {
                    i > 0 || after_imports
                };
                Self::newline(&mut out, 0, blank);
            }
            let is_pub = match item {
                It::Type(d) => d.is_pub,
                It::Enum(d) => d.is_pub,
                It::Fn(d) => d.is_pub,
                It::Test(_) | It::Intrinsic(_) => false,
            };
            if is_pub {
                out.push_str("pub ");
            }
            let text = match item {
                It::Type(d) => self.type_decl(d, end),
                It::Enum(d) => self.enum_decl(d, end),
                It::Fn(d) => self.fn_decl(d),
                It::Test(d) => self.test_decl(d),
                It::Intrinsic(d) => self.intrinsic_decl(d),
            };
            out.push_str(&text);
            // Comments inside the item that no part of it printed.
            self.gap(&mut out, *at, end, 0, false);
            prev = end;
        }
        self.gap(&mut out, prev, self.src.len() + 1, 0, true);
        // Every comment is printed somewhere.
        self.gap(&mut out, 0, self.src.len() + 1, 0, false);
        let mut out = align_comments(out.trim_end());
        if !out.is_empty() {
            out.push('\n');
        }
        out
    }

    fn type_params(&self, ps: &[TypeParam]) -> String {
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

    /// A written type. `inner` is set where a comma may follow, so a function type with
    /// `uses` needs parentheses to end its effect list.
    fn ty(&self, t: &TypeRef, inner: bool) -> String {
        if t.is_fn() {
            let (ret, params) = t.args.split_last().unwrap();
            let ps: Vec<String> = params.iter().map(|p| self.ty(p, true)).collect();
            let mut s = format!("Fn({})", ps.join(", "));
            // `-> Unit` that was not written has the position of `Fn` itself.
            if !(ret.name == "Unit" && ret.args.is_empty() && ret.at == t.at) {
                let r = self.ty(ret, false);
                if ret.is_fn() && !ret.uses.is_empty() && !t.uses.is_empty() {
                    s.push_str(&format!(" -> ({r})"));
                } else {
                    s.push_str(&format!(" -> {r}"));
                }
            }
            if !t.uses.is_empty() {
                s.push_str(&format!(" uses {}", t.uses.join(", ")));
                if inner {
                    return format!("({s})");
                }
            }
            return s;
        }
        if t.name == "Tuple" && !t.args.is_empty() {
            let ps: Vec<String> = t.args.iter().map(|a| self.ty(a, true)).collect();
            return format!("({})", ps.join(", "));
        }
        if t.args.is_empty() {
            return t.name.clone();
        }
        let ps: Vec<String> = t.args.iter().map(|a| self.ty(a, true)).collect();
        format!("{}<{}>", t.name, ps.join(", "))
    }

    /// The start of the field whose type starts at `ty_at`: the name two tokens before.
    fn field_start(&self, ty_at: usize) -> usize {
        let i = self.tok_from(ty_at);
        if i >= 2 {
            self.toks[i - 2].start
        } else {
            ty_at
        }
    }

    fn type_decl(&mut self, d: &TypeDecl, end: usize) -> String {
        let mut out = format!("type {}{} {{", d.name, self.type_params(&d.type_params));
        if d.fields.is_empty() && !self.has_comment(d.at, end) {
            out.push('}');
            return out;
        }
        let (open, close) = self.brace_after(d.at);
        let starts: Vec<usize> = d
            .fields
            .iter()
            .map(|(_, t)| self.field_start(t.at))
            .collect();
        let mut prev = open + 1;
        for (i, (name, t)) in d.fields.iter().enumerate() {
            let last = self.gap(&mut out, prev, starts[i], INDENT, i > 0);
            let blank = i > 0 && self.blank_in(last.max(prev), starts[i]);
            Self::newline(&mut out, INDENT, blank);
            out.push_str(&format!("{name}: {}", self.ty(t, false)));
            prev = self.end_before(starts.get(i + 1).copied().unwrap_or(close));
        }
        self.gap(&mut out, prev, close, INDENT, false);
        self.trailing_to_last_line(&mut out, close);
        out.push_str("\n}");
        out
    }

    fn enum_decl(&mut self, d: &EnumDecl, end: usize) -> String {
        let head = format!("enum {}{} {{", d.name, self.type_params(&d.type_params));
        let variant = |p: &Self, v: &Variant| {
            if v.fields.is_empty() {
                v.name.clone()
            } else {
                let fs: Vec<String> = v.fields.iter().map(|f| p.ty(f, true)).collect();
                format!("{}({})", v.name, fs.join(", "))
            }
        };
        if d.variants.is_empty() && !self.has_comment(d.at, end) {
            return format!("{head}}}");
        }
        if d.variants.iter().all(|v| v.fields.is_empty()) && !self.has_comment(d.at, end) {
            let vs: Vec<String> = d.variants.iter().map(|v| variant(self, v)).collect();
            let flat = format!("{head} {} }}", vs.join(", "));
            if width(&flat) <= WIDTH {
                return flat;
            }
        }
        let (open, close) = self.brace_after(d.at);
        let mut out = head;
        let mut prev = open + 1;
        for (i, v) in d.variants.iter().enumerate() {
            let last = self.gap(&mut out, prev, v.at, INDENT, i > 0);
            let blank = i > 0 && self.blank_in(last.max(prev), v.at);
            Self::newline(&mut out, INDENT, blank);
            out.push_str(&variant(self, v));
            out.push(',');
            prev = self.end_before(d.variants.get(i + 1).map_or(close, |n| n.at));
        }
        self.gap(&mut out, prev, close, INDENT, false);
        self.trailing_to_last_line(&mut out, close);
        out.push_str("\n}");
        out
    }

    fn uses(&self, uses: &[(String, Span)]) -> String {
        if uses.is_empty() {
            String::new()
        } else {
            let us: Vec<&str> = uses.iter().map(|(u, _)| u.as_str()).collect();
            format!(" uses {}", us.join(", "))
        }
    }

    /// `intrinsic fn name(params) -> R uses E`: a signature on one line, with no body.
    fn intrinsic_decl(&mut self, f: &FnDecl) -> String {
        let params: Vec<String> = f
            .params
            .iter()
            .map(|p| format!("{}: {}", p.name, self.ty(&p.ty, false)))
            .collect();
        let mut out = format!(
            "intrinsic fn {}{}({})",
            f.name,
            self.type_params(&f.type_params),
            params.join(", ")
        );
        if let Some(r) = &f.ret {
            out.push_str(&format!(" -> {}", self.ty(r, false)));
        }
        out.push_str(&self.uses(&f.uses));
        out
    }

    fn fn_decl(&mut self, f: &FnDecl) -> String {
        let head = format!("fn {}{}", f.name, self.type_params(&f.type_params));
        let params: Vec<String> = f
            .params
            .iter()
            .map(|p| format!("{}: {}", p.name, self.ty(&p.ty, false)))
            .collect();
        let mut tail = String::new();
        if let Some(r) = &f.ret {
            tail.push_str(&format!(" -> {}", self.ty(r, false)));
        }
        tail.push_str(&self.uses(&f.uses));
        let contracts = !f.requires.is_empty() || !f.ensures.is_empty();
        let brace = if contracts { "" } else { " {" };
        let flat = format!("{head}({}){tail}", params.join(", "));
        // The parameter list's brackets, for the comments inside it (erratum E47).
        let mut i = self.tok_from(f.at);
        while i < self.toks.len() && self.toks[i].tok != Tok::LParen {
            i += 1;
        }
        let (open, close) = match (self.toks.get(i), self.close.get(&i)) {
            (Some(o), Some(c)) => (o.end, self.toks[*c].start),
            _ => (f.at, f.at),
        };
        let commented = self.has_comment(open, close);
        let mut out = if (width(&flat) + width(brace) <= WIDTH || params.is_empty()) && !commented {
            flat
        } else {
            let mut s = format!("{head}(");
            let mut prev = open;
            for (k, p) in params.iter().enumerate() {
                let at = f.params[k].at;
                let last = self.gap(&mut s, prev, at, INDENT, k > 0);
                let blank = k > 0 && self.blank_in(last.max(prev), at);
                Self::newline(&mut s, INDENT, blank);
                s.push_str(p);
                s.push(',');
                let next = f.params.get(k + 1).map_or(close, |n| n.at);
                let end = self.end_before(next).max(at);
                self.gap(&mut s, at, end, INDENT, false);
                prev = end;
            }
            self.gap(&mut s, prev, close, INDENT, false);
            self.trailing_to_last_line(&mut s, close);
            s.push_str(&format!("\n){tail}"));
            s
        };
        let mut x = f.at;
        for c in f.requires.iter().chain(&f.ensures) {
            x = x.max(c.expr.end);
        }
        for (_, at) in &f.uses {
            x = x.max(*at);
        }
        // Contracts, in the order written.
        let mut cs: Vec<(&str, &Contract)> = f
            .requires
            .iter()
            .map(|c| ("requires", c))
            .chain(f.ensures.iter().map(|c| ("ensures", c)))
            .collect();
        cs.sort_by_key(|(_, c)| c.expr.at);
        let mut prev = f.at;
        for (kw, c) in cs {
            let kw_at = self.contract_kw(c.expr.at, c.expr.at);
            self.gap(&mut out, prev, kw_at, INDENT, false);
            out.push('\n');
            out.push_str(&pad(INDENT));
            let col = INDENT + kw.len() + 1;
            let e = self.expr(&c.expr, INDENT, col, 0);
            out.push_str(&format!("{kw} {e}"));
            prev = c.expr.end;
        }
        let (open, close) = self.brace_after(x);
        self.gap(&mut out, prev, open, INDENT, false);
        if contracts {
            out.push('\n');
        } else {
            out.push(' ');
        }
        let body = self.block_broken(&f.body, open, close, 0);
        out.push_str(&body);
        out
    }

    /// The `requires` or `ensures` keyword before a contract (past any `(`).
    fn contract_kw(&self, guess: usize, expr_at: usize) -> usize {
        let mut i = self.tok_from(expr_at);
        while i > 0 {
            i -= 1;
            if matches!(self.toks[i].tok, Tok::Requires | Tok::Ensures) {
                return self.toks[i].start;
            }
            if self.toks[i].tok != Tok::LParen {
                break;
            }
        }
        guess
    }

    fn test_decl(&mut self, t: &TestDecl) -> String {
        let name_tok = self.next_tok(t.at).cloned();
        let name = name_tok.map_or_else(
            || format!("\"{}\"", t.name),
            |tk| self.src[tk.start..tk.end].to_string(),
        );
        let mut out = format!("test {name}{} ", self.uses(&t.uses));
        let (open, close) = self.brace_after(t.at);
        out.push_str(&self.block_broken(&t.body, open, close, 0));
        out
    }

    // ---------- statements and blocks ----------

    /// Where a statement starts in the source.
    fn stmt_start(&self, s: &Stmt) -> usize {
        let base = match s {
            Stmt::Let { at, .. }
            | Stmt::LetPat { at, .. }
            | Stmt::Assign { at, .. }
            | Stmt::Return { at, .. }
            | Stmt::For { at, .. }
            | Stmt::Expect { at, .. }
            | Stmt::Break { at }
            | Stmt::Continue { at } => return *at,
            Stmt::While { cond, .. } => cond.at,
            Stmt::Expr(e) | Stmt::Discard(e) => e.at,
        };
        let mut i = self.tok_from(base);
        while i > 0 && self.toks[i - 1].tok == Tok::LParen {
            i -= 1;
        }
        if matches!(s, Stmt::While { .. }) && i > 0 && self.toks[i - 1].tok == Tok::While {
            i -= 1;
        }
        self.toks.get(i).map_or(base, |t| t.start)
    }

    /// A block on several lines: `{`, each statement at `ind + 4`, and `}` at `ind`.
    /// `open` and `close` are where its braces are.
    fn block_broken(&mut self, b: &Block, open: usize, close: usize, ind: usize) -> String {
        let inner = ind + INDENT;
        let mut out = String::from("{");
        let starts: Vec<usize> = b.iter().map(|s| self.stmt_start(s)).collect();
        let mut prev = open + 1;
        for (i, s) in b.iter().enumerate() {
            let st = starts[i];
            let last = self.gap(&mut out, prev, st, inner, i > 0);
            let blank = i > 0 && self.blank_in(last.max(prev), st);
            Self::newline(&mut out, inner, blank);
            let text = self.stmt(s, inner);
            out.push_str(&text);
            let next = starts.get(i + 1).copied().unwrap_or(close);
            let end = self.end_before(next).max(st);
            // Comments inside the statement that it did not print.
            self.gap(&mut out, st, end, inner, false);
            prev = end;
        }
        self.gap(&mut out, prev, close, inner, false);
        if out == "{" {
            out.push('}');
            return out;
        }
        self.trailing_to_last_line(&mut out, close);
        out.push('\n');
        out.push_str(&pad(ind));
        out.push('}');
        out
    }

    /// A block on one line, if it can be: no comments, and at most one simple statement.
    fn block_flat(&self, b: &Block, open: usize, close: usize) -> Option<String> {
        if self.has_comment(open, close) {
            return None;
        }
        match b.as_slice() {
            [] => Some("{}".into()),
            [s] if simple_stmt(s) => Some(format!("{{ {} }}", self.stmt_flat(s)?)),
            _ => None,
        }
    }

    /// A block: on one line if it fits in `room` columns, otherwise broken.
    fn block(&mut self, b: &Block, open: usize, close: usize, ind: usize, room: usize) -> String {
        if let Some(f) = self.block_flat(b, open, close)
            && width(&f) <= room
        {
            return f;
        }
        self.block_broken(b, open, close, ind)
    }

    /// The operator of `x += v`, if the assignment was written that way.
    fn compound(&self, target: &Expr) -> Option<&'static str> {
        let t = self.toks.get(self.tok_from(target.end))?;
        Some(match t.tok {
            Tok::PlusEq => "+=",
            Tok::MinusEq => "-=",
            Tok::StarEq => "*=",
            Tok::SlashEq => "/=",
            _ => return None,
        })
    }

    fn assigned<'e>(&self, target: &Expr, value: &'e Expr) -> (&'static str, &'e Expr) {
        if let Some(op) = self.compound(target)
            && let ExprKind::Binary { right, .. } = &value.kind
        {
            return (op, right);
        }
        ("=", value)
    }

    fn let_head(&self, s: &Stmt) -> String {
        match s {
            Stmt::Let {
                name, mutable, ty, ..
            } => {
                let m = if *mutable { "mut " } else { "" };
                let t = ty
                    .as_ref()
                    .map(|t| format!(": {}", self.ty(t, false)))
                    .unwrap_or_default();
                format!("let {m}{name}{t} = ")
            }
            Stmt::LetPat { pat, .. } => format!("let {} = ", self.pat(pat)),
            _ => String::new(),
        }
    }

    /// A statement on one line, if it can be.
    fn stmt_flat(&self, s: &Stmt) -> Option<String> {
        Some(match s {
            Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => {
                format!("{}{}", self.let_head(s), self.flat(value)?)
            }
            Stmt::Assign { target, value, .. } => {
                let (op, v) = self.assigned(target, value);
                format!("{} {op} {}", self.flat(target)?, self.flat(v)?)
            }
            Stmt::Return { value: None, .. } => "return".into(),
            Stmt::Return { value: Some(v), .. } => format!("return {}", self.flat(v)?),
            Stmt::Break { .. } => "break".into(),
            Stmt::Continue { .. } => "continue".into(),
            Stmt::Expect { expr, .. } => format!("expect {}", self.flat(expr)?),
            Stmt::Expr(e) => self.flat(e)?,
            Stmt::Discard(e) => format!("{};", self.flat(e)?),
            Stmt::While { .. } | Stmt::For { .. } => return None,
        })
    }

    /// A statement whose first line starts at column `ind`.
    fn stmt(&mut self, s: &Stmt, ind: usize) -> String {
        match s {
            Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => {
                let head = self.let_head(s);
                let v = self.expr(value, ind, ind + width(&head), 0);
                format!("{head}{v}")
            }
            Stmt::Assign { target, value, .. } => {
                let (op, v) = self.assigned(target, value);
                let t = self.expr(target, ind, ind, 0);
                let col = ind + last_width(&t) + op.len() + 2;
                let v = self.expr(v, ind, col, 0);
                format!("{t} {op} {v}")
            }
            Stmt::Return { value: None, .. } => "return".into(),
            Stmt::Return { value: Some(v), .. } => {
                format!("return {}", self.expr(v, ind, ind + 7, 0))
            }
            Stmt::Break { .. } => "break".into(),
            Stmt::Continue { .. } => "continue".into(),
            Stmt::Expect { expr, .. } => format!("expect {}", self.expr(expr, ind, ind + 7, 0)),
            Stmt::Expr(e) => self.expr(e, ind, ind, 0),
            Stmt::Discard(e) => format!("{};", self.expr(e, ind, ind, 1)),
            Stmt::While { cond, body } => {
                let c = self.expr(cond, ind, ind + 6, 2);
                let (open, close) = self.brace_after(cond.end);
                let b = self.block_broken(body, open, close, ind);
                format!("while {c} {b}")
            }
            Stmt::For {
                var,
                pat,
                iter,
                body,
                ..
            } => {
                // `for (a, b) in pairs`: the parser's `let (a, b) = ...` is not printed.
                let (head, body) = match pat {
                    Some(p) => (format!("for {} in ", self.pat(p)), &body[1..]),
                    None => (format!("for {var} in "), &body[..]),
                };
                let it = self.expr(iter, ind, ind + width(&head), 2);
                let (open, close) = self.brace_after(iter.end);
                let b = self.block_broken(&body.to_vec(), open, close, ind);
                format!("{head}{it} {b}")
            }
        }
    }

    // ---------- patterns ----------

    fn pat(&self, p: &Pat) -> String {
        match p {
            Pat::Wild => "_".into(),
            Pat::Bind(n) => n.clone(),
            Pat::Int(n) => n.to_string(),
            Pat::Str(s) => escape(s),
            Pat::Bool(b) => b.to_string(),
            Pat::Ok(x) => format!("Ok({})", self.pat(x)),
            Pat::Err(x) => format!("Err({})", self.pat(x)),
            Pat::Some(x) => format!("Some({})", self.pat(x)),
            Pat::None => "None".into(),
            Pat::Variant(n, subs, _) if subs.is_empty() => n.clone(),
            Pat::Variant(n, subs, _) => {
                let ss: Vec<String> = subs.iter().map(|s| self.pat(s)).collect();
                format!("{n}({})", ss.join(", "))
            }
            Pat::Or(alts, _) => {
                let ss: Vec<String> = alts.iter().map(|s| self.pat(s)).collect();
                ss.join(" | ")
            }
            Pat::Tuple(subs, _) => {
                let ss: Vec<String> = subs.iter().map(|s| self.pat(s)).collect();
                format!("({})", ss.join(", "))
            }
        }
    }

    // ---------- expressions ----------

    /// How many pairs of parentheses go around `e` where it needs to bind at least as
    /// tightly as `min`: those written, or one if it needs them.
    fn paren_count(&self, e: &Expr, min: u8) -> usize {
        let written = self.parens.get(&(e.at, e.end)).copied().unwrap_or(0);
        if written == 0 && prec(e) < min {
            1
        } else {
            written
        }
    }

    fn wrap(s: String, n: usize) -> String {
        format!("{}{s}{}", "(".repeat(n), ")".repeat(n))
    }

    /// The minimum binding strength for the receiver of `.x`, `(...)`, `[...]` and `?`.
    fn recv_min(recv: &Expr, numeric_field: bool) -> u8 {
        // `t.0.1` would lex as `t`, `.`, `0.1`: write `(t.0).1`.
        if numeric_field && (is_numeric_field(recv) || matches!(recv.kind, ExprKind::Int(_))) {
            10
        } else {
            8
        }
    }

    /// `e` on one line, as a child that needs strength `min`.
    fn flat_child(&self, e: &Expr, min: u8) -> Option<String> {
        let n = self.paren_count(e, min);
        Some(Self::wrap(self.flat_inner(e)?, n))
    }

    /// `e` on one line, with the parentheses written around it.
    fn flat(&self, e: &Expr) -> Option<String> {
        self.flat_child(e, 0)
    }

    fn src_of(&self, e: &Expr) -> &str {
        &self.src[e.at..e.end]
    }

    /// The `if let` desugared by the parser: a `match` that starts with `if`.
    fn is_if_let(&self, e: &Expr) -> bool {
        matches!(e.kind, ExprKind::Match { .. }) && self.tok_is(e.at, &Tok::If)
    }

    /// An arm body that is a statement (`Err(e) => return Err(e)`), wrapped by the parser.
    fn stmt_arm<'e>(&self, body: &'e Expr) -> Option<&'e Stmt> {
        match &body.kind {
            ExprKind::Block(b) if b.len() == 1 && !self.tok_is(body.at, &Tok::LBrace) => {
                Some(&b[0])
            }
            _ => None,
        }
    }

    /// The parts of an `if let`: pattern, scrutinee, then block, and the else part.
    fn if_let_parts<'e>(&self, e: &'e Expr) -> Option<IfLet<'e>> {
        let ExprKind::Match { scrut, arms } = &e.kind else {
            return None;
        };
        let [a, b] = arms.as_slice() else {
            return None;
        };
        let (ExprKind::Block(then), ExprKind::Block(els)) = (&a.body.kind, &b.body.kind) else {
            return None;
        };
        let has_else = self.tok_is(b.body.at, &Tok::Else);
        Some(IfLet {
            pat: &a.pat,
            scrut,
            then,
            then_open: a.body.at,
            els: has_else.then_some((els, b.body.at)),
        })
    }

    /// Whether an else part `else if ...` (one `if` expression, written after `else`).
    fn else_if<'e>(&self, els: &'e Block, else_at: usize) -> Option<&'e Expr> {
        match els.as_slice() {
            [Stmt::Expr(e)] if self.next_tok(else_at).is_some_and(|t| t.tok == Tok::If) => Some(e),
            _ => None,
        }
    }

    /// `e` on one line, or `None` if it cannot be: it holds a comment, a string on
    /// several lines, or a block that must break.
    fn flat_inner(&self, e: &Expr) -> Option<String> {
        if self.has_comment(e.at, e.end) {
            return None;
        }
        Some(match &e.kind {
            ExprKind::Unit => "()".into(),
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_) => {
                let s = self.src_of(e);
                if s.contains('\n') {
                    return None;
                }
                s.to_string()
            }
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Var(n) => n.clone(),
            ExprKind::Hole(n) => {
                if n.is_empty() {
                    "_".into()
                } else {
                    format!("?{n}")
                }
            }
            ExprKind::Tuple(items) => {
                let xs: Option<Vec<String>> = items.iter().map(|x| self.flat_child(x, 0)).collect();
                format!("({})", xs?.join(", "))
            }
            ExprKind::List(items) => {
                let xs: Option<Vec<String>> = items.iter().map(|x| self.flat_child(x, 0)).collect();
                format!("[{}]", xs?.join(", "))
            }
            ExprKind::StructLit { name, fields } => {
                if fields.is_empty() {
                    return Some(format!("{name} {{}}"));
                }
                let mut xs = vec![];
                for (f, v, at) in fields {
                    xs.push(self.field_flat(f, v, *at)?);
                }
                format!("{name} {{ {} }}", xs.join(", "))
            }
            ExprKind::Call { name, args } => format!("{name}({})", self.args_flat(args)?),
            ExprKind::Method {
                recv, name, args, ..
            } => format!(
                "{}.{name}({})",
                self.flat_child(recv, 8)?,
                self.args_flat(args)?
            ),
            ExprKind::Field { recv, name, .. } => {
                let min = Self::recv_min(recv, is_numeric_field(e));
                format!("{}.{name}", self.flat_child(recv, min)?)
            }
            ExprKind::Index { recv, index } => {
                format!(
                    "{}[{}]",
                    self.flat_child(recv, 8)?,
                    self.flat_child(index, 0)?
                )
            }
            ExprKind::Apply { callee, args } => {
                let min = if matches!(callee.kind, ExprKind::Var(_)) {
                    10
                } else {
                    8
                };
                format!(
                    "{}({})",
                    self.flat_child(callee, min)?,
                    self.args_flat(args)?
                )
            }
            ExprKind::Try(x) => format!("{}?", self.flat_child(x, 8)?),
            ExprKind::Unary { op, expr } => match op {
                UnOp::Neg => format!("-{}", self.flat_child(expr, 7)?),
                UnOp::Not => format!("not {}", self.flat_child(expr, 3)?),
            },
            ExprKind::Binary { op, left, right } => {
                let p = op_prec(*op);
                let (lmin, rmin) = if p == 4 { (5, 5) } else { (p, p + 1) };
                format!(
                    "{} {} {}",
                    self.flat_child(left, lmin)?,
                    op.symbol(),
                    self.flat_child(right, rmin)?
                )
            }
            ExprKind::If { cond, then, els } => {
                let s = self.if_flat(cond, then, els.as_ref())?;
                if width(&s) > SMALL_IF {
                    return None;
                }
                s
            }
            ExprKind::Match { scrut, arms } => {
                if let Some(il) = self.if_let_parts(e).filter(|_| self.is_if_let(e)) {
                    let s = self.if_let_flat(&il)?;
                    if width(&s) > SMALL_IF {
                        return None;
                    }
                    return Some(s);
                }
                let mut xs = vec![];
                for a in arms {
                    xs.push(format!(
                        "{} => {}",
                        self.pat(&a.pat),
                        self.arm_flat(&a.body)?
                    ));
                }
                let s = format!(
                    "match {} {{ {} }}",
                    self.flat_child(scrut, 0)?,
                    xs.join(", ")
                );
                if width(&s) > SMALL_MATCH {
                    return None;
                }
                s
            }
            ExprKind::Block(b) => self.block_flat(b, e.at, e.end.saturating_sub(1))?,
            ExprKind::Lambda(l) => {
                let (open, close) = self.brace_after(l.at);
                format!(
                    "{} {}",
                    self.lambda_head(l),
                    self.block_flat(&l.body, open, close)?
                )
            }
        })
    }

    fn field_flat(&self, f: &str, v: &Expr, at: Span) -> Option<String> {
        if v.at == at && matches!(&v.kind, ExprKind::Var(n) if n == f) {
            Some(f.to_string())
        } else {
            Some(format!("{f}: {}", self.flat_child(v, 0)?))
        }
    }

    fn args_flat(&self, args: &[Expr]) -> Option<String> {
        let xs: Option<Vec<String>> = args.iter().map(|x| self.flat_child(x, 0)).collect();
        Some(xs?.join(", "))
    }

    fn arm_flat(&self, body: &Expr) -> Option<String> {
        match self.stmt_arm(body) {
            Some(s) => self.stmt_flat(s),
            None => self.flat_child(body, 0),
        }
    }

    /// An `if` on one line: only with an `else`, so a statement `if` always breaks.
    fn if_flat(&self, cond: &Expr, then: &Block, els: Option<&Block>) -> Option<String> {
        let els = els?;
        let c = self.flat_child(cond, 0)?;
        let (o, cl) = self.brace_after(cond.end);
        let mut s = format!("if {c} {}", self.block_flat(then, o, cl)?);
        let else_at = self.toks[self.tok_from(cl) + 1].start;
        s.push_str(&format!(" else {}", self.else_flat(els, else_at)?));
        Some(s)
    }

    fn else_flat(&self, els: &Block, else_at: usize) -> Option<String> {
        if let Some(e) = self.else_if(els, else_at) {
            return self.flat(e);
        }
        let (o, c) = self.brace_after(else_at);
        self.block_flat(els, o, c)
    }

    fn if_let_flat(&self, il: &IfLet) -> Option<String> {
        il.els?;
        let (o, c) = self.brace_after(il.then_open);
        let mut s = format!(
            "if let {} = {} {}",
            self.pat(il.pat),
            self.flat_child(il.scrut, 0)?,
            self.block_flat(il.then, o, c)?
        );
        if let Some((els, at)) = il.els {
            s.push_str(&format!(" else {}", self.else_flat(els, at)?));
        }
        Some(s)
    }

    fn lambda_head(&self, l: &Lambda) -> String {
        let ps: Vec<String> = l
            .params
            .iter()
            .map(|p| match &p.ty {
                Some(t) => format!("{}: {}", p.name, self.ty(t, false)),
                None => p.name.clone(),
            })
            .collect();
        let mut s = format!("fn({})", ps.join(", "));
        if let Some(r) = &l.ret {
            s.push_str(&format!(" -> {}", self.ty(r, false)));
        }
        s.push_str(&self.uses(&l.uses));
        s
    }

    /// `e` as a child that needs strength `min`, starting at column `col` of a line
    /// indented `ind`, with `trail` more characters after it on its last line.
    fn child(&mut self, e: &Expr, min: u8, ind: usize, col: usize, trail: usize) -> String {
        let n = self.paren_count(e, min);
        if n == 0 {
            return self.expr_inner(e, ind, col, trail);
        }
        let inner = self.expr_inner(e, ind, col + n, trail + n);
        Self::wrap(inner, n)
    }

    /// `e`, with the parentheses written around it.
    fn expr(&mut self, e: &Expr, ind: usize, col: usize, trail: usize) -> String {
        self.child(e, 0, ind, col, trail)
    }

    /// `e`, starting at column `col` of a line indented `ind`.
    fn expr_inner(&mut self, e: &Expr, ind: usize, col: usize, trail: usize) -> String {
        if let Some(f) = self.flat_inner(e)
            && col + width(&f) + trail <= WIDTH
        {
            return f;
        }
        self.broken(e, ind, col, trail)
    }

    /// `e` when it does not fit on one line.
    fn broken(&mut self, e: &Expr, ind: usize, col: usize, trail: usize) -> String {
        match &e.kind {
            ExprKind::Tuple(items) => {
                let items: Vec<Item> = items.iter().map(Item::Expr).collect();
                self.list(
                    list("(", ")", e.end.saturating_sub(1), false),
                    &items,
                    ind,
                    col,
                    trail,
                )
            }
            ExprKind::List(items) => {
                let items: Vec<Item> = items.iter().map(Item::Expr).collect();
                self.list(
                    list("[", "]", e.end.saturating_sub(1), false),
                    &items,
                    ind,
                    col,
                    trail,
                )
            }
            ExprKind::StructLit { name, fields } => {
                let items: Vec<Item> = fields
                    .iter()
                    .map(|(f, v, at)| {
                        let short = v.at == *at && matches!(&v.kind, ExprKind::Var(n) if n == f);
                        Item::Field(f, v, *at, short)
                    })
                    .collect();
                let open = format!("{name} {{");
                self.list(
                    list(open, "}", e.end.saturating_sub(1), false),
                    &items,
                    ind,
                    col,
                    trail,
                )
            }
            ExprKind::Call { name, args } => {
                let items: Vec<Item> = args.iter().map(Item::Expr).collect();
                let open = format!("{name}(");
                self.list(
                    list(open, ")", e.end.saturating_sub(1), true),
                    &items,
                    ind,
                    col,
                    trail,
                )
            }
            ExprKind::Method { .. } => self.chain(e, ind, col, trail),
            ExprKind::Field { recv, name, .. } => {
                let min = Self::recv_min(recv, is_numeric_field(e));
                let r = self.child(recv, min, ind, col, trail + name.len() + 1);
                format!("{r}.{name}")
            }
            ExprKind::Index { recv, index } => {
                let r = self.child(recv, 8, ind, col, 1);
                let c = if r.contains('\n') {
                    last_width(&r)
                } else {
                    col + width(&r)
                };
                let i = self.child(index, 0, ind, c + 1, trail + 1);
                format!("{r}[{i}]")
            }
            ExprKind::Apply { callee, args } => {
                let min = if matches!(callee.kind, ExprKind::Var(_)) {
                    10
                } else {
                    8
                };
                let c = self.child(callee, min, ind, col, 1);
                let items: Vec<Item> = args.iter().map(Item::Expr).collect();
                let at = if c.contains('\n') {
                    last_width(&c)
                } else {
                    col + width(&c)
                };
                let rest = self.list(
                    list("(", ")", e.end.saturating_sub(1), true),
                    &items,
                    ind,
                    at,
                    trail,
                );
                format!("{c}{rest}")
            }
            ExprKind::Try(x) => format!("{}?", self.child(x, 8, ind, col, trail + 1)),
            ExprKind::Unary { op, expr } => match op {
                UnOp::Neg => format!("-{}", self.child(expr, 7, ind, col + 1, trail)),
                UnOp::Not => format!("not {}", self.child(expr, 3, ind, col + 4, trail)),
            },
            ExprKind::Binary { .. } => self.binary(e, ind, col, trail),
            ExprKind::If { cond, then, els } => self.if_broken(cond, then, els.as_ref(), ind, col),
            ExprKind::Match { scrut, arms } => {
                if self.is_if_let(e)
                    && let Some(il) = self.if_let_parts(e)
                {
                    return self.if_let_broken(&il, ind, col);
                }
                self.match_broken(scrut, arms, e.end.saturating_sub(1), ind, col)
            }
            ExprKind::Block(b) => self.block_broken(b, e.at, e.end.saturating_sub(1), ind),
            ExprKind::Lambda(l) => self.lambda(l, ind, col),
            // Literals, names, holes and strings on several lines are printed as written.
            _ => self.src_of(e).to_string(),
        }
    }

    fn lambda(&mut self, l: &Arc<Lambda>, ind: usize, col: usize) -> String {
        let head = self.lambda_head(l);
        let (open, close) = self.brace_after(l.at);
        let room = WIDTH.saturating_sub(col + width(&head) + 1);
        let b = self.block(&l.body, open, close, ind, room);
        format!("{head} {b}")
    }

    fn if_broken(
        &mut self,
        cond: &Expr,
        then: &Block,
        els: Option<&Block>,
        ind: usize,
        col: usize,
    ) -> String {
        let c = self.child(cond, 0, ind, col + 3, 2);
        let (o, cl) = self.brace_after(cond.end);
        let mut s = format!("if {c} {}", self.block_broken(then, o, cl, ind));
        if let Some(els) = els {
            let else_at = self.toks[self.tok_from(cl) + 1].start;
            s.push_str(" else ");
            s.push_str(&self.else_broken(els, else_at, ind));
        }
        s
    }

    fn else_broken(&mut self, els: &Block, else_at: usize, ind: usize) -> String {
        if let Some(e) = self.else_if(els, else_at) {
            // An `else if` chain breaks as a whole.
            return self.broken(e, ind, ind, 0);
        }
        let (o, c) = self.brace_after(else_at);
        self.block_broken(els, o, c, ind)
    }

    fn if_let_broken(&mut self, il: &IfLet, ind: usize, col: usize) -> String {
        let head = format!("if let {} = ", self.pat(il.pat));
        let scrut = self.child(il.scrut, 0, ind, col + width(&head), 2);
        let (o, c) = self.brace_after(il.then_open);
        let mut s = format!("{head}{scrut} {}", self.block_broken(il.then, o, c, ind));
        if let Some((els, at)) = il.els {
            s.push_str(" else ");
            s.push_str(&self.else_broken(els, at, ind));
        }
        s
    }

    fn match_broken(
        &mut self,
        scrut: &Expr,
        arms: &[Arm],
        close: usize,
        ind: usize,
        col: usize,
    ) -> String {
        let inner = ind + INDENT;
        let s = self.child(scrut, 0, ind, col + 6, 2);
        let (open, _) = self.brace_after(scrut.end);
        let mut out = format!("match {s} {{");
        let mut prev = open + 1;
        for (i, a) in arms.iter().enumerate() {
            let last = self.gap(&mut out, prev, a.at, inner, i > 0);
            let blank = i > 0 && self.blank_in(last.max(prev), a.at);
            Self::newline(&mut out, inner, blank);
            let head = format!("{} => ", self.pat(&a.pat));
            let body = match self.stmt_arm(&a.body) {
                Some(st) => match self.stmt_flat(st) {
                    Some(f) if inner + width(&head) + width(&f) < WIDTH => f,
                    _ => self.stmt(st, inner),
                },
                None => self.child(&a.body, 0, inner, inner + width(&head), 1),
            };
            out.push_str(&format!("{head}{body},"));
            let next = arms.get(i + 1).map_or(close, |n| n.at);
            let end = self.end_before(next).max(a.at);
            self.gap(&mut out, a.at, end, inner, false);
            prev = end;
        }
        self.gap(&mut out, prev, close, inner, false);
        self.trailing_to_last_line(&mut out, close);
        out.push('\n');
        out.push_str(&pad(ind));
        out.push('}');
        out
    }

    /// A `+`, `and` (and so on) expression that does not fit. If all but the last
    /// operand fit on the line and the last ends with a broken `}` or `]` (a function
    /// literal, a record, a list), it stays on the line. Otherwise it breaks before each
    /// operator of the same strength (after a `-`, since a line that starts with `-`
    /// starts a new statement), and each operand after the first goes on its own line,
    /// indented once.
    fn binary(&mut self, e: &Expr, ind: usize, col: usize, trail: usize) -> String {
        let ExprKind::Binary { op, left, right } = &e.kind else {
            return self.src_of(e).to_string();
        };
        let p = op_prec(*op);
        // The operands of the chain `a op b op c`, left to right, with the operators.
        let mut operands: Vec<&Expr> = vec![];
        let mut ops: Vec<BinOp> = vec![];
        if p == 4 {
            operands = vec![right, left];
            ops.push(*op);
        } else {
            let mut cur = e;
            loop {
                match &cur.kind {
                    ExprKind::Binary { op, left, right } if op_prec(*op) == p => {
                        operands.push(right);
                        ops.push(*op);
                        cur = left;
                        if self.paren_count(cur, 0) > 0 {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            operands.push(cur);
        }
        operands.reverse();
        ops.reverse();
        let min = |i: usize| {
            if p == 4 {
                5
            } else if i == 0 {
                p
            } else {
                p + 1
            }
        };
        let n = operands.len();
        if !self.has_comment(e.at, e.end) {
            let mut head = String::new();
            let mut ok = true;
            for i in 0..n - 1 {
                match self.flat_child(operands[i], min(i)) {
                    Some(f) => head.push_str(&format!("{f} {} ", ops[i].symbol())),
                    None => ok = false,
                }
            }
            let at = col + width(&head);
            if ok && at < WIDTH - 10 {
                let saved = self.used.clone();
                let last = self.child(operands[n - 1], min(n - 1), ind, at, trail);
                let tail = last.rsplit('\n').next().unwrap_or("").trim_start();
                if last.contains('\n')
                    && at + first_width(&last) <= WIDTH
                    && (tail.starts_with('}') || tail.starts_with(']'))
                {
                    return format!("{head}{last}");
                }
                self.used = saved;
            }
        }
        let cont = ind + INDENT;
        let mut out = String::new();
        for (i, x) in operands.iter().enumerate() {
            if i == 0 {
                let t = if ops[0] == BinOp::Sub { 2 } else { 0 };
                out.push_str(&self.child(x, min(0), ind, col, t));
                continue;
            }
            let o = ops[i - 1];
            let t = if i + 1 == n {
                trail
            } else if ops[i] == BinOp::Sub {
                2
            } else {
                0
            };
            if o == BinOp::Sub {
                out.push_str(" -");
            }
            self.gap(&mut out, operands[i - 1].end, x.at, cont, false);
            out.push('\n');
            out.push_str(&pad(cont));
            let mut at = cont;
            if o != BinOp::Sub {
                out.push_str(o.symbol());
                out.push(' ');
                at += o.symbol().len() + 1;
            }
            out.push_str(&self.child(x, min(i), cont, at, t));
        }
        out
    }

    /// A method call, or a chain of them, that does not fit on one line.
    fn chain(&mut self, e: &Expr, ind: usize, col: usize, trail: usize) -> String {
        // The segments: each method call, with the fields, indexes and `?` after it.
        let mut parts: Vec<&Expr> = vec![];
        let mut cur = e;
        loop {
            match &cur.kind {
                ExprKind::Method { recv, .. }
                | ExprKind::Field { recv, .. }
                | ExprKind::Index { recv, .. } => {
                    parts.push(cur);
                    if self.paren_count(recv, 0) > 0 {
                        cur = recv;
                        break;
                    }
                    cur = recv;
                }
                ExprKind::Try(x) => {
                    parts.push(cur);
                    if self.paren_count(x, 0) > 0 {
                        cur = x;
                        break;
                    }
                    cur = x;
                }
                _ => break,
            }
        }
        let root = cur;
        parts.reverse();
        let methods = parts
            .iter()
            .filter(|p| matches!(p.kind, ExprKind::Method { .. }))
            .count();
        if methods < 2 {
            return self.one_method(e, ind, col, trail);
        }
        // All but the last call on one line, and the last call's arguments broken.
        let last_m = parts
            .iter()
            .rposition(|p| matches!(p.kind, ExprKind::Method { .. }))
            .unwrap();
        let ExprKind::Method { recv: head, .. } = &parts[last_m].kind else {
            unreachable!()
        };
        let lambda_last = matches!(&parts[last_m].kind, ExprKind::Method { args, .. }
            if args.last().is_some_and(|a| matches!(a.kind, ExprKind::Lambda(_))));
        if lambda_last
            && let Some(h) = self.flat(head)
            && col + width(&h) < WIDTH - 10
            && !self.has_comment(head.end, e.end.min(parts[last_m].end))
        {
            let saved = self.used.clone();
            let s = self.segment(parts[last_m], &h, ind, col, trail);
            let first_ok = col + first_width(&s) <= WIDTH;
            let hugged = s
                .rsplit('\n')
                .next()
                .unwrap_or("")
                .trim_start()
                .starts_with('}');
            if first_ok && hugged {
                let mut s = s;
                for p in &parts[last_m + 1..] {
                    s = self.suffix(p, s, ind);
                }
                if last_width(&s) + trail <= WIDTH {
                    return s;
                }
            }
            self.used = saved;
        }
        // One call per line. A name keeps its first call on its own line.
        let cont = ind + INDENT;
        let mut out = self.child(root, 8, ind, col, 0);
        let mut i = 0;
        let keep_first = matches!(root.kind, ExprKind::Var(_)) && self.paren_count(root, 0) == 0;
        let mut first_done = !keep_first;
        while i < parts.len() {
            let p = parts[i];
            match &p.kind {
                ExprKind::Method {
                    recv, name, args, ..
                } => {
                    if first_done {
                        let lo = recv.end;
                        self.gap(&mut out, lo, p.end.min(self.dot_before(p)), cont, false);
                        out.push('\n');
                        out.push_str(&pad(cont));
                    }
                    first_done = true;
                    let at = last_width(&out);
                    let items: Vec<Item> = args.iter().map(Item::Expr).collect();
                    let open = format!(".{name}(");
                    let t = if i + 1 == parts.len() { trail } else { 0 };
                    let line_ind = if out.contains('\n') { cont } else { ind };
                    let s = self.list(
                        list(open, ")", p.end.saturating_sub(1), true),
                        &items,
                        line_ind,
                        at,
                        t,
                    );
                    out.push_str(&s);
                }
                _ => out = self.suffix(p, out, cont),
            }
            i += 1;
        }
        out
    }

    /// Where the `.` before a method's name is.
    fn dot_before(&self, p: &Expr) -> usize {
        match &p.kind {
            ExprKind::Method { name_at, .. } | ExprKind::Field { name_at, .. } => {
                let i = self.tok_from(*name_at);
                if i > 0 {
                    self.toks[i - 1].start
                } else {
                    *name_at
                }
            }
            _ => p.at,
        }
    }

    /// Adds a field, index or `?` to the end of `s`.
    fn suffix(&mut self, p: &Expr, s: String, ind: usize) -> String {
        match &p.kind {
            ExprKind::Field { name, .. } => format!("{s}.{name}"),
            ExprKind::Try(_) => format!("{s}?"),
            ExprKind::Index { index, .. } => {
                let c = last_width(&s);
                let i = self.child(index, 0, ind, c + 1, 1);
                format!("{s}[{i}]")
            }
            ExprKind::Method { name, args, .. } => {
                let c = last_width(&s);
                let items: Vec<Item> = args.iter().map(Item::Expr).collect();
                let open = format!(".{name}(");
                let r = self.list(
                    list(open, ")", p.end.saturating_sub(1), true),
                    &items,
                    ind,
                    c,
                    0,
                );
                format!("{s}{r}")
            }
            _ => s,
        }
    }

    /// The method call `p` after its receiver, printed `head`.
    fn segment(&mut self, p: &Expr, head: &str, ind: usize, col: usize, trail: usize) -> String {
        let ExprKind::Method { name, args, .. } = &p.kind else {
            return head.to_string();
        };
        let items: Vec<Item> = args.iter().map(Item::Expr).collect();
        let open = format!("{head}.{name}(");
        self.list(
            list(open, ")", p.end.saturating_sub(1), true),
            &items,
            ind,
            col,
            trail,
        )
    }

    /// One method call that does not fit: its receiver, then its arguments broken.
    fn one_method(&mut self, e: &Expr, ind: usize, col: usize, trail: usize) -> String {
        match &e.kind {
            ExprKind::Method {
                recv, name, args, ..
            } => {
                let r = self.child(recv, 8, ind, col, name.len() + 2);
                let at = if r.contains('\n') {
                    last_width(&r)
                } else {
                    col + width(&r)
                };
                let items: Vec<Item> = args.iter().map(Item::Expr).collect();
                let open = format!(".{name}(");
                let s = self.list(
                    list(open, ")", e.end.saturating_sub(1), true),
                    &items,
                    ind,
                    at,
                    trail,
                );
                format!("{r}{s}")
            }
            ExprKind::Field { recv, name, .. } => {
                let min = Self::recv_min(recv, is_numeric_field(e));
                let r = self.child(recv, min, ind, col, trail + name.len() + 1);
                format!("{r}.{name}")
            }
            ExprKind::Try(x) => format!("{}?", self.child(x, 8, ind, col, trail + 1)),
            ExprKind::Index { recv, index } => {
                let r = self.child(recv, 8, ind, col, 1);
                let c = if r.contains('\n') {
                    last_width(&r)
                } else {
                    col + width(&r)
                };
                let i = self.child(index, 0, ind, c + 1, trail + 1);
                format!("{r}[{i}]")
            }
            _ => self.expr(e, ind, col, trail),
        }
    }

    fn item(&mut self, it: Item, ind: usize, col: usize, trail: usize) -> String {
        match it {
            Item::Expr(e) => self.child(e, 0, ind, col, trail),
            Item::Field(f, _, _, true) => f.to_string(),
            Item::Field(f, v, _, false) => {
                let head = format!("{f}: ");
                let s = self.child(v, 0, ind, col + width(&head), trail);
                format!("{head}{s}")
            }
        }
    }

    fn item_flat(&self, it: Item) -> Option<String> {
        match it {
            Item::Expr(e) => self.flat_child(e, 0),
            Item::Field(f, v, at, _) => self.field_flat(f, v, at),
        }
    }

    /// A list `open items close` that starts at column `col`. It goes on one line if it
    /// fits. If `hug` is set and the last item is a function literal, the others stay
    /// on the line and only the literal breaks. Otherwise each item goes on its own
    /// line, with a trailing comma. `close_at` is where the closing bracket is.
    fn list(&mut self, l: List, items: &[Item], ind: usize, col: usize, trail: usize) -> String {
        let List {
            open,
            close,
            close_at,
            hug,
        } = l;
        let open = open.as_str();
        let space = if open.ends_with('{') { " " } else { "" };
        let lo = items.first().map_or(close_at, |i| i.at());
        // Just past the opening bracket.
        let open_end = self.end_before(lo);
        let comments = self.has_comment(open_end, close_at + 1);
        if items.is_empty() && !comments {
            return format!("{open}{close}");
        }
        if !comments {
            let flat: Option<Vec<String>> = items.iter().map(|i| self.item_flat(*i)).collect();
            if let Some(xs) = flat {
                let s = format!("{open}{space}{}{space}{close}", xs.join(", "));
                if col + width(&s) + trail <= WIDTH {
                    return s;
                }
            }
        }
        // The last argument, a function literal, broken in place. Comments inside it
        // are its own to print, so only comments around it keep it from hugging.
        if hug
            && let Some((Item::Expr(last), rest)) = items.split_last()
            && !self.has_comment(open_end, last.at)
            && !self.has_comment(last.end, close_at + 1)
            && (matches!(last.kind, ExprKind::Lambda(_))
                || (rest.is_empty()
                    && matches!(&last.kind, ExprKind::StructLit { fields, .. } if !fields.is_empty())))
            && self.paren_count(last, 0) == 0
        {
            let flat: Option<Vec<String>> = rest.iter().map(|i| self.item_flat(*i)).collect();
            if let Some(xs) = flat {
                let mut s = open.to_string();
                for x in xs {
                    s.push_str(&x);
                    s.push_str(", ");
                }
                let at = col + width(&s);
                if at < WIDTH - 10 {
                    let saved = self.used.clone();
                    let l = self.expr(last, ind, at, close.len() + trail);
                    let fits = at + first_width(&l) <= WIDTH
                        && last_width(&l) + close.len() + trail <= WIDTH;
                    if fits && l.contains('\n') {
                        return format!("{s}{l}{close}");
                    }
                    self.used = saved;
                }
            }
        }
        let inner = ind + INDENT;
        let mut out = open.to_string();
        let mut prev = open_end;
        for (i, it) in items.iter().enumerate() {
            let last = self.gap(&mut out, prev, it.at(), inner, i > 0);
            let blank = i > 0 && self.blank_in(last.max(prev), it.at());
            Self::newline(&mut out, inner, blank);
            let s = self.item(*it, inner, inner, 1);
            out.push_str(&s);
            out.push(',');
            let next = items.get(i + 1).map_or(close_at, |n| n.at());
            let end = self.end_before(next).max(it.at());
            self.gap(&mut out, it.at(), end, inner, false);
            prev = end;
        }
        self.gap(&mut out, prev, close_at, inner, false);
        self.trailing_to_last_line(&mut out, close_at);
        out.push('\n');
        out.push_str(&pad(ind));
        out.push_str(close);
        out
    }
}

/// The brackets of a list, where its closing bracket is, and whether a last function
/// literal may stay on the line (arguments only).
struct List {
    open: String,
    close: &'static str,
    close_at: usize,
    hug: bool,
}

fn list(open: impl Into<String>, close: &'static str, close_at: usize, hug: bool) -> List {
    List {
        open: open.into(),
        close,
        close_at,
        hug,
    }
}

struct IfLet<'e> {
    pat: &'e Pat,
    scrut: &'e Expr,
    then: &'e Block,
    then_open: usize,
    /// The else block, and where `else` is.
    els: Option<(&'e Block, usize)>,
}

// ---------- the check that formatting kept the meaning ----------

/// Fails unless `out` parses to the same tree as `prog` and keeps every comment.
fn verify(src: &str, prog: &Program, out: &str, std_lib: bool) -> Result<(), FmtError> {
    let parsed = if std_lib {
        crate::parser::parse_std_with_parens(out).map(|(p, _)| p)
    } else {
        crate::parser::parse_program(out)
    };
    let again = parsed.map_err(|d| {
        FmtError::Internal(format!(
            "the formatted text does not parse ({}: {})",
            d.code, d.msg
        ))
    })?;
    if shape(prog) != shape(&again) {
        return Err(FmtError::Internal(
            "the formatted text parses to a different program".into(),
        ));
    }
    let texts = |s: &str| -> Vec<String> {
        let toks = lex(s, 0).unwrap_or_default();
        comments(s, &toks).into_iter().map(|c| c.text).collect()
    };
    if texts(src) != texts(out) {
        return Err(FmtError::Internal(
            "a comment was lost or moved out of order".into(),
        ));
    }
    Ok(())
}

/// The program with every position set to 0 and the source text of contracts and
/// `expect`s cleared, printed: two programs with the same shape mean the same.
pub fn shape(prog: &Program) -> String {
    let mut p = Program {
        imports: prog.imports.clone(),
        types: prog.types.clone(),
        enums: prog.enums.clone(),
        fns: prog.fns.clone(),
        tests: prog.tests.clone(),
        intrinsics: prog.intrinsics.clone(),
        float_sums: Default::default(),
        data_args: Default::default(),
    };
    for i in &mut p.imports {
        i.at = 0;
        i.end = 0;
    }
    p.imports.sort_by_key(|i| i.dotted());
    for t in &mut p.types {
        t.at = 0;
        for tp in &mut t.type_params {
            clear_tparam(tp);
        }
        for (_, ty) in &mut t.fields {
            clear_type(ty);
        }
    }
    for en in &mut p.enums {
        en.at = 0;
        for tp in &mut en.type_params {
            clear_tparam(tp);
        }
        for v in &mut en.variants {
            v.at = 0;
            v.fields.iter_mut().for_each(clear_type);
        }
    }
    for f in p.fns.iter_mut().chain(p.intrinsics.iter_mut()) {
        f.at = 0;
        f.uses_at = 0;
        f.type_params.iter_mut().for_each(clear_tparam);
        for prm in &mut f.params {
            prm.at = 0;
            clear_type(&mut prm.ty);
        }
        if let Some(r) = &mut f.ret {
            clear_type(r);
        }
        f.uses.iter_mut().for_each(|u| u.1 = 0);
        for c in f.requires.iter_mut().chain(f.ensures.iter_mut()) {
            c.text.clear();
            clear_expr(&mut c.expr);
        }
        clear_block(&mut f.body);
    }
    for t in &mut p.tests {
        t.at = 0;
        t.uses_at = 0;
        t.uses.iter_mut().for_each(|u| u.1 = 0);
        clear_block(&mut t.body);
    }
    format!("{p:?}")
}

fn clear_tparam(tp: &mut TypeParam) {
    tp.at = 0;
    tp.bounds.iter_mut().for_each(|b| b.1 = 0);
}

fn clear_type(t: &mut TypeRef) {
    t.at = 0;
    t.args.iter_mut().for_each(clear_type);
}

fn clear_block(b: &mut Block) {
    for s in b {
        match s {
            Stmt::LetPat { pat, value, at } => {
                *at = 0;
                clear_pat(pat);
                clear_expr(value);
            }
            Stmt::Let {
                ty,
                value,
                at,
                name_at,
                ..
            } => {
                *at = 0;
                *name_at = 0;
                if let Some(t) = ty {
                    clear_type(t);
                }
                clear_expr(value);
            }
            Stmt::Assign { target, value, at } => {
                *at = 0;
                clear_expr(target);
                clear_expr(value);
            }
            Stmt::Return { value, at } => {
                *at = 0;
                if let Some(v) = value {
                    clear_expr(v);
                }
            }
            Stmt::While { cond, body } => {
                clear_expr(cond);
                clear_block(body);
            }
            Stmt::For {
                iter,
                body,
                at,
                pat,
                ..
            } => {
                *at = 0;
                if let Some(p) = pat {
                    clear_pat(p);
                }
                clear_expr(iter);
                clear_block(body);
            }
            Stmt::Expect { expr, text, at } => {
                *at = 0;
                text.clear();
                clear_expr(expr);
            }
            Stmt::Break { at } | Stmt::Continue { at } => *at = 0,
            Stmt::Expr(e) | Stmt::Discard(e) => clear_expr(e),
        }
    }
}

fn clear_pat(p: &mut Pat) {
    match p {
        Pat::Ok(x) | Pat::Err(x) | Pat::Some(x) => clear_pat(x),
        Pat::Variant(_, subs, at) | Pat::Or(subs, at) | Pat::Tuple(subs, at) => {
            *at = 0;
            subs.iter_mut().for_each(clear_pat);
        }
        _ => {}
    }
}

fn clear_expr(e: &mut Expr) {
    e.at = 0;
    e.end = 0;
    match &mut e.kind {
        ExprKind::Tuple(xs) | ExprKind::List(xs) => xs.iter_mut().for_each(clear_expr),
        ExprKind::Str(pieces) => {
            for p in pieces {
                if let StrPiece::Expr(x) = p {
                    clear_expr(x);
                }
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, v, at) in fields {
                *at = 0;
                clear_expr(v);
            }
        }
        ExprKind::Call { args, .. } => args.iter_mut().for_each(clear_expr),
        ExprKind::Method {
            recv,
            args,
            name_at,
            ..
        } => {
            *name_at = 0;
            clear_expr(recv);
            args.iter_mut().for_each(clear_expr);
        }
        ExprKind::Field { recv, name_at, .. } => {
            *name_at = 0;
            clear_expr(recv);
        }
        ExprKind::Index { recv, index } => {
            clear_expr(recv);
            clear_expr(index);
        }
        ExprKind::Unary { expr, .. } => clear_expr(expr),
        ExprKind::Binary { left, right, .. } => {
            clear_expr(left);
            clear_expr(right);
        }
        ExprKind::Try(x) => clear_expr(x),
        ExprKind::If { cond, then, els } => {
            clear_expr(cond);
            clear_block(then);
            if let Some(b) = els {
                clear_block(b);
            }
        }
        ExprKind::Match { scrut, arms } => {
            clear_expr(scrut);
            for a in arms {
                a.at = 0;
                a.pat_at = 0;
                a.pat_end = 0;
                clear_pat(&mut a.pat);
                clear_expr(&mut a.body);
            }
        }
        ExprKind::Block(b) => clear_block(b),
        ExprKind::Lambda(l) => {
            let l = Arc::make_mut(l);
            l.at = 0;
            for p in &mut l.params {
                p.at = 0;
                if let Some(t) = &mut p.ty {
                    clear_type(t);
                }
            }
            if let Some(r) = &mut l.ret {
                clear_type(r);
            }
            l.uses.iter_mut().for_each(|u| u.1 = 0);
            clear_block(&mut l.body);
        }
        ExprKind::Apply { callee, args } => {
            clear_expr(callee);
            args.iter_mut().for_each(clear_expr);
        }
        ExprKind::Unit
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Var(_)
        | ExprKind::Hole(_) => {}
    }
}

// ---------- the command ----------

/// The `.drc` files of `paths`: each file as given, and every `.drc` file under each
/// directory, in name order.
pub fn collect(paths: &[&str]) -> Result<Vec<String>, String> {
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) -> Result<(), String> {
        let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        for p in entries {
            // `vendor/` as `drics vendor` writes it holds copies checked by their hashes
            // (RFC 0012, A.7): formatting them would break the hashes.
            if p.is_dir() && p.join("drics-vendor.lock").is_file() {
                continue;
            }
            if p.is_dir() {
                walk(&p, out)?;
            } else if p.extension().is_some_and(|x| x == "drc") {
                out.push(p.to_string_lossy().into_owned());
            }
        }
        Ok(())
    }
    let mut out = vec![];
    for p in paths {
        let path = std::path::Path::new(p);
        if path.is_dir() {
            walk(path, &mut out)?;
        } else {
            out.push(p.to_string());
        }
    }
    Ok(out)
}

/// `drics fmt PATH... [--check] [--diff]`.
/// Whether `path` is a module of the standard library: `src/std/NAME.drc`, where `std.NAME`
/// is one of `modules::STD_MODULES`, the files the std loader embeds. Such a file is
/// parsed as std, where `intrinsic fn` is allowed (0.9.14 refused 6 of the 9 with E701).
fn is_std_file(path: &str) -> bool {
    let p = std::fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let p = p.as_path();
    let name = |q: Option<&std::path::Path>| {
        q.and_then(|q| q.file_name())
            .and_then(|n| n.to_str())
            .map(str::to_string)
    };
    let dir = p.parent();
    p.extension().is_some_and(|e| e == "drc")
        && name(dir).as_deref() == Some("std")
        && name(dir.and_then(|d| d.parent())).as_deref() == Some("src")
        && p.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| crate::modules::std_source(s).is_some())
}

pub fn command(paths: &[&str], check: bool, diff: bool) -> ExitCode {
    let files = match collect(paths) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let (mut changed, mut refused, mut internal) = (0, 0, 0);
    for path in &files {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("error: cannot read {path}: {e}");
                return ExitCode::from(2);
            }
        };
        let formatted = if is_std_file(path) {
            format_std_source(&text)
        } else {
            format_source(&text)
        };
        let out = match formatted {
            Ok(o) => o,
            Err(FmtError::Syntax(d)) => {
                let file = SourceFile::new(path.as_str(), text);
                eprintln!("{}", render_human(&d, &file));
                eprintln!("{path}: not formatted: it does not parse ({})", d.code);
                refused += 1;
                continue;
            }
            Err(FmtError::Internal(why)) => {
                eprintln!("error: {path}: not formatted: {why} (a bug in `drics fmt`)");
                internal += 1;
                continue;
            }
        };
        if out == text {
            continue;
        }
        changed += 1;
        if diff {
            print!(
                "{}",
                crate::fix::unified_diff_labeled(path, &format!("{path} (formatted)"), &text, &out)
            );
        }
        if check {
            if !diff {
                println!("{path}");
            }
        } else if !diff {
            if let Err(e) = std::fs::write(path, &out) {
                eprintln!("error: cannot write {path}: {e}");
                return ExitCode::from(2);
            }
            eprintln!("formatted {path}");
        }
    }
    let n = files.len();
    if check || diff {
        eprintln!("{n} file(s) checked, {changed} would be reformatted");
    } else {
        eprintln!("{n} file(s) checked, {changed} reformatted");
    }
    if refused > 0 {
        eprintln!("{refused} file(s) not formatted because they do not parse");
    }
    if internal > 0 {
        return ExitCode::from(2);
    }
    if refused > 0 || (check && changed > 0) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
