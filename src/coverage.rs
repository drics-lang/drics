//! `drics test --coverage` (PRODUCTION.md, Section 8; 0.9.22): statement coverage of the
//! program under test, per function and per file, as a text summary, JSON and an `lcov` file.
//!
//! The unit is the **statement**: every statement of a block, and every `match` arm whose
//! body is an expression rather than a block (so `A => 1, B => 2` counts two units), in the
//! bodies of the program's own functions and of the function literals inside them. The
//! functions of `std.*` modules and the copies `derive.rs` writes are not counted, nor are
//! the `test` blocks themselves, nor contracts.
//!
//! Counting is done by the tree-walker (`Interp::coverage`), which runs every function body
//! while coverage is on: it is the reference semantics, and counting there costs one test
//! of an `Option` per statement, where the VM would need a new instruction in every lowered
//! function. A run with `--coverage` is therefore slower than one without.

use std::collections::{BTreeMap, HashMap};

use crate::ast::*;
use crate::diag::{SourceFile, json_str};

/// What one run counted: how many times each statement ran, and each function was called,
/// by the span where it starts. Statements outside the program's functions are counted
/// too and ignored by `report`.
#[derive(Debug, Default, Clone)]
pub struct Hits {
    pub stmts: HashMap<Span, u64>,
    pub calls: HashMap<Span, u64>,
}

impl Hits {
    #[inline]
    pub fn stmt(&mut self, at: Span) {
        *self.stmts.entry(at).or_insert(0) += 1;
    }

    #[inline]
    pub fn call(&mut self, at: Span) {
        *self.calls.entry(at).or_insert(0) += 1;
    }

    /// Adds the counts of another run (another test, run on another thread).
    pub fn merge(&mut self, other: &Hits) {
        for (k, n) in &other.stmts {
            *self.stmts.entry(*k).or_insert(0) += n;
        }
        for (k, n) in &other.calls {
            *self.calls.entry(*k).or_insert(0) += n;
        }
    }
}

/// Where a statement starts, as the coverage counts it.
pub fn stmt_at(s: &Stmt) -> Span {
    match s {
        Stmt::LetPat { at, .. }
        | Stmt::Let { at, .. }
        | Stmt::Assign { at, .. }
        | Stmt::Return { at, .. }
        | Stmt::For { at, .. }
        | Stmt::Expect { at, .. }
        | Stmt::Break { at }
        | Stmt::Continue { at } => *at,
        Stmt::While { cond, .. } => cond.at,
        Stmt::Expr(e) | Stmt::Discard(e) => e.at,
    }
}

/// Whether a `match` arm's body is a unit of its own: an expression that is not a block,
/// in an arm that was written (not one the parser adds, as for `if let` without `else`).
pub fn arm_is_unit(a: &Arm) -> bool {
    !matches!(a.body.kind, ExprKind::Block(_)) && a.pat_end > a.pat_at
}

fn walk_block(b: &Block, out: &mut Vec<Span>) {
    for s in b {
        out.push(stmt_at(s));
        match s {
            Stmt::LetPat { value, .. } | Stmt::Let { value, .. } => walk_expr(value, out),
            Stmt::Assign { target, value, .. } => {
                walk_expr(target, out);
                walk_expr(value, out);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    walk_expr(v, out);
                }
            }
            Stmt::While { cond, body } => {
                walk_expr(cond, out);
                walk_block(body, out);
            }
            Stmt::For { iter, body, .. } => {
                walk_expr(iter, out);
                walk_block(body, out);
            }
            Stmt::Expect { expr, .. } => walk_expr(expr, out),
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Expr(e) | Stmt::Discard(e) => walk_expr(e, out),
        }
    }
}

fn walk_expr(e: &Expr, out: &mut Vec<Span>) {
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
                    walk_expr(x, out);
                }
            }
        }
        ExprKind::Tuple(xs) | ExprKind::List(xs) => xs.iter().for_each(|x| walk_expr(x, out)),
        ExprKind::StructLit { fields, .. } => {
            fields.iter().for_each(|(_, x, _)| walk_expr(x, out));
        }
        ExprKind::Call { args, .. } => args.iter().for_each(|x| walk_expr(x, out)),
        ExprKind::Method { recv, args, .. } => {
            walk_expr(recv, out);
            args.iter().for_each(|x| walk_expr(x, out));
        }
        ExprKind::Field { recv, .. } => walk_expr(recv, out),
        ExprKind::Index { recv, index } => {
            walk_expr(recv, out);
            walk_expr(index, out);
        }
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => walk_expr(expr, out),
        ExprKind::Binary { left, right, .. } => {
            walk_expr(left, out);
            walk_expr(right, out);
        }
        ExprKind::If { cond, then, els } => {
            walk_expr(cond, out);
            walk_block(then, out);
            if let Some(b) = els {
                walk_block(b, out);
            }
        }
        ExprKind::Match { scrut, arms } => {
            walk_expr(scrut, out);
            for a in arms {
                if arm_is_unit(a) {
                    out.push(a.body.at);
                }
                walk_expr(&a.body, out);
            }
        }
        ExprKind::Block(b) => walk_block(b, out),
        ExprKind::Lambda(l) => walk_block(&l.body, out),
        ExprKind::Apply { callee, args } => {
            walk_expr(callee, out);
            args.iter().for_each(|x| walk_expr(x, out));
        }
    }
}

/// The coverage of one function.
#[derive(Debug, Clone)]
pub struct FnCov {
    pub name: String,
    pub line: usize,
    pub calls: u64,
    /// Each statement's line and how many times it ran, in source order.
    pub stmts: Vec<(usize, u64)>,
}

impl FnCov {
    pub fn covered(&self) -> usize {
        self.stmts.iter().filter(|(_, n)| *n > 0).count()
    }

    /// The lines with a statement that never ran, each once, in order.
    pub fn missed_lines(&self) -> Vec<usize> {
        let mut out: Vec<usize> = vec![];
        for (l, n) in &self.stmts {
            if *n == 0 && out.last() != Some(l) && !out.contains(l) {
                out.push(*l);
            }
        }
        out
    }
}

/// The coverage of one file of the program.
#[derive(Debug, Clone)]
pub struct FileCov {
    pub file: String,
    pub fns: Vec<FnCov>,
}

impl FileCov {
    pub fn total(&self) -> usize {
        self.fns.iter().map(|f| f.stmts.len()).sum()
    }

    pub fn covered(&self) -> usize {
        self.fns.iter().map(FnCov::covered).sum()
    }

    /// Each line with a statement, and the most times a statement on it ran (lcov's `DA`).
    pub fn lines(&self) -> BTreeMap<usize, u64> {
        let mut out = BTreeMap::new();
        for f in &self.fns {
            for (l, n) in &f.stmts {
                let e = out.entry(*l).or_insert(0);
                *e = (*e).max(*n);
            }
        }
        out
    }
}

/// The coverage report of a run.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub files: Vec<FileCov>,
}

/// The name of a function as written in its file (`total`, not the merged `cart.total`).
fn written_name(src: &str, at: Span) -> Option<String> {
    let rest = src.get(at..)?;
    let rest = rest.strip_prefix("pub ").unwrap_or(rest).trim_start();
    let rest = rest.strip_prefix("fn ")?.trim_start();
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// The coverage of every function of the program that is not in a standard module, from
/// what the runs counted.
pub fn report(prog: &Program, file: &SourceFile, hits: &Hits) -> Report {
    let mut by_file: BTreeMap<usize, Vec<FnCov>> = BTreeMap::new();
    let mut seen = std::collections::HashSet::new();
    let mut fns: Vec<&FnDecl> = prog.fns.iter().collect();
    fns.sort_by_key(|f| f.at);
    for f in fns {
        if f.intrinsic || f.name.starts_with("__") || !seen.insert(f.at) {
            continue;
        }
        if file.file_name(f.at).starts_with("<std>") {
            continue;
        }
        let Some(name) = written_name(&file.text, f.at) else {
            continue;
        };
        let mut spans = vec![];
        walk_block(&f.body, &mut spans);
        spans.sort_unstable();
        spans.dedup();
        let stmts = spans
            .iter()
            .map(|s| (file.line_col(*s).0, hits.stmts.get(s).copied().unwrap_or(0)))
            .collect();
        by_file
            .entry(file.file_index(f.at))
            .or_default()
            .push(FnCov {
                name,
                line: file.line_col(f.at).0,
                calls: hits.calls.get(&f.at).copied().unwrap_or(0),
                stmts,
            });
    }
    Report {
        files: by_file
            .into_iter()
            .map(|(i, fns)| FileCov {
                file: file.file(i).0.to_string(),
                fns,
            })
            .collect(),
    }
}

fn percent(covered: usize, total: usize) -> String {
    if total == 0 {
        "100.0%".into()
    } else {
        format!("{:.1}%", covered as f64 * 100.0 / total as f64)
    }
}

fn lines_text(ls: &[usize]) -> String {
    let words: Vec<String> = ls.iter().map(|l| l.to_string()).collect();
    format!(
        "{} {}",
        if ls.len() == 1 { "line" } else { "lines" },
        words.join(", ")
    )
}

impl Report {
    pub fn total(&self) -> usize {
        self.files.iter().map(FileCov::total).sum()
    }

    pub fn covered(&self) -> usize {
        self.files.iter().map(FileCov::covered).sum()
    }

    /// The text summary `drics test --coverage` prints after the totals.
    pub fn text(&self) -> String {
        let mut s = format!(
            "coverage (statements, run on the tree-walker): {} of {} ({})\n",
            self.covered(),
            self.total(),
            percent(self.covered(), self.total())
        );
        for f in &self.files {
            s.push_str(&format!(
                "  {}: {} of {} ({})\n",
                f.file,
                f.covered(),
                f.total(),
                percent(f.covered(), f.total())
            ));
            for g in &f.fns {
                let missed = g.missed_lines();
                let tail = if missed.is_empty() {
                    String::new()
                } else {
                    format!(", not run: {}", lines_text(&missed))
                };
                s.push_str(&format!(
                    "    {} (line {}): {} of {} ({}){tail}\n",
                    g.name,
                    g.line,
                    g.covered(),
                    g.stmts.len(),
                    percent(g.covered(), g.stmts.len())
                ));
            }
        }
        s
    }

    /// The report as one JSON object, `{"coverage":{...}}`, for `--json`.
    pub fn json(&self) -> String {
        let files: Vec<String> = self
            .files
            .iter()
            .map(|f| {
                let fns: Vec<String> = f
                    .fns
                    .iter()
                    .map(|g| {
                        let missed: Vec<String> =
                            g.missed_lines().iter().map(|l| l.to_string()).collect();
                        format!(
                            "{{\"name\":{},\"line\":{},\"calls\":{},\"statements\":{},\"covered\":{},\"missed_lines\":[{}]}}",
                            json_str(&g.name),
                            g.line,
                            g.calls,
                            g.stmts.len(),
                            g.covered(),
                            missed.join(",")
                        )
                    })
                    .collect();
                format!(
                    "{{\"file\":{},\"statements\":{},\"covered\":{},\"functions\":[{}]}}",
                    json_str(&f.file),
                    f.total(),
                    f.covered(),
                    fns.join(",")
                )
            })
            .collect();
        format!(
            "{{\"coverage\":{{\"unit\":\"statement\",\"engine\":\"tree\",\"statements\":{},\"covered\":{},\"files\":[{}]}}}}",
            self.total(),
            self.covered(),
            files.join(",")
        )
    }

    /// The report in the `lcov` tracefile format (geninfo(1)): for each file `SF`, the
    /// functions (`FN`, `FNDA`, `FNF`, `FNH`), then each line with a statement (`DA`, with
    /// the most times a statement on that line ran), `LF` and `LH`.
    pub fn lcov(&self) -> String {
        let mut s = String::new();
        for f in &self.files {
            s.push_str("TN:\n");
            s.push_str(&format!("SF:{}\n", f.file));
            for g in &f.fns {
                s.push_str(&format!("FN:{},{}\n", g.line, g.name));
            }
            for g in &f.fns {
                s.push_str(&format!("FNDA:{},{}\n", g.calls, g.name));
            }
            s.push_str(&format!("FNF:{}\n", f.fns.len()));
            s.push_str(&format!(
                "FNH:{}\n",
                f.fns.iter().filter(|g| g.calls > 0).count()
            ));
            let lines = f.lines();
            for (l, n) in &lines {
                s.push_str(&format!("DA:{l},{n}\n"));
            }
            s.push_str(&format!("LF:{}\n", lines.len()));
            s.push_str(&format!(
                "LH:{}\n",
                lines.values().filter(|n| **n > 0).count()
            ));
            s.push_str("end_of_record\n");
        }
        s
    }
}
