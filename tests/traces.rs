//! Symbolized traces on abort and reference-count statistics (0.9.25; docs/gates/G3.md rows
//! 12g and 12h; PRODUCTION.md Sections 5 and 8).
//!
//! A run-time error prints the Drics call stack, innermost first, the same on the VM, on the
//! tree-walker and in a native binary (`drics build`, which keeps a shadow stack); `--json` puts
//! it in a `stack` field; a deep stack shows 50 frames and how many more there are. And
//! `drics run --profile` counts allocations, retains, releases, frees and copy-on-write copies,
//! by kind of object, with exact counts on small programs.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A fresh directory under `target/`, for one test.
fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("traces-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `drics args` in `dir` on `engine`: (exit code, stdout, stderr).
fn drics(dir: &Path, engine: &str, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(dir)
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

/// The program `src`, written to `dir/name`, run on the VM and on the tree-walker, and built
/// and run natively when a C compiler is found: what each showed, which must be the same.
fn on_every_engine(dir: &Path, name: &str, src: &str) -> (i32, String, String) {
    std::fs::write(dir.join(name), src).unwrap();
    let vm = drics(dir, "vm", &["run", name]);
    let tree = drics(dir, "tree", &["run", name]);
    assert_eq!(vm, tree, "the VM and the tree-walker differ on {name}");
    if drics::native::find_compiler().is_ok() {
        let exe = dir.join(format!("{name}.bin"));
        let built = drics(dir, "vm", &["build", name, "-o", exe.to_str().unwrap()]);
        assert_eq!(built.0, 0, "{name} does not build natively: {}", built.2);
        let o = Command::new(&exe).current_dir(dir).output().unwrap();
        let native = (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        );
        assert_eq!(native, vm, "the native binary and the VM differ on {name}");
    } else {
        eprintln!("note: no C compiler, so {name} was not built natively");
    }
    vm
}

/// The lines of the stack in a rendered error, from `stack (innermost first):` on.
fn stack_lines(err: &str) -> Vec<&str> {
    err.lines()
        .skip_while(|l| !l.starts_with("stack (innermost first):"))
        .take_while(|l| !l.is_empty())
        .collect()
}

const BOOM: &str = "\
fn inner(xs: List<Int>, i: Int) -> Int {
    return xs[i]
}

fn outer(n: Int) -> Int {
    let xs = [1, 2, 3]
    return inner(xs, n) + 1
}

fn main() uses Io {
    print(outer(1))
    print(outer(5))
}
";

#[test]
fn a_run_time_error_shows_the_same_call_stack_on_every_engine() {
    let dir = workdir("boom");
    let (code, out, err) = on_every_engine(&dir, "boom.drc", BOOM);
    assert_eq!((code, out.as_str()), (1, "3\n"), "{err}");
    assert_eq!(
        err,
        "error[R005]: index 5 is out of bounds for a list of length 3\n --> boom.drc:2:15\n  |\n2 |     return xs[i]\n  |               ^\n  = fix: check the length first, or use `.get(i)`, which returns an Option\nstack (innermost first):\n  inner at boom.drc:2:15\n  outer at boom.drc:7:12\n  main at boom.drc:12:11\n\n"
    );
}

#[test]
fn a_deep_stack_shows_fifty_frames_and_counts_the_rest() {
    let dir = workdir("deep");
    let src = "fn deep(n: Int) -> Int {\n    if n == 0 {\n        return 1 / n\n    }\n    return deep(n - 1) + 1\n}\n\nfn main() uses Io {\n    print(deep(100))\n}\n";
    let (code, _, err) = on_every_engine(&dir, "deep.drc", src);
    assert_eq!(code, 1);
    let lines = stack_lines(&err);
    // 101 calls of `deep` and `main`: the 50 innermost, then the 52 others counted.
    assert_eq!(lines.len(), 1 + 50 + 1, "{err}");
    assert_eq!(lines[1], "  deep at deep.drc:3:16");
    assert!(
        lines[2..51].iter().all(|l| *l == "  deep at deep.drc:5:12"),
        "{err}"
    );
    assert_eq!(lines[51], "  … and 52 more");

    // R009: 10,000 nested calls, on every engine, cut the same way.
    let src = "fn down(n: Int) -> Int {\n    return down(n + 1) + 1\n}\n\nfn main() uses Io {\n    print(down(0))\n}\n";
    let (code, _, err) = on_every_engine(&dir, "r009.drc", src);
    assert_eq!(code, 1);
    assert!(err.starts_with("error[R009]"), "{err}");
    let lines = stack_lines(&err);
    assert_eq!(lines.len(), 52, "{err}");
    assert_eq!(lines[51], "  … and 9950 more");
}

#[test]
fn broken_contracts_show_the_stack_of_the_caller_or_of_the_function() {
    let dir = workdir("contracts");
    // `requires`: the caller broke it, so the stack ends at the call.
    let src = "fn half(n: Int) -> Int\n    requires n % 2 == 0\n{\n    return n / 2\n}\n\nfn go(x: Int) -> Int {\n    return half(x)\n}\n\nfn main() uses Io {\n    print(go(3))\n}\n";
    let (_, _, err) = on_every_engine(&dir, "req.drc", src);
    assert!(err.starts_with("error[R001]"), "{err}");
    assert_eq!(
        stack_lines(&err),
        [
            "stack (innermost first):",
            "  go at req.drc:8:12",
            "  main at req.drc:12:11"
        ]
    );
    // `ensures`: the function broke it, so it is the innermost frame; a function literal has
    // no frame of its own, so it shows as part of the function that called it (`apply`).
    let src = "fn half(n: Int) -> Int\n    ensures result * 2 == n + 1\n{\n    return n / 2\n}\n\nfn apply(f: Fn(Int) -> Int, x: Int) -> Int {\n    return f(x)\n}\n\nfn main() uses Io {\n    print(apply(fn(y: Int) -> Int { half(y) }, 4))\n}\n";
    let (_, _, err) = on_every_engine(&dir, "ens.drc", src);
    assert!(err.starts_with("error[R002]"), "{err}");
    assert_eq!(
        stack_lines(&err),
        [
            "stack (innermost first):",
            "  half at ens.drc:2:13",
            "  apply at ens.drc:12:37",
            "  main at ens.drc:12:11"
        ]
    );
}

/// The native shadow stack is indexed by call depth, and a caller clears its callee's frame
/// after the call (0.9.25, for speed): a frame that returned, a function used as a value, and
/// the calls a contract makes must leave nothing behind, and `ensures` must not lose the frame
/// of the function or the place of its caller.
#[test]
fn frames_that_returned_and_the_calls_of_contracts_leave_no_trace() {
    let dir = workdir("returned");
    let src = "fn leaf(n: Int) -> Int {\n    return n + 1\n}\n\nfn mid(n: Int) -> Int {\n    return leaf(n) * 2\n}\n\nfn after(n: Int) -> Int {\n    let a = mid(n)\n    let f = mid\n    let b = f(a)\n    return 100 / (b - b)\n}\n\nfn main() uses Io {\n    print(after(1))\n}\n";
    let (code, _, err) = on_every_engine(&dir, "after.drc", src);
    assert_eq!(code, 1);
    assert_eq!(
        stack_lines(&err),
        [
            "stack (innermost first):",
            "  after at after.drc:13:12",
            "  main at after.drc:17:11"
        ]
    );
    // The contract calls `pick`, which fails inside it: the stack is the caller's.
    let contracts = "fn pick(xs: List<Int>, i: Int) -> Int {\n    return xs[i]\n}\n\nfn safe(n: Int) -> Int\n    requires pick([1, 2], n) > 0\n{\n    return n\n}\n\nfn twice(n: Int) -> Int\n    ensures result == pick([n, n], 1) + 1\n{\n    return n * 2\n}\n\nfn go(n: Int) -> Int {\n    return safe(n) + twice(n)\n}\n\n";
    let src = format!("{contracts}fn main() uses Io {{\n    print(go(1))\n    print(go(5))\n}}\n");
    let (code, out, err) = on_every_engine(&dir, "req.drc", &src);
    assert_eq!((code, out.as_str()), (1, "3\n"), "{err}");
    assert!(err.starts_with("error[R001]"), "{err}");
    assert_eq!(
        stack_lines(&err),
        [
            "stack (innermost first):",
            "  go at req.drc:18:12",
            "  main at req.drc:23:11"
        ]
    );
    // `ensures` calls `pick`, returns, and is false: `twice` is still the innermost frame.
    let src = format!("{contracts}fn main() uses Io {{\n    print(go(1))\n    print(go(0))\n}}\n");
    let (code, _, err) = on_every_engine(&dir, "ens.drc", &src);
    assert_eq!(code, 1);
    assert!(err.starts_with("error[R002]"), "{err}");
    assert_eq!(
        stack_lines(&err),
        [
            "stack (innermost first):",
            "  twice at ens.drc:12:13",
            "  go at ens.drc:18:22",
            "  main at ens.drc:23:11"
        ]
    );
}

#[test]
fn an_error_in_main_itself_shows_no_stack_but_json_has_one() {
    let dir = workdir("json");
    let src = "fn main() uses Io {\n    let xs = [1]\n    print(xs[3])\n}\n";
    let (_, _, err) = on_every_engine(&dir, "m.drc", src);
    assert!(!err.contains("stack"), "{err}");
    let (_, _, err) = drics(&dir, "vm", &["run", "--json", "m.drc"]);
    assert!(
        err.contains(
            r#""stack":[{"function":"main","file":"m.drc","line":3,"column":14}],"stack_more":0"#
        ),
        "{err}"
    );
    std::fs::write(dir.join("boom.drc"), BOOM).unwrap();
    for engine in ["vm", "tree"] {
        let (_, _, err) = drics(&dir, engine, &["run", "--json", "boom.drc"]);
        assert!(
            err.contains(r#""stack":[{"function":"inner","file":"boom.drc","line":2,"column":15},{"function":"outer","file":"boom.drc","line":7,"column":12},{"function":"main","file":"boom.drc","line":12,"column":11}],"stack_more":0"#),
            "{engine}: {err}"
        );
    }
}

#[test]
fn a_failing_test_shows_its_stack_down_to_the_test() {
    let dir = workdir("test");
    let src = "fn check(x: Int) -> Int {\n    return [x][x]\n}\n\ntest \"fails\" {\n    expect check(9) == 1\n}\n\ntest \"direct\" {\n    let xs = [1]\n    expect xs[2] == 1\n}\n";
    std::fs::write(dir.join("t.drc"), src).unwrap();
    for engine in ["vm", "tree"] {
        let (code, out, err) = drics(&dir, engine, &["test", "t.drc"]);
        let all = out + &err;
        assert_eq!(code, 1, "{all}");
        assert!(
            all.contains(
                "stack (innermost first):\n  check at t.drc:2:16\n  test \"fails\" at t.drc:6:12\n"
            ),
            "{engine}: {all}"
        );
        // A failure in the test's own body has a stack of one frame, which is not shown.
        assert_eq!(all.matches("stack (innermost first)").count(), 1, "{all}");
    }
}

#[test]
fn the_standard_librarys_frames_fold_into_the_one_the_program_called() {
    // The fast path of `json.pretty` (Rust) and its Drics reference fail inside different
    // functions of std/json.drc; the stack the program shows is the same.
    let dir = workdir("std");
    std::fs::write(
        dir.join("j.drc"),
        "import std.json\n\nfn show(v: json.Value) -> Str {\n    return json.pretty(v)\n}\n\nfn main() uses Io {\n    print(show(json.Arr([json.Float((0.0 - 1.0).sqrt())])))\n}\n",
    )
    .unwrap();
    let fast = drics(&dir, "vm", &["run", "j.drc"]);
    let lines = stack_lines(&fast.2);
    assert_eq!(lines.len(), 4, "{}", fast.2);
    assert!(lines[1].starts_with("  std.json.pretty"), "{}", fast.2);
    assert_eq!(lines[2..], ["  show at j.drc:4:12", "  main at j.drc:8:11"]);
    let reference = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(&dir)
        .args(["run", "j.drc"])
        .env("DRICS_JSON", "reference")
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&reference.stderr), fast.2);
}

/// The memory statistics of `drics run --profile --json` on `src`: per kind, the
/// `[allocs, retains, releases, frees, cow]`, then `[peak_live, live_at_end]`.
/// One kind's `[allocs, retains, releases, frees, cow]`, by kind name.
type KindStats = Vec<(String, [u64; 5])>;

fn memory(dir: &Path, name: &str, src: &str) -> (KindStats, [u64; 2], String) {
    std::fs::write(dir.join(name), src).unwrap();
    let (code, _, err) = drics(dir, "vm", &["run", "--profile", "--json", name]);
    assert_eq!(code, 0, "{err}");
    let line = err
        .lines()
        .find(|l| l.starts_with("{\"memory\":"))
        .unwrap_or_else(|| panic!("no memory statistics: {err}"))
        .to_string();
    let num = |s: &str, key: &str| -> u64 {
        let k = format!("\"{key}\":");
        let at = s.find(&k).unwrap_or_else(|| panic!("no {key} in {s}")) + k.len();
        s[at..]
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let mut kinds = vec![];
    for kind in ["Str", "List", "Map", "record", "enum", "closure", "other"] {
        let k = format!("\"{kind}\":{{");
        let at = line.find(&k).unwrap() + k.len();
        let obj = &line[at..at + line[at..].find('}').unwrap()];
        let c = ["allocs", "retains", "releases", "frees", "cow"].map(|f| num(obj, f));
        if c != [0; 5] {
            kinds.push((kind.to_string(), c));
        }
    }
    let rest = [num(&line, "peak_live"), num(&line, "live_at_end")];
    (kinds, rest, err)
}

#[test]
fn the_profile_counts_a_copy_on_write_exactly() {
    let dir = workdir("rc-list");
    // `xs` is shared by `ys` (a retain), moved to `zs` at its last use, and `zs.push` copies
    // the shared list first: two lists, one copy-on-write, three releases, both freed.
    let (kinds, rest, err) = memory(
        &dir,
        "l.drc",
        "fn main() uses Io {\n    let xs = [1, 2, 3]\n    let ys = xs\n    let mut zs = xs\n    zs.push(4)\n    print(ys.len() + zs.len())\n}\n",
    );
    assert_eq!(kinds, [("List".to_string(), [2, 1, 3, 2, 1])], "{err}");
    assert_eq!(rest, [2, 0], "{err}");
    let (code, _, text) = drics(&dir, "vm", &["run", "--profile", "l.drc"]);
    assert_eq!(code, 0);
    assert!(
        text.contains("    List          2          1          3          2        1\n   total          2          1          3          2        1\nmemory: peak 2 live object(s); 0 still live at the end\n"),
        "{text}"
    );
}

#[test]
fn the_profile_counts_strings_records_enums_maps_and_closures_exactly() {
    let dir = workdir("rc-kinds");
    // A Str of more than 64 bytes is shared (b = a is a retain); shorter ones, and the
    // literals the code holds (live at the end), are copied.
    let (kinds, rest, err) = memory(
        &dir,
        "s.drc",
        "fn shout(s: Str) -> Str {\n    return s + \"!\"\n}\n\nfn main() uses Io {\n    let a = \"x\".repeat(100)\n    let b = a\n    let c = shout(a)\n    let short = \"hi\"\n    let d = short + short\n    print(b.len() + c.len() + d.len())\n}\n",
    );
    assert_eq!(kinds, [("Str".to_string(), [9, 1, 7, 6, 0])], "{err}");
    assert_eq!(rest, [7, 3], "{err}");
    let (kinds, rest, err) = memory(
        &dir,
        "k.drc",
        "type P {\n    x: Int,\n}\n\nfn main() uses Io {\n    let mut m: Map<Str, P> = Map()\n    m[\"a\"] = P { x: 1 }\n    let n = m\n    m[\"b\"] = P { x: 2 }\n    let opt = Some(P { x: 3 })\n    let f = fn(k: Int) -> Int { k + n.len() }\n    print(f(m.len()) + opt.map(fn(p: P) -> Int { p.x }).unwrap_or(0))\n}\n",
    );
    let want: Vec<(String, [u64; 5])> = [
        ("Str", [7, 0, 5, 5, 0]),
        ("Map", [2, 3, 5, 2, 1]),
        ("record", [3, 2, 5, 3, 0]),
        ("enum", [2, 0, 2, 2, 0]),
        ("closure", [2, 1, 3, 2, 0]),
    ]
    .into_iter()
    .map(|(k, c)| (k.to_string(), c))
    .collect();
    assert_eq!(kinds, want, "{err}");
    assert_eq!(rest, [13, 2], "{err}");
    // Every object is released once more than it is retained; a shared one is freed once.
    for (k, [allocs, retains, releases, frees, _]) in &kinds {
        assert!(releases <= &(allocs + retains), "{k}: {err}");
        assert!(frees <= allocs, "{k}: {err}");
    }
}

#[test]
fn without_profile_there_are_no_statistics_and_a_failed_run_still_has_them() {
    let dir = workdir("rc-off");
    std::fs::write(dir.join("boom.drc"), BOOM).unwrap();
    let (_, _, err) = drics(&dir, "vm", &["run", "boom.drc"]);
    assert!(!err.contains("memory:"), "{err}");
    let (code, _, err) = drics(&dir, "vm", &["run", "--profile", "boom.drc"]);
    assert_eq!(code, 1);
    assert!(err.contains("memory: peak "), "{err}");
    assert!(err.contains("stack (innermost first):"), "{err}");
}
