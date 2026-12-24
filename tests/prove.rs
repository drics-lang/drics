//! `drics check --prove`: contracts proved with an SMT solver (RFC 0008, part C).
//!
//! These tests do not need z3. Each test answers its queries from `tests/smt/<test>.json`,
//! which maps the hash of each query's exact text to z3's recorded output.
//!
//! - `DRICS_PROVE_RECORD=1 cargo test --test prove` asks the real z3 (`DRICS_Z3` or
//!   `PATH`) instead, and rewrites the recordings.
//! - `DRICS_PROVE_LIVE=1 cargo test --test prove` asks the real z3 too, and fails if any
//!   answer differs from the recording, which confirms the recordings.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use drics::diag::SourceFile;
use drics::json::Json;
use drics::prove::{Kind, Options, Output, Solver, Status, Z3, check_file, query_hash};

enum Mode {
    Replay,
    Record(Z3),
    Live(Z3),
}

/// Answers from a recording, or from z3 while recording or confirming.
struct Recorded {
    path: PathBuf,
    answers: BTreeMap<String, (String, String)>,
    used: BTreeMap<String, (String, String)>,
    mode: Mode,
}

impl Recorded {
    fn open(test: &str, timeout_ms: u64) -> Recorded {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/smt")
            .join(format!("{test}.json"));
        let mut answers = BTreeMap::new();
        if let Ok(text) = std::fs::read_to_string(&path) {
            let Json::Obj(entries) = drics::json::parse(&text).expect("a recording is JSON") else {
                panic!("{} is not a JSON object", path.display());
            };
            for (hash, e) in entries {
                let label = e
                    .get("query")
                    .and_then(|q| q.as_str())
                    .unwrap_or("")
                    .to_string();
                let answer = e
                    .get("answer")
                    .and_then(|a| a.as_str())
                    .expect("each recording has an answer")
                    .to_string();
                answers.insert(hash, (label, answer));
            }
        }
        let flag = |name: &str| std::env::var(name).is_ok_and(|v| v == "1");
        let z3 =
            || Z3::find(timeout_ms).expect("recording needs z3: set DRICS_Z3 or put z3 on PATH");
        let mode = if flag("DRICS_PROVE_RECORD") {
            Mode::Record(z3())
        } else if flag("DRICS_PROVE_LIVE") {
            Mode::Live(z3())
        } else {
            Mode::Replay
        };
        Recorded {
            path,
            answers,
            used: BTreeMap::new(),
            mode,
        }
    }
}

impl Solver for Recorded {
    fn check(&mut self, label: &str, query: &str) -> Result<String, String> {
        let hash = query_hash(query);
        let answer = match &mut self.mode {
            Mode::Record(z3) => z3.check(label, query)?,
            Mode::Live(z3) => {
                let live = z3.check(label, query)?;
                let recorded = self.answers.get(&hash).map(|(_, a)| a.clone());
                assert_eq!(
                    recorded.as_deref(),
                    Some(live.as_str()),
                    "z3's answer to `{label}` ({hash}) differs from {}",
                    self.path.display()
                );
                live
            }
            Mode::Replay => match self.answers.get(&hash) {
                Some((_, a)) => a.clone(),
                None => panic!(
                    "no recorded answer for `{label}` ({hash}) in {}; re-record with DRICS_PROVE_RECORD=1",
                    self.path.display()
                ),
            },
        };
        self.used.insert(hash, (label.to_string(), answer.clone()));
        Ok(answer)
    }

    fn describe(&self) -> String {
        "z3 (recorded)".into()
    }
}

impl Drop for Recorded {
    fn drop(&mut self) {
        if !matches!(self.mode, Mode::Record(_)) || std::thread::panicking() {
            return;
        }
        let items: Vec<String> = self
            .used
            .iter()
            .map(|(h, (label, answer))| {
                format!(
                    "  {}: {{\"query\": {}, \"answer\": {}}}",
                    drics::diag::json_str(h),
                    drics::diag::json_str(label),
                    drics::diag::json_str(answer)
                )
            })
            .collect();
        std::fs::create_dir_all(self.path.parent().unwrap()).unwrap();
        std::fs::write(&self.path, format!("{{\n{}\n}}\n", items.join(",\n"))).unwrap();
    }
}

fn run_with(test: &str, src: &str, opts: &Options) -> Output {
    let file = SourceFile::new(format!("{test}.drc"), src);
    let mut solver = Recorded::open(test, opts.timeout_ms);
    check_file(&file, opts, Some(&mut solver), None)
}

fn run(test: &str, src: &str) -> Output {
    run_with(test, src, &Options::default())
}

/// The result of the obligation for `clause` in `function`.
fn status(out: &Output, function: &str, clause: &str) -> Status {
    let r = out.report.as_ref().expect("the program checks");
    match r.find(function, clause) {
        Some(o) => o.status.clone(),
        None => panic!(
            "no obligation `{clause}` in `{function}`; there are {:?}",
            r.obligations
                .iter()
                .map(|o| (&o.function, &o.clause))
                .collect::<Vec<_>>()
        ),
    }
}

fn codes(out: &Output) -> Vec<&'static str> {
    out.report
        .as_ref()
        .unwrap()
        .diags
        .iter()
        .map(|d| d.code)
        .collect()
}

fn diag<'o>(out: &'o Output, code: &str) -> &'o drics::diag::Diag {
    out.report
        .as_ref()
        .unwrap()
        .diags
        .iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("no {code} in {}", out.stderr))
}

/// The interpreter's answer for `call`, run as a test of the program, as a check on
/// the counterexamples independent of `--prove`.
fn interp_fails(src: &str, call: &str, code: &str) -> bool {
    let program = format!("{src}\ntest \"replay\" {{\n    let _x = {call}\n}}\n");
    let (prog, diags) = drics::frontend(&program);
    assert!(diags.iter().all(|d| !d.is_error()), "{diags:?}");
    let prog = prog.unwrap();
    let mut it = drics::interp::Interp::new(&prog, false);
    match it.run_test(&prog.tests[0]) {
        drics::interp::TestResult::Pass => false,
        drics::interp::TestResult::Fail(d) => d.code == code,
    }
}

const PROVED: &str = r#"
fn magnitude(n: Int) -> Int
    ensures result >= 0
    ensures result == n or result == 0 - n
{
    if n < 0 { 0 - n } else { n }
}

fn larger(a: Int, b: Int) -> Int
    ensures result >= a and result >= b
    ensures result == a or result == b
{
    if a > b { a } else { b }
}

fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo {
        return lo
    }
    if n > hi { hi } else { n }
}

fn percent(part: Int, whole: Int) -> Int
    requires whole > 0 and part >= 0 and part <= whole
    ensures result >= 0 and result <= 100
{
    part * 100 / whole
}

fn spread(xs: Int, ys: Int) -> Int
    ensures result >= 0
{
    let mut d = xs - ys
    if d < 0 {
        d = 0 - d
    }
    d
}
"#;

#[test]
fn abs_max_and_clamp_are_proved() {
    let out = run("proved", PROVED);
    let r = out.report.as_ref().unwrap();
    for o in &r.obligations {
        assert_eq!(o.status, Status::Proved, "{} `{}`", o.function, o.clause);
    }
    assert_eq!(r.count("proved"), 7);
    assert!(r.diags.is_empty(), "{}", out.stderr);
    assert_eq!(out.code, 0);
    assert!(
        out.stdout
            .contains("prove clamp ensures `result >= lo and result <= hi` ... proved")
    );
    assert!(
        out.stdout
            .contains("7 proved, 0 counterexample(s), 0 unknown, 0 unsupported")
    );
    assert!(
        out.stdout
            .contains("every contract is still checked at run time")
    );
}

const PLANTED: &str = r#"
fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo { lo } else { n }
}
"#;

#[test]
fn a_planted_bug_gives_a_replayed_counterexample() {
    let out = run("planted", PLANTED);
    assert_eq!(
        status(&out, "clamp", "result >= lo and result <= hi"),
        Status::Counterexample
    );
    assert_eq!(out.code, 1);
    let d = diag(&out, "E510");
    assert!(d.is_error());
    assert_eq!(
        d.msg,
        "`clamp` does not always ensure `result >= lo and result <= hi`"
    );
    assert!(d.notes[0].starts_with("found by --prove (z3), and confirmed by running clamp("));
    assert!(d.notes.iter().any(|n| n.starts_with("arguments: n = ")));
    assert!(
        d.notes.iter().any(|n| n.contains("`n < lo` is false")),
        "{:?}",
        d.notes
    );
    assert_eq!(
        d.fix.as_deref(),
        Some("replay with `drics check planted.drc --prove --only clamp`")
    );
    // The values break the clause in the interpreter, independently of --prove.
    let call = d.notes[0]
        .trim_start_matches("found by --prove (z3), and confirmed by running ")
        .to_string();
    assert!(interp_fails(PLANTED, &call, "R002"), "{call}");
    // The rendering: the error goes to stderr, the summary to stdout.
    assert!(out.stderr.contains("error[E510]"));
    assert!(out.stdout.contains("... counterexample (E510)"));
}

#[test]
fn the_json_has_the_counterexample_and_a_summary() {
    let opts = Options {
        json: true,
        ..Options::default()
    };
    let out = run_with("planted_json", PLANTED, &opts);
    assert!(out.stderr.is_empty());
    let j = drics::json::parse(out.stdout.trim()).expect("JSON");
    let Some(Json::Arr(ds)) = j.get("diagnostics") else {
        panic!("{}", out.stdout)
    };
    let d = &ds[0];
    assert_eq!(d.get("code").and_then(|c| c.as_str()), Some("E510"));
    let cx = d.get("counterexample").expect("a counterexample object");
    assert_eq!(cx.get("source").and_then(|s| s.as_str()), Some("solver"));
    assert_eq!(cx.get("function").and_then(|s| s.as_str()), Some("clamp"));
    assert_eq!(
        cx.get("clause").and_then(|s| s.as_str()),
        Some("result >= lo and result <= hi")
    );
    assert_eq!(cx.get("replayed"), Some(&Json::Bool(true)));
    let args = cx.get("args").unwrap();
    let int = |k: &str| match args.get(k) {
        Some(Json::Num(n)) => n.parse::<i64>().unwrap(),
        other => panic!("{k}: {other:?}"),
    };
    // The values satisfy `requires` and take the `else` branch, which is the bug.
    assert!(int("lo") <= int("hi") && int("n") > int("hi"));
    assert!(matches!(cx.get("result"), Some(Json::Num(_))));
    assert!(matches!(cx.get("path"), Some(Json::Arr(p)) if !p.is_empty()));
    let prove = j.get("prove").expect("a prove object");
    assert_eq!(
        prove.get("solver").and_then(|s| s.as_str()),
        Some("z3 (recorded)")
    );
    let summary = prove.get("summary").unwrap();
    assert_eq!(summary.get("counterexample"), Some(&Json::Num("1".into())));
    assert_eq!(summary.get("proved"), Some(&Json::Num("0".into())));
    let Some(Json::Arr(obs)) = prove.get("obligations") else {
        panic!()
    };
    assert_eq!(obs[0].get("kind").and_then(|k| k.as_str()), Some("ensures"));
    assert_eq!(
        obs[0].get("result").and_then(|k| k.as_str()),
        Some("counterexample")
    );
    assert!(matches!(prove.get("functions"), Some(Json::Arr(f)) if f.len() == 1));
}

/// A callee without `ensures` is opaque, so the solver may pick any result for it. Its
/// counterexample is false; the replay finds that, and nothing is reported.
const OPAQUE: &str = r#"
fn double(n: Int) -> Int {
    n * 2
}

fn twice_positive(n: Int) -> Int
    requires n > 0
    ensures result > 0
{
    double(n)
}
"#;

#[test]
fn a_false_counterexample_is_never_reported() {
    let out = run("opaque", OPAQUE);
    let s = status(&out, "twice_positive", "result > 0");
    let Status::Unknown(why) = s else {
        panic!("{s:?}")
    };
    assert!(
        why.starts_with("the solver suggested twice_positive("),
        "{why}"
    );
    assert!(why.contains("did not break this clause"), "{why}");
    assert!(codes(&out).is_empty(), "{}", out.stderr);
    assert_eq!(out.code, 0);
}

const FERMAT: &str = r#"
fn cubes(x: Int, y: Int, z: Int) -> Bool
    requires x > 0 and y > 0 and z > 0
    ensures result
{
    x * x * x + y * y * y != z * z * z
}
"#;

#[test]
fn a_hard_clause_is_unknown_and_stays_a_runtime_check() {
    let opts = Options {
        timeout_ms: 300,
        verbose: true,
        ..Options::default()
    };
    let out = run_with("fermat", FERMAT, &opts);
    let s = status(&out, "cubes", "result");
    assert!(matches!(s, Status::Unknown(_)), "{s:?}");
    // With --prove=verbose, W510 says so.
    let w = diag(&out, "W510");
    assert!(!w.is_error());
    assert_eq!(
        w.msg,
        "`result` was not proved (unknown), so it is checked at run time"
    );
    assert_eq!(out.code, 0);
}

const UNSUPPORTED: &str = r#"
fn total(xs: List<Int>) -> Int
    ensures result >= 0
{
    let mut t = 0
    for x in xs {
        t = t + x
    }
    t
}

fn ratio(a: Float) -> Float
    ensures result >= 0.0
{
    a * a
}

fn doubled(xs: List<Int>) -> List<Int>
    ensures result.len() == xs.len()
{
    xs.map(fn(x) { x * 2 })
}

fn shout(n: Int) -> Int uses Io
    ensures result == n
{
    print("${n}")
    n
}

fn ok(n: Int) -> Int
    ensures result == n
{
    n
}
"#;

#[test]
fn unsupported_constructs_say_why() {
    let opts = Options {
        verbose: true,
        ..Options::default()
    };
    let out = run_with("unsupported", UNSUPPORTED, &opts);
    let why = |f: &str, c: &str| match status(&out, f, c) {
        Status::Unsupported(w) => w,
        s => panic!("{f}: {s:?}"),
    };
    assert_eq!(
        why("total", "result >= 0"),
        "a `for` loop (no loop is proved yet, and the bounded search of RFC 0008 is not built) at 6:5"
    );
    assert_eq!(
        why("ratio", "result >= 0.0"),
        "the return type `Float` at 12:23"
    );
    assert_eq!(
        why("doubled", "result.len() == xs.len()"),
        "a function literal at 21:12"
    );
    // A function with effects is proved too: `print` is a call whose result is
    // any `Unit`, and nothing runs (0.8.1; it was unsupported before).
    assert_eq!(status(&out, "shout", "result == n"), Status::Proved);
    assert_eq!(status(&out, "ok", "result == n"), Status::Proved);
    let w: Vec<_> = out
        .report
        .as_ref()
        .unwrap()
        .diags
        .iter()
        .filter(|d| d.code == "W510")
        .collect();
    assert_eq!(w.len(), 3);
    assert_eq!(
        w[0].msg,
        "`result >= 0` was not proved (outside what --prove handles), so it is checked at run time"
    );
    // Without --prove=verbose there is no W510, only the summary.
    let quiet = run("unsupported", UNSUPPORTED);
    assert!(codes(&quiet).is_empty());
    assert!(
        quiet
            .stdout
            .contains("2 proved, 0 counterexample(s), 0 unknown, 3 unsupported")
    );
}

const CALLS: &str = r#"
fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo { lo } else if n > hi { hi } else { n }
}

fn level(x: Int) -> Int
    ensures result >= 0 and result <= 10
{
    clamp(x, 0, 10)
}

fn broken(x: Int, top: Int) -> Int {
    clamp(x, 0, top)
}

fn guarded(x: Int, top: Int) -> Int {
    if top >= 0 { clamp(x, 0, top) } else { 0 }
}

fn fact(n: Int) -> Int
    requires n >= 0
    ensures result >= 1
{
    if n == 0 { 1 } else { n * fact(n - 1) }
}
"#;

#[test]
fn a_callees_requires_is_checked_at_each_call() {
    let out = run("calls", CALLS);
    let call = |f: &str| {
        let r = out.report.as_ref().unwrap();
        let o = r
            .obligations
            .iter()
            .find(|o| o.function == f && matches!(&o.kind, Kind::Call { callee } if callee == "clamp" || callee == "fact"))
            .unwrap_or_else(|| panic!("no call in {f}"));
        o.status.clone()
    };
    assert_eq!(call("level"), Status::Proved);
    // The callee's `ensures` is assumed at the call, so `level` is proved too.
    assert_eq!(
        status(&out, "level", "result >= 0 and result <= 10"),
        Status::Proved
    );
    assert_eq!(call("guarded"), Status::Proved);
    assert_eq!(call("broken"), Status::Counterexample);
    // Recursion is modular: the recursive call assumes `fact`'s own contract.
    assert_eq!(call("fact"), Status::Proved);
    assert_eq!(status(&out, "fact", "result >= 1"), Status::Proved);
    let d = diag(&out, "E511");
    assert_eq!(
        d.msg,
        "this call can break the precondition `lo <= hi` of `clamp`"
    );
    assert_eq!(
        d.fix.as_deref(),
        Some(
            "check that the arguments satisfy `lo <= hi` before the call (here `lo` is `0`, `hi` is `top`), or require it of `broken`"
        )
    );
    assert!(
        d.notes
            .iter()
            .any(|n| n == "in `broken`; replay with `drics check calls.drc --prove --only broken`")
    );
    let (line, _) = SourceFile::new("calls.drc", CALLS).line_col(d.at);
    assert_eq!(line, 16);
    assert_eq!(codes(&out), vec!["E511"]);
    assert_eq!(out.code, 1);
}

/// Drics rounds `/` toward zero, and `%` takes the sign of the dividend, as Rust does;
/// SMT-LIB's `div` and `mod` round down. The encoding must follow Drics.
const DIVISION: &str = r#"
fn half(n: Int) -> Int
    ensures result * 2 <= n
{
    n / 2
}

fn half_toward_zero(n: Int) -> Int
    ensures result * 2 <= n or n < 0
    ensures n >= 0 or result * 2 >= n
{
    n / 2
}

fn split(n: Int, d: Int) -> Int
    requires d != 0
    ensures result == n
{
    (n / d) * d + n % d
}

fn rem_sign(n: Int) -> Int
    ensures result >= 0
{
    n % 3
}

fn rem_bounds(n: Int, d: Int) -> Int
    requires d > 0
    ensures result > 0 - d and result < d
    ensures n < 0 or result >= 0
{
    n % d
}

fn div_any(n: Int, d: Int) -> Int
    ensures result * d <= n or n < 0 or d <= 0
{
    n / d
}
"#;

#[test]
fn division_follows_the_interpreter() {
    let out = run("division", DIVISION);
    // -1 / 2 is 0 in Drics (it would be -1 rounding down), so `half` has a
    // counterexample with an odd negative n.
    assert_eq!(
        status(&out, "half", "result * 2 <= n"),
        Status::Counterexample
    );
    let d = diag(&out, "E510");
    let n: i64 = d
        .notes
        .iter()
        .find_map(|x| x.strip_prefix("arguments: n = "))
        .and_then(|x| x.split(';').next())
        .unwrap()
        .parse()
        .unwrap();
    assert!(n < 0 && n % 2 != 0, "{n}");
    assert_eq!(
        status(&out, "half_toward_zero", "result * 2 <= n or n < 0"),
        Status::Proved
    );
    assert_eq!(
        status(&out, "half_toward_zero", "n >= 0 or result * 2 >= n"),
        Status::Proved
    );
    assert_eq!(status(&out, "split", "result == n"), Status::Proved);
    assert_eq!(
        status(&out, "rem_sign", "result >= 0"),
        Status::Counterexample
    );
    assert_eq!(
        status(&out, "rem_bounds", "result > 0 - d and result < d"),
        Status::Proved
    );
    assert_eq!(
        status(&out, "rem_bounds", "n < 0 or result >= 0"),
        Status::Proved
    );
    // A run that divides by zero stops with R004, so `ensures` assumes `d != 0`.
    assert_eq!(
        status(&out, "div_any", "result * d <= n or n < 0 or d <= 0"),
        Status::Proved
    );
    assert!(
        !out.report
            .as_ref()
            .unwrap()
            .obligations
            .iter()
            .any(|o| o.kind == Kind::Division)
    );
}

#[test]
fn safety_mode_finds_a_division_by_zero() {
    let opts = Options {
        safety: true,
        ..Options::default()
    };
    let out = run_with("safety", DIVISION, &opts);
    let r = out.report.as_ref().unwrap();
    let div = |f: &str| {
        r.obligations
            .iter()
            .find(|o| o.function == f && o.kind == Kind::Division)
            .unwrap()
            .status
            .clone()
    };
    assert_eq!(div("split"), Status::Proved);
    assert_eq!(div("rem_bounds"), Status::Proved);
    assert_eq!(div("div_any"), Status::Counterexample);
    let d = diag(&out, "E513");
    assert_eq!(d.msg, "this may fail at run time: division by zero");
    assert!(
        d.notes.iter().any(|n| n.ends_with("d = 0")),
        "{:?}",
        d.notes
    );
    assert_eq!(
        d.fix.as_deref(),
        Some("check that `d` is not 0 first, or add `requires d != 0`")
    );
}

const DATA: &str = r#"
enum Priority { High, Medium, Low }

type Item { price: Int, qty: Int, tag: Option<Str> }

fn rank(p: Priority) -> Int
    ensures result >= 0 and result <= 2
{
    match p { High => 0, Medium => 1, Low => 2 }
}

fn line_total(item: Item) -> Int
    requires item.price >= 0 and item.qty > 0
    ensures result >= 0
{
    item.price * item.qty
}

fn tagged(item: Item) -> Bool
    ensures result == item.tag.is_some()
{
    match item.tag {
        Some(t) => t == t,
        None => false,
    }
}

fn parse_sign(text: Str) -> Result<Int, Str>
    ensures match result { Ok(n) => n == 1 or n == 0 - 1, Err(_) => true }
{
    if text == "+" {
        return Ok(1)
    }
    if text == "-" { Ok(0 - 1) } else { Err("not a sign: ${text}") }
}

fn first_or(xs: List<Int>, d: Int) -> Int
    requires xs.len() > 0
    ensures xs.contains(result)
{
    xs[0]
}

fn quoted(s: Str) -> Bool
    ensures result
{
    s != "é\"x"
}
"#;

#[test]
fn records_enums_options_strings_and_lists() {
    let out = run("data", DATA);
    assert_eq!(
        status(&out, "rank", "result >= 0 and result <= 2"),
        Status::Proved
    );
    assert_eq!(status(&out, "line_total", "result >= 0"), Status::Proved);
    assert_eq!(
        status(&out, "tagged", "result == item.tag.is_some()"),
        Status::Proved
    );
    assert_eq!(
        status(
            &out,
            "parse_sign",
            "match result { Ok(n) => n == 1 or n == 0 - 1, Err(_) => true }"
        ),
        Status::Proved
    );
    assert_eq!(
        status(&out, "first_or", "xs.contains(result)"),
        Status::Proved
    );
    // The only counterexample is the string itself, with a quote and a non-ASCII
    // character, read back from z3 and replayed.
    assert_eq!(status(&out, "quoted", "result"), Status::Counterexample);
    let d = diag(&out, "E510");
    assert!(
        d.notes
            .iter()
            .any(|n| n == "arguments: s = \"é\\\"x\"; result = false"),
        "{:?}",
        d.notes
    );
}

#[test]
fn impossible_requires_is_e512() {
    let src = r#"
fn never(n: Int) -> Int
    requires n > 0
    requires n < 0
    ensures result == 7
{
    n
}
"#;
    let out = run("e512", src);
    let d = diag(&out, "E512");
    assert_eq!(
        d.msg,
        "the `requires` clauses of `never` can never all hold"
    );
    assert_eq!(d.fix.as_deref(), Some("remove or weaken one"));
    assert!(matches!(
        status(&out, "never", "result == 7"),
        Status::Unknown(_)
    ));
    assert_eq!(out.code, 1);
}

#[test]
fn without_z3_every_clause_stays_a_runtime_check() {
    let file = SourceFile::new("planted.drc", PLANTED);
    let out = check_file(
        &file,
        &Options::default(),
        None,
        Some("`DRICS_Z3` is not set and there is no `z3` on `PATH`".into()),
    );
    let d = diag(&out, "W512");
    assert_eq!(d.msg, "z3 was not found, so no contract was proved");
    assert_eq!(
        d.fix.as_deref(),
        Some("install z3, or set `DRICS_Z3` to the solver's path")
    );
    assert!(matches!(
        status(&out, "clamp", "result >= lo and result <= hi"),
        Status::Unknown(_)
    ));
    assert_eq!(out.code, 0);
    assert!(out.report.as_ref().unwrap().solver.is_none());
}

fn drics(args: &[&str], z3: &str) -> (i32, String, String) {
    // A directory per call: tests run in parallel, and one writing the file while
    // another's `drics` reads it made the reader see an empty file.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("prove/{n}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("planted.drc");
    std::fs::write(&path, PLANTED).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(
            args.iter()
                .map(|a| a.replace("FILE", path.to_str().unwrap())),
        )
        .env("DRICS_Z3", z3)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_command_without_z3_warns_and_plain_check_is_unaffected() {
    let missing = "/nonexistent/z3";
    let (code, stdout, stderr) = drics(&["check", "FILE", "--prove"], missing);
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stderr.contains("warning[W512]: z3 was not found, so no contract was proved"),
        "{stderr}"
    );
    assert!(stderr.contains("`DRICS_Z3` is set to `/nonexistent/z3`, which is not a file"));
    assert!(stdout.contains("... unknown: z3 was not found"), "{stdout}");
    // Plain `check` never looks for z3.
    let (code, stdout, stderr) = drics(&["check", "FILE"], missing);
    assert_eq!(code, 0);
    assert!(stdout.is_empty());
    assert!(stderr.ends_with("planted.drc: ok\n"), "{stderr}");
    assert!(!stderr.contains("W512"));
}

#[test]
fn the_command_rejects_bad_options() {
    let (code, _, stderr) = drics(&["check", "FILE", "--prove=fast"], "/nonexistent/z3");
    assert_eq!(code, 2);
    assert!(stderr.contains("unknown --prove mode `fast`"), "{stderr}");
    let (code, _, stderr) = drics(
        &["check", "FILE", "--prove", "--timeout-ms", "soon"],
        "/nonexistent/z3",
    );
    assert_eq!(code, 2);
    assert!(
        stderr.contains("--timeout-ms needs a whole number"),
        "{stderr}"
    );
    let (code, _, stderr) = drics(
        &["check", "FILE", "--prove", "--seed", "1"],
        "/nonexistent/z3",
    );
    assert_eq!(code, 2);
    assert!(
        stderr.contains("`drics check --prove` does not take --seed"),
        "{stderr}"
    );
}

#[test]
fn proving_removes_no_runtime_check() {
    // A proved clause is still checked when the program runs: here a test calls
    // `clamp` with arguments that break its `requires`, and still gets R001.
    let out = run("proved_runtime", PROVED);
    assert_eq!(
        status(&out, "clamp", "result >= lo and result <= hi"),
        Status::Proved
    );
    assert!(interp_fails(PROVED, "clamp(5, 3, 1)", "R001"));
}

/// A `return` inside a branch: the code after the `if` runs only when it did not
/// return, so its facts (here, that `z` is not 0 at the division) must not be assumed
/// of the run that returned.
const EARLY: &str = r#"
fn early(x: Int, z: Int) -> Int
    ensures result == 1
{
    if x > 0 {
        if z == 0 {
            return 0 - 1
        }
    }
    z / z
}

fn checked(text: Option<Int>) -> Option<Int>
    ensures match result { Some(n) => n > 0, None => true }
{
    let n = text?
    if n <= 0 {
        return None
    }
    Some(n)
}
"#;

#[test]
fn facts_after_an_early_return_are_not_assumed_of_it() {
    let out = run("early", EARLY);
    assert_eq!(status(&out, "early", "result == 1"), Status::Counterexample);
    let d = diag(&out, "E510");
    assert!(
        d.notes.iter().any(|n| n.ends_with("z = 0; result = -1")),
        "{:?}",
        d.notes
    );
    assert_eq!(
        status(
            &out,
            "checked",
            "match result { Some(n) => n > 0, None => true }"
        ),
        Status::Proved
    );
}

/// The result of every obligation of `function`, in order, with its line.
fn all_of(out: &Output, src: &str, function: &str) -> Vec<(usize, Status)> {
    let file = SourceFile::new("x.drc", src);
    out.report
        .as_ref()
        .unwrap()
        .obligations
        .iter()
        .filter(|o| o.function == function)
        .map(|o| (file.line_col(o.at).0, o.status.clone()))
        .collect()
}

const EFFECTS: &str = r#"
fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo { lo } else if n > hi { hi } else { n }
}

fn half(n: Int) -> Int
    requires n >= 0
{
    n / 2
}

fn ticks() -> Int uses Clock
    ensures result >= 0
{
    max(now_ms(), 0)
}

fn use_it(x: Int) -> Int uses Io {
    print("x is ${x}")
    clamp(5, x, 3)
}

fn size(path: Str) -> Int uses File
    ensures result > 0
{
    match read_file(path) {
        Ok(text) => text.len(),
        Err(_) => 1,
    }
}

fn save(n: Int) -> Int uses File
    ensures result > 0
{
    let _r = write_file("PROVE_MUST_NOT_WRITE.txt", "x")
    n
}

fn main() uses Io, Clock, File {
    print(clamp(5, 0, 3))
    let rate = 1.5
    print(clamp(2, 1, 0))
    print(half(ticks()))
    print(use_it(2) + size("a.txt") + save(1))
}
"#;

#[test]
fn functions_with_effects_are_proved_without_running_effects() {
    let _ = std::fs::remove_file("PROVE_MUST_NOT_WRITE.txt");
    let out = run("effects", EFFECTS);
    // In `main`: a pure call is proved; a statement --prove cannot translate (a
    // Float) leaves the others alone; a real mistake is a counterexample, replayed
    // with no effects (it comes before the first one other than printing); and the
    // result of `ticks()`, which reads the clock, is any value its `ensures` allows,
    // so `half`'s `requires` is proved.
    assert_eq!(
        all_of(&out, EFFECTS, "main"),
        vec![
            (43, Status::Proved),
            (45, Status::Counterexample),
            (46, Status::Proved),
        ]
    );
    assert_eq!(status(&out, "ticks", "result >= 0"), Status::Proved);
    // `use_it` prints before the broken call: the replay keeps the line, and prints
    // nothing.
    assert_eq!(
        all_of(&out, EFFECTS, "use_it"),
        vec![(23, Status::Counterexample)]
    );
    let d = out
        .report
        .as_ref()
        .unwrap()
        .diags
        .iter()
        .find(|d| d.code == "E511" && d.notes.iter().any(|n| n.contains("use_it(")))
        .expect("use_it's counterexample");
    assert!(
        d.notes[0].starts_with("found by --prove (z3), and confirmed by running use_it("),
        "{:?}",
        d.notes
    );
    // A counterexample that needs a real effect to replay is not reported: the file is
    // not read, and nothing is written.
    let not_replayed = |f: &str| match status(&out, f, "result > 0") {
        Status::Unknown(why) => why,
        s => panic!("{f}: {s:?}"),
    };
    assert!(
        not_replayed("size").starts_with("not replayed: the function has effects (running size("),
        "{}",
        not_replayed("size")
    );
    assert!(not_replayed("save").starts_with("not replayed: the function has effects"));
    assert!(!std::path::Path::new("PROVE_MUST_NOT_WRITE.txt").exists());
    assert!(!std::path::Path::new("tests/PROVE_MUST_NOT_WRITE.txt").exists());
}

const LOOPS: &str = r#"
fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo { lo } else if n > hi { hi } else { n }
}

fn count(xs: List<Int>, lo: Int) -> Int
    ensures result >= 0
{
    let top = clamp(lo, 0, 10)
    let mut n = 0
    for x in xs {
        n = n + clamp(x, 0, top)
    }
    let after = clamp(n, 0, top)
    let changed = clamp(5, n, 9)
    max(n, after)
}

fn grows(xs: List<Int>) -> Int
    ensures result == xs.len()
{
    let mut ys = xs
    ys.push(1)
    ys.len()
}

fn first_big(xs: List<Int>) -> Int
    ensures result >= 0
{
    let mut i = 0
    while i < xs.len() {
        if xs[i] > 100 {
            return xs[i]
        }
        i += 1
    }
    0
}
"#;

#[test]
fn a_loop_leaves_unsupported_only_what_depends_on_it() {
    let out = run("loops", LOOPS);
    let lp = "a `for` loop (no loop is proved yet, and the bounded search of RFC 0008 is not built) at 14:5";
    assert_eq!(
        all_of(&out, LOOPS, "count"),
        vec![
            // Before the loop.
            (12, Status::Proved),
            // Inside it.
            (15, Status::Unsupported(lp.into())),
            // After it, not depending on what it changes, though `n` is an argument.
            (17, Status::Proved),
            // After it, depending on `n`, which it changes.
            (18, Status::Unsupported(lp.into())),
            // `n` is any Int after the loop, and `max(n, after)` is still at least 0.
            (10, Status::Proved),
        ]
    );
    // `ys.push(1)` cannot be translated, so `ys` is any list afterwards; never the
    // old one, which would prove a false `ensures`.
    assert_eq!(
        status(&out, "grows", "result == xs.len()"),
        Status::Counterexample
    );
    // A `return` inside the loop: the result is not known.
    assert_eq!(
        status(&out, "first_big", "result >= 0"),
        Status::Unsupported(
            "a `while` loop (no loop is proved yet, and the bounded search of RFC 0008 is not built) at 34:11".into()
        )
    );
}

const SMALL: &str = r#"
fn need_pos(n: Int) -> Int
    requires n > 0
{
    n
}

fn use_it(x: Int) -> Int {
    need_pos(0) + x
}

fn far(x: Int, s: Str) -> Int {
    if x < 0 - 1000000 and s.len() > 2 { need_pos(x) } else { 1 }
}

fn twice(x: Int) -> Int
    ensures result != 74
{
    x * 2
}
"#;

#[test]
fn counterexamples_are_small() {
    let out = run("small", SMALL);
    let args_of = |f: &str| {
        let r = out.report.as_ref().unwrap();
        let d = r
            .diags
            .iter()
            .find(|d| d.notes.iter().any(|n| n.contains(&format!("running {f}("))))
            .unwrap_or_else(|| panic!("no counterexample for {f}: {}", out.stderr));
        d.notes
            .iter()
            .find(|n| n.starts_with("arguments: "))
            .unwrap()
            .clone()
    };
    // Any `x` shows the bug, so the smallest is shown, not one z3 happened to pick.
    assert_eq!(args_of("use_it"), "arguments: x = 0");
    // The smallest input that still breaks it, after replaying each smaller one.
    assert_eq!(args_of("far"), "arguments: x = -1000001, s = \"aaa\"");
    assert_eq!(args_of("twice"), "arguments: x = 37; result = 74");
}

const TUPLE_LOOP: &str = r#"
fn pos(n: Int) -> Int
    requires n >= 0
    ensures result == n
{
    n
}

fn sum_firsts(pairs: List<(Int, Int)>, k: Int) -> Int
    ensures result >= 0
{
    let before = pos(max(k, 0))
    let mut t = 0
    for (a, _) in pairs {
        t = t + pos(a)
    }
    before
}
"#;

#[test]
fn a_for_over_tuples_is_a_loop_too() {
    let out = run("tuple_loop", TUPLE_LOOP);
    // Tuples are outside the fragment, so `pairs` is lost and the loop with it; the
    // rest of the function is still proved.
    assert_eq!(
        all_of(&out, TUPLE_LOOP, "sum_firsts"),
        vec![
            (12, Status::Proved),
            (
                15,
                Status::Unsupported(
                    "the type `Tuple<Int, Int>` of parameter `pairs` at 9:15".into()
                )
            ),
            (10, Status::Proved),
        ]
    );
}

const ERRATA: &str = r#"
fn rem(a: Int, b: Int) -> Int {
    a % b
}

fn never(n: Int) -> Int
    requires n > 0 and n < 0
{
    n
}

fn yes(n: Int) -> Int
    ensures true
{
    n
}

fn doubled_big(n: Int) -> Int
    ensures result < 100
{
    if n > 4611686018427387904 { n * 2 } else { 0 }
}
"#;

#[test]
fn errata_e44_e45_and_the_real_reason_for_an_unknown() {
    let opts = Options {
        safety: true,
        ..Options::default()
    };
    let out = run_with("errata", ERRATA, &opts);
    // E44: a division under --prove=safety, and an impossible `requires`, in functions
    // with no `ensures` and no calls.
    assert_eq!(
        all_of(&out, ERRATA, "rem"),
        vec![(3, Status::Counterexample)]
    );
    assert!(codes(&out).contains(&"E513"), "{:?}", codes(&out));
    assert!(codes(&out).contains(&"E512"), "{:?}", codes(&out));
    // E45: `ensures true` is proved.
    assert_eq!(status(&out, "yes", "true"), Status::Proved);
    // The replay overflows first: that is the reason given, not a guess.
    match status(&out, "doubled_big", "result < 100") {
        Status::Unknown(why) => {
            assert!(why.contains("stopped with R003 first"), "{why}");
            assert!(!why.contains("a callee without `ensures`"), "{why}");
        }
        s => panic!("{s:?}"),
    }
}

#[test]
fn w512_points_at_the_first_clause_and_only_names_a_function() {
    let file = SourceFile::new("c.drc", CALLS);
    let out = check_file(&file, &Options::default(), None, Some("not here".into()));
    let w = diag(&out, "W512");
    assert_ne!(w.at, 0);
    assert_eq!(w.at, out.report.as_ref().unwrap().obligations[0].at);
    // E48: `--only` with a name that is no function is a usage error.
    let (code, _, stderr) = drics(
        &["check", "FILE", "--prove", "--only", "nosuch"],
        "/nonexistent/z3",
    );
    assert_eq!(code, 2);
    assert!(
        stderr.starts_with("error: --only nosuch: no function of that name\n"),
        "{stderr}"
    );
}

#[test]
fn a_call_to_another_module_is_proved_with_its_contracts() {
    // RFC 0009, 8.3: `lib.double`'s `ensures` is part of its interface.
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("prove-modules");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("lib.drc"),
        "pub fn double(n: Int) -> Int\n    requires n >= 0\n    ensures result >= n\n{\n    n * 2\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("main.drc"),
        "import lib\n\nfn quad(n: Int) -> Int\n    requires n >= 0\n    ensures result >= n\n{\n    lib.double(lib.double(n))\n}\n\nfn main() uses Io {\n    print(quad(3))\n}\n",
    )
    .unwrap();
    let l = drics::modules::load(dir.join("main.drc").to_str().unwrap()).unwrap();
    let opts = Options::default();
    let mut solver = Recorded::open("modules", opts.timeout_ms);
    let out = drics::prove::check_program(&l.file, l.prog, l.diags, &opts, Some(&mut solver), None);
    assert_eq!(
        status(&out, "quad", "result >= n"),
        Status::Proved,
        "{}",
        out.stdout
    );
    assert_eq!(
        status(&out, "lib.double", "result >= n"),
        Status::Proved,
        "{}",
        out.stdout
    );
    // The `requires` of `lib.double` holds at both calls in `quad`.
    let r = out.report.as_ref().unwrap();
    assert!(
        r.obligations
            .iter()
            .filter(|o| o.function == "quad")
            .all(|o| o.status == Status::Proved),
        "{}",
        out.stdout
    );
}

/// A solver that proves everything, slowly, for the file's budget.
struct Slow;

impl Solver for Slow {
    fn check(&mut self, _label: &str, _query: &str) -> Result<String, String> {
        std::thread::sleep(std::time::Duration::from_millis(40));
        Ok("unsat\n".into())
    }

    fn describe(&self) -> String {
        "slow".into()
    }
}

// [tool.prove.budget]: each obligation has `--timeout-ms`, and the file as a whole 30 s; the
// obligations reached after that are `unknown` with the reason "the file's 30 s budget ran
// out". The budget is an internal option, so a test need not wait 30 s (0.9.24).
#[test]
fn tool_prove_budget_obligations_after_the_files_budget_are_unknown() {
    assert_eq!(Options::default().budget_ms, 30_000);
    let mut src = String::new();
    for i in 0..12 {
        src.push_str(&format!(
            "fn f{i}(n: Int) -> Int\n    requires n > 0 and n < 1000\n    ensures result > n\n{{\n    n + {}\n}}\n\n",
            i + 1
        ));
    }
    let opts = Options {
        budget_ms: 150,
        ..Options::default()
    };
    let file = SourceFile::new("budget.drc", src.as_str());
    let out = check_file(&file, &opts, Some(&mut Slow), None);
    let r = out.report.expect("the program checks");
    let late: Vec<_> = r
        .obligations
        .iter()
        .filter(|o| matches!(&o.status, Status::Unknown(why) if why.contains("budget ran out")))
        .collect();
    // The first obligations were asked within the budget; the rest never reach the solver.
    assert!(late.len() < r.obligations.len(), "{:?}", r.obligations);
    assert!(!late.is_empty(), "{:?}", r.obligations);
    let first_late = r
        .obligations
        .iter()
        .position(|o| late.iter().any(|l| std::ptr::eq(*l, o)));
    assert!(first_late.is_some_and(|i| r.obligations[i..].len() == late.len()));
    // Under the default budget of 30 s, the same file runs out of nothing.
    let out = check_file(&file, &Options::default(), Some(&mut Slow), None);
    let r = out.report.expect("the program checks");
    let reasons = |o: &&drics::prove::Obligation| matches!(&o.status, Status::Unknown(w) if w.contains("budget"));
    assert!(!r.obligations.iter().any(|o| reasons(&o)));
    assert!(
        matches!(&late[0].status, Status::Unknown(w) if w == "the file's 150 ms budget ran out")
    );
}
