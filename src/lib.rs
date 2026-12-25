//! Drics: a small language prototype. See README.md and docs/PLAN.md.

pub mod add;
pub mod ast;
pub mod audit;
pub mod bigint;
pub mod builtins;
pub mod capdiff;
pub mod checker;
pub mod coverage;
pub mod derive;
pub mod diag;
pub mod doc;
pub mod drcpkg;
pub mod fetch;
pub mod fix;
pub mod fmt;
pub mod grant;
pub mod interp;
pub mod journal;
pub mod json;
pub mod lexer;
pub mod lock;
pub mod lost;
pub mod lsp;
pub mod manifest;
pub mod mcp;
pub mod modules;
pub mod native;
pub mod parser;
pub mod positivity;
pub mod profile;
pub mod props;
pub mod prove;
pub mod rt;
pub mod sandbox;
pub mod semver;
pub mod stdcrypto;
pub mod stdfs;
pub mod stdhttp;
pub mod stdjson;
pub mod stdproc;
pub mod stdrandom;
pub mod stdregex;
pub mod stdserve;
pub mod stdtcp;
pub mod stdtime;
pub mod stdtls;
pub mod stdurl;
pub mod testrun;
pub mod text;
pub mod types;

use ast::Program;
use diag::Diag;

/// Parses and checks a program. Returns the program if it parsed, and every
/// diagnostic, errors and warnings alike.
pub fn frontend(src: &str) -> (Option<Program>, Vec<Diag>) {
    match parser::parse_program(src) {
        Err(d) => (None, vec![d]),
        Ok(prog) => {
            let mut diags = check(&prog);
            // W008 needs the source, for its write-back edit, and only makes sense for
            // a program that checks.
            if !diags.iter().any(|d| d.is_error()) {
                diags.extend(lost::check(&prog, src));
            }
            (Some(prog), diags)
        }
    }
}

/// Checks a parsed program: names, effects and the rest (`checker.rs`), then static
/// types (`types.rs`, RFC 0001). The type checker runs first, because the effect
/// checker uses what it learns about function values, but its errors are reported
/// after the checker's. A type error about code that contains an error the checker
/// already reported is left out: it is the same mistake seen again, such as
/// `print(n) == n` in a contract, which is E006 and would also be `Unit == Int`.
/// Every other type error is reported, so independent mistakes in one function all
/// show up in one run.
pub fn check(prog: &Program) -> Vec<Diag> {
    let typed = types::check(prog);
    let _ = prog.float_sums.set(typed.facts.float_sums.clone());
    let _ = prog.data_args.set(typed.facts.data.clone());
    let mut diags = checker::check(prog, &typed.facts);
    // Strict positivity of record and enum types (E107, F-11 option 1).
    diags.extend(positivity::check(prog));
    let points: Vec<usize> = diags
        .iter()
        .filter(|d| d.is_error())
        .map(|d| d.at)
        .collect();
    let same_mistake = |t: &Diag| {
        let (start, end) = t
            .span()
            .map(|(s, e)| (s as usize, e as usize))
            .unwrap_or((t.at, t.at + 1));
        points
            .iter()
            .any(|p| start <= *p && *p < end.max(start + 1))
    };
    diags.extend(typed.diags.into_iter().filter(|d| !same_mistake(d)));
    if diags.iter().any(|d| d.is_error()) {
        diags.retain(|d| d.code != "W001");
    }
    // The same diagnostic twice, such as from the target of `x += ...`, which is
    // checked as the target and again as the left side of `x + ...`: keep one. Two
    // diagnostics with one code at one place but different messages, such as E003 for
    // two effects of one call, are different mistakes and both stay.
    let mut seen = std::collections::HashSet::new();
    diags.retain(|d| seen.insert((d.code, d.at, d.span(), d.msg.clone())));
    diags
}
