//! The standard library of 0.9.11 (RFC 0011, 4 and 9.4): `std.json`, `std.csv`, `std.base64`
//! and the `Data` bound. The conformance programs in `tests/std/` run on the tree-walker, the
//! VM and (where `drics build` takes them) native code, which must agree byte for byte.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh directory under `target/`, for one test.
fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("std-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `drics args` on one engine: (exit code, stdout, stderr).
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

/// The same on both engines, which must agree; returns the outcome.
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

fn have_cc() -> bool {
    ["cc", "gcc", "clang"].iter().any(|c| {
        Command::new(c)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

/// Builds `file` natively and runs it: (exit code, stdout, stderr).
fn native(dir: &Path, file: &str) -> (i32, String, String) {
    let bin = dir.join("prog");
    let (code, _, err) = drics("vm", &["build", file, "-o", bin.to_str().unwrap()]);
    assert_eq!(code, 0, "`drics build {file}` failed: {err}");
    let out = Command::new(&bin).output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Writes a program of one file to a fresh directory and returns its path.
fn program(name: &str, src: &str) -> (PathBuf, String) {
    let dir = workdir(name);
    let path = dir.join("main.drc");
    std::fs::write(&path, src).unwrap();
    (dir, path.to_string_lossy().into_owned())
}

const FILES: [&str; 4] = [
    "tests/std/json_conformance.drc",
    "tests/std/json_typed.drc",
    "tests/std/csv_rfc4180.drc",
    "tests/std/base64_rfc4648.drc",
];

#[test]
fn the_conformance_tests_pass_on_both_engines() {
    for f in FILES {
        let (code, out, err) = same(&["test", f]);
        assert_eq!(code, 0, "{f}: {out}{err}");
        assert!(
            out.contains(" passed, 0 failed") || err.contains(" passed, 0 failed"),
            "{f}: {out}{err}"
        );
        let (code, out, err) = same(&["run", f]);
        assert_eq!(code, 0, "{f}: {err}");
        assert!(!out.is_empty(), "{f}");
    }
}

#[test]
fn native_code_agrees_with_the_vm_on_json_and_csv() {
    if !have_cc() {
        eprintln!("skipped: no C compiler");
        return;
    }
    let dir = workdir("native");
    for f in &FILES[..3] {
        let vm = drics("vm", &["run", f]);
        assert_eq!(native(&dir, f), vm, "{f}");
    }
    // `std.base64` works on Bytes, which this stage of `drics build` refuses, with E651 at
    // the first function of std.base64 that takes one.
    let bin = dir.join("b64");
    let (code, _, err) = drics("vm", &["build", FILES[3], "-o", bin.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(err.contains("E651") && err.contains("`Bytes`"), "{err}");
    assert!(err.contains("<std>/base64.drc"), "{err}");
}

#[test]
fn the_round_trip_laws_hold_under_props() {
    for seed in ["1", "2", "3"] {
        let (code, out, err) = same(&["test", "--props", "--seed", seed, "tests/std/props.drc"]);
        assert_eq!(code, 0, "{out}{err}");
        let all = out + &err;
        assert!(all.contains("5 passed, 0 failed, 0 skipped"), "{all}");
    }
}

#[test]
fn r701_stops_json_encode_of_nan_and_infinity_on_every_engine() {
    let (dir, path) = program(
        "r701",
        "import std.json\n\ntype P {\n    name: Str\n    xs: List<Float>\n}\n\nfn main() uses Io {\n    print(json.encode(P { name: \"a\", xs: [1.0, (0.0 - 1.0).sqrt()] }))\n}\n",
    );
    let (code, out, err) = same(&["run", &path]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(
        err.contains(
            "error[R701]: `json.encode`: the Float at /xs/1 is NaN, which JSON cannot represent"
        ),
        "{err}"
    );
    if have_cc() {
        assert_eq!(native(&dir, &path), (code, out, err));
    }
    let (_, path) = program(
        "r701-inf",
        "import std.json\n\nfn main() uses Io {\n    let m: Map<Str, Float> = Map()\n    let mut n = m\n    n[\"a/b\"] = (1000.0).exp()\n    print(json.pretty(n))\n}\n",
    );
    let (code, _, err) = same(&["run", &path]);
    assert_eq!(code, 1);
    assert!(
        err.contains(
            "`json.pretty`: the Float at /a~1b is an infinity, which JSON cannot represent"
        ),
        "{err}"
    );
}

#[test]
fn decode_takes_its_type_from_the_context_through_the_question_mark() {
    let src = "import std.json\n\ntype Order {\n    id: Int\n}\n\nfn total(o: Order) -> Int {\n    o.id\n}\n\nfn main() -> Result<Unit, Str> uses Io {\n    let a: Order = json.decode(\"{\\\"id\\\": 1}\")?\n    let b = json.decode(\"{\\\"id\\\": 2}\")?\n    let n: Int = json.decode(\"3\")?\n    print(a.id + total(b) + n)\n    Ok(())\n}\n";
    let (_, path) = program("infer", src);
    assert_eq!(same(&["run", &path]), (0, "6\n".to_string(), String::new()));
    // Nothing says what `v` is: E102, with the fix.
    let src = "import std.json\n\nfn main() -> Result<Unit, Str> uses Io {\n    let v = json.decode(\"1\")?\n    print(\"read\")\n    Ok(())\n}\n";
    let (_, path) = program("e102", src);
    let (code, _, err) = same(&["check", &path]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E102]: cannot infer the type `T` of `json.decode`"),
        "{err}"
    );
    assert!(
        err.contains("fix: add a type: `let order: Order = json.decode(text)?`"),
        "{err}"
    );
}

#[test]
fn a_type_that_is_not_data_is_e105_naming_the_field() {
    let src = "import std.json\n\ntype Order {\n    id: Int\n    callback: Fn() -> Unit\n}\n\nfn main() -> Result<Unit, Str> uses Io {\n    let o: Order = json.decode(\"{}\")?\n    print(o.id)\n    Ok(())\n}\n";
    let (_, path) = program("e105", src);
    let (code, _, err) = same(&["check", &path]);
    assert_eq!(code, 1);
    assert!(
        err.contains(
            "error[E105]: `Order` does not support `T: Data` in `json.decode`: it is not `Data`"
        ),
        "{err}"
    );
    assert!(
        err.contains("note: `Order.callback` has type `Fn() -> Unit`, which has no JSON form"),
        "{err}"
    );
}

#[test]
fn data_generic_functions_of_the_program_get_a_copy_for_each_type() {
    let src = "import std.json\n\ntype P {\n    x: Int\n}\n\nfn save<T: Data>(v: T) -> Str {\n    \"saved \" + json.encode(v)\n}\n\nfn load<T: Data>(text: Str) -> Result<T, Str> {\n    json.decode(text)\n}\n\nfn main() -> Result<Unit, Str> uses Io {\n    print(save(P { x: 1 }))\n    print(save([1, 2]))\n    let p: P = load(\"{\\\"x\\\": 5}\")?\n    print(p.x)\n    let xs: List<Str> = load(\"[\\\"a\\\"]\")?\n    print(xs)\n    Ok(())\n}\n";
    let (dir, path) = program("copies", src);
    let want = (
        0,
        "saved {\"x\":1}\nsaved [1,2]\n5\n[\"a\"]\n".to_string(),
        String::new(),
    );
    assert_eq!(same(&["run", &path]), want);
    if have_cc() {
        assert_eq!(native(&dir, &path), want);
    }
    let l = drics::modules::load(&path).unwrap();
    let copies = drics::derive::copies(l.prog.as_ref().unwrap());
    assert!(copies.contains_key("save<P>"), "{copies:?}");
    assert!(copies.contains_key("save<List<Int>>"), "{copies:?}");
    assert!(
        copies.contains_key("std.json.__from_value<P>"),
        "{copies:?}"
    );
    assert!(
        copies.contains_key("std.json.__to_value<List<Int>>"),
        "{copies:?}"
    );
}

#[test]
fn the_intrinsics_are_only_for_the_standard_library() {
    let (_, path) = program(
        "intrinsic",
        "import std.json\n\nfn main() uses Io {\n    print(json.encode(1))\n    __r701(\"x\")\n}\n",
    );
    let (code, _, err) = same(&["check", &path]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E014]: unknown function `__r701`"),
        "{err}"
    );
    let (_, path) = program(
        "private",
        "import std.json\n\nfn main() uses Io {\n    print(json.__to_value(1))\n}\n",
    );
    let (code, _, err) = same(&["check", &path]);
    assert_eq!(code, 1);
    assert!(err.contains("E602"), "{err}");
    // The declarations agree with the trusted lists (`FUNCTIONS`, `DERIVED`).
    assert_eq!(drics::modules::intrinsic_mismatches(), Vec::<String>::new());
}

#[test]
fn e704_a_csv_row_must_be_a_record_of_cells() {
    let (_, path) = program(
        "e704",
        "import std.csv\n\ntype Row {\n    name: Str\n    tags: List<Str>\n}\n\nfn main() -> Result<Unit, Str> uses Io {\n    let rows: List<Row> = csv.decode(\"name,tags\\n\")?\n    print(rows.len())\n    let ns: List<Int> = csv.decode(\"\")?\n    print(ns.len())\n    Ok(())\n}\n",
    );
    let (code, _, err) = same(&["check", &path]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E704]: `csv.decode` cannot put the field `Row.tags` in a CSV cell: its type is `List<Str>`"),
        "{err}"
    );
    assert!(
        err.contains("error[E704]: `csv.decode` needs a record type for its rows, not `Int`"),
        "{err}"
    );
    assert!(
        err.contains("main.drc:9:27") && err.contains("main.drc:11:25"),
        "{err}"
    );
}

#[test]
fn e703_and_e600_know_the_new_modules() {
    let src = "fn main() uses Io {\n    print(json.encode(1))\n}\n";
    let (_, d) = drics::frontend(src);
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), vec!["E703"]);
    assert_eq!(
        d[0].fix.as_deref(),
        Some("add `import std.json` at the top of the file")
    );
    let (_, path) = program(
        "e600",
        "import std.jsonn\n\nfn main() uses Io {\n    print(1)\n}\n",
    );
    let (_, _, err) = same(&["check", &path]);
    assert!(err.contains("did you mean `import std.json`?"), "{err}");
}

// ---------------------------------------------------------------- std.cli (0.9.24)

#[test]
fn std_cli_suite_passes_and_agrees_on_every_engine() {
    let f = "tests/std/cli_suite.drc";
    let (code, out, err) = same(&["test", f]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        (out.clone() + &err).contains("10 passed, 0 failed"),
        "{out}{err}"
    );
    let (code, out, err) = same(&["run", f]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("did you mean `--ignore-case`?"), "{out}");
    if have_cc() {
        let dir = workdir("cli-native");
        assert_eq!(native(&dir, f), drics("vm", &["run", f]));
    }
}

#[test]
fn std_cli_round_trip_law_holds_under_props() {
    for seed in ["1", "2", "3", "4"] {
        let (code, out, err) =
            same(&["test", "--props", "--seed", seed, "tests/std/cli_props.drc"]);
        assert_eq!(code, 0, "{out}{err}");
        assert!((out + &err).contains("1 passed, 0 failed, 0 skipped"));
    }
}

#[test]
fn std_cli_reads_the_arguments_of_drics_run_and_help_after_the_dashes_is_the_programs() {
    let (_, path) = program(
        "cli-run",
        "import std.cli\n\ntype Opts { pattern: Str, max_count: Option<Int>, ignore_case: Bool, files: List<Str> }\n\nfn main() -> Result<Unit, Str> uses Io, Env {\n    let o: Opts = cli.decode(args())?\n    print(o)\n    Ok(())\n}\n",
    );
    let (code, out, err) = same(&[
        "run",
        &path,
        "--allow",
        "Io,Env",
        "--",
        "--ignore-case",
        "--max-count",
        "5",
        "ERR",
        "a.log",
    ]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "Opts { pattern: \"ERR\", max_count: Some(5), ignore_case: true, files: [\"a.log\"] }\n"
    );
    // `--help` after `--` goes to the program (it printed drics' own usage up to 0.9.23).
    let (code, out, err) = same(&["run", &path, "--", "--help"]);
    assert_eq!(code, 1, "{out}");
    assert!(!out.contains("drics run"), "{out}");
    assert!(err.contains("usage: [flags] <pattern> [files...]"), "{err}");
    let (_, out, _) = same(&["--help"]);
    assert!(out.contains("drics run"));
}

#[test]
fn e703_knows_std_cli() {
    let (_, d) = drics::frontend("fn main() uses Io {\n    print(cli.usage(1))\n}\n");
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), vec!["E703"]);
    assert_eq!(
        d[0].fix.as_deref(),
        Some("add `import std.cli` at the top of the file")
    );
}
