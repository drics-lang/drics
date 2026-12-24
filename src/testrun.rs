//! Running tests for `drics test` (PRODUCTION.md, Section 8; 0.9.22): each test on an
//! interpreter of its own, so nothing is shared between tests (the fakes, the seed of
//! `Random`, the fake clock, handles and output all start afresh), on several threads at
//! once, with the results given back in the order the tests are written.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use crate::ast::{Program, TestDecl};
use crate::coverage::Hits;
use crate::diag::{Diag, SourceFile, render_human, render_json};
use crate::interp::{FakeClock, Interp, TestResult};
use crate::journal::{Fakes, Mode, Trace};
use crate::sandbox::Grants;

/// The stack of each worker thread: room for the checker of a doc test, as the command's
/// own thread has (`main.rs`, `CLI_STACK_BYTES`). Only the pages used are touched.
const WORKER_STACK: usize = 256 << 20;

/// How each test runs: the same for every test of a run.
#[derive(Default)]
pub struct Settings {
    pub grants: Option<Grants>,
    pub fakes: Option<Trace>,
    /// `--seed N`, else 1.
    pub seed: Option<u64>,
    pub clock: Option<FakeClock>,
    /// `--coverage`: count what runs, on the tree-walker.
    pub coverage: bool,
    /// Render a failure as JSON (`--json`).
    pub json: bool,
}

/// What one test did.
pub struct Outcome {
    pub passed: bool,
    /// The failure's diagnostics, rendered for stderr; empty when it passed.
    pub report: String,
    /// The lines the interpreter wrote to stderr while the test ran.
    pub stderr: Vec<String>,
    /// What ran, with `--coverage`.
    pub hits: Option<Hits>,
}

/// Diagnostics as `drics` prints them on stderr.
pub fn render(diags: &[Diag], file: &SourceFile, json: bool) -> String {
    if json {
        render_json(diags, file)
    } else {
        diags
            .iter()
            .map(|d| render_human(d, file))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Runs one test on a new interpreter, as `drics test` does: hermetic (empty stdin, no
/// arguments, `Random` seeded, secrets from the seed, `Net` and `Proc` denied unless
/// `--allow` or `--fakes`), with the settings' grants, fakes and clock.
pub fn run_one(prog: &Program, file: &SourceFile, t: &TestDecl, s: &Settings) -> Outcome {
    let mut it = Interp::new(prog, false);
    it.deny_net = s.grants.is_none() && s.fakes.is_none();
    it.deny_proc = s.grants.is_none() && s.fakes.is_none();
    it.grants = s.grants.clone();
    it.set_source_file(file);
    it.real_stdin = false;
    it.random = crate::stdrandom::Source::seeded(s.seed.unwrap_or(1));
    it.warn_seeded = s.seed.is_some();
    it.seed_secrets = true;
    it.clock = s.clock;
    it.stderr_lines = Some(vec![]);
    if let Some(tr) = &s.fakes {
        it.journal = Mode::Fakes(Fakes::new(tr));
    }
    if s.coverage {
        // Coverage is counted by the tree-walker (`coverage.rs`).
        it.engine = crate::interp::Engine::Tree;
        it.coverage = Some(Box::default());
    }
    let (passed, report) = match it.run_test(t) {
        TestResult::Pass => (true, String::new()),
        TestResult::Fail(d) => (false, render(&[d], file, s.json)),
    };
    Outcome {
        passed,
        report,
        stderr: it.stderr_lines.take().unwrap_or_default(),
        hits: it.coverage.take().map(|b| *b),
    }
}

/// How many threads run tests by default: one for each CPU this process may use, and no
/// more than there are tests.
pub fn default_jobs(tests: usize) -> usize {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    cpus.min(tests).max(1)
}

/// Runs `work(0)`, ..., `work(n - 1)` on up to `jobs` threads, and calls `done` with each
/// result in index order, as soon as it and every result before it are ready. With one
/// job, everything runs on the calling thread, one after another.
pub fn in_order<T: Send>(
    n: usize,
    jobs: usize,
    work: impl Fn(usize) -> T + Sync,
    mut done: impl FnMut(usize, T),
) {
    let jobs = jobs.clamp(1, n.max(1));
    if jobs == 1 {
        for i in 0..n {
            done(i, work(i));
        }
        return;
    }
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel::<(usize, T)>();
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            let tx = tx.clone();
            let (next, work) = (&next, &work);
            std::thread::Builder::new()
                .stack_size(WORKER_STACK)
                .spawn_scoped(scope, move || {
                    loop {
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        if i >= n || tx.send((i, work(i))).is_err() {
                            break;
                        }
                    }
                })
                .expect("failed to start a test thread");
        }
        drop(tx);
        let mut waiting = BTreeMap::new();
        let mut want = 0;
        for (i, r) in rx {
            waiting.insert(i, r);
            while let Some(r) = waiting.remove(&want) {
                done(want, r);
                want += 1;
            }
        }
    });
}

/// Whether a test's name, as `drics test` prints it, has `pattern` in it.
pub fn selected(name: &str, filter: Option<&str>) -> bool {
    filter.is_none_or(|p| name.contains(p))
}
