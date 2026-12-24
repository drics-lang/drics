//! `drics check --prove`: tiered static checking of contracts with an SMT solver
//! (RFC 0008, part C, tier 1).
//!
//! For each function, every `ensures` clause (given the `requires`) and every callee
//! `requires` at every call site is an obligation. Each is sent to the solver (z3, as a
//! subprocess) as an SMT-LIB 2 query, and gets one result:
//!
//! - **proved**: the solver showed it holds for every input. The run-time check stays.
//! - **counterexample**: the solver found inputs that break it, *and running the
//!   function in the interpreter with those inputs broke it too* (E510, E511, E513). A
//!   counterexample the interpreter does not confirm is never shown.
//! - **unknown**: the solver timed out or gave up, or its counterexample did not replay.
//! - **unsupported**: the function uses something outside the fragment (`encode.rs`).
//!
//! Unknown and unsupported clauses stay what they are today: run-time checks (W510
//! with `--prove=verbose`). No result removes a run-time check.

mod encode;
mod smt;

use std::process::ExitCode;
use std::time::Instant;

use crate::ast::{FnDecl, Program, Span};
use crate::diag::{Diag, SourceFile, json_str, render_human, render_json_with};
use crate::interp::{Interp, Probe, Value};
use crate::json::value_to_json;
use encode::{Ctx, Encoded, ObKind, Site, not};
pub use smt::{Solver, Z3, query_hash};

/// Per obligation, as RFC 0008 says.
pub const DEFAULT_TIMEOUT_MS: u64 = 2_000;
/// Per file: obligations after this are left unknown.
pub const FILE_BUDGET_MS: u64 = 30_000;
/// Calls and loop iterations a replay may take.
const REPLAY_FUEL: u64 = 200_000;
/// The bounds on the arguments when asking again for a smaller counterexample.
const SMALL_BOUNDS: [u64; 3] = [10, 1_000, 1 << 31];
/// How many simpler arguments the shrinking replays at most.
const SHRINK_TRIES: usize = 200;

#[derive(Debug, Clone)]
pub struct Options {
    pub timeout_ms: u64,
    /// `--prove=verbose`: W510 for every clause that stays a run-time check.
    pub verbose: bool,
    /// `--prove=safety`: also prove that no divisor is zero (E513).
    pub safety: bool,
    /// `--only FN`
    pub only: Option<String>,
    pub json: bool,
    /// The file's budget in milliseconds, `FILE_BUDGET_MS` ([tool.prove.budget]). Not a flag:
    /// only for tests, which cannot wait 30 seconds (0.9.24).
    pub budget_ms: u64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            timeout_ms: DEFAULT_TIMEOUT_MS,
            verbose: false,
            safety: false,
            only: None,
            json: false,
            budget_ms: FILE_BUDGET_MS,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Proved,
    Counterexample,
    /// The solver timed out or gave up, or its counterexample did not replay.
    Unknown(String),
    /// Outside the fragment.
    Unsupported(String),
}

impl Status {
    pub fn word(&self) -> &'static str {
        match self {
            Status::Proved => "proved",
            Status::Counterexample => "counterexample",
            Status::Unknown(_) => "unknown",
            Status::Unsupported(_) => "unsupported",
        }
    }

    fn reason(&self) -> Option<&str> {
        match self {
            Status::Unknown(r) | Status::Unsupported(r) => Some(r),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Ensures,
    /// A callee's `requires` at a call site.
    Call {
        callee: String,
    },
    /// A divisor (`--prove=safety`).
    Division,
}

/// One obligation and its result.
#[derive(Debug, Clone)]
pub struct Obligation {
    pub function: String,
    pub kind: Kind,
    /// The clause as written (for a division, the divisor).
    pub clause: String,
    pub at: Span,
    pub status: Status,
}

pub struct Report {
    pub obligations: Vec<Obligation>,
    /// E510-E513 and W510-W513, in order.
    pub diags: Vec<Diag>,
    /// For each of `diags`, the `counterexample` JSON object, if any.
    pub counterexamples: Vec<Option<String>>,
    /// The solver used, or `None` when it was not found.
    pub solver: Option<String>,
}

impl Report {
    pub fn count(&self, word: &str) -> usize {
        self.obligations
            .iter()
            .filter(|o| o.status.word() == word)
            .count()
    }

    pub fn find(&self, function: &str, clause: &str) -> Option<&Obligation> {
        self.obligations
            .iter()
            .find(|o| o.function == function && o.clause == clause)
    }

    fn push(&mut self, d: Diag, cx: Option<String>) {
        self.diags.push(d);
        self.counterexamples.push(cx);
    }
}

/// Does this command line ask for `drics check --prove`?
pub fn wants(argv: &[String]) -> bool {
    argv.first().is_some_and(|a| a == "check")
        && argv
            .iter()
            .any(|a| a == "--prove" || a.starts_with("--prove="))
}

const USAGE: &str =
    "usage: drics check <file.drc> --prove[=verbose,safety] [--json] [--timeout-ms N] [--only FN]";

/// `drics check <file.drc> --prove ...`, with its own options.
pub fn cli(argv: &[String]) -> ExitCode {
    let mut opts = Options::default();
    let mut path = None;
    let mut it = argv.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--prove" => {}
            "--json" => opts.json = true,
            "--timeout-ms" | "--only" => {
                let Some(v) = it.next() else {
                    eprintln!("error: {a} needs a value\n\n{USAGE}");
                    return ExitCode::from(2);
                };
                if a == "--only" {
                    opts.only = Some(v.clone());
                } else {
                    match v.parse::<u64>() {
                        Ok(n) if n > 0 => opts.timeout_ms = n,
                        _ => {
                            eprintln!(
                                "error: --timeout-ms needs a whole number of milliseconds above 0, not `{v}`\n\n{USAGE}"
                            );
                            return ExitCode::from(2);
                        }
                    }
                }
            }
            _ if a.starts_with("--prove=") => {
                for m in a["--prove=".len()..].split(',') {
                    match m {
                        "verbose" => opts.verbose = true,
                        "safety" => opts.safety = true,
                        _ => {
                            eprintln!(
                                "error: unknown --prove mode `{m}` (there are `verbose` and `safety`)\n\n{USAGE}"
                            );
                            return ExitCode::from(2);
                        }
                    }
                }
            }
            _ if a.starts_with("--") => {
                eprintln!("error: `drics check --prove` does not take {a}\n\n{USAGE}");
                return ExitCode::from(2);
            }
            _ if path.is_none() => path = Some(a.clone()),
            _ => {
                eprintln!("error: `drics check` takes one file\n\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(path) = path else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    // The entry and every module it imports (RFC 0009); a call to `m.f` is proved
    // against `m.f`'s contracts, as any call is.
    let loaded = match crate::modules::load(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let file = loaded.file;
    let (prog, diags) = (loaded.prog, loaded.diags);
    let out = match Z3::find(opts.timeout_ms) {
        Ok(mut z3) => check_program(&file, prog, diags, &opts, Some(&mut z3), None),
        Err(why) => check_program(&file, prog, diags, &opts, None, Some(why)),
    };
    print!("{}", out.stdout);
    eprint!("{}", out.stderr);
    ExitCode::from(out.code)
}

/// What `drics check --prove` prints, and its exit code.
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub code: u8,
    /// `None` when the program did not check.
    pub report: Option<Report>,
}

/// Checks the file as `drics check` does, then proves what it can. `solver` is `None`
/// when no solver was found, and `missing` then says where it was looked for.
pub fn check_file(
    file: &SourceFile,
    opts: &Options,
    solver: Option<&mut dyn Solver>,
    missing: Option<String>,
) -> Output {
    let (prog, diags) = crate::frontend(&file.text);
    check_program(file, prog, diags, opts, solver, missing)
}

/// `check_file` for a program already parsed and checked, such as one of several
/// modules (`modules::load`).
pub fn check_program(
    file: &SourceFile,
    prog: Option<Program>,
    diags: Vec<Diag>,
    opts: &Options,
    solver: Option<&mut dyn Solver>,
    missing: Option<String>,
) -> Output {
    let has_errors = diags.iter().any(|d| d.is_error());
    let Some(prog) = prog.filter(|_| !has_errors) else {
        let (stdout, stderr) = if opts.json {
            (
                format!("{}\n", crate::diag::render_json(&diags, file)),
                String::new(),
            )
        } else {
            (String::new(), human(&diags, file))
        };
        return Output {
            stdout,
            stderr,
            code: 1,
            report: None,
        };
    };
    // `--only` with a name that is no function is a usage error, as with `--props`
    // (erratum E48).
    if let Some(name) = &opts.only
        && !prog.fns.iter().any(|f| f.name == *name)
    {
        return Output {
            stdout: String::new(),
            stderr: format!("error: --only {name}: no function of that name\n\n{USAGE}\n"),
            code: 2,
            report: None,
        };
    }
    let report = prove(&prog, file, opts, solver, missing);
    let failed = report.diags.iter().any(|d| d.is_error());
    let mut all: Vec<Diag> = diags.clone();
    let mut cxs: Vec<Option<String>> = vec![None; diags.len()];
    all.extend(report.diags.iter().cloned());
    cxs.extend(report.counterexamples.iter().cloned());
    let (stdout, stderr) = if opts.json {
        let refs: Vec<Option<&str>> = cxs.iter().map(|c| c.as_deref()).collect();
        let d = render_json_with(&all, file, &refs);
        // `{"diagnostics":[...]}` gains `"prove"`.
        let body = &d[..d.len() - 1];
        (
            format!("{body},\"prove\":{}}}\n", prove_json(&report, file, opts)),
            String::new(),
        )
    } else {
        let mut out = String::new();
        for o in &report.obligations {
            out.push_str(&format!(
                "prove {} ... {}\n",
                describe(o, file),
                status_text(o)
            ));
        }
        out.push_str(&format!(
            "\nprove: {} proved, {} counterexample(s), {} unknown, {} unsupported; every contract is still checked at run time\n",
            report.count("proved"),
            report.count("counterexample"),
            report.count("unknown"),
            report.count("unsupported"),
        ));
        let mut err = human(&all, file);
        if !failed {
            let warnings = all.len();
            err.push_str(&format!(
                "{}: ok{}\n",
                file.name,
                if warnings > 0 {
                    format!(" ({warnings} warning(s))")
                } else {
                    String::new()
                }
            ));
        }
        (out, err)
    };
    Output {
        stdout,
        stderr,
        code: if failed { 1 } else { 0 },
        report: Some(report),
    }
}

fn human(diags: &[Diag], file: &SourceFile) -> String {
    diags.iter().map(|d| render_human(d, file) + "\n").collect()
}

fn describe(o: &Obligation, file: &SourceFile) -> String {
    let (l, c) = file.line_col(o.at);
    match &o.kind {
        Kind::Ensures => format!("{} ensures `{}`", o.function, o.clause),
        Kind::Call { callee } => format!(
            "{} call of `{callee}` at {l}:{c} requires `{}`",
            o.function, o.clause
        ),
        Kind::Division => format!(
            "{} divisor `{}` at {l}:{c} is not zero",
            o.function, o.clause
        ),
    }
}

fn status_text(o: &Obligation) -> String {
    match &o.status {
        Status::Proved => "proved".into(),
        Status::Counterexample => format!(
            "counterexample ({})",
            match o.kind {
                Kind::Ensures => "E510",
                Kind::Call { .. } => "E511",
                Kind::Division => "E513",
            }
        ),
        Status::Unknown(r) => format!("unknown: {r}"),
        Status::Unsupported(r) => format!("unsupported: {r}"),
    }
}

fn prove_json(r: &Report, file: &SourceFile, opts: &Options) -> String {
    let obs: Vec<String> = r
        .obligations
        .iter()
        .map(|o| {
            let (l, c) = file.line_col(o.at);
            let (kind, callee) = match &o.kind {
                Kind::Ensures => ("ensures", "null".to_string()),
                Kind::Call { callee } => ("requires", json_str(callee)),
                Kind::Division => ("division", "null".to_string()),
            };
            format!(
                "{{\"function\":{},\"kind\":\"{kind}\",\"callee\":{callee},\"clause\":{},\"line\":{l},\"column\":{c},\"result\":\"{}\",\"reason\":{}}}",
                json_str(&o.function),
                json_str(&o.clause),
                o.status.word(),
                o.status.reason().map_or("null".into(), json_str)
            )
        })
        .collect();
    let mut names: Vec<&str> = vec![];
    for o in &r.obligations {
        if !names.contains(&o.function.as_str()) {
            names.push(&o.function);
        }
    }
    let counts = |of: &dyn Fn(&Obligation) -> bool| {
        let n = |w: &str| {
            r.obligations
                .iter()
                .filter(|o| of(o) && o.status.word() == w)
                .count()
        };
        format!(
            "\"proved\":{},\"counterexample\":{},\"unknown\":{},\"unsupported\":{}",
            n("proved"),
            n("counterexample"),
            n("unknown"),
            n("unsupported")
        )
    };
    let fns: Vec<String> = names
        .iter()
        .map(|n| {
            format!(
                "{{\"function\":{},{}}}",
                json_str(n),
                counts(&|o: &Obligation| o.function == *n)
            )
        })
        .collect();
    format!(
        "{{\"solver\":{},\"timeout_ms\":{},\"obligations\":[{}],\"functions\":[{}],\"summary\":{{{}}}}}",
        r.solver.as_deref().map_or("null".into(), json_str),
        opts.timeout_ms,
        obs.join(","),
        fns.join(","),
        counts(&|_| true)
    )
}

// ---------- proving ----------

/// The calls of functions with `requires` that `f`'s body makes, found by syntax, for
/// listing their obligations when the body cannot be translated.
fn call_sites<'p>(prog: &'p Program, f: &'p FnDecl) -> Vec<(Span, &'p FnDecl)> {
    use crate::ast::{Expr, ExprKind, Stmt};
    fn expr<'p>(prog: &'p Program, e: &'p Expr, out: &mut Vec<(Span, &'p FnDecl)>) {
        match &e.kind {
            ExprKind::Call { name, args } => {
                if let Some(g) = prog.fns.iter().find(|g| g.name == *name)
                    && !g.requires.is_empty()
                {
                    out.push((e.at, g));
                }
                args.iter().for_each(|a| expr(prog, a, out));
            }
            ExprKind::Tuple(xs) | ExprKind::List(xs) => xs.iter().for_each(|a| expr(prog, a, out)),
            ExprKind::StructLit { fields, .. } => {
                fields.iter().for_each(|(_, v, _)| expr(prog, v, out))
            }
            ExprKind::Method { recv, args, .. } => {
                expr(prog, recv, out);
                args.iter().for_each(|a| expr(prog, a, out));
            }
            ExprKind::Apply { callee, args } => {
                expr(prog, callee, out);
                args.iter().for_each(|a| expr(prog, a, out));
            }
            ExprKind::Field { recv, .. }
            | ExprKind::Unary { expr: recv, .. }
            | ExprKind::Try(recv) => expr(prog, recv, out),
            ExprKind::Index { recv, index } => {
                expr(prog, recv, out);
                expr(prog, index, out);
            }
            ExprKind::Binary { left, right, .. } => {
                expr(prog, left, out);
                expr(prog, right, out);
            }
            ExprKind::If { cond, then, els } => {
                expr(prog, cond, out);
                block(prog, then, out);
                if let Some(b) = els {
                    block(prog, b, out);
                }
            }
            ExprKind::Match { scrut, arms } => {
                expr(prog, scrut, out);
                arms.iter().for_each(|a| expr(prog, &a.body, out));
            }
            ExprKind::Block(b) => block(prog, b, out),
            ExprKind::Lambda(l) => block(prog, &l.body, out),
            _ => {}
        }
    }
    fn block<'p>(prog: &'p Program, b: &'p [Stmt], out: &mut Vec<(Span, &'p FnDecl)>) {
        for s in b {
            match s {
                Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => expr(prog, value, out),
                Stmt::Assign { target, value, .. } => {
                    expr(prog, target, out);
                    expr(prog, value, out);
                }
                Stmt::Return { value: Some(v), .. } => expr(prog, v, out),
                Stmt::While { cond, body } => {
                    expr(prog, cond, out);
                    block(prog, body, out);
                }
                Stmt::For { iter, body, .. } => {
                    expr(prog, iter, out);
                    block(prog, body, out);
                }
                Stmt::Expr(e) | Stmt::Discard(e) | Stmt::Expect { expr: e, .. } => {
                    expr(prog, e, out)
                }
                _ => {}
            }
        }
    }
    let mut out = vec![];
    block(prog, &f.body, &mut out);
    out
}

struct Prover<'a, 'p, 's> {
    cx: Ctx<'p>,
    file: &'a SourceFile,
    opts: &'a Options,
    solver: Option<&'s mut dyn Solver>,
    started: Instant,
    report: Report,
    solver_failures: Vec<String>,
}

/// Proves what it can in a program that checks.
pub fn prove(
    prog: &Program,
    file: &SourceFile,
    opts: &Options,
    solver: Option<&mut dyn Solver>,
    missing: Option<String>,
) -> Report {
    let solver_name = solver.as_ref().map(|s| s.describe());
    let mut p = Prover {
        cx: Ctx::new(prog, &file.text, opts.safety),
        file,
        opts,
        solver,
        started: Instant::now(),
        report: Report {
            obligations: vec![],
            diags: vec![],
            counterexamples: vec![],
            solver: solver_name,
        },
        solver_failures: vec![],
    };
    for f in &prog.fns {
        if opts.only.as_ref().is_some_and(|o| *o != f.name) {
            continue;
        }
        p.function(prog, f);
    }
    let asked = p
        .report
        .obligations
        .iter()
        .any(|o| matches!(&o.status, Status::Unknown(r) if r == NO_SOLVER));
    // Reported at the first clause that was left unproved, not at 1:1.
    let first_at = p.report.obligations.first().map_or(0, |o| o.at);
    if asked && let Some(why) = missing {
        p.report.push(
            Diag::warning(
                "W512",
                "z3 was not found, so no contract was proved",
                first_at,
            )
            .with_note(why)
            .with_note("every contract is still checked at run time, as without --prove")
            .with_fix("install z3, or set `DRICS_Z3` to the solver's path"),
            None,
        );
    }
    if let Some(first) = p.solver_failures.first() {
        let n = p.solver_failures.len();
        let d = Diag::warning(
            "W513",
            format!("the solver failed on {n} obligation(s), so they are checked at run time"),
            first_at,
        )
        .with_note(format!("the first failure: {first}"))
        .with_fix("check that `DRICS_Z3` or `z3` on PATH is z3 4.8 or later");
        p.report.push(d, None);
    }
    p.report
}

const NO_SOLVER: &str = "z3 was not found";
/// Where the datatypes go in a query.
const DATATYPES: &str = "; datatypes";

/// An obligation's query, without the goal.
struct Query {
    label: String,
    lines: Vec<String>,
}

impl<'a, 'p, 's> Prover<'a, 'p, 's> {
    fn function(&mut self, prog: &'p Program, f: &'p FnDecl) {
        let sites = call_sites(prog, f);
        // A `requires` alone is checked for E512, and with `--prove=safety` every
        // division is an obligation, so only a function with none of these is left out
        // (erratum E44).
        if f.ensures.is_empty() && sites.is_empty() && f.requires.is_empty() && !self.opts.safety {
            return;
        }
        let enc = match encode::encode(&self.cx, f) {
            Ok(e) => e,
            Err(u) => {
                let why = self.why(&u);
                for c in &f.ensures {
                    self.add(
                        f,
                        Kind::Ensures,
                        &c.text,
                        c.expr.at,
                        Status::Unsupported(why.clone()),
                    );
                }
                for (at, g) in &sites {
                    for c in &g.requires {
                        self.add(
                            f,
                            Kind::Call {
                                callee: g.name.clone(),
                            },
                            &c.text,
                            *at,
                            Status::Unsupported(why.clone()),
                        );
                    }
                }
                return;
            }
        };
        let base = self.base(&enc);

        // A precondition that can never hold makes every proof vacuous (E512).
        let any_requires = enc.requires.iter().any(|r| r.is_ok());
        if any_requires && self.solver.is_some() && !self.out_of_time() {
            let q = self.finish(&base, &format!("{} requires (satisfiable)", f.name), "true");
            if let Ok(smt::Answer::Unsat) = self.ask(&q) {
                let clauses: Vec<String> =
                    f.requires.iter().map(|c| format!("`{}`", c.text)).collect();
                self.report.push(
                    Diag::error(
                        "E512",
                        format!("the `requires` clauses of `{}` can never all hold", f.name),
                        f.requires[0].expr.at,
                    )
                    .with_note(format!("the solver showed that no input satisfies {}", clauses.join(" and ")))
                    .with_note("so the function can never be called, and every clause of it would be proved for nothing")
                    .with_fix("remove or weaken one"),
                    None,
                );
                for c in &f.ensures {
                    self.add(
                        f,
                        Kind::Ensures,
                        &c.text,
                        c.expr.at,
                        Status::Unknown("its `requires` can never hold (E512)".into()),
                    );
                }
                return;
            }
        }

        let body = &enc.body;

        for site in &body.sites {
            let (kind, text) = match &site.kind {
                ObKind::Call { callee, .. } => (
                    Kind::Call {
                        callee: callee.clone(),
                    },
                    site.text.clone(),
                ),
                ObKind::Division => (Kind::Division, site.text.clone()),
            };
            let goal = match &site.goal {
                Ok(g) => g.clone(),
                Err(u) => {
                    let why = self.why(u);
                    self.add(f, kind, &text, site.at, Status::Unsupported(why));
                    continue;
                }
            };
            let mut lines = base.lines.clone();
            for fact in &body.facts[..site.nfacts] {
                lines.push(format!("(assert {fact})"));
            }
            let what = match &kind {
                Kind::Call { callee } => format!("{} calls {callee}: {text}", f.name),
                _ => format!("{} divides by {text}", f.name),
            };
            let goal_full = if site.path == "true" {
                goal.clone()
            } else {
                format!("(=> {} {goal})", site.path)
            };
            if goal_full == "true" {
                // Nothing to show, such as a `requires true` (erratum E45).
                self.add(f, kind, &text, site.at, Status::Proved);
                continue;
            }
            let q = self.finish(&Query { label: what, lines }, "", &goal_full);
            let ask = Ask {
                nbranches: site.nbranches,
                target: Target::Site(site),
                kind: &kind,
                text: &text,
                taint: enc.depends(&goal_full),
            };
            let status = self.solve(f, &enc, &q, ask);
            self.add(f, kind, &text, site.at, status);
        }

        // Each `ensures`, assuming the `requires`, the facts of the body, and the earlier
        // `ensures` (a later clause is checked only after the earlier ones held).
        let mut earlier: Vec<String> = vec![];
        for (i, c) in f.ensures.iter().enumerate() {
            let clause = match &enc.ensures[i] {
                Ok(cl) => cl,
                Err(u) => {
                    let why = self.why(u);
                    self.add(
                        f,
                        Kind::Ensures,
                        &c.text,
                        c.expr.at,
                        Status::Unsupported(why),
                    );
                    continue;
                }
            };
            if clause.term == "true" {
                // `ensures true` holds; asking would treat "no goal" as satisfiable
                // (erratum E45).
                self.add(f, Kind::Ensures, &c.text, c.expr.at, Status::Proved);
                continue;
            }
            let mut lines = base.lines.clone();
            for fact in &body.facts {
                lines.push(format!("(assert {fact})"));
            }
            lines.extend(earlier.iter().cloned());
            for fact in &clause.facts {
                lines.push(format!("(assert {fact})"));
            }
            let q = self.finish(
                &Query {
                    label: format!("{} ensures {}", f.name, c.text),
                    lines,
                },
                "",
                &clause.term,
            );
            let ask = Ask {
                nbranches: body.branches.len(),
                target: Target::Ensures(i),
                kind: &Kind::Ensures,
                text: &c.text,
                taint: enc.depends(&format!("{} {}", clause.term, clause.facts.join(" "))),
            };
            let status = self.solve(f, &enc, &q, ask);
            self.add(f, Kind::Ensures, &c.text, c.expr.at, status);
            for fact in &clause.facts {
                earlier.push(format!("(assert {fact})"));
            }
            earlier.push(format!("(assert {})", clause.term));
        }
    }

    fn why(&self, u: &encode::Unsup) -> String {
        let (l, c) = self.file.line_col(u.at);
        format!("{} at {l}:{c}", u.reason)
    }

    fn add(&mut self, f: &FnDecl, kind: Kind, clause: &str, at: Span, status: Status) {
        if self.opts.verbose
            && let Some(r) = status.reason()
        {
            let what = match status {
                Status::Unknown(_) => "unknown",
                _ => "outside what --prove handles",
            };
            self.report.push(
                Diag::warning(
                    "W510",
                    format!("`{clause}` was not proved ({what}), so it is checked at run time"),
                    at,
                )
                .with_note(format!("in `{}`: {r}", f.name)),
                None,
            );
        }
        self.report.obligations.push(Obligation {
            function: f.name.clone(),
            kind,
            clause: clause.to_string(),
            at,
            status,
        });
    }

    /// The declarations, the parameters' bounds and the `requires`, which every query
    /// of the function shares.
    fn base(&self, enc: &Encoded) -> Query {
        let mut lines = vec![
            format!("(set-option :timeout {})", self.opts.timeout_ms),
            "(set-logic ALL)".to_string(),
            // The datatypes, filled in by `ask` once the query is known.
            DATATYPES.to_string(),
        ];
        // Division and remainder as Drics does them: rounding toward zero, and the
        // remainder has the sign of the dividend. A zero divisor never gets here (R004).
        lines.push("(define-fun drics_div ((a Int) (b Int)) Int (ite (>= a 0) (ite (> b 0) (div a b) (- (div a (- b)))) (ite (> b 0) (- (div (- a) b)) (div (- a) (- b)))))".to_string());
        lines.push(
            "(define-fun drics_rem ((a Int) (b Int)) Int (- a (* b (drics_div a b))))".to_string(),
        );
        lines.extend(enc.lines.iter().cloned());
        for b in &enc.bounds {
            lines.push(format!("(assert {b})"));
        }
        for cl in enc.requires.iter().flatten() {
            for fact in &cl.facts {
                lines.push(format!("(assert {fact})"));
            }
            lines.push(format!("(assert {})", cl.term));
        }
        Query {
            label: String::new(),
            lines,
        }
    }

    /// The query `q`, then the negated goal and `check-sat`.
    fn finish(&self, q: &Query, label: &str, goal: &str) -> Query {
        let mut lines = q.lines.clone();
        if goal != "true" {
            lines.push(format!("(assert {})", not(goal)));
        }
        lines.push("(check-sat)".into());
        Query {
            label: if label.is_empty() {
                q.label.clone()
            } else {
                label.to_string()
            },
            lines,
        }
    }

    fn out_of_time(&self) -> bool {
        self.started.elapsed().as_millis() as u64 > self.opts.budget_ms
    }

    fn ask(&mut self, q: &Query) -> Result<smt::Answer, String> {
        let Some(solver) = self.solver.as_mut() else {
            return Err(NO_SOLVER.into());
        };
        let rest: Vec<&str> = q
            .lines
            .iter()
            .map(|l| l.as_str())
            .filter(|l| *l != DATATYPES)
            .collect();
        let rest = rest.join("\n");
        let generic = encode::generic_sorts(&format!("{rest}\n{}", self.cx.data_decls(&[])));
        let data = self.cx.data_decls(&generic);
        let mut text = String::new();
        for l in &q.lines {
            if l == DATATYPES {
                text.push_str(&data);
            } else {
                text.push_str(l);
                text.push('\n');
            }
        }
        // `DRICS_PROVE_DUMP=dir` keeps every query, to look into an encoding problem.
        if let Some(dir) = std::env::var_os("DRICS_PROVE_DUMP") {
            let path = std::path::Path::new(&dir).join(format!("{}.smt2", query_hash(&text)));
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(path, &text);
        }
        let out = solver.check(&q.label, &text)?;
        smt::read_answer(&out)
    }

    /// Asks the solver about an obligation, and replays a counterexample.
    fn solve(&mut self, f: &'p FnDecl, enc: &Encoded, q: &Query, ask: Ask) -> Status {
        let nbranches = ask.nbranches;
        if self.solver.is_none() {
            return Status::Unknown(NO_SOLVER.into());
        }
        if self.out_of_time() {
            let b = self.opts.budget_ms;
            let shown = if b.is_multiple_of(1000) {
                format!("{} s", b / 1000)
            } else {
                format!("{b} ms")
            };
            return Status::Unknown(format!("the file's {shown} budget ran out"));
        }
        let branches = &enc.body.branches[..nbranches];
        let mut values: Vec<String> = enc.params.iter().map(|(_, n, _)| n.clone()).collect();
        for b in branches {
            values.push(b.path.clone());
            values.push(b.cond.clone());
        }
        let mut q = Query {
            label: q.label.clone(),
            lines: q.lines.clone(),
        };
        if !values.is_empty() {
            q.lines.push(format!("(get-value ({}))", values.join(" ")));
        }
        q.lines.push("(get-info :reason-unknown)".into());
        let answer = match self.ask(&q) {
            Ok(a) => a,
            Err(e) => {
                self.solver_failures.push(e.clone());
                return Status::Unknown(format!("the solver failed: {e}"));
            }
        };
        match answer {
            smt::Answer::Unsat => Status::Proved,
            smt::Answer::Unknown(r) => Status::Unknown(match r.as_str() {
                "timeout" | "canceled" => {
                    format!("the solver timed out after {} ms", self.opts.timeout_ms)
                }
                "" => "the solver could not decide it".into(),
                r => format!("the solver could not decide it ({r})"),
            }),
            smt::Answer::Sat(vals) => self.replay(f, enc, &q, &vals, branches, ask),
        }
    }

    /// The arguments in the solver's values, in the order of the parameters.
    fn args_of(&self, enc: &Encoded, vals: &[smt::Sexp]) -> Result<Vec<Value>, String> {
        let mut args = vec![];
        for (i, (_, _, sort)) in enc.params.iter().enumerate() {
            let Some(v) = vals.get(i) else {
                return Err("the solver gave no values for the counterexample".into());
            };
            match smt::to_value(&self.cx, v, sort) {
                Ok(v) => args.push(v),
                Err(e) => return Err(format!("the solver's counterexample was not replayed: {e}")),
            }
        }
        Ok(args)
    }

    /// The branches a counterexample takes, from the solver's values.
    fn path_of(
        &self,
        enc: &Encoded,
        vals: &[smt::Sexp],
        branches: &[encode::Branch],
    ) -> Vec<String> {
        let mut path = vec![];
        let truth = |s: Option<&smt::Sexp>| matches!(s, Some(smt::Sexp::Atom(a)) if a == "true");
        let base = enc.params.len();
        for (i, b) in branches.iter().enumerate() {
            let reached = truth(vals.get(base + 2 * i));
            let cond = truth(vals.get(base + 2 * i + 1));
            if !reached {
                continue;
            }
            let (l, c) = self.file.line_col(b.at);
            if b.is_arm {
                if cond {
                    path.push(format!("{l}:{c} arm `{}`", b.text));
                }
            } else {
                path.push(format!("{l}:{c} `{}` is {cond}", b.text));
            }
        }
        path
    }

    /// Runs `f` with `args`. `Ok` with what it returned when the run breaks the clause
    /// of `target` in the same place; otherwise why it is not a counterexample.
    fn run_once(
        &self,
        f: &'p FnDecl,
        args: &[Value],
        target: &Target,
        text: &str,
    ) -> Result<Option<Value>, String> {
        let prog = self.cx.prog;
        let mut it = Interp::new(prog, false);
        it.set_source(&self.file.text);
        let a2 = args.to_vec();
        // A function with effects runs with none: printing is kept, and any other effect
        // stops the replay (R016) before it happens.
        let effects = !f.uses.is_empty();
        let probe = if effects {
            it.on_big_stack(move |it| it.probe_isolated(f, a2, REPLAY_FUEL))
        } else {
            it.on_big_stack(move |it| it.probe(f, a2, REPLAY_FUEL))
        };
        let call = format!(
            "{}({})",
            f.name,
            args.iter().map(|v| v.repr()).collect::<Vec<_>>().join(", ")
        );
        let (code, site_at) = target_code(f, target);
        match probe {
            Probe::Fail(d, result)
                if d.code == code
                    && d.at == site_at
                    && (code != "R001" || d.msg.contains(&format!("`{text}`"))) =>
            {
                Ok(result)
            }
            Probe::Fail(d, _) if effects && d.code == "R016" => Err(format!(
                "not replayed: the function has effects (running {call} reached an effect other than printing, and --prove performs none)"
            )),
            // The run stopped earlier for another reason, such as an overflow (R003),
            // which --prove does not model: that is the reason.
            Probe::Fail(d, _) => Err(format!(
                "the solver suggested {call}, but running it stopped with {} first ({}), so it is not reported",
                d.code, d.msg
            )),
            other => {
                let what = match other {
                    Probe::Discard => "the arguments do not satisfy its `requires`".to_string(),
                    Probe::Pass(v) => format!("it returned {} and broke nothing", v.repr()),
                    Probe::Fail(..) => unreachable!("handled above"),
                };
                Err(format!(
                    "the solver suggested {call}, but running it did not break this clause ({what}), so it is not reported (a callee without `ensures`, or something --prove does not model)"
                ))
            }
        }
    }

    /// `q` with `extra` asserted before its `check-sat`.
    fn with_asserts(q: &Query, label: &str, extra: &[String]) -> Query {
        let mut lines = q.lines.clone();
        let at = lines
            .iter()
            .position(|l| l == "(check-sat)")
            .unwrap_or(lines.len());
        for (k, e) in extra.iter().enumerate() {
            lines.insert(at + k, format!("(assert {e})"));
        }
        Query {
            label: format!("{} {label}", q.label),
            lines,
        }
    }

    /// Replays the solver's counterexample, and looks for a smaller one: first by
    /// asking again with the arguments bounded (|n| <= 10, then 1,000, then 2^31, and
    /// as many characters and items), then by shrinking the arguments as `--props`
    /// does. Every candidate is replayed, and only a run that breaks the same clause
    /// in the same place makes a counterexample.
    fn replay(
        &mut self,
        f: &'p FnDecl,
        enc: &Encoded,
        q: &Query,
        vals: &[smt::Sexp],
        branches: &[encode::Branch],
        ask: Ask,
    ) -> Status {
        let Ask {
            target,
            kind,
            text,
            taint,
            ..
        } = ask;
        // What a counterexample that does not replay means: when the obligation depends
        // on what the translation could not follow (a loop, say), it stays unsupported
        // for that reason; otherwise the solver's answer is unknown.
        let not_replayed = |p: &Self, why: String| match &taint {
            Some(u) => Status::Unsupported(p.why(u)),
            None => Status::Unknown(why),
        };
        if let Some((name, _)) = enc.lost_params.first() {
            return not_replayed(
                self,
                format!("not replayed: --prove cannot make a value for the parameter `{name}`"),
            );
        }
        // Small models first.
        let mut found: Option<(Vec<Value>, Vec<smt::Sexp>, Option<Value>)> = None;
        for bound in SMALL_BOUNDS {
            let mut extra = vec![];
            for (_, n, sort) in &enc.params {
                match sort {
                    encode::Sort::Int => {
                        extra.push(format!("(and (<= (- {bound}) {n}) (<= {n} {bound}))"))
                    }
                    encode::Sort::Str => extra.push(format!("(<= (str.len {n}) {bound})")),
                    encode::Sort::List(_) => extra.push(format!("(<= (seq.len {n}) {bound})")),
                    _ => {}
                }
            }
            if extra.is_empty() || self.out_of_time() {
                break;
            }
            let qb = Self::with_asserts(q, &format!("(small: {bound})"), &extra);
            let Ok(smt::Answer::Sat(small)) = self.ask(&qb) else {
                continue;
            };
            let Ok(args) = self.args_of(enc, &small) else {
                continue;
            };
            if let Ok(result) = self.run_once(f, &args, &target, text) {
                found = Some((args, small, result));
                break;
            }
        }
        let (mut args, model, mut result) = match found {
            Some(x) => x,
            None => {
                let args = match self.args_of(enc, vals) {
                    Ok(a) => a,
                    Err(e) => return Status::Unknown(e),
                };
                match self.run_once(f, &args, &target, text) {
                    Ok(result) => (args, vals.to_vec(), result),
                    Err(why) => return not_replayed(self, why),
                }
            }
        };
        let mut path = self.path_of(enc, &model, branches);
        // Then shrink, keeping each simpler argument that still breaks the clause.
        let mut tries = SHRINK_TRIES;
        let mut shrunk = false;
        'search: loop {
            for i in 0..args.len() {
                for c in crate::props::shrinks(&args[i]) {
                    if tries == 0 {
                        break 'search;
                    }
                    tries -= 1;
                    let mut a = args.clone();
                    a[i] = c;
                    if let Ok(r) = self.run_once(f, &a, &target, text) {
                        args = a;
                        result = r;
                        shrunk = true;
                        continue 'search;
                    }
                }
            }
            break;
        }
        if shrunk {
            // The path of the smaller arguments, from the solver, when it can be asked.
            path = vec![];
            let pins: Option<Vec<String>> = enc
                .params
                .iter()
                .zip(&args)
                .map(|((_, n, sort), v)| smt_value(v, sort).map(|t| format!("(= {n} {t})")))
                .collect();
            if let Some(pins) = pins
                && !self.out_of_time()
            {
                let qp = Self::with_asserts(q, "(shrunk)", &pins);
                if let Ok(smt::Answer::Sat(v)) = self.ask(&qp) {
                    path = self.path_of(enc, &v, branches);
                }
            }
        }
        let call = format!(
            "{}({})",
            f.name,
            args.iter().map(|v| v.repr()).collect::<Vec<_>>().join(", ")
        );
        let (_, site_at) = target_code(f, &target);
        let shown_args: Vec<String> = f
            .params
            .iter()
            .zip(&args)
            .map(|(p, v)| format!("{} = {}", p.name, v.repr()))
            .collect();
        let replay = format!("drics check {} --prove --only {}", self.file.name, f.name);
        let mut args_note = format!("arguments: {}", shown_args.join(", "));
        if let Some(r) = &result {
            args_note.push_str(&format!("; result = {}", r.repr()));
        }
        let (code, msg, fix) = match kind {
            Kind::Ensures => (
                "E510",
                format!("`{}` does not always ensure `{text}`", f.name),
                format!("replay with `{replay}`"),
            ),
            Kind::Call { callee } => {
                // Name the arguments the clause is about, when they are not written as
                // the callee's parameters.
                let words: Vec<&str> = text
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .collect();
                let renamed: Vec<String> = match &target {
                    Target::Site(s) => s
                        .args
                        .iter()
                        .filter(|(p, a)| p != a && words.contains(&p.as_str()))
                        .map(|(p, a)| format!("`{p}` is `{a}`"))
                        .collect(),
                    Target::Ensures(_) => vec![],
                };
                let here = if renamed.is_empty() {
                    String::new()
                } else {
                    format!(" (here {})", renamed.join(", "))
                };
                (
                    "E511",
                    format!("this call can break the precondition `{text}` of `{callee}`"),
                    format!(
                        "check that the arguments satisfy `{text}` before the call{here}, or require it of `{}`",
                        f.name
                    ),
                )
            }
            Kind::Division => (
                "E513",
                "this may fail at run time: division by zero".to_string(),
                format!("check that `{text}` is not 0 first, or add `requires {text} != 0`"),
            ),
        };
        let at = match &target {
            Target::Ensures(_) => site_at,
            Target::Site(s) => s.at,
        };
        let mut diag = Diag::error(code, msg, at)
            .with_note(format!(
                "found by --prove (z3), and confirmed by running {call}"
            ))
            .with_note(args_note);
        if !path.is_empty() {
            diag = diag.with_note(format!("path: {}", path.join(", ")));
        }
        if code != "E510" {
            diag = diag.with_note(format!("in `{}`; replay with `{replay}`", f.name));
        }
        diag = diag.with_fix(fix);
        let args_json: Vec<String> = f
            .params
            .iter()
            .zip(&args)
            .map(|(p, v)| format!("{}:{}", json_str(&p.name), value_to_json(v)))
            .collect();
        let path_json: Vec<String> = path.iter().map(|p| json_str(p)).collect();
        let callee = match kind {
            Kind::Call { callee } => json_str(callee),
            _ => "null".into(),
        };
        let cx = format!(
            "{{\"source\":\"solver\",\"function\":{},\"callee\":{callee},\"clause\":{},\"args\":{{{}}},\"result\":{},\"path\":[{}],\"replayed\":true,\"replay\":{}}}",
            json_str(&f.name),
            json_str(text),
            args_json.join(","),
            result.as_ref().map_or("null".into(), value_to_json),
            path_json.join(","),
            json_str(&replay)
        );
        self.report.push(diag, Some(cx));
        Status::Counterexample
    }
}

/// The run-time error a counterexample must stop with, and where.
fn target_code(f: &FnDecl, target: &Target) -> (&'static str, Span) {
    match target {
        Target::Ensures(i) => ("R002", f.ensures[*i].expr.at),
        Target::Site(s) => (
            match s.kind {
                ObKind::Call { .. } => "R001",
                ObKind::Division => "R004",
            },
            s.at,
        ),
    }
}

/// A Drics value as an SMT term of `sort`, for the values the solver reads back.
fn smt_value(v: &Value, sort: &encode::Sort) -> Option<String> {
    use encode::Sort;
    Some(match (v, sort) {
        (Value::Int(n), Sort::Int) => encode::int_lit(*n),
        (Value::Bool(b), Sort::Bool) => b.to_string(),
        (Value::Unit, Sort::Unit) => "true".into(),
        (Value::Str(s), Sort::Str) => smt::str_lit(s),
        (Value::None, Sort::Opt(_)) => encode::mk(sort, "None", None),
        (Value::Some(x), Sort::Opt(t)) => encode::mk(sort, "Some", Some(&smt_value(x, t)?)),
        (Value::List(xs), Sort::List(t)) => {
            if xs.is_empty() {
                format!("(as seq.empty {})", sort.smt())
            } else {
                let items: Option<Vec<String>> = xs
                    .iter()
                    .map(|x| smt_value(x, t).map(|s| format!("(seq.unit {s})")))
                    .collect();
                let items = items?;
                if items.len() == 1 {
                    items[0].clone()
                } else {
                    format!("(seq.++ {})", items.join(" "))
                }
            }
        }
        _ => return None,
    })
}

/// What an obligation is about, for the replay and the message.
struct Ask<'s> {
    nbranches: usize,
    target: Target<'s>,
    kind: &'s Kind,
    text: &'s str,
    /// Why the obligation depends on what the translation could not follow, if it does.
    taint: Option<encode::Unsup>,
}

enum Target<'s> {
    Ensures(usize),
    Site(&'s Site),
}
