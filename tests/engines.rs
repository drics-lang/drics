//! The bytecode VM against the tree-walker, the reference semantics: the same programs run
//! under `DRICS_ENGINE=tree` and `DRICS_ENGINE=vm` must give the same exit code, stdout and
//! stderr, and the same run-time errors with the same messages and spans. A representative
//! set of the repository's files here; `bench/perf/diff_engines.py` runs every file, and
//! `tests/vm_fuzz.rs` random programs.

use std::path::{Path, PathBuf};
use std::process::Command;

use drics::interp::{Engine, Interp, TestResult};

const ENGINES: [&str; 2] = ["tree", "vm"];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh directory under `target/`, for one test.
fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("engines-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `drics args` in `dir` on one engine: (exit code, stdout, stderr).
fn drics(dir: &Path, engine: &str, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_drics"));
    c.current_dir(dir)
        .args(args)
        .env("DRICS_ENGINE", engine)
        .env_remove("DRICS_VM_REPORT");
    for (k, v) in env {
        c.env(k, v);
    }
    let out = c.output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Runs `drics args` on both engines, requires the same outcome, and returns it.
fn same(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let tree = drics(dir, "tree", args, env);
    let vm = drics(dir, "vm", args, env);
    assert_eq!(
        tree,
        vm,
        "`drics {}` differs between the engines",
        args.join(" ")
    );
    tree
}

#[test]
fn representative_files_give_the_same_results_on_both_engines() {
    let root = repo();
    let mut files: Vec<String> = vec![
        "examples/features.drc",
        "examples/hello.drc",
        "examples/mistakes.drc",
        "examples/shop.drc",
        "examples/modules/shop.drc",
        "programs/loglens/loglens.drc",
        "programs/rules/rules.drc",
        "programs/todo/todo.drc",
        "tests/engines/order.drc",
        "bench/perf/progs/hello.drc",
        "bench/perf/progs/parser.drc",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mut refs: Vec<String> = std::fs::read_dir(root.join("bench/reference"))
        .unwrap()
        .map(|e| {
            format!(
                "bench/reference/{}",
                e.unwrap().file_name().to_string_lossy()
            )
        })
        .filter(|f| f.ends_with(".drc"))
        .collect();
    refs.sort();
    files.extend(refs);
    let todo = workdir("todo").join("todo.txt");
    let todo = todo.to_string_lossy().into_owned();
    for f in &files {
        for cmd in ["check", "run", "test"] {
            // The to-do list program writes its file: start from none, on each engine.
            let _ = std::fs::remove_file(&todo);
            let tree = drics(&root, "tree", &[cmd, f], &[("TODO_FILE", &todo)]);
            let _ = std::fs::remove_file(&todo);
            let vm = drics(&root, "vm", &[cmd, f], &[("TODO_FILE", &todo)]);
            assert_eq!(tree, vm, "`drics {cmd} {f}` differs between the engines");
        }
    }
}

#[test]
fn the_order_of_evaluation_and_value_semantics_are_the_tree_walkers() {
    let (code, out, err) = same(&repo(), &["run", "tests/engines/order.drc"], &[]);
    assert_eq!(code, 0, "{err}");
    let want = [
        "y 6 x 10",
        "xs [1, 202, 3] i 2",
        "q.x 1 p.x 9",
        "lens 3 4",
        "f 11",
        "a 1 b 20",
        "k 2 zs [1, 2, 3]",
        "fs 10 0",
        "o Outer { p: Point { x: 0, y: 42 }, tag: \"t\" }",
        "rs [Point { x: 3, y: 40 }, Point { x: 0, y: 40 }]",
        "m {\"a\": 6, \"b\": 12}",
        "total 19",
        "Some((1, 1)) None",
        "Ok(3) Err(\"not an integer: \\\"x\\\"\")",
        "uw 2 3",
        "olléh",
        "[1, 2, 3] [99, 2, 3] Some(3) [99, 2]",
        "[2, 3] 123",
        "cond true x 1",
        "one",
        "at 0,0",
    ];
    assert_eq!(out.lines().collect::<Vec<_>>(), want);
    let (code, out, err) = same(&repo(), &["test", "tests/engines/order.drc"], &[]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        format!("{out}{err}").contains("expect failed: bump(1) == 3"),
        "{out}{err}"
    );
}

/// Programs that pass `drics check` and stop with a run-time error: each must stop with
/// the same code, message, span and notes on both engines.
#[test]
fn run_time_errors_are_the_same_on_both_engines() {
    let dir = workdir("errors");
    let cases: &[(&str, &str, &str)] = &[
        (
            "R003",
            "run",
            "fn main() uses Io {\n    let a = 9223372036854775807\n    let mut t = 0\n    t += a\n    t += 1\n    print(t)\n}\n",
        ),
        (
            "R003",
            "run",
            "fn sq(n: Int) -> Int {\n    n * n\n}\n\nfn main() uses Io {\n    print(sq(4000000000))\n}\n",
        ),
        (
            "R003",
            "run",
            "fn main() uses Io {\n    let m = -9223372036854775807 - 1\n    print(-m)\n}\n",
        ),
        (
            "R003",
            "run",
            "fn main() uses Io {\n    print([9223372036854775807, 1].sum())\n}\n",
        ),
        (
            "R003",
            "run",
            "fn main() uses Io {\n    let mut f = 1.0\n    for i in range(0, 40) {\n        f = f * 10.0\n    }\n    print(f.to_int())\n}\n",
        ),
        (
            "R004",
            "run",
            "fn div(a: Int, b: Int) -> Int {\n    a / b\n}\n\nfn main() uses Io {\n    print(div(7, 0))\n}\n",
        ),
        (
            "R004",
            "run",
            "fn main() uses Io {\n    let mut i = 3\n    while i >= 0 {\n        print(10 % i)\n        i -= 1\n    }\n}\n",
        ),
        (
            "R005",
            "run",
            "fn main() uses Io {\n    let xs = [1, 2, 3]\n    let mut i = 0\n    while true {\n        print(xs[i])\n        i += 1\n    }\n}\n",
        ),
        (
            "R005",
            "run",
            "fn main() uses Io {\n    let mut xs = [1, 2, 3]\n    xs[3] = 4\n}\n",
        ),
        (
            "R005",
            "run",
            "fn main() uses Io {\n    let mut xs = [[1], [2]]\n    xs[1][1] += 4\n}\n",
        ),
        (
            "R005",
            "run",
            "fn main() uses Io {\n    print(\"abc\".slice(1, 9))\n}\n",
        ),
        (
            "R001",
            "run",
            "fn half(n: Int) -> Int\n    requires n % 2 == 0\n{\n    n / 2\n}\n\nfn main() uses Io {\n    print(half(4))\n    print(half(3))\n}\n",
        ),
        (
            "R002",
            "run",
            "fn inc(n: Int) -> Int\n    ensures result > n\n{\n    if n > 5 {\n        return n\n    }\n    n + 1\n}\n\nfn main() uses Io {\n    print(inc(1))\n    print(inc(9))\n}\n",
        ),
        (
            "R009",
            "run",
            "fn down(n: Int) -> Int {\n    if n == 0 {\n        return 0\n    }\n    down(n - 1) + 1\n}\n\nfn main() uses Io {\n    print(down(100))\n    print(down(20000))\n}\n",
        ),
        (
            "R010",
            "run",
            "fn main() uses Io {\n    for i in range(0, 20000000) {\n        print(i)\n    }\n}\n",
        ),
        (
            "R013",
            "run",
            "fn main() uses Io {\n    let mut m: Map<Str, Int> = Map()\n    m[\"a\"] = 1\n    print(m[\"b\"])\n}\n",
        ),
        (
            "R008",
            "test",
            "fn twice(n: Int) -> Int {\n    n * 2\n}\n\ntest \"doubles\" {\n    expect twice(2) == 4\n    expect twice(3) == 7\n}\n",
        ),
        (
            "R014",
            "test",
            "fn parse(s: Str) -> Result<Int, Str> {\n    let n = s.parse_int()?\n    Ok(n)\n}\n\ntest \"parses\" {\n    let v = parse(\"x\")?\n    expect v == 1\n}\n",
        ),
    ];
    for (i, (code, cmd, src)) in cases.iter().enumerate() {
        let file = format!("case{i}.drc");
        std::fs::write(dir.join(&file), src).unwrap();
        let (_, out, err) = same(&dir, &[cmd, &file], &[]);
        let all = format!("{out}{err}");
        assert!(
            all.contains(&format!("[{code}]")),
            "case {i} should stop with {code}:\n{all}"
        );
    }
}

/// The effect journal and the sandbox: R015, R016 and R017, on both engines.
#[test]
fn the_journal_and_the_sandbox_are_the_same_on_both_engines() {
    let dir = workdir("journal");
    let app = "fn load(path: Str) -> Result<Str, Str> uses File {\n    read_file(path)\n}\n\nfn main() -> Result<Unit, Str> uses Io, File, Env {\n    let who = env_var(\"WHO\").unwrap_or(\"nobody\")\n    print(\"hello ${who}\")\n    let data = load(\"data.txt\")?\n    for line in data.lines() {\n        print(line)\n    }\n    Ok(())\n}\n\ntest \"counts the lines\" uses File {\n    let data = load(\"data.txt\")?\n    expect data.lines().len() == 2\n    let more = load(\"other.txt\")?\n    expect more == \"\"\n}\n";
    std::fs::write(dir.join("app.drc"), app).unwrap();
    std::fs::write(dir.join("data.txt"), "a\nb\n").unwrap();
    for engine in ENGINES {
        let (code, _, err) = drics(
            &dir,
            engine,
            &["run", "app.drc", "--record", &format!("{engine}.json")],
            &[("WHO", "ada")],
        );
        assert_eq!(code, 0, "{err}");
    }
    let tree = std::fs::read_to_string(dir.join("tree.json")).unwrap();
    let vm = std::fs::read_to_string(dir.join("vm.json")).unwrap();
    assert_eq!(tree, vm, "the recorded traces differ");
    // Replay matches; replay of a changed program diverges (R016).
    let (code, _, _) = same(&dir, &["replay", "app.drc", "tree.json", "--check"], &[]);
    assert_eq!(code, 0);
    let changed = app.replace("load(\"data.txt\")?", "load(\"moved.txt\")?");
    std::fs::write(dir.join("changed.drc"), changed).unwrap();
    let (_, _, err) = same(&dir, &["replay", "changed.drc", "tree.json"], &[]);
    assert!(err.contains("[R016]"), "{err}");
    // The fakes have no answer for the second file (R017).
    let (_, out, err) = same(&dir, &["test", "app.drc", "--fakes", "tree.json"], &[]);
    assert!(format!("{out}{err}").contains("[R017]"), "{out}{err}");
    // The sandbox denies a read outside the granted paths (R015).
    let (_, _, err) = same(
        &dir,
        &["run", "app.drc", "--allow", "Io,Env,File:./other.txt"],
        &[],
    );
    assert!(err.contains("[R015]"), "{err}");
    let (code, out, _) = same(
        &dir,
        &["run", "app.drc", "--allow", "Io,Env,File:./data.txt"],
        &[],
    );
    assert_eq!((code, out.as_str()), (0, "hello nobody\na\nb\n"));
}

#[test]
fn property_tests_are_the_same_on_both_engines() {
    let dir = workdir("props");
    let src = "fn clamp(n: Int, lo: Int, hi: Int) -> Int\n    requires lo <= hi\n    ensures result >= lo and result <= hi\n{\n    if n < lo {\n        return lo\n    }\n    if n > hi {\n        return hi\n    }\n    n\n}\n\nfn bad_abs(n: Int) -> Int\n    ensures result >= 0\n{\n    if n < -1000 {\n        return n\n    }\n    if n < 0 {\n        return -n\n    }\n    n\n}\n\nfn spin(n: Int) -> Int\n    requires n >= 0\n{\n    let mut t = 0\n    let mut i = 0\n    while i < n {\n        t += i % 3\n        i += 1\n    }\n    t\n}\n";
    std::fs::write(dir.join("p.drc"), src).unwrap();
    let (_, out, err) = same(&dir, &["test", "p.drc", "--props"], &[]);
    assert!(format!("{out}{err}").contains("bad_abs"), "{out}{err}");
    same(
        &dir,
        &["test", "p.drc", "--props=extreme", "--seed", "7"],
        &[],
    );
    same(&repo(), &["test", "examples/shop.drc", "--props"], &[]);
}

/// What running `src` without checking it first shows, on one engine: `main`'s outcome and
/// output, then each test's. This reaches the run-time checks that checked programs never
/// reach (R006, R007, R011, R012, R018), which both engines keep as defense in depth.
fn unchecked(src: &str, engine: Engine) -> String {
    let prog = drics::parser::parse_program(src).expect("parses");
    let mut it = Interp::new(&prog, false);
    it.engine = engine;
    let main = if prog.fns.iter().any(|f| f.name == "main") {
        format!("{:?}", it.run_main().map(|v| v.repr()))
    } else {
        String::new()
    };
    let mut out = format!("{main}\n{:?}\n", it.output);
    for t in &prog.tests {
        match it.run_test(t) {
            TestResult::Pass => out.push_str("pass\n"),
            TestResult::Fail(d) => out.push_str(&format!("{d:?}\n")),
        }
    }
    out
}

#[test]
fn unchecked_programs_fail_the_same_way_on_both_engines() {
    let cases: &[(&str, &str)] = &[
        ("R006", "fn main() uses Io {\n    print(1 + \"a\")\n}\n"),
        (
            "R006",
            "fn f(n: Int) -> Int {\n    n\n}\n\nfn main() uses Io {\n    print(f(\"no\"))\n}\n",
        ),
        (
            "R006",
            "fn f(n: Int) -> Str {\n    n\n}\n\nfn main() uses Io {\n    print(f(1))\n}\n",
        ),
        (
            "R006",
            "fn main() uses Io {\n    let mut x = 1\n    x = \"s\"\n}\n",
        ),
        ("R006", "fn main() uses Io {\n    let x: Int = \"s\"\n}\n"),
        ("R006", "fn main() uses Io {\n    let x = 1\n    x = 2\n}\n"),
        (
            "R006",
            "fn main() uses Io {\n    if 1 {\n        print(1)\n    }\n}\n",
        ),
        (
            "R006",
            "fn main() uses Io {\n    while \"s\" {\n        print(1)\n    }\n}\n",
        ),
        ("R006", "fn main() uses Io {\n    print(1 and true)\n}\n"),
        (
            "R006",
            "fn main() uses Io {\n    print(true or 2)\n    print(false or 2)\n}\n",
        ),
        ("R006", "fn main() uses Io {\n    print(not 3)\n}\n"),
        (
            "R006",
            "fn main() uses Io {\n    let f = 3\n    print(f(1))\n}\n",
        ),
        (
            "R006",
            "fn main() uses Io {\n    for x in 5 {\n        print(x)\n    }\n}\n",
        ),
        ("R006", "fn main() uses Io {\n    print(nothing)\n}\n"),
        (
            "R006",
            "fn f(a: Int, b: Int) -> Int {\n    a + b\n}\n\nfn main() uses Io {\n    print(f(1))\n}\n",
        ),
        (
            "R006",
            "fn main() uses Io {\n    let g = fn(x: Int) -> Int { x }\n    print(g(1, 2))\n}\n",
        ),
        (
            "R006",
            "fn main() uses Io {\n    let g = fn(x: Int) -> Str { x }\n    print(g(1))\n}\n",
        ),
        ("R006", "fn main() uses Io {\n    print(3?)\n}\n"),
        (
            "R006",
            "fn main() uses Io {\n    print([1].map(fn(x) { x } == fn(x) { x }))\n}\n",
        ),
        (
            "R007",
            "enum E {\n    A,\n    B,\n}\n\nfn main() uses Io {\n    let v = B\n    print(match v {\n        A => 1,\n    })\n}\n",
        ),
        (
            "R007",
            "fn main() uses Io {\n    let (a, b) = (1, 2, 3)\n    print(a)\n}\n",
        ),
        (
            "R011",
            "type P {\n    x: Int\n}\n\nfn main() uses Io {\n    let p = P { y: 1 }\n    print(p)\n}\n",
        ),
        (
            "R011",
            "type P {\n    x: Int\n}\n\nfn main() uses Io {\n    let p = P { x: 1 }\n    print(p.z)\n}\n",
        ),
        (
            "R012",
            "fn run(f: Fn(Int) -> Int uses Io) -> Int {\n    f(1)\n}\n\nfn main() uses Io {\n    print(run(fn(x: Int) -> Int uses Io {\n        print(x)\n        x\n    }))\n}\n",
        ),
        (
            "R012",
            "fn quiet() -> Int {\n    print(1)\n    1\n}\n\nfn main() uses Io {\n    print(quiet())\n}\n",
        ),
        (
            "R018",
            "fn f(n: Int) -> Int {\n    n + ?rest\n}\n\nfn main() uses Io {\n    print(f(1))\n}\n",
        ),
        (
            "R018",
            "fn main() uses Io {\n    let x = 1\n    print(_)\n}\n",
        ),
        (
            "R008",
            "fn f() -> Int {\n    expect 1 == 2\n    1\n}\n\nfn main() uses Io {\n    print(f())\n}\n",
        ),
        (
            "R006",
            "fn f() -> Int {\n    expect 1\n    1\n}\n\nfn main() uses Io {\n    print(f())\n}\n",
        ),
        (
            "R006",
            "fn f() -> Int {\n    break\n    1\n}\n\nfn main() uses Io {\n    print(f())\n}\n",
        ),
        (
            "R006",
            "fn main() uses Io {\n    let mut m = Map()\n    m[1] = 1\n    m[\"a\"] = 2\n}\n",
        ),
        ("R006", "fn main() uses Io {\n    f().x = 1\n}\n"),
        (
            "R006",
            "fn main() uses Io {\n    let xs = [1]\n    xs.push(2)\n}\n",
        ),
    ];
    for (i, (code, src)) in cases.iter().enumerate() {
        let tree = unchecked(src, Engine::Tree);
        let vm = unchecked(src, Engine::Vm);
        assert_eq!(tree, vm, "case {i} differs between the engines:\n{src}");
        assert!(
            tree.contains(&format!("code: \"{code}\"")),
            "case {i} should stop with {code}:\n{tree}"
        );
    }
}

/// The effect leaks of proofs/FINDINGS.md F-07, which the checker rejects since 0.9.8 (E033,
/// decision 3A), still stop at run time with R006 when run unchecked, before the effect
/// happens: the run-time check stays as a second line of defense.
#[test]
fn effect_leaks_the_checker_rejects_still_stop_at_run_time() {
    let leaks = [
        // A mixed list (join2.drc).
        "fn pure_apply(h: Fn(Int) -> Int) -> Int {\n    h(1)\n}\n\nfn ignore(h: Fn(Int) -> Int uses Io) -> Int {\n    0\n}\n\nfn noisy(n: Int) -> Int uses Io {\n    print(\"side effect\")\n    n\n}\n\nfn sneaky() -> Int {\n    let fs = [pure_apply, ignore]\n    let f = fs[0]\n    f(noisy)\n}\n\nfn main() uses Io {\n    print(sneaky())\n}\n",
        // A return type (sub.drc).
        "fn pure_apply(h: Fn(Int) -> Int) -> Int {\n    h(1)\n}\n\nfn noisy(n: Int) -> Int uses Io {\n    print(\"side effect\")\n    n\n}\n\nfn pick() -> Fn(Fn(Int) -> Int uses Io) -> Int {\n    pure_apply\n}\n\nfn sneaky() -> Int {\n    let f = pick()\n    f(noisy)\n}\n\nfn main() uses Io {\n    print(sneaky())\n}\n",
    ];
    for (i, src) in leaks.iter().enumerate() {
        let prog = drics::frontend(src).0.expect("parses");
        assert!(
            drics::check(&prog).iter().any(|d| d.code == "E033"),
            "case {i} should be rejected with E033"
        );
        let tree = unchecked(src, Engine::Tree);
        let vm = unchecked(src, Engine::Vm);
        assert_eq!(tree, vm, "case {i} differs between the engines");
        assert!(tree.contains("code: \"R006\""), "case {i}: {tree}");
        assert!(!tree.contains("side effect"), "case {i}: {tree}");
    }
}

/// What the VM cannot lower (an or-pattern that binds names, `break` outside a loop; the
/// checker refuses both) runs on the tree-walker, one function at a time, and calls in
/// and out of it work as usual.
#[test]
fn functions_the_vm_cannot_lower_run_on_the_tree_walker() {
    let src = "enum Shape {\n    Circle(Int),\n    Square(Int),\n    Empty,\n}\n\nfn size(s: Shape) -> Int {\n    match s {\n        Circle(n) | Square(n) => twice(n),\n        Empty => 0,\n    }\n}\n\nfn stop() -> Int {\n    break\n    1\n}\n\nfn twice(n: Int) -> Int {\n    n * 2\n}\n\nfn main() uses Io {\n    print(twice(size(Square(21))))\n    print(size(Circle(1)) + size(Empty))\n    print(stop())\n}\n";
    let tree = unchecked(src, Engine::Tree);
    let vm = unchecked(src, Engine::Vm);
    assert_eq!(tree, vm);
    assert!(tree.contains("[\"84\", \"2\"]"), "{tree}");
}

/// `DRICS_ENGINE` picks the engine (the VM by default) and `DRICS_VM_REPORT` says what
/// the VM lowered.
#[test]
fn drics_engine_picks_the_engine() {
    let dir = workdir("switch");
    let src = "fn f(n: Int) -> Int {\n    n * 2\n}\n\nfn main() uses Io {\n    print(f(21))\n}\n";
    std::fs::write(dir.join("p.drc"), src).unwrap();
    let report = [("DRICS_VM_REPORT", "1")];
    for engine in ["vm", ""] {
        let (code, out, err) = drics(&dir, engine, &["run", "p.drc"], &report);
        assert_eq!((code, out.as_str()), (0, "42\n"));
        assert!(err.contains("vm: `f` lowered"), "{err}");
        assert!(err.contains("vm: `main` lowered"), "{err}");
    }
    let (code, out, err) = drics(&dir, "tree", &["run", "p.drc"], &report);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "42\n", ""));
    let (code, out, _) = drics(&dir, "vm", &["run", "p.drc"], &[]);
    assert_eq!((code, out.as_str()), (0, "42\n"));
}

// ---------- `drics build` (RFC 0010, stages 1 and 2, an early stage) against the VM ----------

/// Whether a C compiler is there for `drics build`; when not, says so, so a test that needs
/// one reports that it could not run rather than passing in silence.
fn have_cc(test: &str) -> bool {
    match drics::native::find_compiler() {
        Ok(_) => true,
        Err(d) => {
            eprintln!(
                "note: {test}: no C compiler, so `drics build` was not tested ({})",
                d.msg
            );
            false
        }
    }
}

/// Builds `file` in `dir` with `drics build` at `opt`, runs the binary, and returns what it
/// shows: (exit code, stdout, stderr).
fn native(dir: &Path, file: &str, opt: &str) -> (i32, String, String) {
    let exe = format!("{}{opt}.bin", file.trim_end_matches(".drc"));
    let (code, _, err) = drics(dir, "vm", &["build", file, "-o", &exe, opt], &[]);
    assert_eq!(code, 0, "`drics build {file}` failed:\n{err}");
    let out = Command::new(dir.join(&exe))
        .current_dir(dir)
        .env("DRICS_LEAK_CHECK", "1")
        .output()
        .unwrap();
    let _ = std::fs::remove_file(dir.join(&exe));
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// `file`, built natively at `-O0` and `-O2`, shows exactly what `drics run` shows on the VM.
fn native_same(dir: &Path, file: &str) -> (i32, String, String) {
    let vm = drics(dir, "vm", &["run", file], &[]);
    for opt in ["-O0", "-O2"] {
        let n = native(dir, file, opt);
        assert_eq!(
            vm, n,
            "`drics build {file} {opt}` differs from `drics run {file}`"
        );
    }
    vm
}

#[test]
fn native_builds_of_the_subset_agree_with_the_vm() {
    if !have_cc("native_builds_of_the_subset_agree_with_the_vm") {
        return;
    }
    let dir = workdir("native-subset");
    let root = repo();
    for p in ["fib", "loop_sum"] {
        let f = format!("{p}.drc");
        std::fs::copy(root.join("bench/perf/progs").join(&f), dir.join(&f)).unwrap();
        let (code, out, _) = native_same(&dir, &f);
        assert_eq!(code, 0);
        assert_eq!(
            out,
            if p == "fib" {
                "1964180\n"
            } else {
                "13499989500002\n"
            }
        );
    }
    let cases: &[&str] = &[
        // Functions, recursion, `return`, `if` as a value, Bool operators.
        "fn gcd(a: Int, b: Int) -> Int {\n    if b == 0 {\n        return a\n    }\n    gcd(b, a % b)\n}\n\nfn odd(n: Int) -> Bool {\n    n % 2 != 0\n}\n\nfn main() uses Io {\n    print(gcd(1071, 462))\n    let big = if gcd(10, 4) > 1 { 100 } else { 0 }\n    print(big)\n    print(odd(3) and not odd(4))\n    print(odd(4) or false)\n    print(true < false)\n    print(true >= false)\n}\n",
        // Loops: `while`, `for ... in range`, `break`, `continue`, `let mut`, compound assignment.
        "fn main() uses Io {\n    let mut total = 0\n    for i in range(0, 100) {\n        if i % 3 == 0 {\n            continue\n        }\n        if i > 50 {\n            break\n        }\n        total += i\n    }\n    print(total)\n    let mut n = 27\n    let mut steps = 0\n    while n != 1 {\n        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 }\n        steps += 1\n    }\n    print(steps)\n    for j in range(5, 2) {\n        print(j)\n    }\n    for k in range(-2, 1) {\n        print(k)\n    }\n}\n",
        // Floats, as the VM prints them.
        "fn mean(a: Float, b: Float) -> Float {\n    (a + b) / 2.0\n}\n\nfn main() uses Io {\n    print(0.1 + 0.2)\n    print(mean(1.0, 2.0))\n    print(1.0 / 3.0)\n    print(-0.0)\n    print(100000000000000000000.0 * 1000.0)\n    print(0.000001 / 7.0)\n    print(5.5 % 2.0)\n    print(-(2.5))\n    let mut x = 1.0\n    for i in range(0, 30) {\n        x = x * 1.7 - 0.3\n    }\n    print(x)\n    print(x > 1000.0)\n    print(0.1 + 0.2 == 0.3)\n}\n",
        // Unit, a function without `-> T`, `eprint`, and a value of Unit printed.
        "fn shout(n: Int) uses Io {\n    print(n * 10)\n}\n\nfn nothing() -> Unit {\n    ()\n}\n\nfn main() uses Io {\n    shout(4)\n    let u = nothing()\n    print(u)\n    print(u == ())\n    eprint(7)\n    print(8)\n}\n",
        // Shadowing, blocks as values, and variables read before a later operand changes them.
        "fn main() uses Io {\n    let x = 1\n    let y = {\n        let x = 10\n        x * 2\n    }\n    print(x + y)\n    let mut a = 5\n    let b = a + {\n        a = 100\n        1\n    }\n    print(b)\n    print(a)\n}\n",
    ];
    for (i, src) in cases.iter().enumerate() {
        let f = format!("case{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (code, out, err) = native_same(&dir, &f);
        assert_eq!(code, 0, "case {i}: {err}");
        assert!(!out.is_empty(), "case {i}");
    }
}

#[test]
fn native_run_time_errors_are_the_vms_byte_for_byte() {
    if !have_cc("native_run_time_errors_are_the_vms_byte_for_byte") {
        return;
    }
    let dir = workdir("native-errors");
    let cases: &[(&str, &str)] = &[
        (
            "R003",
            "fn main() uses Io {\n    let a = 9223372036854775807\n    let mut t = 0\n    t += a\n    print(t)\n    t += 1\n    print(t)\n}\n",
        ),
        (
            "R003",
            "fn sq(n: Int) -> Int {\n    n * n\n}\n\nfn main() uses Io {\n    print(sq(3))\n    print(sq(4000000000))\n}\n",
        ),
        (
            "R003",
            "fn main() uses Io {\n    let m = -9223372036854775807 - 1\n    print(m)\n    print(-m)\n}\n",
        ),
        (
            "R003",
            "fn main() uses Io {\n    let m = -9223372036854775807 - 1\n    let d = -1\n    print(m / d)\n}\n",
        ),
        (
            "R003",
            "fn main() uses Io {\n    let m = -9223372036854775807 - 1\n    print(m % (-1))\n}\n",
        ),
        (
            "R003",
            "fn main() uses Io {\n    let m = -9223372036854775807\n    print(m - 2)\n}\n",
        ),
        (
            "R004",
            "fn div(a: Int, b: Int) -> Int {\n    a / b\n}\n\nfn main() uses Io {\n    print(div(7, 2))\n    print(div(7, 0))\n}\n",
        ),
        (
            "R004",
            "fn main() uses Io {\n    let mut i = 3\n    while i >= 0 {\n        print(10 % i)\n        i -= 1\n    }\n}\n",
        ),
        ("R004", "fn main() uses Io {\n    print(10 / 0)\n}\n"),
        (
            "R004",
            "fn main() uses Io {\n    let z = 0.0\n    print(1.5 / 2.0)\n    print(1.5 / z)\n}\n",
        ),
        ("R004", "fn main() uses Io {\n    print(1.5 % (-0.0))\n}\n"),
        (
            "R009",
            "fn down(n: Int) -> Int {\n    if n == 0 {\n        return 0\n    }\n    down(n - 1) + 1\n}\n\nfn main() uses Io {\n    print(down(100))\n    print(down(9998))\n    print(down(9999))\n}\n",
        ),
        (
            "R009",
            "fn ping(n: Int) -> Int {\n    pong(n + 1)\n}\n\nfn pong(n: Int) -> Int {\n    if n > 100000 {\n        return n\n    }\n    ping(n + 1)\n}\n\nfn main() uses Io {\n    print(ping(0))\n}\n",
        ),
        (
            "R010",
            "fn main() uses Io {\n    for i in range(0, 20000000) {\n        print(i)\n    }\n}\n",
        ),
        (
            "R010",
            "fn main() uses Io {\n    let lo = -9223372036854775807\n    for i in range(lo, 9223372036854775807) {\n        print(i)\n    }\n}\n",
        ),
    ];
    for (i, (code, src)) in cases.iter().enumerate() {
        let f = format!("err{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (exit, _, err) = native_same(&dir, &f);
        assert_eq!(exit, 1, "case {i}: {err}");
        assert!(
            err.starts_with(&format!("error[{code}]")),
            "case {i} should stop with {code}:\n{err}"
        );
    }
}

#[test]
fn native_floats_print_as_the_vm_prints_them() {
    if !have_cc("native_floats_print_as_the_vm_prints_them") {
        return;
    }
    let dir = workdir("native-floats");
    // Random bit patterns, written as Drics literals (Rust's shortest form, which reads back
    // exactly), and values made by arithmetic.
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut src = String::from("fn main() uses Io {\n");
    let mut n = 0;
    while n < 3000 {
        let bits = next();
        let x = match n % 3 {
            0 => f64::from_bits(bits),
            1 => (bits >> 11) as f64 / (1u64 << 53) as f64 * 10f64.powi((bits % 40) as i32 - 20),
            _ => (bits % 2_000_000) as f64 / 7.0 - 100_000.0,
        };
        if !x.is_finite() {
            continue;
        }
        let mut lit = format!("{}", x.abs());
        if !lit.contains('.') {
            lit.push_str(".0");
        }
        if x.is_sign_negative() {
            lit = format!("(-{lit})");
        }
        src.push_str(&format!("    print({lit})\n"));
        n += 1;
    }
    src.push_str("    let mut x = 1.0\n    let mut i = 0\n    while i < 1000 {\n        x = x * 1.37 + 0.1 / (x + 0.3)\n        if x > 1000000.0 {\n            x = x / 999983.0\n        }\n        print(x)\n        print(x / 7.0)\n        print(-x * 0.001)\n        i += 1\n    }\n}\n");
    std::fs::write(dir.join("floats.drc"), &src).unwrap();
    let (code, out, err) = native_same(&dir, "floats.drc");
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.lines().count(), 6000);
}

/// Stage 2, the memory model (RFC 0010, 0.9.6): strings, lists, records (flat and boxed),
/// tuples, enums (one that holds itself, too), `Option`, `Result`, `match` and `?`, with
/// value semantics kept by copy-on-write, each built at -O0 and -O2 and run with the leak
/// check on, against the VM.
#[test]
fn native_memory_model_agrees_with_the_vm() {
    if !have_cc("native_memory_model_agrees_with_the_vm") {
        return;
    }
    let dir = workdir("native-memory");
    let root = repo();
    for p in ["records", "listops", "strings", "parser"] {
        let f = format!("{p}.drc");
        std::fs::copy(root.join("bench/perf/progs").join(&f), dir.join(&f)).unwrap();
        let (code, out, err) = native_same(&dir, &f);
        assert_eq!((code, err.as_str()), (0, ""), "{p}");
        assert!(!out.is_empty(), "{p}");
    }
    std::fs::write(dir.join("cow.drc"), COW).unwrap();
    let (code, out, err) = native_same(&dir, "cow.drc");
    assert_eq!((code, err.as_str()), (0, ""));
    // A copy made before a change in place keeps the old value.
    assert!(
        out.starts_with("[1, 2, 3] [10, 2, 3, 4]\n[[1], [2, 3]] [[7], [2, 3, 9]]\n"),
        "{out}"
    );
    assert!(out.contains("Big { a: 1, b: 2, c: 3, d: 4, e: 5, name: \"big\" } Big { a: 1, b: 2, c: 3, d: 4, e: 50, name: \"big!\" }\n"), "{out}");
    assert!(out.contains("Err(\"missing 5\") Ok(7)\n"), "{out}");
    // A `for` over a string, `.chars()` or `.split()` walks the string with no list, and keeps
    // the string it started with when the loop changes the variable; the last case is R006.
    std::fs::write(dir.join("walk.drc"), WALK).unwrap();
    let (code, out, err) = native_same(&dir, "walk.drc");
    assert_eq!(code, 1);
    assert!(out.starts_with("héllo,wörld,,xhéllo,wörld,,x\n"), "{out}");
    assert!(
        out.contains("a,b,a,b\n[]\n[a]\n[]\n[]\n[]\n<>\n<a>\n"),
        "{out}"
    );
    assert!(
        err.starts_with("error[R006]: `split` needs a non-empty Str separator"),
        "{err}"
    );
    // A call that borrows one variable for two parameters, or reads it again for a third.
    // Floats inside lists, records, enums and tuples: -0.0, NaN, and the orders of `==`, `<`,
    // `min`, `.contains()` and `.min()`, each as the VM has them.
    std::fs::write(dir.join("floats.drc"), FLOATS).unwrap();
    let (code, out, _) = native_same(&dir, "floats.drc");
    assert_eq!(code, 0);
    assert!(out.starts_with("inf NaN false false true\n"), "{out}");
    std::fs::write(dir.join("alias.drc"), ALIAS).unwrap();
    let (code, out, _) = native_same(&dir, "alias.drc");
    assert_eq!((code, out.as_str()), (0, "abcabc\nxyxy!\n6\n[1, 2]\n"));
    std::fs::write(dir.join("tree.drc"), TREE).unwrap();
    let (code, out, _) = native_same(&dir, "tree.drc");
    assert_eq!(code, 0);
    assert!(
        out.starts_with("[1, 2, 3, 4, 5, 8, 9]\n2\nNode(Node("),
        "{out}"
    );
}

const COW: &str = r#"type Point { x: Int, y: Int }
type Big { a: Int, b: Int, c: Int, d: Int, e: Int, name: Str }
enum Shape { Circle(Float), Rect(Int, Int), Named(Str, List<Int>), Empty }

fn area(s: Shape) -> Float {
    match s {
        Circle(r) => r * r * 3.0,
        Rect(w, h) => (w * h).to_float(),
        Named(n, xs) => n.len().to_float() + xs.len().to_float(),
        Empty => 0.0,
    }
}

fn bump(p: Point) -> Point {
    let mut q = p
    q.x = q.x + 1
    q
}

fn lookup(xs: List<Int>, i: Int) -> Option<Int> {
    xs.get(i)
}

fn need(xs: List<Int>, i: Int) -> Result<Int, Str> {
    match lookup(xs, i) {
        Some(v) => Ok(v),
        None => Err("missing ${i}"),
    }
}

fn total(xs: List<Int>) -> Result<Int, Str> {
    let a = need(xs, 0)?
    let b = need(xs, 5)?
    Ok(a + b)
}

fn main() uses Io {
    let a = [1, 2, 3]
    let mut b = a
    b.push(4)
    b[0] = 10
    print("${a} ${b}")
    let mut nested = [[1], [2, 3]]
    let keep = nested
    nested[1].push(9)
    nested[0][0] = 7
    print("${keep} ${nested}")
    let p = Point { x: 1, y: 2 }
    let q = bump(p)
    print("${p} ${q}")
    let big = Big { a: 1, b: 2, c: 3, d: 4, e: 5, name: "big" }
    let mut big2 = big
    big2.name = big2.name + "!"
    big2.e = 50
    print("${big} ${big2}")
    let shapes = [Circle(1.5), Rect(2, 3), Named("hi", [1, 2]), Empty]
    for s in shapes {
        print("${s} ${area(s)}")
    }
    print("${total([1, 2, 3])} ${total([1, 2, 3, 4, 5, 6])}")
    let t = (1, "two", [3.5])
    let (x, y, z) = t
    print("${t} ${x} ${y} ${z} ${t.1}")
    let mut s = ""
    for i in range(0, 5) {
        s = s + i.to_str() + ","
    }
    print(s)
    let words = "the quick  brown fox".split(" ")
    let v1 = "a-b-c".replace("-", "+")
    let v2 = "Hello".upper()
    let v3 = "  x ".trim()
    print("${words} ${words.len()} ${v1} ${v2} ${v3}")
    let v4 = "héllo".len()
    let v5 = "héllo".slice(1, 3)
    let v6 = "héllo".reverse()
    let v7 = "abc".index_of("c")
    print("${v4} ${v5} ${v6} ${v7}")
    let jn = ["a", "b"].join("-")
    print("${[3, 1, 2].min()} ${[3, 1, 2].max()} ${[1, 2, 3].sum()} ${[1, 2].reverse()} ${jn}")
    let v8 = "42".parse_int()
    let v9 = "4x".parse_int()
    print("${v8} ${v9} ${Some(3).unwrap_or(0)} ${None.unwrap_or(5)}")
    print("${1.5} ${0.1 + 0.2} ${100000000000000000000.0 * 100000000000000000000.0} ${-0.0} ${2.0 / 3.0}")
    let mut st: List<Str> = []
    st.push("a")
    st.push("b")
    let top = st.pop()
    print("${top} ${st} ${st.pop()} ${st.pop()}")
    let mut ins = [1, 2, 3]
    ins.insert(1, 9)
    let r = ins.remove(0)
    print("${ins} ${r}")
    let o: Option<Str> = Some("x")
    if let Some(v) = o {
        print("got ${v}")
    }
    let v10 = max("a", "b")
    let v11 = "A".code()
    print("${min(3, 4)} ${v10} ${from_code(65)} ${v11} ${[1, 2] + [3]}")
    let c1 = [Point { x: 1, y: 2 }] == [Point { x: 1, y: 2 }]
    let c2 = (1, "a") < (1, "b")
    print("${c1} ${c2} ${Rect(1, 2) == Rect(1, 2)}")
}
"#;

const WALK: &str = r#"fn main() uses Io {
    let mut s = "héllo,wörld,,x"
    for c in s.chars() {
        s = s + c
    }
    print(s)
    for c in s {
        s = s + "!"
    }
    print(s)
    let mut t = "a,b"
    for p in t.split(",") {
        t = t + "," + p
        print(p)
    }
    print(t)
    for p in ",a,,".split(",") {
        print("[${p}]")
    }
    for p in "".split(",") {
        print("[${p}]")
    }
    for p in "aaa".split("aa") {
        print("<${p}>")
    }
    let parts = "x y".split(" ")
    for p in parts {
        print(p)
    }
    print(parts)
    for c in "" {
        print("never")
    }
    let sep = ""
    for p in "ab".split(sep) {
        print(p)
    }
}
"#;

const FLOATS: &str = r#"type R { f: Float, s: Str }
enum E { V(Float), W }
fn main() uses Io {
    let big = 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0 * 100000000000000000000.0
    let nan = big - big
    let z = 0.0
    let nz = -0.0
    print("${big} ${nan} ${nan == nan} ${nan < 1.0} ${z == nz}")
    let a = [z]
    let b = [nz]
    let c = [nan]
    print("${a == b} ${a < b} ${b < a} ${c == c} ${c < a} ${a < c} ${[1.0] < [2.0]}")
    let r1 = R { f: z, s: "a" }
    let r2 = R { f: nz, s: "a" }
    print("${r1 == r2} ${V(nan) == V(nan)} ${(nan, 1) == (nan, 1)} ${(z, 1) < (nz, 2)}")
    print("${[nan, 1.0].contains(nan)} ${[z].contains(nz)} ${[nan, 1.0].index_of(1.0)}")
    print("${min(z, nz)} ${max(z, nz)} ${min(nan, 1.0)} ${max(1.0, nan)} ${[3.0, nan, 1.0].min()} ${[3.0, nan, 1.0].max()}")
    print("${[nz, z].min()} ${[z, nz].max()} ${min([z], [nz])} ${min((nan, 1), (1.0, 2))}")
    match Some(nz) {
        Some(x) => print("${x}"),
        None => print("none"),
    }
}
"#;

const ALIAS: &str = r#"fn two(a: Str, b: Str) -> Str {
    a + b
}
fn three(a: List<Int>, b: List<Int>, c: Int) -> Int {
    a.len() + b.len() + c
}
fn main() uses Io {
    let s = "ab" + "c"
    print(two(s, s))
    let t = "x" + "y"
    let u = two(t, t + "!")
    print(u)
    let xs = [1, 2]
    print(three(xs, xs, xs.len()))
    let mut ys = [1]
    let n = three(ys, ys, 0)
    ys.push(n)
    print(ys)
}
"#;

const TREE: &str = r#"enum Tree { Leaf, Node(Tree, Int, Tree) }
type Pair { a: Tree, b: List<Tree> }
fn insert(t: Tree, v: Int) -> Tree {
    match t {
        Leaf => Node(Leaf, v, Leaf),
        Node(l, x, r) => if v < x { Node(insert(l, v), x, r) } else { Node(l, x, insert(r, v)) },
    }
}
fn walk(t: Tree) -> List<Int> {
    match t {
        Leaf => [],
        Node(l, x, r) => walk(l) + [x] + walk(r),
    }
}
fn main() uses Io {
    let mut t = Leaf
    for v in [5, 3, 8, 1, 4, 9, 2] { t = insert(t, v) }
    print(walk(t))
    let p = Pair { a: t, b: [Leaf, t] }
    print(p.b.len())
    print(t)
}
"#;

/// The run-time errors that stage 2 reaches, each as the VM reports it, byte for byte: the
/// message, the place, the fix and the exit code.
#[test]
fn native_memory_errors_are_the_vms_byte_for_byte() {
    if !have_cc("native_memory_errors_are_the_vms_byte_for_byte") {
        return;
    }
    let dir = workdir("native-memory-errors");
    let cases: &[(&str, &str)] = &[
        (
            "R005",
            r#"fn main() uses Io {
    let xs = [1, 2]
    let i = 3
    print(xs[i])
}
"#,
        ),
        (
            "R005",
            r#"fn main() uses Io {
    let s = "héllo"
    print(s[9])
}
"#,
        ),
        (
            "R005",
            r#"fn main() uses Io {
    print(0)
    let mut xs = [[1], [2]]
    xs[1][4] = 3
}
"#,
        ),
        (
            "R005",
            r#"fn main() uses Io {
    print("abc".slice(2, 9))
}
"#,
        ),
        (
            "R005",
            r#"fn main() uses Io {
    print([1, 2].slice_from(5))
}
"#,
        ),
        (
            "R005",
            r#"fn main() uses Io {
    print(0)
    let mut xs = [1]
    xs.insert(4, 2)
}
"#,
        ),
        (
            "R005",
            r#"fn main() uses Io {
    print(0)
    let mut xs = [1]
    xs.remove(4)
}
"#,
        ),
        (
            "R006",
            r#"fn main() uses Io {
    print("ab".code())
}
"#,
        ),
        (
            "R006",
            r#"fn main() uses Io {
    print(from_code(55296))
}
"#,
        ),
        (
            "R003",
            r#"fn main() uses Io {
    let x = 10000000000000000000000.0
    print(x.to_int())
}
"#,
        ),
        (
            "R010",
            r#"fn main() uses Io {
    print("ab".repeat(-1))
}
"#,
        ),
        (
            "R006",
            r#"fn main() uses Io {
    print("ab".split(""))
}
"#,
        ),
        (
            "R003",
            r#"fn main() uses Io {
    print(0)
    let mut x = 9223372036854775807
    x = x + 1
}
"#,
        ),
        (
            "R004",
            r#"fn main() uses Io {
    let z = 0
    print(10 / z)
}
"#,
        ),
        (
            "R009",
            r#"fn f(n: Int) -> Int {
    f(n + 1) + 1
}
fn main() uses Io {
    print(f(0))
}
"#,
        ),
        (
            "main returned Err",
            r#"type P { x: Int, s: Str }
fn main() -> Result<Int, P> uses Io {
    print("before")
    Err(P { x: 1, s: "bad" })
}
"#,
        ),
        (
            "R010",
            r#"fn main() uses Io {
    for i in range(0, 9000000000000) { print(i) }
}
"#,
        ),
        (
            "R003",
            r#"fn main() uses Io {
    let x = -9223372036854775807 - 1
    print(x.abs())
}
"#,
        ),
        (
            "R003",
            r#"fn main() uses Io {
    print([9223372036854775807, 1].sum())
}
"#,
        ),
    ];
    for (i, (code, src)) in cases.iter().enumerate() {
        let f = format!("e{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (exit, _, err) = native_same(&dir, &f);
        assert_eq!(exit, 1, "case {i}: {err}");
        let want = if code.starts_with('R') {
            format!("error[{code}]")
        } else {
            code.to_string()
        };
        assert!(err.contains(&want), "case {i}: {err}");
    }
}

/// `DRICS_LEAK_CHECK=1` makes a native binary count its heap objects and fail (exit 3) when
/// any is left at exit; without it, nothing is checked.
#[test]
fn native_leak_check_finds_a_leak() {
    let Ok(cc) = drics::native::find_compiler() else {
        let _ = have_cc("native_leak_check_finds_a_leak");
        return;
    };
    let dir = workdir("native-leak");
    std::fs::write(
        dir.join("p.drc"),
        "fn main() uses Io {\n    let s = \"ab\" + 1.to_str()\n    print(s)\n}\n",
    )
    .unwrap();
    let (code, _, err) = drics(&dir, "vm", &["build", "p.drc", "--emit-c"], &[]);
    assert_eq!(code, 0, "{err}");
    let c = std::fs::read_to_string(dir.join("p.c")).unwrap();
    let head = "static U drc_main(uint32_t d) {\n";
    assert!(c.contains(head), "{c}");
    // The program as built is clean; with one string that is never freed, it is not.
    for (leak, want) in [(false, 0), (true, 3)] {
        let src = if leak {
            c.replace(head, &format!("{head}    (void)drc_int_str(12345);\n"))
        } else {
            c.clone()
        };
        let exe = dir.join(if leak { "leaky" } else { "clean" });
        cc.compile(&src, &exe, "-O0").unwrap();
        let run = |check: &str| {
            Command::new(&exe)
                .env("DRICS_LEAK_CHECK", check)
                .output()
                .unwrap()
        };
        let out = run("1");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "ab1\n");
        assert_eq!(out.status.code(), Some(want), "leak {leak}");
        let err = String::from_utf8_lossy(&out.stderr);
        if leak {
            assert_eq!(
                err,
                "drics: leak check: 1 heap object(s) were not freed at exit; this is a bug in `drics build`\n"
            );
        } else {
            assert_eq!(err, "");
        }
        assert_eq!(run("0").status.code(), Some(0));
    }
}

/// What stage 1 refused (the cases its refusal test had), built by stage 2: each shows what
/// `drics run` shows.
#[test]
fn native_builds_what_stage_one_refused() {
    if !have_cc("native_builds_what_stage_one_refused") {
        return;
    }
    let dir = workdir("native-stage-one");
    let cases: &[(&str, &str)] = &[
        (
            "fn main() uses Io {\n    let xs = [1, 2, 3]\n    print(xs[0])\n}\n",
            "1\n",
        ),
        ("fn main() uses Io {\n    print(\"hi\")\n}\n", "hi\n"),
        (
            "fn main() uses Io {\n    let n = 3\n    print(n.abs())\n}\n",
            "3\n",
        ),
        (
            "fn f(s: Str) -> Int {\n    1\n}\n\nfn main() uses Io {\n    print(f(\"a\"))\n}\n",
            "1\n",
        ),
        (
            "fn main() uses Io {\n    let n = 2\n    let k = match n {\n        2 => 1,\n        _ => 0,\n    }\n    print(k)\n}\n",
            "1\n",
        ),
        ("fn main() uses Io {\n    print(max(1, 2))\n}\n", "2\n"),
        (
            "fn main() uses Io {\n    let mut t = 0\n    for i in [1, 2] {\n        t += i\n    }\n    print(t)\n}\n",
            "3\n",
        ),
    ];
    for (i, (src, want)) in cases.iter().enumerate() {
        let f = format!("s{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (code, out, err) = native_same(&dir, &f);
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, *want, ""),
            "case {i}"
        );
    }
}

#[test]
fn the_sum_of_an_empty_float_list_is_a_float_on_every_engine() {
    let dir = workdir("float-sum");
    std::fs::write(
        dir.join("s.drc"),
        "fn total(xs: List<Float>) -> Float {\n    xs.sum()\n}\n\nfn main() uses Io {\n    let e: List<Float> = []\n    print(e.sum())\n    print(total(e) + 0.25)\n    let ints: List<Int> = []\n    print(ints.sum())\n    print([[1.5], []].map(fn(xs) { xs.sum() }))\n}\n",
    )
    .unwrap();
    let want = (0, "0.0\n0.25\n0\n[1.5, 0.0]\n".to_string(), String::new());
    assert_eq!(same(&dir, &["run", "s.drc"], &[]), want);
    if have_cc("the_sum_of_an_empty_float_list_is_a_float_on_every_engine") {
        assert_eq!(native_same(&dir, "s.drc"), want);
    }
}

#[test]
fn native_builds_what_stage_two_refused() {
    if !have_cc("native_builds_what_stage_two_refused") {
        return;
    }
    let dir = workdir("native-stage-two");
    // Each was refused by `drics build` 0.9.6 (`drics_build_refuses_what_it_does_not_compile_yet`).
    let cases: &[(&str, &str)] = &[
        (
            "fn main() uses Io {\n    let mut m: Map<Str, Int> = Map()\n    m[\"a\"] = 1\n    print(m)\n}\n",
            "{\"a\": 1}\n",
        ),
        (
            "fn main() uses Io {\n    let xs = [1, 2, 3]\n    print(xs.map(fn(x) { x * 2 }))\n}\n",
            "[2, 4, 6]\n",
        ),
        (
            "fn main() uses Io {\n    let f = fn(x: Int) { x + 1 }\n    print(f(1))\n}\n",
            "2\n",
        ),
        (
            "fn twice(n: Int) -> Int {\n    n * 2\n}\n\nfn main() uses Io {\n    let f = twice\n    print(f(2))\n}\n",
            "4\n",
        ),
        (
            "fn first<T>(xs: List<T>) -> Option<T> {\n    xs.first()\n}\n\nfn main() uses Io {\n    print(first([1]))\n}\n",
            "Some(1)\n",
        ),
        (
            "fn main() uses Io {\n    let xs = [3, 1]\n    print(xs.sort())\n}\n",
            "[1, 3]\n",
        ),
        (
            "fn main() uses Io {\n    let xs = [1.5, 2.0]\n    print(xs.sum())\n}\n",
            "3.5\n",
        ),
        (
            "fn half(n: Int) -> Int\n    requires n > 0\n{\n    n / 2\n}\n\nfn main() uses Io {\n    print(half(2))\n}\n",
            "1\n",
        ),
    ];
    for (i, (src, want)) in cases.iter().enumerate() {
        let f = format!("s{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (code, out, err) = native_same(&dir, &f);
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, *want, ""),
            "case {i}"
        );
    }
}

/// Stage 3 (0.9.7): broken contracts, a deep recursion through a function value, a missing map
/// key and a BigInt division by zero stop a native binary exactly as they stop the VM.
#[test]
fn native_stage_three_errors_are_the_vms_byte_for_byte() {
    if !have_cc("native_stage_three_errors_are_the_vms_byte_for_byte") {
        return;
    }
    let dir = workdir("native-stage-three-errors");
    let cases: &[(&str, &str)] = &[
        (
            "R001",
            r#"fn half(n: Int) -> Int
    requires n % 2 == 0
{
    n / 2
}
fn main() uses Io {
    print(half(4))
    print(half(5))
}
"#,
        ),
        (
            "R002",
            r#"fn bad(n: Int) -> Int
    ensures result > n
{
    n - 1
}
fn main() uses Io {
    print(bad(3))
}
"#,
        ),
        (
            "R001",
            r#"fn half(a: Int, b: Str) -> Int
    requires a > 0
{
    a
}
fn main() uses Io {
    let f = half
    print(f(1, "x"))
    print(f(0, "y"))
}
"#,
        ),
        (
            "R009",
            r#"fn rec(f: Fn(Int) -> Int, n: Int) -> Int {
    if n == 0 { 0 } else { f(n) + rec(f, n - 1) }
}
fn main() uses Io {
    let g = fn(x) { x }
    print(rec(g, 100))
    print(rec(g, 20000))
}
"#,
        ),
        (
            "R013",
            r#"fn main() uses Io {
    let mut m: Map<Str, Int> = Map()
    m["a"] = 1
    print(m["a"])
    print(m["zz"])
}
"#,
        ),
        (
            "R013",
            r#"fn main() uses Io {
    let mut m: Map<Int, List<Int>> = Map()
    m[1] = [1]
    m[1].push(2)
    print(m)
    m[2].push(3)
}
"#,
        ),
        (
            "R004",
            r#"fn main() uses Io {
    print(big(5) / big(0))
}
"#,
        ),
    ];
    for (i, (code, src)) in cases.iter().enumerate() {
        let f = format!("e{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (exit, _, err) = native_same(&dir, &f);
        assert_eq!(exit, 1, "case {i}: {err}");
        assert!(err.contains(&format!("error[{code}]")), "case {i}: {err}");
    }
}

/// RFC 0010, Q7: a debug build checks every contract; `drics build --release` checks only the
/// `requires` of `pub` functions.
#[test]
fn native_release_profile_checks_only_public_requires() {
    if !have_cc("native_release_profile_checks_only_public_requires") {
        return;
    }
    let dir = workdir("native-release-profile");
    let src = "pub fn half(n: Int) -> Int\n    requires n % 2 == 0\n{\n    n / 2\n}\n\nfn third(n: Int) -> Int\n    requires n % 3 == 0\n{\n    n / 3\n}\n\nfn bad(n: Int) -> Int\n    ensures result > n\n{\n    n - 1\n}\n\nfn main() uses Io {\n    print(third(4))\n    print(bad(3))\n    print(half(3))\n}\n";
    std::fs::write(dir.join("p.drc"), src).unwrap();
    // The VM, and a debug build, stop at the first broken contract.
    let (code, out, err) = native_same(&dir, "p.drc");
    assert_eq!((code, out.as_str()), (1, ""), "{err}");
    assert!(
        err.starts_with("error[R001]") && err.contains("`third`"),
        "{err}"
    );
    // A release build skips the private `requires` and the `ensures`, and stops at the public one.
    let (code, out, err) = native(&dir, "p.drc", "--release");
    assert_eq!((code, out.as_str()), (1, "1\n2\n"), "{err}");
    assert!(
        err.starts_with("error[R001]") && err.contains("`half`"),
        "{err}"
    );
}

#[test]
fn drics_build_refuses_what_it_does_not_compile_yet() {
    let dir = workdir("native-refuse");
    // Stage 1 (0.9.5) refused lists, strings, `.abs()`, a `Str` parameter, `match`, `max` and
    // a `for` loop over a list; stage 2 (0.9.6) builds them, and
    // `native_builds_what_stage_one_refused` checks them against the VM. Stage 3 (0.9.7)
    // builds maps, `.map()`, function literals, functions used as values, generic functions,
    // `.sort()`, `.sum()` of a `List<Float>` and contracts, which stage 2 refused here;
    // `native_builds_what_stage_two_refused` checks those. What stays outside the subset is
    // refused here.
    let cases: &[(&str, &str, &str)] = &[
        (
            "a parameter of the type `Box<Int>`",
            "type Box<T> { v: T }\n\nfn get(b: Box<Int>) -> Int {\n    b.v\n}\n\nfn main() uses Io {\n    print(get(Box { v: 1 }))\n}\n",
            "3:8",
        ),
        (
            "records",
            "type P {\n    x: Int\n}\n\nfn get(p: P) -> Int {\n    p.x\n}\n\nfn main() uses Io {\n    print(1)\n}\n\nfn other() -> Int {\n    get(P { x: 1 })\n}\n",
            "0:0",
        ),
        (
            "the generic function `first` used as a value",
            "fn first<T>(xs: List<T>) -> Option<T> {\n    xs.first()\n}\n\nfn main() uses Io {\n    let f = first\n    print(f([1]))\n}\n",
            "6:13",
        ),
        (
            "`expect`",
            "fn main() uses Io {\n    expect 1 == 1\n    print(1)\n}\n",
            "2:5",
        ),
        (
            "the built-in function `read_file`",
            "fn main() uses Io, File {\n    print(read_file(\"x\"))\n}\n",
            "2:11",
        ),
    ];
    for (i, (what, src, place)) in cases.iter().enumerate() {
        let f = format!("r{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (code, out, err) = drics(&dir, "vm", &["build", &f, "-o", "never"], &[]);
        if *place == "0:0" {
            // Unreachable from `main`, so not refused: only what `main` reaches counts.
            assert!(!err.contains("E651"), "case {i}: {err}");
            let _ = std::fs::remove_file(dir.join("never"));
            continue;
        }
        assert_eq!(code, 1, "case {i}: {out}{err}");
        assert!(
            err.starts_with(&format!(
                "error[E651]: `drics build` does not support {what}"
            )),
            "case {i}: {err}"
        );
        assert!(
            err.contains(&format!(" --> {f}:{place}\n")),
            "case {i}: {err}"
        );
        assert!(
            err.contains("= fix: run the program with `drics run`"),
            "case {i}: {err}"
        );
        assert!(!dir.join("never").exists(), "case {i}");
    }
    // A program with no `main` stops as `drics run` stops it (R000).
    std::fs::write(dir.join("nomain.drc"), "fn f() -> Int {\n    1\n}\n").unwrap();
    let run = drics(&dir, "vm", &["run", "nomain.drc"], &[]);
    let build = drics(&dir, "vm", &["build", "nomain.drc"], &[]);
    assert_eq!(run, build);
    assert!(run.2.starts_with("error[R000]"), "{}", run.2);
    // A program that does not check is not built.
    std::fs::write(
        dir.join("bad.drc"),
        "fn main() uses Io {\n    print(nope)\n}\n",
    )
    .unwrap();
    let (code, _, err) = drics(&dir, "vm", &["build", "bad.drc"], &[]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E001]"), "{err}");
}

#[test]
fn drics_build_without_a_c_compiler_says_how_to_get_one() {
    let dir = workdir("native-no-cc");
    std::fs::write(
        dir.join("hi.drc"),
        "fn main() uses Io {\n    print(1 + 2)\n}\n",
    )
    .unwrap();
    let (code, out, err) = drics(
        &dir,
        "vm",
        &["build", "hi.drc"],
        &[("DRICS_CC", "no-such-compiler-for-drics")],
    );
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        err.starts_with(
            "error[E650]: `drics build` needs a C compiler, and none was found (DRICS_CC is `no-such-compiler-for-drics`"
        ),
        "{err}"
    );
    assert!(err.contains("sudo apt install gcc"), "{err}");
    assert!(err.contains("`drics run` needs no C compiler"), "{err}");
    assert!(!dir.join("hi").exists());
    // `drics run` needs none, and `--emit-c` writes the C without one.
    let (code, out, _) = drics(
        &dir,
        "vm",
        &["run", "hi.drc"],
        &[("DRICS_CC", "no-such-compiler-for-drics")],
    );
    assert_eq!((code, out.as_str()), (0, "3\n"));
    let (code, _, err) = drics(
        &dir,
        "vm",
        &["build", "hi.drc", "--emit-c"],
        &[("DRICS_CC", "no-such-compiler-for-drics")],
    );
    assert_eq!(code, 0, "{err}");
    let c = std::fs::read_to_string(dir.join("hi.c")).unwrap();
    assert!(
        c.contains("drc_print_i") && c.contains("int main(void)"),
        "{c}"
    );
    // With no PATH at all, every place it looks is named.
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_drics"));
    let out = cmd
        .current_dir(&dir)
        .args(["build", "hi.drc"])
        .env_remove("DRICS_CC")
        .env("PATH", "")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(
        err.contains("none of cc, gcc, clang and zig is on the PATH"),
        "{err}"
    );
}

/// Decision 4A (proofs/FINDINGS.md F-06): an error while a contract is checked is the
/// contract's failure (R001 or R002, with the error as a note), and a step limit stops a
/// contract that does not finish; the same on the tree-walker, the VM and native code.
#[test]
fn contracts_that_fail_or_do_not_finish_are_contract_failures_on_every_engine() {
    let dir = workdir("contract-failures");
    let stops = "inside the contract: error";
    let steps = "did not finish within 1000000 steps";
    let cases: &[(&str, &str, &str)] = &[
        // A division by zero (f05c.drc), in `requires` and in `ensures`.
        (
            "R001",
            "inside the contract: error[R004]: division by zero",
            "fn check(x: Int) -> Int\n    requires 10 / x == 0\n{\n    1\n}\n\nfn main() uses Io {\n    print(check(20))\n    print(check(0))\n}\n",
        ),
        (
            "R002",
            "inside the contract: error[R004]: division by zero",
            "fn half(n: Int) -> Int\n    ensures 10 / result > 0\n{\n    n / 2\n}\n\nfn main() uses Io {\n    print(half(5))\n    print(half(1))\n}\n",
        ),
        // An index out of bounds.
        (
            "R001",
            "inside the contract: error[R005]",
            "fn third(xs: List<Int>) -> Int\n    requires xs[2] > 0\n{\n    xs[2]\n}\n\nfn main() uses Io {\n    print(third([1, 2, 3]))\n    print(third([1]))\n}\n",
        ),
        // f11.drc (a record that holds a function on itself) is E107 at check time since
        // 0.9.25 (F-11, option 1): see `a_type_in_its_own_function_argument_*` below.
        // A contract broken inside a contract.
        (
            "R001",
            "inside the contract: error[R001]: contract broken: `pos` requires `n > 0`",
            "fn pos(n: Int) -> Bool\n    requires n > 0\n{\n    true\n}\n\nfn f(n: Int) -> Int\n    requires pos(n)\n{\n    n\n}\n\nfn main() uses Io {\n    print(f(1))\n    print(f(0))\n}\n",
        ),
        // Loops and calls that do not finish in time.
        (
            "R001",
            steps,
            "fn forever(n: Int) -> Bool {\n    let mut i = 0\n    while i >= 0 {\n        i = (i + 1) % 1000\n    }\n    true\n}\n\nfn ok(n: Int) -> Int\n    requires forever(n)\n{\n    n\n}\n\nfn main() uses Io {\n    print(ok(1))\n}\n",
        ),
        (
            "R002",
            steps,
            "fn fib(n: Int) -> Int {\n    if n < 2 {\n        return n\n    }\n    fib(n - 1) + fib(n - 2)\n}\n\nfn f(n: Int) -> Int\n    ensures fib(result) >= 0\n{\n    n\n}\n\nfn main() uses Io {\n    print(f(10))\n    print(f(40))\n}\n",
        ),
        (
            "R001",
            steps,
            "fn total(n: Int) -> Int {\n    let mut t = 0\n    for i in range(0, n) {\n        t += i % 2\n    }\n    t\n}\n\nfn f(n: Int) -> Int\n    requires total(n) >= 0\n{\n    n\n}\n\nfn main() uses Io {\n    print(f(900000))\n    print(f(2000000))\n}\n",
        ),
    ];
    let cc = have_cc("contracts_that_fail_or_do_not_finish_are_contract_failures_on_every_engine");
    for (i, (code, note, src)) in cases.iter().enumerate() {
        let f = format!("c{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (exit, _, err) = same(&dir, &["run", &f], &[]);
        assert_eq!(exit, 1, "case {i}: {err}");
        assert!(
            err.starts_with(&format!("error[{code}]: contract failed: ")),
            "case {i} should stop with {code}:\n{err}"
        );
        assert!(err.contains(note), "case {i}:\n{err}");
        assert!(
            err.contains(stops) || err.contains(steps),
            "case {i}:\n{err}"
        );
        if cc {
            native_same(&dir, &f);
        }
    }
}

/// The F-11 program, f11.drc: a record that holds a function on itself, with no recursion in
/// sight. Before 0.9.25 it ran, and its contract stopped at the call-depth limit.
const F11: &str = "type Loop {\n    f: Fn(Loop) -> Bool\n}\n\nfn spin(x: Loop) -> Bool {\n    let g = x.f\n    g(x)\n}\n\nfn ok(n: Int) -> Int\n    requires spin(Loop { f: spin })\n{\n    n\n}\n\nfn main() uses Io {\n    print(ok(1))\n}\n";

/// Since 0.9.25 (F-11, option 1, strict positivity) the checker rejects f11.drc with E107,
/// so it never runs (the expectation of this case was R001 with R009 inside the contract
/// until 0.9.25; the change is Hardik's, December 24, 2026).
#[test]
fn a_type_in_its_own_function_argument_is_a_check_time_error() {
    let dir = workdir("f11-checked");
    std::fs::write(dir.join("f11.drc"), F11).unwrap();
    let (exit, out, err) = same(&dir, &["run", "f11.drc"], &[]);
    assert_eq!(exit, 1, "{out}{err}");
    assert!(
        err.contains("error[E107]: `Loop` refers to itself inside a function argument (`f: Fn(Loop) -> Bool`)"),
        "{err}"
    );
    assert!(!err.contains("R009"), "{err}");
}

/// Run unchecked, f11.drc still stops on both engines: its contract fails (R001) with the
/// call-depth limit (R009) as the note, as every checked run did until 0.9.25. The run-time
/// guard stays as a second line of defense.
#[test]
fn a_type_in_its_own_function_argument_still_stops_at_run_time_unchecked() {
    let tree = unchecked(F11, Engine::Tree);
    let vm = unchecked(F11, Engine::Vm);
    assert_eq!(tree, vm);
    assert!(tree.contains("code: \"R001\""), "{tree}");
    assert!(
        tree.contains("calls nested more than 10000 deep, in `spin`"),
        "{tree}"
    );
}

/// R014 points at the `?` that stopped the test, not at the `test` line (DOGFOOD.md, F9).
#[test]
fn r014_points_at_the_question_mark_that_failed() {
    let dir = workdir("r014");
    let src = "fn f() -> Result<Int, Str> {\n    Err(\"no\")\n}\n\nfn g() -> Result<Int, Str> {\n    let x = f()?\n    Ok(x)\n}\n\ntest \"q\" {\n    let a = g()\n    expect a.is_err()\n    let b = f()?\n    expect b == 2\n}\n";
    std::fs::write(dir.join("r014.drc"), src).unwrap();
    let (code, out, err) = same(&dir, &["test", "r014.drc"], &[]);
    assert_eq!(code, 1, "{out}{err}");
    let all = format!("{out}{err}");
    assert!(all.contains("error[R014]"), "{all}");
    // Line 13, column 16: the `?` of `f()?` in the test, not `g`'s (line 6) or the
    // `test` line (10).
    assert!(all.contains("r014.drc:13:16"), "{all}");
}

/// Rebinding a list or a string, changing it and assigning it back, and an enum's payload
/// rebuilt by `match`: the VM moves a variable on its last use, and the tree-walker on
/// the shapes `let y = x`, `y = x` and `x = match x { ... }` (DOGFOOD.md, F2). Values
/// must stay values: a change through one name never shows through another.
#[test]
fn moves_on_the_last_use_keep_value_semantics() {
    let (code, out, err) = same(&repo(), &["run", "tests/engines/rebind.drc"], &[]);
    assert_eq!(code, 0, "{err}");
    let want = [
        "[1] [1, 2]",
        "[1, 2] [1, 2, 3]",
        "[0, 1, 2]",
        "[0, 1, 2] InArr([0, 1, 2, 0, 10])",
        "ab abc abcd",
        "100 101 é xxé",
        "[1] [1, 2]",
        "[0, 1, 2, 7]",
        "[0, 1, 2]",
        "[0, 1, 2] [0, 1, 2, 5] [9]",
        "[InArr([1, 2])]",
    ];
    assert_eq!(out.lines().collect::<Vec<_>>(), want);
    if have_cc("moves_on_the_last_use_keep_value_semantics") {
        let dir = workdir("rebind-native");
        std::fs::copy(
            repo().join("tests/engines/rebind.drc"),
            dir.join("rebind.drc"),
        )
        .unwrap();
        native_same(&dir, "rebind.drc");
    }
}

/// Fuzz seed 1000012858 (0.9.14), minimized: `let u = t`, then a loop with a `break` or a
/// `continue`, then a read of `t`. The tree-walker's scan for later reads stopped at the
/// jump and took `t`'s value, so it printed `((), ())` and `[]`.
#[test]
fn a_jump_between_a_copy_and_a_read_keeps_the_value() {
    let (code, out, err) = same(&repo(), &["run", "tests/engines/move_jump.drc"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        ["(3, 4) (3, 4)", "[1, 2] [1, 2]", "[5]", "[0]"]
    );
}

/// The copy-on-write cliffs of DOGFOOD.md, F2 and F3, on both engines: 100,000 rounds of
/// rebind-push-reassign on a list and on an enum's payload, `s += x`, indexing a
/// non-ASCII string, and `len()` and `slice()` of a long one. Each was quadratic (the
/// list alone took about 26 s on the VM in 0.9.8, the string index about 50 s); now the
/// whole program takes well under a second in a release build. The bound is loose, for
/// a debug build on a busy machine.
#[test]
fn rebinding_and_string_building_are_linear() {
    for engine in ENGINES {
        let t = std::time::Instant::now();
        let (code, out, err) = drics(&repo(), engine, &["run", "tests/engines/linear.drc"], &[]);
        let secs = t.elapsed().as_secs_f64();
        assert_eq!(code, 0, "{err}");
        assert_eq!(out, "100000 100000 100000 20000100000\n");
        assert!(secs < 30.0, "{engine}: {secs:.1} s");
    }
}

// ---------- `drics build` and the std-1 foundations (0.9.10, RFC 0011, 9.1 and 9.3) ----------

/// Runs `cmd` with `args` after it and `input` on its standard input: (exit code, stdout,
/// stderr).
fn run_with_input(mut cmd: Command, args: &[&str], input: &[u8]) -> (i32, String, String) {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut child = cmd
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn native_builds_the_prelude_functions_and_the_new_methods_as_the_vm_runs_them() {
    if !have_cc("native_builds_the_prelude_functions_and_the_new_methods_as_the_vm_runs_them") {
        return;
    }
    let dir = workdir("native-std1");
    let src = "fn show(xs: List<Float>) -> Str {\n    xs.map(fn(x: Float) -> Str { x.fixed(4) }).join(\" \")\n}\n\n\
fn main() uses Io, Env {\n    let a = args()\n    print(a)\n    print(a.len())\n    print(cwd().len() > 0)\n    print(env_vars().len() > 0)\n\
    let x = 2.5\n    print([x.floor(), x.ceil(), x.round(), (-2.5).round(), x.sqrt(), x.ln(), x.exp(), x.sin(), x.cos(), x.pow(1.5)])\n\
    print(show([0.1, -1.25, 1000000.0]))\n    print(3.14159.fixed(0))\n    print(2.pow(62))\n    print((-3).pow(3))\n    print(17.clamp(0, 10))\n    print((-5).clamp(0, 10))\n\
    print(\"  hi  \".trim_start() + \"|\" + \"  hi  \".trim_end() + \"|\")\n    print(\"prefix-rest\".strip_prefix(\"prefix-\"))\n    print(\"prefix-rest\".strip_suffix(\"nope\"))\n\
    print(\"file.drc\".strip_suffix(\".drc\"))\n    print(\"7\".pad_start(3, \"0\"))\n    print(\"ab\".pad_end(5, \"é\") + \"|\")\n    print(\"abc\".pad_start(1, \"x\"))\n\
    print(\"3.5\".parse_float())\n    print(\" -1e3 \".parse_float())\n    print(\"x\".parse_float())\n\
    let l = [1, 2, 3, 4, 5]\n    print(l.take(2))\n    print(l.drop(3))\n    print(l.take(9))\n    print(l.drop(9))\n    print(l.enumerate())\n    print(l.zip([\"a\", \"b\"]))\n\
    print([[1], [], [2, 3]].concat())\n    print([[\"s\"], [\"t\", \"u\"]].concat())\n    let mut m = Map()\n    m.insert(\"b\", [2])\n    m.insert(\"a\", [1])\n    print(m.entries())\n\
    match read_line() {\n        Some(s) => print(\"line: \" + s)\n        None => print(\"eof\")\n    }\n\
    match read_line() {\n        Some(s) => print(\"line: \" + s)\n        None => print(\"eof\")\n    }\n\
    match read_stdin() {\n        Ok(s) => print(\"rest: \" + s)\n        Err(e) => print(e)\n    }\n\
    match read_line() {\n        Some(s) => print(\"line: \" + s)\n        None => print(\"eof\")\n    }\n\
    eprint(\"bye\")\n    exit(3)\n    print(\"never\")\n}\n";
    std::fs::write(dir.join("std1.drc"), src).unwrap();
    let args = ["x", "y z", "-1"];
    let input = b"first\r\nsecond\nthird\nlast";
    let mut vm = Command::new(env!("CARGO_BIN_EXE_drics"));
    vm.current_dir(&dir)
        .env("DRICS_ENGINE", "vm")
        .args(["run", "std1.drc"]);
    let want = run_with_input(vm, &args, input);
    assert_eq!(want.0, 3, "{}", want.2);
    assert!(
        want.1
            .starts_with("[\"x\", \"y z\", \"-1\"]\n3\ntrue\ntrue\n"),
        "{}",
        want.1
    );
    assert!(
        want.1
            .ends_with("line: first\nline: second\nrest: third\nlast\neof\n"),
        "{}",
        want.1
    );
    assert_eq!(want.2, "bye\n");
    for opt in ["-O0", "-O2"] {
        let exe = format!("std1{opt}.bin");
        let (code, _, err) = drics(&dir, "vm", &["build", "std1.drc", "-o", &exe, opt], &[]);
        assert_eq!(code, 0, "{err}");
        let mut bin = Command::new(dir.join(&exe));
        bin.current_dir(&dir).env("DRICS_LEAK_CHECK", "1");
        let got = run_with_input(bin, &args, input);
        assert_eq!(
            want, got,
            "`drics build std1.drc {opt}` differs from `drics run`"
        );
    }
    // Invalid UTF-8: `read_stdin` names the byte, and `read_line` replaces it.
    let src = "fn main() uses Io {\n    print(read_line())\n    print(read_stdin())\n}\n";
    std::fs::write(dir.join("utf8.drc"), src).unwrap();
    let input = b"a\xffb\nok\xfe";
    let mut vm = Command::new(env!("CARGO_BIN_EXE_drics"));
    vm.current_dir(&dir)
        .env("DRICS_ENGINE", "vm")
        .args(["run", "utf8.drc"]);
    let want = run_with_input(vm, &[], input);
    assert_eq!(
        want,
        (
            0,
            "Some(\"a\u{fffd}b\")\nErr(\"standard input: invalid UTF-8 at byte 2\")\n".into(),
            String::new()
        )
    );
    let (code, _, err) = drics(&dir, "vm", &["build", "utf8.drc", "-o", "utf8.bin"], &[]);
    assert_eq!(code, 0, "{err}");
    let mut bin = Command::new(dir.join("utf8.bin"));
    bin.current_dir(&dir).env("DRICS_LEAK_CHECK", "1");
    assert_eq!(want, run_with_input(bin, &[], input));
}

#[test]
fn native_errors_of_the_new_methods_and_exit_are_the_vms_byte_for_byte() {
    if !have_cc("native_errors_of_the_new_methods_and_exit_are_the_vms_byte_for_byte") {
        return;
    }
    let dir = workdir("native-std1-errors");
    let cases: &[(&str, &str)] = &[
        ("R006", "print(2.pow(-1))"),
        ("R003", "print(3037000500.pow(2))"),
        ("R006", "print(5.clamp(3, 1))"),
        ("R006", "print(1.5.fixed(21))"),
        ("R006", "print(1.5.fixed(-1))"),
        ("R006", "print(\"a\".pad_start(3, \"xy\"))"),
        ("R006", "print(\"a\".pad_end(3, \"\"))"),
        ("R010", "print(\"a\".pad_start(99999999999, \"x\"))"),
        ("R006", "print([1].take(-2))"),
        ("R006", "print([1].drop(-1))"),
        ("R006", "exit(256)"),
        ("R006", "exit(-1)"),
    ];
    for (i, (code, body)) in cases.iter().enumerate() {
        let f = format!("e{i}.drc");
        let src = format!("fn main() uses Io {{\n    print(\"before\")\n    {body}\n}}\n");
        std::fs::write(dir.join(&f), src).unwrap();
        let (status, out, err) = native_same(&dir, &f);
        assert_eq!((status, out.as_str()), (1, "before\n"), "case {i}: {err}");
        assert!(
            err.starts_with(&format!("error[{code}]")),
            "case {i}: {err}"
        );
    }
    // `exit(0)` ends the run at once, with what was printed.
    std::fs::write(
        dir.join("ok.drc"),
        "fn main() uses Io {\n    print(1)\n    exit(0)\n    print(2)\n}\n",
    )
    .unwrap();
    assert_eq!(
        native_same(&dir, "ok.drc"),
        (0, "1\n".into(), String::new())
    );
}

#[test]
fn drics_build_refuses_set_bytes_and_the_newer_list_methods_naming_them() {
    let dir = workdir("native-refuse-std1");
    let cases: &[(&str, &str, &str)] = &[
        (
            "a variable of the type `Set<Int>`",
            "fn main() uses Io {\n    let s: Set<Int> = Set()\n    print(s.len())\n}\n",
            "2:12",
        ),
        (
            "the built-in function `Bytes.from_list`",
            "fn main() uses Io {\n    print(Bytes.from_list([1, 2]).len())\n}\n",
            "2:11",
        ),
        (
            "the method `.bytes()`",
            "fn main() uses Io {\n    print(\"ab\".bytes().len())\n}\n",
            "2:16",
        ),
        (
            "the method `.chunks()`",
            "fn main() uses Io {\n    print([1, 2, 3].chunks(2))\n}\n",
            "2:21",
        ),
        (
            "the method `.flat_map()`",
            "fn main() uses Io {\n    print([1].flat_map(fn(x: Int) -> List<Int> { [x, x] }))\n}\n",
            "2:15",
        ),
        (
            "the method `.unique()`",
            "fn main() uses Io {\n    print([1, 1].unique())\n}\n",
            "2:18",
        ),
    ];
    for (i, (what, src, place)) in cases.iter().enumerate() {
        let f = format!("s{i}.drc");
        std::fs::write(dir.join(&f), src).unwrap();
        let (code, out, err) = drics(&dir, "vm", &["build", &f, "-o", "never"], &[]);
        assert_eq!(code, 1, "case {i}: {out}{err}");
        assert!(
            err.starts_with(&format!(
                "error[E651]: `drics build` does not support {what} yet"
            )),
            "case {i}: {err}"
        );
        assert!(
            err.contains(&format!(" --> {f}:{place}\n")),
            "case {i}: {err}"
        );
        assert!(!dir.join("never").exists(), "case {i}");
    }
}

/// L004 retired (0.9.15): strings inside `${...}`, with escapes, braces and interpolations
/// of their own, give the same text on both engines and in native code (at -O0 and -O2,
/// with the leak check), and `drics fmt` keeps the file as it is.
#[test]
fn strings_inside_interpolations_agree_on_every_engine() {
    let (code, out, err) = same(&repo(), &["run", "tests/engines/nested_strings.drc"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        [
            "<x>",
            "n: a, b, c",
            "1",
            "q: <say \"hi\">",
            "brace: <}> and <{>",
            "nested: <in <deep a>>",
            "esc: tab\there",
            "abc",
        ]
    );
    let (code, _, err) = drics(
        &repo(),
        "vm",
        &["fmt", "--check", "tests/engines/nested_strings.drc"],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    if have_cc("strings_inside_interpolations_agree_on_every_engine") {
        let dir = workdir("nested-strings-native");
        std::fs::copy(
            repo().join("tests/engines/nested_strings.drc"),
            dir.join("n.drc"),
        )
        .unwrap();
        native_same(&dir, "n.drc");
    }
}

/// 0.9.26: the VM tests a pattern before it binds, binds into the registers, and on a last use
/// moves the parts nothing else shares. A tree, variants with counted fields, an option of a
/// tuple and a record are taken apart while other variables still share them, and each must
/// keep its value.
#[test]
fn taking_values_apart_leaves_shared_copies_whole() {
    let (code, out, err) = same(&repo(), &["run", "tests/engines/patterns.drc"], &[]);
    assert_eq!(code, 0, "{err}");
    let want = [
        "63 63 31 63",
        "Box(1, \"b\", [7]) Box(2, \"b+\", [7, 1]) Box(3, \"b++\", [7, 1, 2])",
        "Some((1, [1, 2])) [1, 2] [1, 2, 3]",
        "P { x: 1, tags: [\"a\"] } P { x: 1, tags: [\"a\"] } P { x: 2, tags: [\"a\"] }",
        "dot",
        "box 2",
        "Box(3, \"b++\", [7, 1, 2]) 2",
    ];
    assert_eq!(out.lines().collect::<Vec<_>>(), want);
}

/// 0.9.26: `chars()` and `s[i]` share one string for each ASCII character. Changing a
/// character taken out, in a variable or in a list, copies it first: the original string, the
/// list it came from, and the shared character itself keep their values.
#[test]
fn shared_characters_are_copied_before_they_change() {
    let (code, out, err) = same(&repo(), &["run", "tests/engines/shared_chars.drc"], &[]);
    assert_eq!(code, 0, "{err}");
    let want = [
        "[\"a\", \"b\", \"c\", \" \", \"é\", \"!\"] az bb [\"a\", \"b\", \"c!\", \" \", \"é\", \"!\"] a.b.c. .é.!.",
        "true é true 6",
        "[\"ab\"] [\"a\"]",
    ];
    assert_eq!(out.lines().collect::<Vec<_>>(), want);
}

/// RFC 0013 stage 2: `hashmap.HashMap` in insertion order, the same on the tree-walker and the
/// VM (and natively, when a C compiler is found): thousands of inserts, removals and
/// re-insertions that grow the table through several resizes, Int and Str keys, nested values,
/// and copies that stay apart after one is changed. The expected lines are what Python's `dict`
/// gives for the same steps.
#[test]
fn hashmap_agrees_on_every_engine() {
    let (code, out, err) = same(&repo(), &["run", "tests/engines/hashmap.drc"], &[]);
    assert_eq!(code, 0, "{err}");
    let want = [
        "2069 428992496",
        "[174, 999, 2652, 1701, 586, 2707, 2168, 1513]",
        "[8684, 18133, 1168, 2810, 18988, 12572, 13136, 8995]",
        "1380 187509797 true None Some(19133)",
        "[(2432, 5968), (2752, 5992), (174, -1)]",
        "1380 1380 false false false",
        "true",
        "true false true",
        "{\"the\": [0, 6, 10], \"quick\": [1], \"brown\": [2], \"fox\": [3], \"jumps\": [4], \"over\": [5], \"lazy\": [7], \"dog\": [8], \"and\": [9], \"cat\": [11]}",
        "{\"the\": [0, 6, 10, 100], \"quick\": [1], \"brown\": [2], \"jumps\": [4], \"over\": [5], \"lazy\": [7], \"dog\": [8], \"and\": [9], \"cat\": [11], \"fox\": [7], \"new\": [1, 2]}",
        "{\"the\": [0, 6, 10], \"quick\": [1], \"brown\": [2], \"fox\": [3], \"jumps\": [4], \"over\": [5], \"lazy\": [7], \"dog\": [8], \"and\": [9], \"cat\": [11]}",
        "[0, 6, 10]",
        "1578 698283934 [\"k2\", \"k3\", \"k4\", \"k6\", \"k7\"] [\"k0\", \"k10\", \"k1000\", \"k1001\", \"k1003\"]",
        "true false",
        "{} true 0",
    ];
    assert_eq!(out.lines().collect::<Vec<_>>(), want);
    let (code, _, err) = drics(
        &repo(),
        "vm",
        &["fmt", "--check", "tests/engines/hashmap.drc"],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    if have_cc("hashmap_agrees_on_every_engine") {
        let dir = workdir("hashmap-native");
        std::fs::copy(repo().join("tests/engines/hashmap.drc"), dir.join("h.drc")).unwrap();
        native_same(&dir, "h.drc");
    }
}
