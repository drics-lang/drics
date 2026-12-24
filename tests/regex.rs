//! `std.regex` (RFC 0011, 5; release 0.9.13): the API on both engines, the ReDoS corpus in
//! linear time, E700 for invalid literal patterns, the opaque `regex.Regex` (E705), and
//! native code refusing the module (E651).

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("regex-{name}"));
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

fn codes(src: &str) -> Vec<(&'static str, String)> {
    // One directory per text, since the tests run in parallel.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in src.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    let path = program(&format!("codes-{h:x}"), src);
    let loaded = drics::modules::load(&path).unwrap();
    loaded
        .diags
        .iter()
        .filter(|d| d.is_error())
        .map(|d| (d.code, d.msg.clone()))
        .collect()
}

#[test]
fn the_regex_suite_passes_on_both_engines() {
    let f = "tests/std/regex_suite.drc";
    let (code, out, err) = same(&["test", f]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        (out.clone() + &err).contains("15 passed, 0 failed"),
        "{out}{err}"
    );
    let (code, out, err) = same(&["run", f]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("b at a!, d at c!"), "{out}");
    assert!(out.contains("<regex \"(?i)straße\">"), "{out}");
}

#[test]
fn the_redos_corpus_runs_in_linear_time() {
    // Each pattern takes exponential time in a backtracking engine on a few dozen characters;
    // here every search over 100 KB and 200 KB is linear: twice the text, at most about twice
    // the time (with room for a noisy machine), and well under a second.
    for engine in ["vm", "tree"] {
        let (code, out, err) = drics(engine, &["run", "tests/std/redos.drc"]);
        assert_eq!(code, 0, "{err}");
        let rows: Vec<(String, usize, u64)> = out
            .lines()
            .map(|l| {
                let w: Vec<&str> = l.rsplitn(5, ' ').collect();
                (
                    w[4].to_string(),
                    w[3].parse().unwrap(),
                    w[0].parse().unwrap(),
                )
            })
            .collect();
        assert_eq!(rows.len(), 18, "{out}");
        for pair in rows.chunks(2) {
            let (p, small, t1) = (&pair[0].0, pair[0].1, pair[0].2);
            let (big, t2) = (pair[1].1, pair[1].2);
            assert_eq!((small, big), (100_000, 200_000));
            assert!(
                t1 < 2000 && t2 < 4000,
                "{engine}: `{p}` took {t1} ms and {t2} ms"
            );
            assert!(
                t2 <= 3 * t1 + 50,
                "{engine}: `{p}`: {t1} ms for 100 KB, {t2} ms for 200 KB"
            );
        }
    }
}

#[test]
fn e700_rejects_an_invalid_literal_pattern_before_the_run() {
    let src = "import std.regex as rx\n\nfn main() uses Io {\n    print(rx.new(\"(a)\\\\1\"))\n    print(rx.new(\"[z-a]\"))\n    print(rx.new(\"(?=x)\"))\n    let p = \"(\"\n    print(rx.new(p))\n    print(rx.new(\"${p}a\"))\n    print(rx.new(\"\\\\d+\"))\n}\n";
    let got = codes(src);
    assert_eq!(
        got,
        vec![
            (
                "E700",
                "the regex `(a)\\1` is invalid: `\\1` (a backreference) is not supported".into()
            ),
            (
                "E700",
                "the regex `[z-a]` is invalid: invalid character class range, the start must be <= the end"
                    .into()
            ),
            (
                "E700",
                "the regex `(?=x)` is invalid: `(?=` (look-around) is not supported".into()
            ),
        ]
    );
    let path = program("e700", src);
    let loaded = drics::modules::load(&path).unwrap();
    let d = &loaded.diags[0];
    assert_eq!(
        d.fix.as_deref(),
        Some("Drics regexes run in linear time; capture the part and compare it in code")
    );
    assert!(loaded.diags[1].fix.is_none());
    // A pattern made at run time is an `Err` with the same reason.
    let src = "import std.regex\n\nfn main() uses Io {\n    let p = \"(\"\n    print(regex.new(p + \"a\"))\n}\n";
    let path = program("e700-run", src);
    assert_eq!(
        same(&["run", &path]),
        (
            0,
            "Err(\"the regex `(a` is invalid: unclosed group\")\n".into(),
            String::new()
        )
    );
}

#[test]
fn a_regex_is_opaque() {
    let src = "import std.regex\nimport std.json\n\ntype Holder {\n    re: regex.Regex\n}\n\nfn main() uses Io {\n    let r = regex.Regex {}\n}\n\nfn eq(a: regex.Regex, b: regex.Regex) -> Bool {\n    a == b\n}\n\nfn enc(h: Holder) -> Str {\n    json.encode(h)\n}\n\nfn key(m: Map<regex.Regex, Int>) -> Int {\n    m.len()\n}\n";
    let all = codes(src);
    let got: Vec<&str> = all.iter().map(|(c, _)| *c).collect();
    assert_eq!(got, vec!["E705", "E028", "E105", "E105"], "{all:?}");
    assert_eq!(
        all[0].1,
        "`regex.Regex` is opaque: only `regex.new` makes one"
    );
    // `--props` has no generator for it, so it skips such a function with W500.
    let src = "import std.regex\n\nfn hit(re: regex.Regex, s: Str) -> Bool\n    ensures result or not result\n{\n    regex.is_match(re, s)\n}\n";
    let path = program("props", src);
    let (code, out, err) = same(&["test", "--props", &path]);
    assert_eq!(code, 0, "{out}{err}");
    assert!((out + &err).contains("W500"));
}

#[test]
fn native_code_refuses_std_regex_with_e651() {
    let path = program(
        "native",
        "import std.regex\n\nfn main() uses Io {\n    match regex.new(\"a+\") {\n        Ok(re) => print(regex.is_match(re, \"caat\")),\n        Err(e) => print(e),\n    }\n}\n",
    );
    let out = workdir("native-out").join("prog");
    let (code, _, err) = drics("vm", &["build", &path, "-o", out.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        err.contains("E651")
            && err.contains(
                "`regex.new` (std.regex needs the `regex` crate, which native code does not link)"
            ),
        "{err}"
    );
}

/// proofs/FINDINGS.md, F-16, N1: a function of the program named like an intrinsic took
/// over std's call to it (`fn __regex_escape` made `regex.escape` return "hijacked").
/// Now the name is refused (E034), and even a program run without the checker binds std's
/// call to the built-in, on both engines.
#[test]
fn a_function_named_like_an_intrinsic_is_e034_and_never_takes_over_std() {
    let src = "import std.regex\n\nfn __regex_escape(t: Str) -> Str {\n    \"hijacked\"\n}\n\nfn main() uses Io {\n    print(regex.escape(\"a.b\"))\n}\n";
    let dir = workdir("e034");
    let path = dir.join("hijack.drc").to_string_lossy().into_owned();
    std::fs::write(&path, src).unwrap();
    let loaded = drics::modules::load(&path).unwrap();
    let (prog, diags) = (loaded.prog, loaded.diags);
    let e034: Vec<_> = diags.iter().filter(|d| d.code == "E034").collect();
    assert_eq!(e034.len(), 1, "{diags:?}");
    assert_eq!(
        e034[0].msg,
        "`__regex_escape` is a reserved name: names that start with `__` belong to the standard library's intrinsics"
    );
    assert_eq!(
        e034[0].fix.as_deref(),
        Some("rename the function, for example to `regex_escape`")
    );
    let prog = prog.expect("the program parses");
    for engine in [drics::interp::Engine::Tree, drics::interp::Engine::Vm] {
        let mut it = drics::interp::Interp::new(&prog, false);
        it.engine = engine;
        it.run_main().expect("main runs");
        assert_eq!(it.output, ["a\\.b"], "{engine:?}");
    }
    // Any `__` name, also one no intrinsic has, and in a module of the program.
    std::fs::write(
        dir.join("main.drc"),
        "import util\n\nfn main() uses Io {\n    print(util.f())\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("util.drc"),
        "fn __helper() -> Int {\n    1\n}\n\npub fn f() -> Int {\n    __helper()\n}\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(&dir)
        .args(["check", "main.drc"])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(
        err.contains("error[E034]: `__helper` is a reserved name"),
        "{err}"
    );
    assert!(err.contains("util.drc:1:1"), "{err}");
}

/// E015's fix for a std function called as a method (bench/cost/ANALYSIS.md, L5; approved
/// December 23, 2026): `re.find_all(text)` says "call `regex.find_all(re, text)`", and its
/// edit (`call-std-function`) rewrites the call, under the name the import binds. A module
/// that is not imported gets the advice only; two modules with the function are both named.
#[test]
fn e015_points_a_method_call_to_the_std_function() {
    let dir = workdir("e015");
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let body = "fn main() uses Io {\n    match M.new(\"a+\") {\n        Ok(re) => {\n            let text = \"caab\"\n            print(re.find_all(text).len())\n        }\n        Err(e) => print(e),\n    }\n}\n";
    for (import, m) in [
        ("import std.regex", "regex"),
        ("import std.regex as rx", "rx"),
    ] {
        let src = format!("{import}\n\n{}", body.replace("M.", &format!("{m}.")));
        std::fs::write(dir.join("a.drc"), &src).unwrap();
        let (code, _, err) = run(&["check", "a.drc"]);
        assert_eq!(code, 1);
        assert!(
            err.contains("error[E015]: unknown method `.find_all()`"),
            "{err}"
        );
        assert!(
            err.contains(&format!(
                "fix: `find_all` is a function of `std.regex`, not a method: call `{m}.find_all(re, text)`"
            )),
            "{err}"
        );
        let (code, _, err) = run(&["fix", "a.drc"]);
        assert_eq!(code, 0, "{err}");
        assert!(err.contains("E015 (call-std-function)"), "{err}");
        let fixed = std::fs::read_to_string(dir.join("a.drc")).unwrap();
        assert!(
            fixed.contains(&format!("print({m}.find_all(re, text).len())")),
            "{fixed}"
        );
        let (code, out, err) = run(&["run", "a.drc"]);
        assert_eq!((code, out.as_str()), (0, "1\n"), "{err}");
    }
    // Not imported: advice, no edit.
    std::fs::write(
        dir.join("b.drc"),
        "fn main() uses Io {\n    let s = \"a.b\"\n    print(s.escape())\n}\n",
    )
    .unwrap();
    let (_, out, _) = run(&["check", "--json", "b.drc"]);
    assert!(
        // Since 0.9.19 `std.url` has an `escape` too, so both modules are named (pending
        // Hardik's approval: docs/APPROVALS.md, 0.9.19).
        out.contains("\"fix\":\"`escape` is a function of `std.regex` and of `std.url`, not a method: call `regex.escape(s)` (after `import std.regex`), or `url.escape(s)` (after `import std.url`)\""),
        "{out}"
    );
    assert!(out.contains("\"edit\":null"), "{out}");
    // Two modules: both named, the imported one first, and its edit.
    std::fs::write(
        dir.join("c.drc"),
        "import std.hex\n\nfn main() uses Io {\n    let b = Bytes.from_list([1, 255])\n    print(b.encode())\n}\n",
    )
    .unwrap();
    let (_, _, err) = run(&["check", "c.drc"]);
    assert!(
        err.contains("fix: `encode` is a function of `std.hex` and of `std.base64`, not a method: call `hex.encode(b)`, or `base64.encode(b)` (after `import std.base64`)"),
        "{err}"
    );
    let (code, _, err) = run(&["fix", "c.drc"]);
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = run(&["run", "c.drc"]);
    assert_eq!((code, out.as_str()), (0, "01ff\n"), "{err}");
}
