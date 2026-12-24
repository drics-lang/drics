//! `drics test --props`: property tests from contracts (RFC 0008, part A).

use std::path::Path;
use std::process::Command;

use drics::props::{DEFAULT_CASES, DEFAULT_SEED, Options, Outcome, Report};

fn props(src: &str, seed: u64) -> Report {
    props_with(src, seed, false)
}

/// `--props=extreme` when `extreme` is set.
fn props_with(src: &str, seed: u64, extreme: bool) -> Report {
    let (prog, diags) = drics::frontend(src);
    assert!(
        diags.iter().all(|d| !d.is_error()),
        "unexpected check errors: {diags:?}"
    );
    let opts = Options {
        seed,
        cases: DEFAULT_CASES,
        only: None,
        extreme,
    };
    drics::props::run(&prog.unwrap(), "p.drc", &opts)
}

/// Each function's name and its result: "ok", a failure's code, or a skip's code.
fn summary(r: &Report) -> Vec<(String, String)> {
    r.functions
        .iter()
        .map(|f| {
            let s = match &f.outcome {
                Outcome::Passed { .. } => "ok".to_string(),
                Outcome::Failed(d, _) => d.code.to_string(),
                Outcome::Skipped(d) => d.code.to_string(),
            };
            (f.name.clone(), s)
        })
        .collect()
}

fn failure<'r>(r: &'r Report, name: &str) -> (&'r drics::diag::Diag, &'r str) {
    match &r.functions.iter().find(|f| f.name == name).unwrap().outcome {
        Outcome::Failed(d, cx) => (d, cx),
        _ => panic!("{name} did not fail"),
    }
}

const CLAMP: &str = "fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo { lo } else { n }
}
";

#[test]
fn props_find_a_broken_ensures_and_shrink_it() {
    let r = props(CLAMP, DEFAULT_SEED);
    let (d, cx) = failure(&r, "clamp");
    assert_eq!(d.code, "R002");
    // The shrunk counterexample breaks the clause and satisfies `requires`.
    let args = d
        .notes
        .iter()
        .find(|n| n.starts_with("arguments: "))
        .unwrap();
    let nums: Vec<i64> = args
        .trim_start_matches("arguments: ")
        .split(';')
        .next()
        .unwrap()
        .split(", ")
        .map(|kv| kv.split(" = ").nth(1).unwrap().parse().unwrap())
        .collect();
    let (n, lo, hi) = (nums[0], nums[1], nums[2]);
    assert!(lo <= hi && n > hi, "{args}");
    assert!(
        n.abs() <= 1 && lo.abs() <= 1 && hi.abs() <= 1,
        "not shrunk: {args}"
    );
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("found by --props after") && n.contains("(seed 1)"))
    );
    assert_eq!(
        d.fix.as_deref(),
        Some("replay with `drics test p.drc --props --seed 1 --only clamp`")
    );
    // The JSON counterexample has the shape RFC 0008 gives.
    for key in [
        "\"source\":\"props\"",
        "\"function\":\"clamp\"",
        "\"clause\":\"result >= lo and result <= hi\"",
        "\"args\":{\"n\":",
        "\"result\":",
        "\"replayed\":true",
        "\"replay\":\"drics test p.drc --props --seed 1 --only clamp\"",
    ] {
        assert!(cx.contains(key), "{key} in {cx}");
    }
    assert!(drics::json::parse(cx).is_ok(), "{cx}");
}

#[test]
fn props_are_deterministic_for_a_seed() {
    let a = props(CLAMP, 1);
    let b = props(CLAMP, 1);
    assert_eq!(failure(&a, "clamp").1, failure(&b, "clamp").1);
    let c = props(CLAMP, 99);
    assert!(failure(&c, "clamp").1.contains("\"seed\":99"));
}

#[test]
fn props_report_overflow_bounds_division_and_callee_preconditions() {
    let src = "fn total(xs: List<Int>) -> Int
    requires xs.all(fn(x) { x >= 0 })
    ensures result >= 0
{
    xs.sum()
}

fn mean(xs: List<Int>) -> Int
    requires xs.len() >= 0
{
    xs.sum() / xs.len()
}

fn head(xs: List<Str>) -> Str
    ensures result.len() >= 0
{
    xs[0]
}

fn half(n: Int) -> Int
    requires n % 2 == 0
{
    n / 2
}

fn quarter(n: Int) -> Int
    requires n >= 0
{
    half(n) / 2
}
";
    // Since 0.8.1 the extremes, where `total` overflows, are tried only with
    // `--props=extreme`; the other results are the same either way.
    let ordinary = summary(&props(src, DEFAULT_SEED));
    assert_eq!(ordinary.iter().find(|(n, _)| n == "total").unwrap().1, "ok");
    let r = props_with(src, DEFAULT_SEED, true);
    let s = summary(&r);
    let code = |name: &str| s.iter().find(|(n, _)| n == name).unwrap().1.clone();
    assert_eq!(code("total"), "R003");
    assert_eq!(code("head"), "R005");
    // Division by zero, or overflow in `sum` first: both are real failures.
    assert!(["R004", "R003"].contains(&code("mean").as_str()));
    // `half`'s own `requires` filters its inputs; `quarter` breaks it, which is
    // `quarter`'s fault (R001 from the callee).
    assert_eq!(code("half"), "ok");
    assert_eq!(code("quarter"), "R001");
    let (d, cx) = failure(&r, "head");
    assert!(
        d.notes.iter().any(|n| n == "arguments: xs = []"),
        "{:?}",
        d.notes
    );
    assert!(cx.contains("\"args\":{\"xs\":[]}"), "{cx}");
    assert!(cx.contains("\"clause\":null"));
}

#[test]
fn correct_functions_of_every_generated_type_pass() {
    let src = "type Point { x: Int, y: Int }
type Box<T> { v: T }
enum Tree { Leaf, Node(Tree, Int, Tree) }
enum Shape { Circle(Float), Square(Float) }

fn abs_all(xs: List<Int>) -> List<Int>
    requires xs.all(fn(x) { x > -1000000 })
    ensures result.len() == xs.len()
    ensures result.all(fn(x) { x >= 0 })
{
    xs.map(fn(x: Int) -> Int { x.abs() })
}

fn swap(p: Point) -> Point
    ensures result.x == p.y and result.y == p.x
{
    Point { x: p.y, y: p.x }
}

fn size(t: Tree) -> Int
    ensures result >= 0
{
    match t {
        Leaf => 0,
        Node(l, _, r) => 1 + size(l) + size(r),
    }
}

fn keys_sorted(m: Map<Str, Int>) -> List<Str>
    ensures result.len() == m.len()
{
    m.keys()
}

fn pick<T: Eq>(o: Option<T>, d: T) -> T
    ensures o.is_some() or result == d
{
    match o {
        Some(v) => v,
        None => d,
    }
}

fn unbox<T: Eq>(b: Box<T>) -> T
    ensures result == b.v
{
    b.v
}

fn both(r: Result<Int, Str>, t: (Bool, Str), f: Float, u: Unit) -> Bool
    ensures result == r.is_ok()
{
    r.is_ok()
}

fn upper_len(s: Str) -> Int
    ensures result == s.len()
{
    s.chars().len()
}

fn kind(s: Shape) -> Str
    ensures result.len() > 0
{
    match s {
        Circle(_) => \"circle\",
        Square(_) => \"square\",
    }
}
";
    let r = props(src, DEFAULT_SEED);
    for (name, s) in summary(&r) {
        assert_eq!(s, "ok", "{name}");
    }
    assert_eq!(r.counts(), (9, 0, 0));
    for f in &r.functions {
        if let Outcome::Passed { cases, .. } = f.outcome {
            assert_eq!(cases, DEFAULT_CASES, "{}", f.name);
        }
    }
}

#[test]
fn props_skip_effects_function_parameters_and_impossible_preconditions() {
    let src = "fn twice(f: Fn(Int) -> Int, x: Int) -> Int
    ensures true
{
    f(f(x))
}

fn shout(s: Str) -> Str uses Io
    ensures result.len() >= 0
{
    print(s)
    s.upper()
}

fn never(n: Int) -> Int
    requires n > 5 and n < 3
{
    n
}

fn plain(n: Int) -> Int {
    n
}
";
    let r = props(src, DEFAULT_SEED);
    assert_eq!(
        summary(&r),
        vec![
            ("twice".to_string(), "W500".to_string()),
            ("shout".to_string(), "W502".to_string()),
            ("never".to_string(), "W501".to_string()),
        ],
        "functions without contracts are not listed"
    );
    let msg = |name: &str| match &r.functions.iter().find(|f| f.name == name).unwrap().outcome {
        Outcome::Skipped(d) => d.msg.clone(),
        _ => unreachable!(),
    };
    assert_eq!(
        msg("twice"),
        "`twice` was not property-tested: parameter `f` has type `Fn(Int) -> Int`, which has no generator"
    );
    assert_eq!(
        msg("shout"),
        "`shout` was not property-tested: it uses `Io`, which `--props` does not fake yet"
    );
    assert_eq!(
        msg("never"),
        "no generated input satisfies the `requires` of `never`"
    );
}

#[test]
fn a_function_that_does_not_finish_is_r501() {
    let src = "fn spin(n: Int) -> Int
    requires n >= 0
{
    let mut i = 0
    while i < n { i += 1 }
    i
}
";
    let r = props(src, DEFAULT_SEED);
    let (d, _) = failure(&r, "spin");
    assert_eq!(d.code, "R501");
    assert!(
        d.msg.starts_with("`spin` did not finish within"),
        "{}",
        d.msg
    );
}

#[test]
fn drics_test_props_on_the_command_line() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("props-cli");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("c.drc"),
        format!("{CLAMP}\ntest \"clamp\" {{\n    expect clamp(5, 0, 10) == 5\n}}\n"),
    )
    .unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    // Without --props, the bug goes unnoticed.
    let out = run(&["test", "c.drc"]);
    assert_eq!(out.status.code(), Some(0));
    let out = run(&["test", "c.drc", "--props", "--verbose"]);
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("test clamp ... ok"));
    assert!(stdout.contains("props clamp ... FAILED"));
    assert!(stdout.contains("props (seed 1): 0 passed, 1 failed, 0 skipped"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("error[R002]"));
    let out = run(&[
        "test", "c.drc", "--props", "--json", "--seed", "5", "--cases", "50",
    ]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("\"counterexample\":{\"source\":\"props\""),
        "{err}"
    );
    assert!(
        err.contains("--props --seed 5 --cases 50 --only clamp"),
        "{err}"
    );
    // Options that need --props, and bad values, are usage errors.
    assert_eq!(
        run(&["test", "c.drc", "--seed", "3"]).status.code(),
        Some(2)
    );
    assert_eq!(
        run(&["test", "c.drc", "--props", "--cases", "x"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        run(&["test", "c.drc", "--props", "--only", "nope"])
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn props_on_a_file_with_no_tests_does_not_say_no_tests() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("props-no-tests");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("c.drc"), CLAMP).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    let out = run(&["test", "c.drc", "--props"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("no tests"), "{err}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("props clamp ... FAILED"));
    // Without --props, the line is still printed.
    let out = run(&["test", "c.drc"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("c.drc: no tests"));
}

#[test]
fn ints_are_ordinary_unless_props_extreme() {
    let src = "fn next(total: Int) -> Int
    requires total >= 0
    ensures result > total
{
    total + 1
}

fn share(part: Int, total: Int, sub: Int) -> Int
    requires sub > 0
{
    part * total / sub
}

fn fourth(n: Int) -> Int
    ensures result >= 0
{
    n * n * n * n
}
";
    // Correct code passes: no input within 1,000,000 of 0 overflows it.
    let s = summary(&props(src, DEFAULT_SEED));
    let code =
        |s: &[(String, String)], name: &str| s.iter().find(|(n, _)| n == name).unwrap().1.clone();
    assert_eq!(code(&s, "next"), "ok");
    assert_eq!(code(&s, "share"), "ok");
    // An overflow that ordinary inputs cause still fails.
    assert_eq!(code(&s, "fourth"), "R003");
    // With the extremes, `total + 1` overflows at the largest Int.
    let r = props_with(src, DEFAULT_SEED, true);
    let e = summary(&r);
    assert_eq!(code(&e, "next"), "R003");
    let (d, _) = failure(&r, "next");
    assert!(
        d.notes
            .iter()
            .any(|n| n == "arguments: total = 9223372036854775807"),
        "{:?}",
        d.notes
    );
    assert_eq!(
        d.fix.as_deref(),
        Some("replay with `drics test p.drc --props=extreme --seed 1 --only next`")
    );
    // On the command line.
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("props-extreme");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("n.drc"), src).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    let out = run(&["test", "n.drc", "--props", "--only", "next"]);
    assert_eq!(out.status.code(), Some(0));
    let out = run(&["test", "n.drc", "--props=extreme", "--only", "next"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("error[R003]"));
}

#[test]
fn bigint_and_heap_parameters_get_generated_values() {
    // 0.9.1: BigInt and Heap<T> have generators, so their contracts are tested too.
    let src = "fn double(b: BigInt) -> BigInt\n    ensures result == b + b\n{\n    b * big(2)\n}\n\nfn least(h: Heap<Int>) -> Option<Int>\n    ensures result == h.peek()\n{\n    let mut c = h\n    let top = c.pop()\n    top\n}\n\nfn wrong(b: BigInt) -> BigInt\n    ensures result > b\n{\n    b + big(0)\n}\n";
    let r = props(src, DEFAULT_SEED);
    assert_eq!(
        summary(&r),
        vec![
            ("double".to_string(), "ok".to_string()),
            ("least".to_string(), "ok".to_string()),
            ("wrong".to_string(), "R002".to_string()),
        ]
    );
}

#[test]
fn generated_strings_hold_the_characters_that_break_printers() {
    // programs/DOGFOOD.md, F6: no generated Str held `"`, `\`, a line end, a control
    // character, `$` or a character outside the Basic Multilingual Plane, so none of these
    // properties failed.
    let src = r#"fn p_quote(s: Str) -> Bool ensures result { not s.contains("\"") }
fn p_backslash(s: Str) -> Bool ensures result { not s.contains("\\") }
fn p_newline(s: Str) -> Bool ensures result { not s.contains("\n") }
fn p_tab(s: Str) -> Bool ensures result { not s.contains("\t") }
fn p_dollar(s: Str) -> Bool ensures result { not s.contains("\$") }
fn p_ctrl(s: Str) -> Bool ensures result { s.chars().all(fn(c: Str) -> Bool { c.code() >= 32 }) }
fn p_cr(s: Str) -> Bool ensures result { s.chars().all(fn(c: Str) -> Bool { c.code() != 13 }) }
fn p_bmp(s: Str) -> Bool ensures result { s.chars().all(fn(c: Str) -> Bool { c.code() < 65536 }) }
fn p_ascii(s: Str) -> Bool ensures result { s.chars().all(fn(c: Str) -> Bool { c.code() < 128 }) }
"#;
    for seed in [1, 2, 3] {
        let r = props(src, seed);
        for (name, s) in summary(&r) {
            assert_eq!(s, "R002", "{name} passed with seed {seed}");
        }
    }
    // Still deterministic for a seed.
    let shown = |r: &Report| -> Vec<String> {
        r.functions
            .iter()
            .map(|f| match &f.outcome {
                Outcome::Failed(d, _) => d.notes.join("|"),
                _ => String::new(),
            })
            .collect()
    };
    assert_eq!(shown(&props(src, 7)), shown(&props(src, 7)));
}

#[test]
fn passing_properties_say_how_many_cases_met_requires() {
    // programs/DOGFOOD.md, F6: "ok (200 cases)" did not say how many inputs met `requires`.
    let src = "fn small(n: Int) -> Int
    requires n % 7 == 3
    ensures result == n
{
    n
}

fn any(n: Int) -> Int
    ensures result == n
{
    n
}
";
    let r = props(src, DEFAULT_SEED);
    let small = r.functions.iter().find(|f| f.name == "small").unwrap();
    let Outcome::Passed { cases, tried } = small.outcome else {
        panic!("small did not pass")
    };
    assert!(tried > cases, "{tried} {cases}");
    assert_eq!(
        small.cases_text().unwrap(),
        format!("{tried} cases, {cases} met `requires`")
    );
    let any = r.functions.iter().find(|f| f.name == "any").unwrap();
    assert_eq!(any.cases_text().unwrap(), format!("{DEFAULT_CASES} cases"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("props-met-requires");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.drc"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(&dir)
        .args(["test", "p.drc", "--props", "--verbose"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!(
            "props small ... ok ({tried} cases, {cases} met `requires`)\n"
        )),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("props any ... ok ({DEFAULT_CASES} cases)\n")),
        "{stdout}"
    );
}

#[test]
fn the_replay_command_is_always_the_fix() {
    // programs/DOGFOOD.md, F16: the replay command was the fix of one failure and a note of
    // the next, when that error had a fix of its own.
    let src = "fn d(n: Int) -> Int ensures true { 10 / n }
fn h(n: Int) -> Int ensures result > 0 { n * 2 }
";
    let r = props(src, DEFAULT_SEED);
    for name in ["d", "h"] {
        let (d, _) = failure(&r, name);
        assert_eq!(
            d.fix.as_deref(),
            Some(format!("replay with `drics test p.drc --props --seed 1 --only {name}`").as_str()),
            "{name}"
        );
        assert!(
            d.notes.iter().all(|n| !n.starts_with("replay with")),
            "{:?}",
            d.notes
        );
    }
    let (d, _) = failure(&r, "d");
    assert_eq!(d.code, "R004");
    assert!(
        d.notes
            .iter()
            .any(|n| n == "to fix it: check the divisor first, or add `requires divisor != 0`"),
        "{:?}",
        d.notes
    );
}

// ---------- 0.9.10: generators for `Bytes` and `Set` (RFC 0011, 4.1 and 4.4) ----------

#[test]
fn bytes_and_sets_are_generated() {
    let src = r#"fn roundtrip(s: Str) -> Bool ensures result {
    s.bytes().utf8() == Ok(s)
}

fn union_len(a: Set<Int>, b: Set<Int>) -> Int ensures result >= a.len() and result >= b.len() {
    a.union(b).len()
}

fn sorted(a: Set<Str>) -> Bool ensures result {
    let xs = a.to_list()
    xs == xs.sort() and xs == xs.unique()
}

fn bytes_len(b: Bytes) -> Int ensures result == b.len() {
    b.slice(0, b.len()).len()
}

fn short(b: Bytes) -> Int ensures result < 3 {
    b.len()
}
"#;
    let r = props(src, DEFAULT_SEED);
    assert_eq!(
        summary(&r),
        vec![
            ("roundtrip".to_string(), "ok".to_string()),
            ("union_len".to_string(), "ok".to_string()),
            ("sorted".to_string(), "ok".to_string()),
            ("bytes_len".to_string(), "ok".to_string()),
            ("short".to_string(), "R002".to_string()),
        ]
    );
    // The failing case shrinks to the simplest Bytes that breaks it.
    let (_, cx) = failure(&r, "short");
    assert!(cx.contains(r#""args":{"b":{"Bytes":[0,0,0]}}"#), "{cx}");
}
