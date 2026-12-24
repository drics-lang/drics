//! `std.random` and the `Random` label (RFC 0011, 3.1, 3.3 to 3.5 and 9.5; release 0.9.14):
//! every function on both engines, `--seed` and the seeded `Rng` agreeing, a seeded run's trace
//! byte for byte, the hermetic default of `drics test`, record and replay, fakes, grants and
//! denial, and native code refusing the module (E651).

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("random-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drics(engine: &str, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(repo())
        .args(args)
        .env("DRICS_ENGINE", engine)
        .env_remove("DRICS_VM_REPORT")
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn same(args: &[&str]) -> (i32, String, String) {
    let tree = drics("tree", args);
    let vm = drics("vm", args);
    assert_eq!(
        tree,
        vm,
        "`drics {}` differs between the engines",
        args.join(" ")
    );
    vm
}

fn program(name: &str, src: &str) -> String {
    let dir = workdir(name);
    let path = dir.join("main.drc");
    std::fs::write(&path, src).unwrap();
    path.to_string_lossy().into_owned()
}

const SUITE: &str = "tests/std/random_suite.drc";

#[test]
fn the_random_suite_passes_on_both_engines_with_any_seed() {
    for seed in [None, Some("9"), Some("18446744073709551615")] {
        let mut args = vec!["test", SUITE];
        if let Some(s) = seed {
            args.extend(["--seed", s]);
        }
        let (code, out, err) = same(&args);
        assert_eq!(code, 0, "{out}{err}");
        assert!(out.contains("5 passed, 0 failed"), "{out}{err}");
        match seed {
            None => assert!(!err.contains("seeded"), "{err}"),
            Some(s) => {
                assert!(
                    err.contains(&format!("Random is seeded (--seed {s}): not for secrets")),
                    "{err}"
                );
                // `random.token` says it again at each call (RFC 0011, 11).
                assert!(
                    err.contains(&format!(
                        "random.token: Random is seeded (--seed {s}): not for secrets"
                    )),
                    "{err}"
                );
            }
        }
    }
}

#[test]
fn a_seed_gives_the_numbers_of_the_seeded_generator() {
    // `drics run --seed 5` draws what `random.seeded(5)` gives, on both engines.
    let (code, live, err) = same(&["run", SUITE, "--seed", "5"]);
    assert_eq!(code, 0, "{err}");
    let first: Vec<&str> = live.lines().take(3).collect();
    let pure = program(
        "pure",
        "import std.random\n\nfn main() uses Io {\n    let (a, g) = random.next_int(random.seeded(5), 0, 1000)\n    let (b, g2) = random.next_int(g, 0, 1000)\n    let (x, _) = random.next_float(g2)\n    print(a)\n    print(b)\n    print(x)\n}\n",
    );
    let (code, out, err) = same(&["run", &pure]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.lines().collect::<Vec<_>>(), first);
    // The numbers are fixed for good: ChaCha20 from SplitMix64 of the seed.
    assert_eq!(
        live,
        "618\n719\n0.7068047825013672\n[\"b\", \"c\", \"e\", \"d\", \"a\"]\nSome(10)\nb\"c8 8c 25 eb d3\"\n252b4ec9-57fb-44b0-886b-1abd7d2bc8d7\n"
    );
    // Unseeded runs draw from the operating system: two runs differ.
    let (_, a, _) = drics("vm", &["run", SUITE]);
    let (_, b, _) = drics("vm", &["run", SUITE]);
    assert_ne!(a, b);
}

#[test]
fn a_seeded_runs_trace_is_byte_identical() {
    let dir = workdir("trace");
    let t1 = dir.join("1.json");
    let t2 = dir.join("2.json");
    for (engine, t) in [("tree", &t1), ("vm", &t2)] {
        let (code, _, err) = drics(
            engine,
            &["run", SUITE, "--seed", "7", "--record", t.to_str().unwrap()],
        );
        assert_eq!(code, 0, "{err}");
    }
    let a = std::fs::read(&t1).unwrap();
    let b = std::fs::read(&t2).unwrap();
    assert_eq!(
        a, b,
        "two seeded runs, one on each engine, wrote different traces"
    );
    let text = String::from_utf8(a).unwrap();
    assert!(
        text.starts_with(&format!(
            "{{\"drics_trace\":1,\"drics\":\"{}\",\"program\":\"tests/std/random_suite.drc\",\"seed\":7,\"tzdb\":\"2026f\",\"events\":[\n",
            env!("CARGO_PKG_VERSION")
        )),
        "{text}"
    );
    assert!(
        text.contains(
            "{\"call\":\"random.int\",\"effect\":\"Random\",\"args\":[0,1000],\"result\":"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "{\"call\":\"random.shuffle\",\"effect\":\"Random\",\"args\":[5],\"result\":["
        )
    );
    assert!(
        text.contains("{\"call\":\"random.pick\",\"effect\":\"Random\",\"args\":[3],\"result\":")
    );
    assert!(
        text.contains("{\"call\":\"random.uuid\",\"effect\":\"Random\",\"args\":[],\"result\":\"")
    );
    assert!(text.contains(
        "{\"call\":\"random.bytes\",\"effect\":\"Random\",\"args\":[5],\"result\":{\"Bytes\":["
    ));
    // The trace reads back, and keeps its seed.
    let trace = drics::journal::Trace::parse(&text).unwrap();
    assert_eq!(trace.seed, Some(7));
    assert_eq!(trace.events.len(), 14);
}

#[test]
fn replay_answers_the_draws_and_checks_the_seed() {
    let dir = workdir("replay");
    let t = dir.join("t.json");
    let t = t.to_str().unwrap();
    let (code, out, err) = drics("vm", &["run", SUITE, "--record", t]);
    assert_eq!(code, 0, "{err}");
    assert!(
        std::fs::read_to_string(t)
            .unwrap()
            .contains("\"seed\":null,")
    );
    for engine in ["tree", "vm"] {
        let (code, again, err) = drics(engine, &["replay", SUITE, t]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(again, out, "the replay gives the recorded numbers");
        let (code, _, err) = drics(engine, &["replay", SUITE, t, "--check"]);
        assert_eq!(code, 0, "{err}");
        assert!(
            err.contains("replay: matches the trace (14 of 14 effect call(s))"),
            "{err}"
        );
    }
    // `--seed` on replay must be the recorded one (E445).
    let (code, _, err) = drics("vm", &["replay", SUITE, t, "--seed", "3"]);
    assert_eq!(code, 2);
    assert!(err.contains("error[E445]: cannot use the trace `"), "{err}");
    assert!(
        err.contains("it was recorded without --seed, and this replay asks for --seed 3"),
        "{err}"
    );
    let seeded = dir.join("s.json");
    let s = seeded.to_str().unwrap();
    let (code, _, _) = drics("vm", &["run", SUITE, "--seed", "3", "--record", s]);
    assert_eq!(code, 0);
    let (code, _, err) = drics("vm", &["replay", SUITE, s, "--seed", "3", "--check"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = drics("vm", &["replay", SUITE, s, "--seed", "4"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("it was recorded with --seed 3, and this replay asks for --seed 4"),
        "{err}"
    );
    // A program that draws in another order diverges (R016).
    let other = program(
        "other",
        "import std.random\n\nfn main() uses Io, Random {\n    print(random.float())\n}\n",
    );
    let (code, _, err) = drics("vm", &["replay", &other, t]);
    assert_eq!(code, 1);
    assert!(err.contains("error[R016]"), "{err}");
    assert!(
        err.contains(
            "the program called `random.float()`, but the trace has `random.int(0, 1000)`"
        ),
        "{err}"
    );
}

#[test]
fn drics_test_is_hermetic_for_random() {
    let src = "import std.random\n\ntest \"first draw\" uses Random {\n    expect random.int(0, 1000000) == random.next_int(random.seeded(1), 0, 1000000).0\n}\n\ntest \"again from the seed\" uses Random {\n    expect random.int(0, 1000000) == random.next_int(random.seeded(1), 0, 1000000).0\n}\n";
    let path = program("hermetic", src);
    let (code, out, err) = same(&["test", &path]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("2 passed, 0 failed"), "{out}");
    let (code, out, err) = same(&["test", &path, "--seed", "1"]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, _) = same(&["test", &path, "--seed", "2"]);
    assert_eq!(code, 1, "another seed draws other numbers");
    assert!(out.contains("0 passed, 2 failed"), "{out}");
    // `--seed` without `--props` needs a test that draws.
    let none = program("no-random", "test \"t\" {\n    expect 1 == 1\n}\n");
    let (code, _, err) = drics("vm", &["test", &none, "--seed", "3"]);
    assert_eq!(code, 2);
    assert!(
        err.contains(
            "error: --seed goes with --props, or with tests that use `Random`; no test of"
        ),
        "{err}"
    );
    let (code, _, err) = drics("vm", &["test", &none, "--seed", "x"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("--seed needs a whole number, not `x`"),
        "{err}"
    );
}

#[test]
fn fakes_answer_the_draws_in_order() {
    let dir = workdir("fakes");
    let t = dir.join("t.json");
    let t = t.to_str().unwrap();
    let prog = dir.join("p.drc");
    std::fs::write(
        &prog,
        "import std.random\n\nfn main() uses Io, Random {\n    print(random.int(0, 10))\n    print(random.int(0, 10))\n    print(random.uuid())\n}\n\ntest \"faked\" uses Random {\n    let a = random.int(50, 60)\n    let b = random.int(50, 60)\n    let c = random.int(50, 60)\n    expect a < 10 and b < 10 and c == b\n    expect random.uuid().len() == 36\n}\n",
    )
    .unwrap();
    let p = prog.to_str().unwrap();
    let (code, _, err) = drics("vm", &["run", p, "--seed", "1", "--record", t]);
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = same(&["test", p, "--fakes", t]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("1 passed, 0 failed"), "{out}");
}

#[test]
fn random_is_an_effect_that_the_sandbox_grants() {
    let path = program(
        "grants",
        "import std.random\n\nfn roll() -> Int uses Random {\n    random.int(1, 7)\n}\n\nfn main() uses Io, Random {\n    print(roll() >= 1)\n}\n",
    );
    let (code, out, err) = same(&["run", &path, "--allow", "Io,Random"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "true\n");
    let (code, _, err) = drics("vm", &["run", &path, "--allow", "Io"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E440]: this program needs `Random`, which this run does not grant"),
        "{err}"
    );
    assert!(
        err.contains("main → roll (line 8) → random.int (line 4)"),
        "{err}"
    );
    let (code, _, err) = drics("vm", &["run", &path, "--allow", "Io,Random:x"]);
    assert_eq!(code, 2);
    assert!(err.contains("error[E444]"), "{err}");
    assert!(err.contains("`Random` cannot be narrowed"), "{err}");
    let (code, out, _) = drics("vm", &["capabilities", &path]);
    assert_eq!(code, 0);
    assert!(out.contains("main: Io, Random"), "{out}");
    let (code, out, _) = drics("vm", &["effects"]);
    assert_eq!(code, 0);
    assert!(out.contains("Random random numbers: std.random"), "{out}");
    // A pure function cannot draw (E003), and neither can a contract.
    let pure = program(
        "pure-fn",
        "import std.random\n\nfn roll() -> Int {\n    random.int(1, 7)\n}\n\nfn main() uses Io {\n    print(roll())\n}\n",
    );
    let (code, _, err) = drics("vm", &["check", &pure]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E003]"), "{err}");
    assert!(err.contains("`Random`"), "{err}");
}

#[test]
fn a_bad_range_breaks_the_contract_where_the_program_called() {
    let path = program(
        "range",
        "import std.random\n\nfn main() uses Io, Random {\n    print(random.int(3, 3))\n}\n",
    );
    for engine in ["tree", "vm"] {
        let (code, _, err) = drics(engine, &["run", &path]);
        assert_eq!(code, 1);
        assert!(err.contains("error[R001]"), "{err}");
        assert!(err.contains("lo < hi"), "{err}");
        assert!(err.contains("main.drc:4:11"), "{err}");
    }
    let opaque = program(
        "opaque",
        "import std.random\n\nfn main() uses Io {\n    let g = random.Rng {}\n    print(random.seeded(1))\n}\n\nfn eq(a: random.Rng, b: random.Rng) -> Bool {\n    a == b\n}\n",
    );
    let loaded = drics::modules::load(&opaque).unwrap();
    let codes: Vec<&str> = loaded
        .diags
        .iter()
        .filter(|d| d.is_error())
        .map(|d| d.code)
        .collect();
    assert!(codes.contains(&"E705"), "{codes:?}");
    assert!(codes.contains(&"E105"), "{codes:?}");
}

#[test]
fn native_code_refuses_std_random_with_e651() {
    let dir = workdir("native");
    let path = dir.join("main.drc");
    std::fs::write(
        &path,
        "import std.random\n\nfn main() uses Io, Random {\n    print(random.int(0, 6))\n    print(random.seeded(1))\n}\n",
    )
    .unwrap();
    let out = dir.join("main");
    let (code, _, err) = drics(
        "vm",
        &["build", path.to_str().unwrap(), "-o", out.to_str().unwrap()],
    );
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("error[E651]: `drics build` does not support `random.int` (std.random needs the `Random` journal and `--seed`, which native code does not have) yet"),
        "{err}"
    );
    assert!(err.contains("`random.seeded` (std.random"), "{err}");
    assert!(!out.exists());
}
