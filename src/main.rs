//! The `drics` command: check, run and test Drics programs.

use std::process::ExitCode;

use drics::ast::Program;
use drics::diag::{Diag, SourceFile, json_str, render_human, render_json, render_json_with};
use drics::interp::{Interp, Value};
use drics::journal::{Mode, Replayer, Trace};
use drics::modules::ModuleCaps;
use drics::sandbox::{Grants, Roots};

/// The usage text. Its first line takes the version from Cargo.toml, so it cannot
/// drift from `drics version` (0.9.4, erratum E51).
const USAGE: &str = concat!(
    "Drics ",
    env!("CARGO_PKG_VERSION"),
    " (prototype)\n",
    "
usage:
  drics run   <file.drc> [ARGS...] [--allow EFFECTS] [--record TRACE] [--seed N]
              [--clock RFC3339] [--profile] [--profile-out FOLDED] [--json] [-- ARGS...]
                                                      check the program, then run `main`; `args()`
                                                      gives ARGS (words after `--` too, even `--x`);
                                                      --profile prints each function's calls, self
                                                      and total time to stderr; --profile-out also
                                                      writes folded stacks for flame-graph tools
  drics test  <file.drc> [--allow EFFECTS] [--fakes TRACE] [--seed N] [--clock RFC3339] [--json]
              [--verbose | --compact] [--props[=extreme] [--cases N] [--only FN]]
              [--filter TEXT] [--list] [-j N] [--coverage] [--coverage-out LCOV]
                                                      check the program, then run its `test` blocks;
                                                      the default prints only failures and the totals;
                                                      --verbose lists every test (--compact: the default);
                                                      --filter runs the tests whose name has TEXT in it,
                                                      --list prints their names; -j N runs N at once
                                                      (default: one per CPU), each on its own, results
                                                      in order; --coverage counts the statements run
                                                      (on the tree-walker), --coverage-out writes lcov
  drics test  <file.drc | std | std.NAME> --doc [--filter TEXT] [--list] [-j N] [--json] [--verbose]
                                                      run the doc tests: the ```drics blocks of the
                                                      `///` and `//!` doc comments
  drics doc   <file.drc | std | std.NAME>... [--format html|md] [-o DIR]
                                                      write API documentation of every `pub` item from
                                                      its `///` comment: a page per module and an
                                                      index, to DIR (default `doc`)
  drics replay <file.drc> <trace.json> [--check] [--diff] [--allow EFFECTS] [--seed N] [--json]
                                                      run `main` again, answering every effect from
                                                      the trace; nothing touches the outside world
  drics check <file.drc> [--json]                     only check; with --json, print diagnostics as JSON
  drics check <file.drc> --prove[=verbose,safety] [--timeout-ms N] [--only FN] [--json]
                                                      also prove contracts with z3 (DRICS_Z3 or PATH)
  drics capabilities <file.drc> [--json]              print the effects `main` and each test need
  drics capabilities <file.drc> --deps [--json]       for each dependency: its grant, what its code
                                                      uses, and the functions that use each effect
  drics capabilities <file.drc> --diff REV [--json]   every grant, budget and `uses` that grew since
                                                      the git commit REV (exit 1 if any did), for CI
  drics fix   <file.drc> [--code CODE] [--dry-run] [--check] [--likely]
                                                      apply the checker's safe fixes, then check again;
                                                      --likely also changes other modules' `pub` signatures
  drics fix   <file.drc> --edition YEAR [--dry-run] [--check]
                                                      migrate the package to an edition and update drics.toml
  drics fmt   <file.drc | dir>... [--check] [--diff]  format files in place, the one canonical way;
                                                      --check lists files that would change (exit 1)
  drics effects                                       list the effects a function can declare with `uses`
  drics add   <file.drc> --path DIR [--json]          add the package in DIR, or the one at a git
  drics add   <file.drc> --git URL --rev COMMIT       commit (a full 40-digit COMMIT), if it is pure (with
                                                      a grant of nothing in [grants]); otherwise print what
                                                      it uses and the lines a person would add
  drics remove <file.drc> NAME                        remove a dependency and its grant
  drics fetch <file.drc>                              fetch every git dependency into the cache
                                                      (~/.drics, or DRICS_HOME) with the system's git;
                                                      `--offline` on check, run, test, capabilities,
                                                      build, vendor, update and add never fetches (E280)
  drics semver <old.drc> <new.drc> [--json]          compare the `pub` API of two versions of a package
                                                      (each its entry file): every change, whether it
                                                      is major, minor or a patch, and the version it
                                                      needs (E288 if drics.toml's is too small)
  drics audit <file.drc> [--advisories FILE] [--json]
                                                      for the locked dependencies: the advisories of
                                                      drics-advisories.toml (or FILE): yanked (W277),
                                                      blocked (E278, exit 1), vulnerable (W278); every
                                                      granted effect; grants wider than used (W279)
  drics grant <file.drc> NAME EFFECT...              for people: widen the grant of dependency NAME,
                                                      after showing what its code does with each
                                                      effect; asks for NAME to be typed at a terminal,
                                                      and refuses when standard input is not one
  drics vendor <file.drc> [--check]                   copy every dependency into vendor/, which builds
                                                      then read from, checking each copy's hash
                                                      (E275); --check fails unless vendor/ matches
                                                      drics.lock
  drics update <file.drc> [NAME...]                   write drics.lock again, recording the effects the
                                                      named dependencies (all, with no name) came to use
                                                      (E271 otherwise); `--locked` on check, run, test,
                                                      capabilities and build fails (E276) if drics.lock
                                                      is missing or would change
  drics build <file.drc> [-o OUT] [-O0|-O1|-O2|-O3] [-g] [--release] [--emit-c]
              [--target native|wasi]
                                                      early stage (RFC 0010, stage 3): compile to a
                                                      native binary through C, with the C compiler in
                                                      DRICS_CC, else cc, gcc, clang or zig cc; scalars,
                                                      Str, List, Map, Heap, BigInt, Option, Result,
                                                      tuples, records, enums, closures, generic
                                                      functions and contracts (E651 otherwise);
                                                      --release checks only the `requires` of `pub`
                                                      functions (debug, the default, checks all);
                                                      --emit-c writes the C instead: to OUT with
                                                      -o, else to FILE.c
                                                      -g adds debug information (DWARF) that maps
                                                      the machine code to .drc lines, for gdb,
                                                      lldb and perf;
                                                      --target wasi builds a WebAssembly module
                                                      (WASI 0.1, FILE.wasm) with zig cc or
                                                      DRICS_WASI_CC, for wasmtime, node and the edge
  drics lsp [--stdio]                                 a language server for editors (LSP on stdin and
                                                      stdout); it never runs or writes anything
  drics mcp [--root DIR] [--write]                    a Model Context Protocol server for AI agents
                                                      (MCP on stdin and stdout): check, fix, test, run
                                                      and more, sandboxed, read-only unless --write
  drics --help                                        print this text (also -h)

--allow runs the program in a sandbox that grants only the effects listed, such as
`--allow Io,File:./data,Env:PORT`. Without --allow, a program may use every effect `main` declares.

--record writes every effectful built-in call (its arguments, result and effect) to a JSON
trace. A trace holds file contents and environment values, so it can hold secrets.
--fakes answers the tests' effects from a trace. --props generates inputs for every pure
function with `requires` or `ensures` and checks its contracts (seed 1 unless --seed). Ints
are drawn within 1,000,000 of 0; --props=extreme also tries the extremes, such as the largest Int.

--seed N makes `Random` (std.random) draw the same numbers on every run; `drics test` always
seeds it, with 1 unless --seed, and the trace records the seed (not for secrets; outside
`drics test`, random.token and crypto.password_hash never take it). --clock
starts a fake clock at an RFC 3339 instant, such as 2026-12-23T09:30:00Z, that only
`time.sleep` moves on, without waiting.

Diagnostics go to stderr, so program output on stdout stays clean.",
);

/// The command line, read once.
#[derive(Default)]
struct Opts {
    json: bool,
    allow: Option<Vec<String>>,
    code: Option<String>,
    dry_run: bool,
    check: bool,
    record: Option<String>,
    fakes: Option<String>,
    diff: bool,
    props: bool,
    /// `--props=extreme`: Int arguments include the extremes, such as `i64::MAX`.
    extreme: bool,
    seed: Option<String>,
    /// `--clock RFC3339` (RFC 0011, 3.5): a fake clock for `run` and `test`.
    clock: Option<String>,
    cases: Option<String>,
    only: Option<String>,
    /// `drics fix --likely`: also the `likely` fixes (RFC 0009, 7.1).
    likely: bool,
    /// `drics fix --edition YEAR`: the edition migrations (COMPATIBILITY.md §4.7).
    edition: Option<String>,
    /// `drics build --emit-c`: write the C, do not compile it.
    emit_c: bool,
    /// `drics build --target native|wasi` (0.9.29).
    target: Option<String>,
    /// `--locked` (RFC 0012, A.5): drics.lock must exist and not change (E276).
    locked: bool,
    /// `drics capabilities --deps` (RFC 0012, A.6): one row per dependency.
    deps: bool,
    /// `drics add --path DIR` (RFC 0012, A.6): the package to add.
    dep_path: Option<String>,
    /// `drics add --git URL --rev COMMIT`: the git package to add.
    dep_git: Option<String>,
    dep_rev: Option<String>,
    /// `--offline` (RFC 0012, A.7): never fetch; a git source not in the cache is E280.
    offline: bool,
    /// `drics capabilities FILE --diff REV` (RFC 0012, A.8): the commit to compare with.
    diff_rev: Option<String>,
    /// `drics audit FILE --advisories PATH` (RFC 0012, A.6): the advisory file.
    advisories: Option<String>,
    /// `drics build --release`: the release profile of contracts (RFC 0010, Q7).
    release: bool,
    /// `drics test --verbose`: a line for every test.
    verbose: bool,
    /// `drics test --compact`: only the failures and the totals (the default since 0.9.1;
    /// kept so scripts that pass it keep working).
    compact: bool,
    /// `drics test --filter PATTERN` (0.9.22): only tests whose name has PATTERN in it.
    filter: Option<String>,
    /// `drics test --list` (0.9.22): print the tests' names, run nothing.
    list: bool,
    /// `drics test -j N` (0.9.22): run N tests at once (the default: one per CPU).
    jobs: Option<String>,
    /// `drics test --coverage` (0.9.22), and `--coverage-out FILE` for an lcov file.
    coverage: bool,
    coverage_out: Option<String>,
    /// `drics test --doc` (0.9.22): run the doc tests instead of the `test` blocks.
    doc: bool,
    /// `drics doc --format html|md` (0.9.22).
    format: Option<String>,
    /// `drics run --profile` (0.9.23), and `--profile-out FILE` for folded stacks.
    profile: bool,
    profile_out: Option<String>,
    rest: Vec<String>,
    /// `drics run app.drc a b -- --c`: the program's own arguments, for `args()`.
    program_args: Vec<String>,
}

fn parse_args(args: Vec<String>) -> Result<Opts, String> {
    let mut o = Opts::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            // Everything after `--` is the program's (`drics run app.drc -- --name=x`).
            "--" => {
                o.program_args.extend(it.by_ref());
                break;
            }
            "--json" => o.json = true,
            "--dry-run" => o.dry_run = true,
            "--check" => o.check = true,
            "--diff" => o.diff = true,
            "--likely" => o.likely = true,
            "--emit-c" => o.emit_c = true,
            "--locked" => o.locked = true,
            "--offline" => o.offline = true,
            "--deps" => o.deps = true,
            "--release" => o.release = true,
            "--verbose" => o.verbose = true,
            "--compact" => o.compact = true,
            "--props" => o.props = true,
            "--list" => o.list = true,
            "--coverage" => o.coverage = true,
            "--doc" => o.doc = true,
            "--profile" => o.profile = true,
            "--props=extreme" => {
                o.props = true;
                o.extreme = true;
            }
            "--allow" | "--code" | "--record" | "--fakes" | "--seed" | "--clock" | "--cases"
            | "--only" | "--filter" | "-j" | "--coverage-out" | "--format" | "--profile-out"
            | "--edition" | "--path" | "--git" | "--rev" | "--advisories" | "--target" => {
                let Some(v) = it.next() else {
                    return Err(format!("{a} needs a value"));
                };
                match a.as_str() {
                    "--allow" => o.allow.get_or_insert_with(Vec::new).push(v),
                    "--code" => o.code = Some(v),
                    "--edition" => o.edition = Some(v),
                    "--path" => o.dep_path = Some(v),
                    "--git" => o.dep_git = Some(v),
                    "--rev" => o.dep_rev = Some(v),
                    "--advisories" => o.advisories = Some(v),
                    "--target" => o.target = Some(v),
                    "--record" => o.record = Some(v),
                    "--fakes" => o.fakes = Some(v),
                    "--seed" => o.seed = Some(v),
                    "--clock" => o.clock = Some(v),
                    "--cases" => o.cases = Some(v),
                    "--filter" => o.filter = Some(v),
                    "-j" => o.jobs = Some(v),
                    "--coverage-out" => {
                        o.coverage = true;
                        o.coverage_out = Some(v);
                    }
                    "--format" => o.format = Some(v),
                    "--profile-out" => {
                        o.profile = true;
                        o.profile_out = Some(v);
                    }
                    _ => o.only = Some(v),
                }
            }
            _ if a.starts_with("--allow=") => o
                .allow
                .get_or_insert_with(Vec::new)
                .push(a["--allow=".len()..].to_string()),
            _ if a.starts_with("--diff=") => {
                o.diff = true;
                o.diff_rev = Some(a["--diff=".len()..].to_string())
            }
            _ if a.starts_with("--code=") => o.code = Some(a["--code=".len()..].to_string()),
            _ if a.starts_with("-j")
                && a.len() > 2
                && a[2..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                o.jobs = Some(a[2..].to_string())
            }
            _ if a.starts_with("--") && a != "--version" => {
                return Err(format!("unknown option `{a}`"));
            }
            _ => o.rest.push(a),
        }
    }
    Ok(o)
}

/// A reader that stops early (`drics fmt --diff | head`) closes the pipe, and Rust's `print!`
/// then panics with "failed printing to stdout: Broken pipe". Every command, and a program's
/// own `print`, writes with `print!` and `eprint!`, so this hook makes a closed stdout or stderr
/// end the process quietly with status 0, the reader having taken all it wanted; any other
/// panic is reported as before.
fn quiet_on_broken_pipe() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info
            .payload()
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| info.payload().downcast_ref::<&str>().copied())
            .unwrap_or("");
        let printing = payload.starts_with("failed printing to stdout")
            || payload.starts_with("failed printing to stderr");
        if printing && (payload.contains("Broken pipe") || payload.contains("os error 32")) {
            std::process::exit(0);
        }
        default(info);
    }));
}

/// The stack every command runs on: the passes recurse on the syntax tree, which the parser
/// keeps at most `parser::MAX_NESTING` deep (P012); this is room for that depth in a debug
/// build too (64 MiB is enough there, 16 MiB is not), whatever the main thread's stack is
/// (0.9.14 overflowed and aborted). Only the pages used are ever touched; `drics mcp`'s
/// address-space limit counts it (`mcp::jail::MEMORY_KB`).
const CLI_STACK_BYTES: usize = 256 << 20;

fn main() -> ExitCode {
    std::thread::Builder::new()
        .stack_size(CLI_STACK_BYTES)
        .spawn(cli_main)
        .map_or_else(
            |_| cli_main(),
            |t| {
                t.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            },
        )
}

fn cli_main() -> ExitCode {
    quiet_on_broken_pipe();
    // `drics check --prove` (RFC 0008, part C) reads its own options: src/prove.rs.
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Only before `--`: after it, `--help` is an argument of the program (`drics run app.drc
    // -- --help`, for `std.cli`).
    let own = argv.iter().take_while(|a| *a != "--");
    if own.into_iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    // `drics mcp` (RFC 0012, B.2) speaks MCP on stdin and stdout: src/mcp/.
    if argv.first().is_some_and(|a| a == "mcp") {
        return drics::mcp::cli(&argv[1..]);
    }
    if drics::prove::wants(&argv) {
        return drics::prove::cli(&argv);
    }
    // `drics lsp` (RFC 0012, B.1) speaks LSP on stdin and stdout: src/lsp/.
    if argv.first().is_some_and(|a| a == "lsp") {
        return drics::lsp::cli(&argv[1..]);
    }
    let mut opts = match parse_args(argv) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // `drics run app.drc a b`: the words after the file are the program's arguments.
    if opts.rest.first().is_some_and(|c| c == "run") && opts.rest.len() > 2 {
        let extra: Vec<String> = opts.rest.drain(2..).collect();
        opts.program_args.splice(0..0, extra);
    }
    // `drics capabilities app.drc --diff REV`: the word after the file is the commit.
    if opts.diff
        && opts.diff_rev.is_none()
        && opts.rest.first().is_some_and(|c| c == "capabilities")
        && opts.rest.len() == 3
    {
        opts.diff_rev = opts.rest.pop();
    }
    if opts.rest.first().is_some_and(|c| c == "capabilities")
        && opts.diff
        && opts.diff_rev.is_none()
    {
        eprintln!("error: --diff needs a commit, such as `--diff origin/main`\n\n{USAGE}");
        return ExitCode::from(2);
    }
    if !opts.program_args.is_empty() && opts.rest.first().is_none_or(|c| c != "run") {
        eprintln!("error: only `drics run` takes arguments for the program\n\n{USAGE}");
        return ExitCode::from(2);
    }
    let rest: Vec<&str> = opts.rest.iter().map(|s| s.as_str()).collect();
    let only = |cmd: &str, ok: &[&str]| -> Result<(), String> {
        let used = [
            ("--allow", opts.allow.is_some()),
            ("--code", opts.code.is_some()),
            ("--dry-run", opts.dry_run),
            ("--check", opts.check),
            ("--record", opts.record.is_some()),
            ("--fakes", opts.fakes.is_some()),
            ("--diff", opts.diff),
            ("--props", opts.props),
            ("--seed", opts.seed.is_some()),
            ("--clock", opts.clock.is_some()),
            ("--cases", opts.cases.is_some()),
            ("--only", opts.only.is_some()),
            ("--likely", opts.likely),
            ("--edition", opts.edition.is_some()),
            ("--emit-c", opts.emit_c),
            ("--target", opts.target.is_some()),
            ("--locked", opts.locked),
            ("--deps", opts.deps),
            ("--path", opts.dep_path.is_some()),
            ("--git", opts.dep_git.is_some()),
            ("--rev", opts.dep_rev.is_some()),
            ("--advisories", opts.advisories.is_some()),
            ("--offline", opts.offline),
            ("--release", opts.release),
            ("--verbose", opts.verbose),
            ("--compact", opts.compact),
            ("--filter", opts.filter.is_some()),
            ("--list", opts.list),
            ("-j", opts.jobs.is_some()),
            ("--coverage", opts.coverage && opts.coverage_out.is_none()),
            ("--coverage-out", opts.coverage_out.is_some()),
            ("--doc", opts.doc),
            ("--format", opts.format.is_some()),
            ("--profile", opts.profile && opts.profile_out.is_none()),
            ("--profile-out", opts.profile_out.is_some()),
        ];
        match used.iter().find(|(n, on)| *on && !ok.contains(n)) {
            Some((n, _)) => Err(format!("`drics {cmd}` does not take {n}")),
            None => Ok(()),
        }
    };
    // `--seed` also seeds `Random` (RFC 0011, 3.5), so outside `--props` it is checked once
    // the program is loaded.
    let props_flags = !opts.props && [&opts.cases, &opts.only].iter().any(|o| o.is_some());
    // `fix` and `effects` print no diagnostics of their own, so `--json` would mean
    // nothing for them (erratum E41).
    if opts.json
        && matches!(
            rest.first(),
            Some(
                &("fix"
                    | "effects"
                    | "fmt"
                    | "build"
                    | "doc"
                    | "update"
                    | "vendor"
                    | "remove"
                    | "fetch"
                    | "grant")
            )
        )
    {
        eprintln!("error: `drics {}` does not take --json\n\n{USAGE}", rest[0]);
        return ExitCode::from(2);
    }
    if opts.verbose && opts.compact {
        eprintln!("error: --verbose and --compact cannot go together\n\n{USAGE}");
        return ExitCode::from(2);
    }
    if props_flags {
        eprintln!("error: --cases and --only go with --props\n\n{USAGE}");
        return ExitCode::from(2);
    }
    let allowed = match rest.as_slice() {
        ["test", _] if opts.doc => only(
            "test --doc",
            &[
                "--doc",
                "--filter",
                "--list",
                "-j",
                "--verbose",
                "--compact",
            ],
        ),
        ["run", _] => only(
            "run",
            &[
                "--allow",
                "--record",
                "--seed",
                "--clock",
                "--profile",
                "--profile-out",
                "--locked",
                "--offline",
            ],
        ),
        ["test", _] => only(
            "test",
            &[
                "--allow",
                "--fakes",
                "--props",
                "--seed",
                "--clock",
                "--cases",
                "--only",
                "--verbose",
                "--compact",
                "--filter",
                "--list",
                "-j",
                "--coverage",
                "--coverage-out",
                "--locked",
                "--offline",
            ],
        ),
        ["replay", _, _] => only("replay", &["--allow", "--check", "--diff", "--seed"]),
        ["fix", _] if opts.edition.is_some() => {
            only("fix --edition", &["--edition", "--dry-run", "--check"])
        }
        ["fix", _] => only("fix", &["--code", "--dry-run", "--check", "--likely"]),
        ["fmt", ..] => only("fmt", &["--check", "--diff"]),
        ["build", ..] => only(
            "build",
            &["--emit-c", "--release", "--locked", "--offline", "--target"],
        ),
        ["check", _] => only("check", &["--locked", "--offline"]),
        ["capabilities", _] if opts.diff => {
            only("capabilities --diff", &["--diff", "--locked", "--offline"])
        }
        ["capabilities", _] => only("capabilities", &["--locked", "--deps", "--offline"]),
        ["update", ..] => only("update", &["--offline"]),
        ["vendor", _] => only("vendor", &["--check", "--offline"]),
        ["fetch", _] => only("fetch", &[]),
        ["semver", _, _] => only("semver", &["--offline"]),
        ["audit", _] => only("audit", &["--advisories", "--offline"]),
        ["grant", ..] => only("grant", &["--offline"]),
        ["add", ..] => only("add", &["--path", "--git", "--rev", "--offline"]),
        ["remove", ..] => only("remove", &[]),
        ["doc", ..] => only("doc", &["--format"]),
        [cmd, _] => only(cmd, &[]),
        _ => Ok(()),
    };
    if let Err(e) = allowed {
        eprintln!("error: {e}\n\n{USAGE}");
        return ExitCode::from(2);
    }
    let jobs = match opts.jobs.as_deref().map(str::parse::<usize>) {
        None => None,
        Some(Ok(n)) if n >= 1 => Some(n),
        Some(_) => {
            eprintln!(
                "error: -j needs a whole number from 1, not `{}`\n\n{USAGE}",
                opts.jobs.as_deref().unwrap_or("")
            );
            return ExitCode::from(2);
        }
    };
    if opts.list && opts.props {
        eprintln!("error: --list cannot go with --props\n\n{USAGE}");
        return ExitCode::from(2);
    }

    // Git sources are fetched only by the commands that build or change the dependencies
    // (RFC 0012, A.7), and never with `--offline`.
    drics::fetch::set_network(
        !opts.offline
            && matches!(
                rest.first(),
                Some(
                    &("check"
                        | "run"
                        | "test"
                        | "capabilities"
                        | "build"
                        | "vendor"
                        | "update"
                        | "add"
                        | "fetch"
                        | "semver"
                        | "audit"
                        | "grant")
                )
            ),
    );
    match rest.as_slice() {
        ["test", target] if opts.doc => drics::doc::test_command(
            target,
            &drics::doc::TestOpts {
                filter: opts.filter.as_deref(),
                list: opts.list,
                jobs,
                json: opts.json,
                verbose: opts.verbose,
            },
        ),
        ["doc", args @ ..] => {
            let mut targets = vec![];
            let mut out = None;
            let mut it = args.iter();
            while let Some(a) = it.next() {
                if *a == "-o" {
                    match it.next() {
                        Some(d) => out = Some(*d),
                        None => {
                            eprintln!("error: -o needs a value\n\n{USAGE}");
                            return ExitCode::from(2);
                        }
                    }
                } else {
                    targets.push(*a);
                }
            }
            if targets.is_empty() {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            drics::doc::command(&targets, opts.format.as_deref(), out)
        }
        ["effects"] => {
            for (name, what) in drics::builtins::EFFECTS {
                println!("{name:<6} {what}");
            }
            ExitCode::SUCCESS
        }
        [cmd @ ("run" | "test" | "check" | "capabilities"), path] => {
            command(cmd, path, None, &opts, jobs)
        }
        ["replay", path, trace] => command("replay", path, Some(trace), &opts, None),
        ["fix", path] if opts.edition.is_some() => drics::fix::edition_command(
            path,
            opts.edition.as_deref().unwrap_or_default(),
            opts.dry_run,
            opts.check,
        ),
        ["fix", path] => drics::fix::command(
            path,
            opts.code.as_deref(),
            opts.dry_run,
            opts.check,
            opts.likely,
        ),
        ["build", args @ ..] => {
            let mut args = args.to_vec();
            if let Some(t) = &opts.target {
                args.extend(["--target", t.as_str()]);
            }
            drics::native::command(&args, opts.emit_c, opts.release, opts.locked, USAGE)
        }
        ["update", path, names @ ..] => update(path, names),
        ["vendor", path] => vendor(path, opts.check),
        ["fetch", path] => fetch(path),
        ["semver", old, new] => drics::semver::command(old, new, opts.json),
        ["audit", path] => drics::audit::command(path, opts.advisories.as_deref(), opts.json),
        ["grant", path, name, effects @ ..] if !effects.is_empty() => {
            drics::grant::command(path, name, effects)
        }
        ["add", path] => {
            let source = match (&opts.dep_path, &opts.dep_git, &opts.dep_rev) {
                (Some(d), None, None) => Some(drics::add::Source::Path(d.clone())),
                (None, Some(u), r) => Some(drics::add::Source::Git(u.clone(), r.clone())),
                (None, None, None) => None,
                _ => {
                    eprintln!(
                        "error: drics add takes `--path DIR` or `--git URL --rev COMMIT`, not both\n\n{USAGE}"
                    );
                    return ExitCode::from(2);
                }
            };
            drics::add::add_command(path, source, None, opts.json)
        }
        ["add", path, name] if opts.dep_path.is_none() && opts.dep_git.is_none() => {
            drics::add::add_command(path, None, Some(name), opts.json)
        }
        ["remove", path, name] => drics::add::remove_command(path, name),
        ["fmt", paths @ ..] if !paths.is_empty() => {
            drics::fmt::command(paths, opts.check, opts.diff)
        }
        ["version" | "--version"] => {
            println!("drics {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn report(diags: &[Diag], file: &SourceFile, json: bool, to_stdout: bool) {
    if diags.is_empty() && !(json && to_stdout) {
        return;
    }
    let text = if json {
        render_json(diags, file)
    } else {
        diags
            .iter()
            .map(|d| render_human(d, file))
            .collect::<Vec<_>>()
            .join("\n")
    };
    if to_stdout {
        println!("{text}");
    } else {
        eprintln!("{text}");
    }
}

/// A diagnostic about the command line, which has no place in the source (E444, E445).
/// `drics update <file.drc> [NAME...]` (RFC 0012, A.6): writes drics.lock again, taking
/// the effects that the named packages (every package, with no name) came to use since
/// it was written, which is E271 elsewhere. It never widens a grant: an effect outside
/// the grant is still E270.
fn update(path: &str, names: &[&str]) -> ExitCode {
    let loaded = match drics::modules::load(path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let Some(plan) = &loaded.lock else {
        eprintln!("error: {path} has no dependencies, so there is no drics.lock to update");
        return ExitCode::from(2);
    };
    for n in names {
        if !loaded.packages.iter().any(|p| p.key == *n) {
            eprintln!("error: the program imports no dependency `{n}`");
            return ExitCode::from(2);
        }
    }
    let taken = |key: &str| names.is_empty() || names.contains(&key);
    let accepted: Vec<&(String, String)> = plan.grew.iter().filter(|(k, _)| taken(k)).collect();
    let diags: Vec<Diag> = loaded
        .diags
        .iter()
        .filter(|d| {
            !(d.code == "E271"
                && accepted
                    .iter()
                    .any(|(k, _)| d.msg.starts_with(&format!("`{k}` "))))
        })
        .cloned()
        .collect();
    report(&diags, &loaded.file, false, false);
    if diags.iter().any(|d| d.is_error()) {
        return ExitCode::FAILURE;
    }
    for (k, e) in &accepted {
        eprintln!("{k} now uses `{e}`: recorded in drics.lock");
    }
    match drics::lock::settle(Some(plan), false) {
        Ok(Some(msg)) => eprintln!("{msg}"),
        Ok(None) => eprintln!("drics.lock: up to date"),
        Err(d) => {
            report_cli(&d, false, "drics.lock");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// `drics fetch FILE` (RFC 0012, A.6): puts every git source the program needs into the
/// cache, so that `--offline` builds work. Writes only the cache.
fn fetch(path: &str) -> ExitCode {
    let loaded = match drics::modules::load_sources(path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    report(&loaded.diags, &loaded.file, false, false);
    if loaded.diags.iter().any(|d| d.is_error()) {
        return ExitCode::FAILURE;
    }
    let git = loaded.packages.iter().filter(|p| p.git.is_some()).count();
    eprintln!(
        "{git} git package(s) in the cache, {} from a path",
        loaded.packages.len() - git
    );
    ExitCode::SUCCESS
}

/// `drics vendor <file.drc> [--check]` (RFC 0012, A.7 [pkg.vendor]): copies every
/// dependency into `vendor/`, from which builds then read; with `--check`, fails (E275)
/// unless `vendor/` matches drics.lock.
fn vendor(path: &str, check: bool) -> ExitCode {
    let load = if check {
        drics::modules::load
    } else {
        drics::modules::load_sources
    };
    let loaded = match load(path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    report(&loaded.diags, &loaded.file, false, false);
    if loaded.diags.iter().any(|d| d.is_error()) {
        return ExitCode::FAILURE;
    }
    let Some(plan) = &loaded.lock else {
        eprintln!("error: {path} has no dependencies, so there is nothing to vendor");
        return ExitCode::from(2);
    };
    if check {
        return match drics::lock::vendor_check(plan) {
            Ok(()) => {
                eprintln!("vendor/ matches drics.lock");
                ExitCode::SUCCESS
            }
            Err(d) => {
                report_cli(&d, false, "vendor/");
                ExitCode::FAILURE
            }
        };
    }
    match drics::lock::settle(Some(plan), false) {
        Ok(Some(msg)) => eprintln!("{msg}"),
        Ok(None) => {}
        Err(d) => {
            report_cli(&d, false, "drics.lock");
            return ExitCode::FAILURE;
        }
    }
    match drics::lock::vendor(&loaded) {
        Ok(msg) => {
            eprintln!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn report_cli(d: &Diag, json: bool, place: &str) {
    let kind = if d.is_error() { "error" } else { "warning" };
    if json {
        let fix = d.fix.as_deref().map(json_str).unwrap_or("null".into());
        eprintln!(
            "{{\"diagnostics\":[{{\"severity\":\"{kind}\",\"code\":\"{}\",\"message\":{},\"file\":null,\"line\":null,\"column\":null,\"fix\":{fix},\"notes\":[],\"edit\":null}}]}}",
            d.code,
            json_str(&d.msg)
        );
    } else {
        let mut s = format!("{kind}[{}]: {}\n --> {place}\n", d.code, d.msg);
        if let Some(f) = &d.fix {
            s.push_str(&format!("  = fix: {f}\n"));
        }
        eprint!("{s}");
    }
}

fn failed(bad: bool) -> ExitCode {
    if bad {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn command(
    cmd: &str,
    path: &str,
    trace_path: Option<&str>,
    opts: &Opts,
    jobs: Option<usize>,
) -> ExitCode {
    let json = opts.json;
    if let Err(e) = std::fs::read_to_string(path) {
        eprintln!("error: cannot read {path}: {e}");
        return ExitCode::from(2);
    }
    let grants = match &opts.allow {
        None => None,
        Some(specs) => match Grants::parse(specs.iter().map(|s| s.as_str())) {
            Ok(g) => {
                // What each `Proc:` grant runs, fixed now (RFC 0011, 3.3; 0.9.20), and W700
                // for the whole of `Proc`.
                for (written, path) in g.proc_resolved() {
                    eprintln!("note: `Proc:{written}` runs `{}`", path.display());
                }
                if g.allows_any_proc() {
                    report_cli(
                        &Diag::warning(
                            "W700",
                            "`Proc` is granted for every program: the sandbox does not apply inside child processes",
                            0,
                        )
                        .with_fix("grant only the programs needed, as in `--allow Proc:git`"),
                        json,
                        "the --allow option",
                    );
                }
                Some(g)
            }
            Err(e) => {
                report_cli(&e.to_diag(), json, "the --allow option");
                return ExitCode::from(2);
            }
        },
    };
    // The trace to replay, or to answer the tests' effects from (E445 if unusable).
    let trace = match trace_path.or(opts.fakes.as_deref()) {
        None => None,
        Some(t) => match Trace::load(t) {
            Ok(tr) => Some(tr),
            Err(d) => {
                report_cli(&d, json, &format!("the trace {t}"));
                return ExitCode::from(2);
            }
        },
    };
    let props = match props_options(opts) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // `--seed N` seeds `Random`, and `--clock` starts a fake clock (RFC 0011, 3.5).
    let seed = match &opts.seed {
        None => None,
        Some(v) => match v.parse::<u64>() {
            Ok(n) => Some(n),
            Err(_) => {
                eprintln!("error: --seed needs a whole number, not `{v}`\n\n{USAGE}");
                return ExitCode::from(2);
            }
        },
    };
    let clock = match &opts.clock {
        None => None,
        Some(v) => match drics::stdtime::parse_rfc3339(v) {
            Ok(ns) => Some(drics::interp::FakeClock {
                start_ns: ns,
                elapsed_ns: 0,
            }),
            Err(e) => {
                eprintln!("error: --clock needs an RFC 3339 instant: {e}\n\n{USAGE}");
                return ExitCode::from(2);
            }
        },
    };
    // `drics replay --seed N`: the trace must have been recorded with that seed.
    if let (Some(n), Some(t)) = (seed, &trace)
        && cmd == "replay"
        && t.seed != Some(n)
    {
        let was = match t.seed {
            Some(k) => format!("with --seed {k}"),
            None => "without --seed".to_string(),
        };
        let d = Diag::error(
            "E445",
            format!(
                "cannot use the trace `{}`: it was recorded {was}, and this replay asks for --seed {n}",
                trace_path.unwrap_or("")
            ),
            0,
        )
        .with_fix("replay with the seed the trace was recorded with, or without --seed");
        report_cli(&d, json, &format!("the trace {}", trace_path.unwrap_or("")));
        return ExitCode::from(2);
    }
    // The entry file and every module it imports (RFC 0009). A program of one file
    // with no `drics.toml` is read and checked exactly as before.
    let loaded = match drics::modules::load(path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let caps_table = if cmd == "capabilities" && !loaded.is_single() {
        Some(drics::modules::module_caps(&loaded))
    } else {
        None
    };
    let entry_module = if loaded.is_single() {
        None
    } else {
        loaded.modules.last().map(|m| m.path.clone())
    };
    let dep_rows = (cmd == "capabilities" && opts.deps).then(|| drics::lock::deps_report(&loaded));
    let caps_now =
        (cmd == "capabilities" && opts.diff_rev.is_some()).then(|| drics::capdiff::caps(&loaded));
    let lock = loaded.lock;
    let (file, prog, diags) = (loaded.file, loaded.prog, loaded.diags);
    let has_errors = diags.iter().any(|d| d.is_error());
    // drics.lock (RFC 0012, A.5): written when it changed, after a check with no errors;
    // with `--locked`, a missing or changed lock is E276.
    if !has_errors {
        match drics::lock::settle(lock.as_ref(), opts.locked) {
            Ok(Some(msg)) => eprintln!("{msg}"),
            Ok(None) => {}
            Err(d) => {
                report(&diags, &file, json, false);
                report_cli(&d, json, "drics.lock");
                return ExitCode::FAILURE;
            }
        }
    }

    if cmd == "check" {
        report(&diags, &file, json, json);
        if !json && !has_errors {
            let warnings = diags.len();
            eprintln!(
                "{path}: ok{}",
                if warnings > 0 {
                    format!(" ({warnings} warning(s))")
                } else {
                    String::new()
                }
            );
        }
        return failed(has_errors);
    }

    report(&diags, &file, json, false);
    let Some(prog) = prog.filter(|_| !has_errors) else {
        return ExitCode::FAILURE;
    };

    if let (Some(now), Some(rev)) = (&caps_now, &opts.diff_rev) {
        return drics::capdiff::command(path, now, rev, json);
    }
    if let Some(rows) = &dep_rows {
        print_deps(path, rows, json);
        return ExitCode::SUCCESS;
    }
    if cmd == "capabilities" {
        print_capabilities(&prog, &file, json, caps_table.as_deref());
        return ExitCode::SUCCESS;
    }

    // The static layer of the sandbox: nothing runs if a needed effect is not granted.
    if let Some(g) = &grants {
        let roots = if cmd == "test" {
            Roots::Tests
        } else {
            Roots::Main
        };
        let denied = drics::sandbox::check(&prog, g, roots, |at| file.line_col(at).0);
        if !denied.is_empty() {
            report(&denied, &file, json, false);
            return ExitCode::FAILURE;
        }
    }

    // `drics test` is hermetic (RFC 0011, 3.5 and 11): without `--allow` or `--fakes`, a test
    // that needs `Net` does not run (E440), since a test that passes only while a live service
    // answers is a flaky test.
    if cmd == "test" && grants.is_none() && trace.is_none() {
        let denied = drics::sandbox::test_net_denials(&prog, |at| file.line_col(at).0);
        if !denied.is_empty() {
            report(&denied, &file, json, false);
            return ExitCode::FAILURE;
        }
    }
    // Which roots draw from `Random`: `--seed` says so once on stderr (RFC 0011, 3.5), and
    // outside `--props`, `drics test --seed` needs a test that draws.
    let caps = drics::sandbox::capabilities(&prog);
    let draws = |needs: &[drics::sandbox::Need]| needs.iter().any(|n| n.effect == "Random");
    let main_draws = caps.main.as_deref().is_some_and(draws);
    let tests_draw = caps.tests.iter().any(|(_, n)| draws(n));
    if cmd == "test" && seed.is_some() && !opts.props && !tests_draw {
        eprintln!(
            "error: --seed goes with --props, or with tests that use `Random`; no test of {path} does\n\n{USAGE}"
        );
        return ExitCode::from(2);
    }
    if let Some(n) = seed
        && ((cmd == "run" && main_draws) || (cmd == "test" && tests_draw))
    {
        eprintln!("Random is seeded (--seed {n}): not for secrets");
    }
    let timing = Timing { seed, clock, jobs };
    match cmd {
        "run" => run_main(&prog, &file, grants, opts, entry_module, timing),
        "replay" => replay(&prog, &file, grants, trace.unwrap_or_default(), opts),
        _ => run_tests(&prog, &file, grants, trace, props, opts, timing),
    }
}

/// `--seed` and `--clock`, for `run` and `test` (RFC 0011, 3.5), and `drics test -j N`.
#[derive(Clone, Copy)]
struct Timing {
    seed: Option<u64>,
    clock: Option<drics::interp::FakeClock>,
    jobs: Option<usize>,
}

fn run_main(
    prog: &Program,
    file: &SourceFile,
    grants: Option<Grants>,
    opts: &Opts,
    entry_module: Option<String>,
    timing: Timing,
) -> ExitCode {
    let mut it = Interp::new(prog, true);
    if let Some(n) = timing.seed {
        it.random = drics::stdrandom::Source::seeded(n);
        it.warn_seeded = true;
    }
    it.clock = timing.clock;
    it.entry_module = entry_module;
    it.grants = grants;
    it.args = opts.program_args.clone();
    it.set_source_file(file);
    if opts.record.is_some() {
        it.journal = Mode::Record(vec![]);
    }
    if opts.profile {
        it.profile = Some(Box::default());
        drics::interp::rcstats::start();
    }
    let outcome = it.run_main();
    let memory = opts.profile.then(drics::interp::rcstats::stop);
    // The profile is reported even when the run fails, as the trace is.
    if let Some(mut p) = it.profile.take() {
        p.finish();
        eprint!("{}", p.summary());
        // Allocation and reference-count statistics (0.9.25), text or `--json`.
        if let Some(m) = &memory {
            let engine = match it.engine {
                drics::interp::Engine::Vm => "vm",
                drics::interp::Engine::Tree => "tree-walker",
            };
            if opts.json {
                eprintln!("{}", m.json(engine));
            } else {
                eprint!("{}", m.summary(engine));
            }
        }
        if let Some(out) = &opts.profile_out {
            if let Err(e) = std::fs::write(out, p.folded()) {
                eprintln!("error: cannot write the profile {out}: {e}");
                return ExitCode::from(2);
            }
            eprintln!("wrote the folded stacks to {out} (for flame-graph tools)");
        }
    }
    // The trace is written even when the run fails: that is when it is most useful.
    if let (Some(out), Mode::Record(events)) = (&opts.record, std::mem::take(&mut it.journal)) {
        let n = events.len();
        let trace = Trace {
            program: file.name.clone(),
            events,
            seed: timing.seed,
        };
        if let Err(e) = std::fs::write(out, trace.to_json()) {
            eprintln!("error: cannot write the trace {out}: {e}");
            return ExitCode::from(2);
        }
        eprintln!("recorded {n} effect call(s) to {out}");
        let secrets = drics::journal::redacted_calls(&trace.events);
        if !secrets.is_empty() {
            let names: Vec<String> = secrets.iter().map(|c| format!("`{c}`")).collect();
            report_cli(
                &Diag::warning(
                    "W701",
                    format!(
                        "the trace redacted the result of {}: a replay stops at the first such call (R700)",
                        names.join(" and ")
                    ),
                    0,
                )
                .with_fix(if secrets.iter().any(|c| c == "http.next") {
                    "a trace never keeps a credential header (`authorization`, `cookie`) of a request in clear; record a session whose requests carry none, and test the handler by calling it"
                } else if secrets.iter().all(|c| c.starts_with("http.")) {
                    "a trace never keeps a `set-cookie` value in clear; answer the call in tests with `--fakes` and a trace whose response sets no cookie"
                } else if secrets.iter().all(|c| c.starts_with("proc.")) {
                    "a trace never keeps a secret of a command in clear; record with a program that does not print it, or with a stand-in secret"
                } else {
                    "a trace never keeps a secret in clear; test the code that makes it with `drics test`, where `Random` is seeded"
                }),
                opts.json,
                out,
            );
        }
    }
    if let Some(code) = it.exit_code {
        return ExitCode::from(code as u8);
    }
    match outcome {
        Ok(Value::Err(ref e)) => {
            eprintln!("main returned Err({})", e.repr());
            ExitCode::FAILURE
        }
        Ok(_) => ExitCode::SUCCESS,
        Err(d) => {
            report(&[d], file, opts.json, false);
            ExitCode::FAILURE
        }
    }
}

/// `drics replay`: `main` again, with every effect answered from the trace.
fn replay(
    prog: &Program,
    file: &SourceFile,
    grants: Option<Grants>,
    trace: Trace,
    opts: &Opts,
) -> ExitCode {
    let calls = trace.events.len();
    // With --check, only the verdict is printed; with --diff, the output is compared
    // at the end instead of call by call.
    let mut it = Interp::new(prog, !opts.check && !opts.diff);
    it.grants = grants;
    it.set_source_file(file);
    it.journal = Mode::Replay(Replayer::new(trace, opts.diff));
    let outcome = it.run_main();
    let Mode::Replay(r) = std::mem::take(&mut it.journal) else {
        unreachable!("the journal is in replay mode");
    };
    let mut problems = vec![];
    let mut ended_err = None;
    match outcome {
        Ok(Value::Err(ref e)) => ended_err = Some(e.repr()),
        Ok(_) => {}
        Err(d) => problems.push(d),
    }
    if problems.is_empty()
        && let Some(msg) = r.leftover()
    {
        let at = prog
            .fns
            .iter()
            .find(|f| f.name == "main")
            .map_or(0, |m| m.at);
        problems.push(
            Diag::error("R016", msg, at)
                .with_note("the program made fewer effect calls than the recorded run")
                .with_fix(
                    "if the program changed on purpose, record a new trace with `drics run <file.drc> --record <trace.json>`",
                ),
        );
    }
    let mut differs = false;
    if opts.diff {
        let want = lines_text(&r.recorded_output);
        let got = lines_text(&it.output);
        let d = drics::fix::unified_diff_labeled("recorded output", "replayed output", &want, &got);
        if d.is_empty() {
            eprintln!("replay: the output is the same as the recorded run");
        } else {
            differs = true;
            print!("{d}");
        }
    }
    let diverged = problems.iter().any(|d| d.code == "R016");
    report(&problems, file, opts.json, false);
    if let Some(e) = &ended_err {
        eprintln!("main returned Err({e})");
    }
    if opts.check && !diverged {
        eprintln!(
            "replay: matches the trace ({} of {calls} effect call(s))",
            r.pos + r.recorded_output.len()
        );
    }
    if problems.is_empty()
        && !opts.check
        && !opts.diff
        && let Some(code) = it.exit_code
    {
        // The status the recorded run ended with, as the trace's last event says.
        return ExitCode::from(code as u8);
    }
    failed(!problems.is_empty() || differs || ended_err.is_some())
}

fn lines_text(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

fn props_options(opts: &Opts) -> Result<Option<drics::props::Options>, String> {
    if !opts.props {
        return Ok(None);
    }
    let num = |v: &Option<String>, flag: &str, default: u64| -> Result<u64, String> {
        match v {
            None => Ok(default),
            Some(s) => s
                .parse::<u64>()
                .map_err(|_| format!("{flag} needs a whole number, not `{s}`")),
        }
    };
    let cases = num(&opts.cases, "--cases", drics::props::DEFAULT_CASES as u64)?;
    if cases == 0 {
        return Err("--cases needs at least 1".into());
    }
    Ok(Some(drics::props::Options {
        seed: num(&opts.seed, "--seed", drics::props::DEFAULT_SEED)?,
        cases: cases as usize,
        only: opts.only.clone(),
        extreme: opts.extreme,
    }))
}

fn run_tests(
    prog: &Program,
    file: &SourceFile,
    grants: Option<Grants>,
    fakes: Option<Trace>,
    props: Option<drics::props::Options>,
    opts: &Opts,
    timing: Timing,
) -> ExitCode {
    let json = opts.json;
    // A line for each test that passes only with --verbose. `--json` always has them,
    // for tools that read them.
    let each = json || opts.verbose;
    let path = &file.name;
    if prog.tests.is_empty() && props.is_none() {
        eprintln!("{path}: no tests");
        return ExitCode::SUCCESS;
    }
    let selected: Vec<&drics::ast::TestDecl> = prog
        .tests
        .iter()
        .filter(|t| drics::testrun::selected(&t.name, opts.filter.as_deref()))
        .collect();
    let filtered = prog.tests.len() - selected.len();
    if opts.list {
        if json {
            let items: Vec<String> = selected
                .iter()
                .map(|t| {
                    format!(
                        "{{\"kind\":\"test\",\"name\":{},\"file\":{},\"line\":{}}}",
                        json_str(&t.name),
                        json_str(file.file_name(t.at)),
                        file.line_col(t.at).0
                    )
                })
                .collect();
            println!("{{\"tests\":[{}]}}", items.join(","));
        } else {
            for t in &selected {
                println!("test {}", t.name);
            }
        }
        return ExitCode::SUCCESS;
    }
    let (mut passed, mut failed_n) = (0, 0);
    let mut hits = drics::coverage::Hits::default();
    if !selected.is_empty() {
        // Each test on an interpreter of its own, several at once; the results in order.
        let settings = drics::testrun::Settings {
            grants,
            fakes,
            seed: timing.seed,
            clock: timing.clock,
            coverage: opts.coverage,
            json,
        };
        let jobs = timing
            .jobs
            .unwrap_or_else(|| drics::testrun::default_jobs(selected.len()));
        drics::testrun::in_order(
            selected.len(),
            jobs,
            |i| drics::testrun::run_one(prog, file, selected[i], &settings),
            |i, r| {
                for l in &r.stderr {
                    eprintln!("{l}");
                }
                if let Some(h) = &r.hits {
                    hits.merge(h);
                }
                if r.passed {
                    passed += 1;
                    if each {
                        println!("test {} ... ok", selected[i].name);
                    }
                } else {
                    failed_n += 1;
                    println!("test {} ... FAILED", selected[i].name);
                    eprintln!("{}", r.report);
                }
            },
        );
    }
    let mut props_failed = false;
    if let Some(p) = props {
        let rep = drics::props::run(prog, &file.name, &p);
        if let Some(name) = &p.only
            && rep.functions.is_empty()
        {
            eprintln!("error: --only {name}: no function of that name has `requires` or `ensures`");
            return ExitCode::from(2);
        }
        for f in &rep.functions {
            match &f.outcome {
                drics::props::Outcome::Passed { .. } => {
                    if each {
                        println!(
                            "props {} ... ok ({})",
                            f.name,
                            f.cases_text().unwrap_or_default()
                        )
                    }
                }
                drics::props::Outcome::Failed(d, cx) => {
                    println!("props {} ... FAILED", f.name);
                    if json {
                        eprintln!("{}", render_json_with(&[(**d).clone()], file, &[Some(cx)]));
                    } else {
                        report(&[(**d).clone()], file, json, false);
                    }
                }
                drics::props::Outcome::Skipped(d) => {
                    println!("props {} ... skipped ({})", f.name, d.code);
                    report(&[(**d).clone()], file, json, false);
                }
            }
        }
        let (ok, bad, skip) = rep.counts();
        props_failed = bad > 0;
        let gap = if each || bad + skip > 0 { "\n" } else { "" };
        println!(
            "{gap}props (seed {}): {ok} passed, {bad} failed, {skip} skipped",
            p.seed
        );
    }
    if !prog.tests.is_empty() {
        let gap = if each || failed_n > 0 { "\n" } else { "" };
        let filtered_text = if opts.filter.is_some() {
            format!(", {filtered} filtered out")
        } else {
            String::new()
        };
        println!("{gap}{passed} passed, {failed_n} failed{filtered_text}");
    }
    if opts.coverage {
        let rep = drics::coverage::report(prog, file, &hits);
        if json {
            println!("{}", rep.json());
        } else {
            print!("\n{}", rep.text());
        }
        if let Some(out) = &opts.coverage_out {
            if let Err(e) = std::fs::write(out, rep.lcov()) {
                eprintln!("error: cannot write the coverage file {out}: {e}");
                return ExitCode::from(2);
            }
            eprintln!(
                "wrote the lcov coverage of {} file(s) to {out}",
                rep.files.len()
            );
        }
    }
    failed(failed_n > 0 || props_failed)
}

/// `drics capabilities FILE --deps` (RFC 0012, A.6): for each dependency, its grant,
/// what its code uses, and the functions that use each effect.
fn print_deps(path: &str, rows: &[drics::lock::DepRow], json: bool) {
    let list = |v: &[String]| v.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(",");
    if json {
        let items: Vec<String> = rows
            .iter()
            .map(|r| {
                let fns: Vec<String> = r
                    .functions
                    .iter()
                    .map(|f| {
                        format!(
                            "{{\"effect\":{},\"function\":{},\"pub\":{},\"file\":{},\"line\":{}}}",
                            json_str(&f.effect),
                            json_str(&f.function),
                            f.public,
                            json_str(&f.file.replace('\\', "/")),
                            f.line
                        )
                    })
                    .collect();
                format!(
                    "{{\"name\":{},\"version\":{},\"source\":{},\"via\":{},\"grant\":[{}],\"uses\":[{}],\"functions\":[{}]}}",
                    json_str(&r.name),
                    json_str(&r.version),
                    json_str(&r.source),
                    r.via.as_deref().map_or("null".to_string(), json_str),
                    list(&r.grant),
                    list(&r.uses),
                    fns.join(",")
                )
            })
            .collect();
        println!("{{\"dependencies\":[{}]}}", items.join(","));
        return;
    }
    if rows.is_empty() {
        println!("{path} has no dependencies");
        return;
    }
    let words = |v: &[String]| {
        if v.is_empty() {
            "nothing".to_string()
        } else {
            v.join(", ")
        }
    };
    println!("dependencies of {path}:");
    for r in rows {
        let via = r
            .via
            .as_deref()
            .map_or(String::new(), |v| format!(", through {v}"));
        println!("  {} {}  ({}{via})", r.name, r.version, r.source);
        let at = r
            .grant_at
            .as_ref()
            .map_or(String::new(), |(f, n)| format!("  ({f}, line {n})"));
        println!("    granted: {}{at}", words(&r.grant));
        let pure = if r.uses.is_empty() { " (pure)" } else { "" };
        println!("    uses:    {}{pure}", words(&r.uses));
        for f in &r.functions {
            let vis = if f.public { "pub fn" } else { "fn" };
            println!(
                "      {:<6} {vis} {} ({}:{})",
                f.effect,
                f.function,
                f.file.replace('\\', "/"),
                f.line
            );
        }
    }
}

fn print_capabilities(
    prog: &Program,
    file: &SourceFile,
    json: bool,
    modules: Option<&[ModuleCaps]>,
) {
    use drics::sandbox::Need;
    let caps = drics::sandbox::capabilities(prog);
    let line = |at| file.line_col(at).0;
    if json {
        let modes_json = |modes: &[drics::sandbox::Access]| {
            let names: Vec<String> = modes
                .iter()
                .map(|a| {
                    json_str(if a.verb() == "reading" {
                        "read"
                    } else {
                        "write"
                    })
                })
                .collect();
            if names.is_empty() {
                String::new()
            } else {
                format!(",\"file_access\":[{}]", names.join(","))
            }
        };
        let needs_json = |needs: &[Need]| {
            let effects: Vec<String> = needs.iter().map(|n| json_str(&n.effect)).collect();
            let items: Vec<String> = needs
                .iter()
                .map(|n| {
                    let hops: Vec<String> = n
                        .path
                        .iter()
                        .map(|h| {
                            let (l, c) = file.line_col(h.at);
                            format!(
                                "{{\"name\":{},\"line\":{l},\"column\":{c}}}",
                                json_str(&h.name)
                            )
                        })
                        .collect();
                    format!(
                        "{{\"effect\":{},\"path\":[{}]}}",
                        json_str(&n.effect),
                        hops.join(",")
                    )
                })
                .collect();
            format!(
                "{{\"effects\":[{}],\"needs\":[{}]}}",
                effects.join(","),
                items.join(",")
            )
        };
        let with_modes = |inner: String, modes: &[drics::sandbox::Access]| {
            format!("{}{}}}", &inner[..inner.len() - 1], modes_json(modes))
        };
        let main = match &caps.main {
            Some(n) => with_modes(needs_json(n), &caps.main_file),
            None => "null".into(),
        };
        let tests: Vec<String> = caps
            .tests
            .iter()
            .zip(&caps.tests_file)
            .map(|((name, n), modes)| {
                let inner = with_modes(needs_json(n), modes);
                format!("{{\"name\":{},{}", json_str(name), &inner[1..])
            })
            .collect();
        // With modules (RFC 0009, 7.2), one object for each module.
        let mods = match modules {
            None => String::new(),
            Some(ms) => {
                let items: Vec<String> = ms.iter().map(module_json).collect();
                format!(",\"modules\":[{}]", items.join(","))
            }
        };
        println!(
            "{{\"file\":{},\"main\":{main},\"tests\":[{}]{mods}}}",
            json_str(&file.name),
            tests.join(",")
        );
        return;
    }
    let show = |label: &str, needs: &[Need], modes: &[drics::sandbox::Access]| {
        let effects: Vec<&str> = needs.iter().map(|n| n.effect.as_str()).collect();
        if effects.is_empty() {
            println!("{label}: nothing");
        } else {
            println!("{label}: {}", effects.join(", "));
        }
        for n in needs {
            println!(
                "  {:<6} {}",
                n.effect,
                drics::sandbox::show_path(&n.path, line)
            );
            // How it uses `File`, and the narrowest grants that would do (RFC 0011, 3.3).
            if n.effect == "File" && !modes.is_empty() {
                let verbs: Vec<&str> = modes.iter().map(|a| a.verb()).collect();
                let grants: Vec<String> = modes
                    .iter()
                    .map(|a| format!("{}:PATH", a.grant()))
                    .collect();
                println!(
                    "         {}: the narrowest grant is `{}`",
                    verbs.join(" and "),
                    grants.join(",")
                );
            }
        }
    };
    match &caps.main {
        Some(n) => show("main", n, &caps.main_file),
        None => println!("main: (no `fn main`)"),
    }
    for ((label, (_, n)), modes) in caps
        .test_labels
        .iter()
        .zip(&caps.tests)
        .zip(&caps.tests_file)
    {
        show(label, n, modes);
    }
    if let Some(ms) = modules {
        print_module_table(ms);
    }
}

/// The per-module table of `drics capabilities` (RFC 0009, 7.2).
fn print_module_table(ms: &[ModuleCaps]) {
    let effects = |list: &[String]| {
        if list.is_empty() {
            "pure".to_string()
        } else {
            list.join(", ")
        }
    };
    let rows: Vec<[String; 4]> = ms
        .iter()
        .map(|m| {
            let budget = match &m.budget {
                None => "none".to_string(),
                Some(b) => {
                    let source = if b.package {
                        "(package default)".to_string()
                    } else {
                        format!("(drics.toml:{})", b.line)
                    };
                    format!("{}   {source}", effects(&b.effects))
                }
            };
            let mut declares = effects(&m.declares);
            if !m.passes_on.is_empty() {
                let vars: Vec<String> = m
                    .passes_on
                    .iter()
                    .map(|(v, fs)| format!("{v}: {}", fs.join(", ")))
                    .collect();
                declares.push_str(&format!(" (passes on {})", vars.join("; ")));
            }
            // The functions that use each effect, public ones marked `pub`.
            let mut by = vec![];
            for (name, is_pub, uses) in &m.functions {
                if uses.iter().any(|u| m.declares.contains(u)) {
                    by.push(if *is_pub {
                        format!("pub {name}")
                    } else {
                        name.clone()
                    });
                }
            }
            [m.path.clone(), budget, declares, by.join(", ")]
        })
        .collect();
    let header = [
        "module".to_string(),
        "budget".to_string(),
        "declares".to_string(),
        "by".to_string(),
    ];
    let mut widths = [0usize; 4];
    for r in std::iter::once(&header).chain(rows.iter()) {
        for (k, c) in r.iter().enumerate() {
            widths[k] = widths[k].max(c.chars().count());
        }
    }
    for r in std::iter::once(&header).chain(rows.iter()) {
        let mut line = String::new();
        for (k, c) in r.iter().enumerate() {
            if k == 3 {
                line.push_str(c);
            } else {
                line.push_str(c);
                line.push_str(&" ".repeat(widths[k] - c.chars().count() + 3));
            }
        }
        println!("{}", line.trim_end());
    }
}

fn module_json(m: &ModuleCaps) -> String {
    let list = |l: &[String]| {
        let items: Vec<String> = l.iter().map(|x| json_str(x)).collect();
        format!("[{}]", items.join(","))
    };
    let (budget, source) = match &m.budget {
        None => ("null".to_string(), "null".to_string()),
        Some(b) => (
            list(&b.effects),
            if b.package {
                json_str("package")
            } else {
                json_str(&format!("drics.toml:{}", b.line))
            },
        ),
    };
    let fns: Vec<String> = m
        .functions
        .iter()
        .map(|(n, p, u)| {
            format!(
                "{{\"name\":{},\"pub\":{p},\"uses\":{}}}",
                json_str(n),
                list(u)
            )
        })
        .collect();
    format!(
        "{{\"path\":{},\"file\":{},\"budget\":{budget},\"budget_source\":{source},\"declares\":{},\"functions\":[{}]}}",
        json_str(&m.path),
        json_str(&m.file),
        list(&m.declares),
        fns.join(",")
    )
}
