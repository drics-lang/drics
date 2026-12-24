//! `drics fmt`: the canonical formatter (docs/PLAN.md Phase 1; competitors.md item 9).

use std::path::{Path, PathBuf};
use std::process::Command;

use drics::fmt::{FmtError, format_source, shape};

fn fmt(src: &str) -> String {
    match format_source(src) {
        Ok(s) => s,
        Err(e) => panic!("not formatted: {e:?}\n{src}"),
    }
}

fn repo_files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let paths = [root.join("examples"), root.join("programs")];
    let paths: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
    let files = drics::fmt::collect(&refs).unwrap();
    assert!(files.len() >= 7, "{files:?}");
    files.into_iter().map(PathBuf::from).collect()
}

fn comment_texts(src: &str) -> Vec<String> {
    src.lines()
        .filter_map(|l| l.find("//").map(|k| l[k..].trim_end().to_string()))
        .collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    drics::frontend(src).1.iter().map(|d| d.code).collect()
}

#[test]
fn fmt_is_idempotent_on_the_examples_and_programs() {
    for f in repo_files() {
        let src = std::fs::read_to_string(&f).unwrap();
        let once = fmt(&src);
        assert_eq!(fmt(&once), once, "{}", f.display());
    }
}

#[test]
fn fmt_keeps_the_meaning_of_the_examples_and_programs() {
    for f in repo_files() {
        let src = std::fs::read_to_string(&f).unwrap();
        let out = fmt(&src);
        let before = drics::parser::parse_program(&src).unwrap();
        let after = drics::parser::parse_program(&out).unwrap();
        assert_eq!(shape(&before), shape(&after), "{}", f.display());
        assert_eq!(codes(&src), codes(&out), "{}", f.display());
    }
}

#[test]
fn the_examples_and_programs_are_already_formatted() {
    for f in repo_files() {
        let src = std::fs::read_to_string(&f).unwrap();
        assert_eq!(fmt(&src), src, "{} is not formatted", f.display());
    }
}

#[test]
fn fmt_keeps_run_and_test_output() {
    use drics::interp::{Interp, TestResult};
    let src = std::fs::read_to_string(format!("{}/examples/shop.drc", env!("CARGO_MANIFEST_DIR")))
        .unwrap();
    // Tabs for indentation, and runs of blank lines.
    let messy: String = src.replace("    ", "\t").replace("\n\n", "\n\n\n\n");
    let out = fmt(&messy);
    let results = |s: &str| {
        let prog = drics::frontend(s).0.unwrap();
        let mut it = Interp::new(&prog, false);
        it.run_main().unwrap();
        let tests: Vec<bool> = prog
            .tests
            .iter()
            .map(|t| matches!(it.run_test(t), TestResult::Pass))
            .collect();
        (it.output.clone(), tests)
    };
    assert_eq!(results(&src), results(&out));
    assert_eq!(out, src, "the messy copy formats back to the original");
}

const MESSY: &str = "// header comment

type Point {   x: Int, y: Int }
enum Color {Red,Green,
  Blue}
fn add(a:Int,b:Int)->Int requires a>=0 ensures result>=a {a+b}
fn main() uses Io {
  let p=Point{x:1,y:2}   // a point
  // before the print


  print(add(p.x,p.y))
  let xs=[1,2,3]
  for x in xs { if x>1 { print(x) } }
  let c = match Red { Red => 1, Green => 2, Blue => 3 }
  let mut n = 0
  n += c
  let s = if n > 1 { \"big\" } else { \"small\" }
  print(s)
}
";

const TIDY: &str = "// header comment

type Point {
    x: Int
    y: Int
}

enum Color { Red, Green, Blue }

fn add(a: Int, b: Int) -> Int
    requires a >= 0
    ensures result >= a
{
    a + b
}

fn main() uses Io {
    let p = Point { x: 1, y: 2 } // a point
    // before the print

    print(add(p.x, p.y))
    let xs = [1, 2, 3]
    for x in xs {
        if x > 1 {
            print(x)
        }
    }
    let c = match Red { Red => 1, Green => 2, Blue => 3 }
    let mut n = 0
    n += c
    let s = if n > 1 { \"big\" } else { \"small\" }
    print(s)
}
";

#[test]
fn fmt_has_one_style() {
    assert_eq!(fmt(MESSY), TIDY);
    assert_eq!(fmt(TIDY), TIDY);
}

#[test]
fn long_lists_break_one_item_per_line_with_a_trailing_comma() {
    let src = "fn f(a: Int, b: Int, c: Int) -> Int {\n    a\n}\n\
               fn main() uses Io {\n    print(f(100000000000000, 200000000000000, 300000000000000) + f(400000000000000, 500000000000000, 600000000000000))\n}\n";
    let out = fmt(src);
    assert!(
        out.contains(
            "    print(\n        f(100000000000000, 200000000000000, 300000000000000)\n            + f(400000000000000, 500000000000000, 600000000000000),\n    )\n"
        ),
        "{out}"
    );
    assert!(out.lines().all(|l| l.chars().count() <= drics::fmt::WIDTH));
    // A last argument that is a function literal stays on the line.
    let src = "fn main() uses Io {\n    let xs = [1, 2, 3].map(fn(x) {\n        let y = x * 2\n        y + 1\n    })\n    print(xs)\n}\n";
    assert_eq!(fmt(src), src);
    // A long signature puts each parameter on its own line.
    let src = "fn simulate(start: List<Int>, handler: Fn(Int) -> List<Int> uses e, limit: Int) -> Result<List<Str>, Str> uses e {\n    Ok([])\n}\n";
    assert_eq!(
        fmt(src),
        "fn simulate(\n    start: List<Int>,\n    handler: Fn(Int) -> List<Int> uses e,\n    limit: Int,\n) -> Result<List<Str>, Str> uses e {\n    Ok([])\n}\n"
    );
}

#[test]
fn fmt_keeps_every_comment_in_place() {
    let src = "// one\nfn main() uses Io { // two\n    let xs = [\n        1, // three\n        // four\n        2,\n    ]\n    match xs.len() {\n        // five\n        0 => print(\"none\"), // six\n        _ => print(\"some\"),\n    }\n    print(xs) // seven\n    // eight\n}\n// nine\n";
    let out = fmt(src);
    assert_eq!(comment_texts(&out), comment_texts(src));
    assert!(out.contains("fn main() uses Io { // two\n"), "{out}");
    assert!(
        out.contains("        1, // three\n        // four\n        2,\n"),
        "{out}"
    );
    assert!(
        out.contains("        0 => print(\"none\"), // six\n"),
        "{out}"
    );
    assert!(
        out.contains("    print(xs) // seven\n    // eight\n}\n// nine\n"),
        "{out}"
    );
    assert_eq!(fmt(&out), out);
    // Trailing comments on consecutive lines line up.
    let src = "type T {\n    a: Int // x\n    bbbbbb: Int // y\n}\n";
    assert_eq!(
        fmt(src),
        "type T {\n    a: Int      // x\n    bbbbbb: Int // y\n}\n"
    );
}

#[test]
fn fmt_keeps_parentheses_literals_and_shorthand_as_written() {
    let src = "type P {\n    a: Int\n}\n\nfn f(a: Int, t: (Int, (Int, Int))) -> P {\n    let x = (a + 1) * 2 + (3)\n    let y = 1_000 + (t.1).0\n    let s = \"tab\\t${a} \\${a}\"\n    P { a }\n}\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn fmt_refuses_a_file_that_does_not_parse() {
    match format_source("fn main( {\n}\n") {
        Err(FmtError::Syntax(d)) => assert_eq!(d.code, "P001"),
        other => panic!("{other:?}"),
    }
    match format_source("fn main() { let s = \"open\n}\n") {
        Err(FmtError::Syntax(d)) => assert_eq!(d.code, "L002"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn fmt_on_the_command_line() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fmt-cli");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let ugly = "fn main() uses Io {print(1)}\n";
    let good = "fn main() uses Io {\n    print(1)\n}\n";
    let bad = "fn main( {\n";
    std::fs::write(dir.join("a.drc"), ugly).unwrap();
    std::fs::write(dir.join("sub/b.drc"), good).unwrap();
    std::fs::write(dir.join("sub/notes.txt"), "not drics").unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    // --check lists the files that would change and exits 1; it changes nothing.
    let out = run(&["fmt", "--check", "."]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "./a.drc\n");
    assert_eq!(std::fs::read_to_string(dir.join("a.drc")).unwrap(), ugly);
    // --diff prints a unified diff.
    let out = run(&["fmt", "--diff", "a.drc"]);
    assert_eq!(out.status.code(), Some(0));
    let diff = String::from_utf8_lossy(&out.stdout);
    assert!(
        diff.starts_with("--- a.drc\n+++ a.drc (formatted)\n"),
        "{diff}"
    );
    assert!(diff.contains("-fn main() uses Io {print(1)}\n+fn main() uses Io {\n"));
    // Without options, it rewrites in place, recursing into directories.
    let out = run(&["fmt", "."]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(std::fs::read_to_string(dir.join("a.drc")).unwrap(), good);
    assert_eq!(run(&["fmt", "--check", "."]).status.code(), Some(0));
    // A file that does not parse is refused with its code, and never rewritten.
    std::fs::write(dir.join("c.drc"), bad).unwrap();
    let out = run(&["fmt", "c.drc", "a.drc"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("error[P001]"), "{err}");
    assert!(
        err.contains("c.drc: not formatted: it does not parse (P001)"),
        "{err}"
    );
    assert_eq!(std::fs::read_to_string(dir.join("c.drc")).unwrap(), bad);
    // Options it does not take are usage errors.
    assert_eq!(run(&["fmt", "a.drc", "--json"]).status.code(), Some(2));
    assert_eq!(
        run(&["fmt", "a.drc", "--allow", "Io"]).status.code(),
        Some(2)
    );
    assert_eq!(run(&["fmt"]).status.code(), Some(2));
}

#[test]
fn fmt_prints_holes() {
    let src = "fn f(n: Int) -> Int {\n    ?x + _\n}\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn a_contract_split_over_lines_is_quoted_on_one_line() {
    // `drics fmt` breaks a long `ensures` and `expect`; the messages that quote them
    // (R001, R002, R008) read the same as before formatting, with string literals kept.
    let src = "fn pick(first_value: Int, second_value: Int, third_value: Int) -> Int requires first_value > 0 and second_value > 0 and third_value > 0 and first_value < 1000 and \"a  b\" != \"c\" ensures result >= first_value and result >= second_value and result >= third_value and result < 1000000 { first_value }\n\
test \"pick\" {\n    expect 100000000000 + 200000000000 + 300000000000 == 1 + 2 + 3 + 4 + 5 + 6 + 7 + 8 + 9 + 10 + 11 + 12 + 13 + 14 + 15 + 16\n}\n\
fn main() uses Io {\n    print(pick(1, 2, 3))\n}\n";
    let formatted = fmt(src);
    assert!(
        formatted.contains("\n        and result >= second_value\n"),
        "{formatted}"
    );
    assert!(formatted.contains("\n        == 1 + 2"), "{formatted}");
    let run = |text: &str| {
        let (prog, _) = drics::frontend(text);
        let prog = prog.unwrap();
        let mut it = drics::interp::Interp::new(&prog, false);
        let main = it.run_main().expect_err("ensures is broken");
        let test = match it.run_test(&prog.tests[0]) {
            drics::interp::TestResult::Fail(d) => d,
            drics::interp::TestResult::Pass => panic!("the test passes"),
        };
        (main.msg, test.msg)
    };
    let (ensures, expect) = run(&formatted);
    assert_eq!(
        ensures,
        "contract broken: `pick` ensures `result >= first_value and result >= second_value and result >= third_value and result < 1000000`"
    );
    assert!(expect.starts_with(
        "expect failed: 100000000000 + 200000000000 + 300000000000 == 1 + 2 + 3 + 4 "
    ));
    assert!(!expect.contains('\n') && !expect.contains("  "), "{expect}");
    assert_eq!(
        run(&formatted),
        run(src),
        "the same before and after formatting"
    );
    let calls = formatted.replace("print(pick(1, 2, 3))", "print(pick(0, 2, 3))");
    let (prog, _) = drics::frontend(&calls);
    let mut it = drics::interp::Interp::new(prog.as_ref().unwrap(), false);
    let d = it.run_main().expect_err("requires is broken");
    assert_eq!(d.code, "R001");
    assert_eq!(
        d.msg,
        "contract broken: `pick` requires `first_value > 0 and second_value > 0 and third_value > 0 and first_value < 1000 and \"a  b\" != \"c\"`"
    );
    assert_eq!(
        drics::ast::one_line("a\n    // why\n    and \"x  \\\"  y\"   b"),
        "a and \"x  \\\"  y\" b"
    );
}

#[test]
fn a_trailing_comment_stays_on_the_line_of_its_code_when_a_bracket_breaks() {
    let cases: &[(&str, &str)] = &[
        // A function body on one line.
        (
            "fn tax(o: Order) -> Int { o.total/10 }   // 10 percent\n",
            "fn tax(o: Order) -> Int {\n    o.total / 10 // 10 percent\n}\n",
        ),
        // A test body, and the last line of a body on two lines.
        (
            "test \"t\" { expect 1 + 1 == 2 }  // check\n",
            "test \"t\" {\n    expect 1 + 1 == 2 // check\n}\n",
        ),
        (
            "fn two(n: Int) -> Int { let t = n   // first\n    t / 2 }   // half\n",
            "fn two(n: Int) -> Int {\n    let t = n // first\n    t / 2     // half\n}\n",
        ),
        // A record type, an enum, a `for` body and an `else` block.
        (
            "type T { a: Int, b: Int }  // record\n",
            "type T {\n    a: Int\n    b: Int // record\n}\n",
        ),
        (
            "enum S { A(Int), B(Int) }  // shapes\n",
            "enum S {\n    A(Int),\n    B(Int), // shapes\n}\n",
        ),
        (
            "fn f(xs: List<Int>) uses Io {\n    for x in xs { print(x) }  // each\n}\n",
            "fn f(xs: List<Int>) uses Io {\n    for x in xs {\n        print(x) // each\n    }\n}\n",
        ),
        // A function literal that breaks inside a call keeps the call on its line.
        (
            "fn big(xs: List<Int>) -> List<Int> { xs.map(fn(x) { let y = x * 2\n    y + 1 }) }  // doubled\n",
            "fn big(xs: List<Int>) -> List<Int> {\n    xs.map(fn(x) {\n        let y = x * 2\n        y + 1 // doubled\n    })\n}\n",
        ),
    ];
    for (src, want) in cases {
        let out = fmt(src);
        assert_eq!(&out, want, "from:\n{src}");
        assert_eq!(fmt(&out), out, "idempotent:\n{out}");
        assert_eq!(comment_texts(&out), comment_texts(src));
    }
    // A long list, call and match: the comment goes with the last item, and nothing
    // ends up after the closing bracket.
    let src = "fn f(a: Int, b: Int, c: Int, d: Int, e: Int, g: Int, h: Int) -> Int { a }\n\
fn main() uses Io {\n    let xs = [1111111111, 2222222222, 3333333333, 4444444444, 5555555555, 6666666666, 77777777777, 8]  // numbers\n    let n = f(111111111111111, 2222222222, 3333333333, 4444444444, 5555555555, 6666666666, 777777777777)  // call\n    let m = match xs.len() { 0 => \"none\", 1 => \"one\", _ => \"many and many and many and many and many and more\" }  // how many\n    print(m)\n}\n";
    let out = fmt(src);
    assert!(out.contains("        8, // numbers\n    ]\n"), "{out}");
    assert!(
        out.contains("        777777777777, // call\n    )\n"),
        "{out}"
    );
    assert!(
        out.contains("\"many and many and many and many and many and more\", // how many\n    }\n"),
        "{out}"
    );
    assert_eq!(fmt(&out), out);
    assert_eq!(comment_texts(&out), comment_texts(src));
    // A closing brace that was already on its own line keeps its comment, and a block
    // that stays on one line keeps the comment after it.
    let src = "fn f() -> Int {\n    1\n} // end\n\nfn g(n: Int) -> Int {\n    let h = fn(x: Int) -> Int { x + 1 } // inc\n    h(n)\n}\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn comments_inside_a_parameter_list_are_kept() {
    // Erratum E47: this was refused as "a bug in `drics fmt`".
    let src = "fn f(\n    a: Int, // first\n    // own line\n    b: Int, // last\n) -> Int {\n    a + b\n}\n";
    assert_eq!(fmt(src), src);
    let short = "fn g(a: Int, // the only one\n) -> Int { a }\n";
    let out = fmt(short);
    assert_eq!(
        out,
        "fn g(\n    a: Int, // the only one\n) -> Int {\n    a\n}\n"
    );
    assert_eq!(fmt(&out), out);
    let after = "fn h(a: Int,\n    b: Int) -> Int { a + b } // sum\n";
    assert_eq!(
        fmt(after),
        "fn h(a: Int, b: Int) -> Int {\n    a + b // sum\n}\n"
    );
}

#[test]
fn a_carriage_return_prints_back_as_the_r_escape() {
    // The `\r` escape (0.9.8): in a pattern, `drics fmt` rebuilds the literal from its text.
    let src = "fn f(s: Str) -> Int {\n    match s { \"\\r\" => 1, \"a\\r\\n\" => 2, _ => 0 }\n}\n\nfn g() -> Str {\n    \"x\\ry\"\n}\n";
    let out = fmt(src);
    assert_eq!(out, src);
    assert!(!out.contains('\r'), "{out:?}");
    assert_eq!(fmt(&out), out);
}

/// `drics fmt` knows the standard library by its path, `src/std/NAME.drc` for a module
/// `std.NAME`, as the std loader does, and parses it as std, where `intrinsic fn` is
/// allowed: 0.9.14 refused 6 of the 9 files with E701. The std stays formatted. The same
/// text elsewhere is a user's file, still refused, and `--check` then exits 1.
#[test]
fn fmt_formats_the_standard_library_and_check_fails_on_a_refused_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let run = |dir: &Path, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap()
    };
    let out = run(root, &["fmt", "--check", "src/std"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{err}");
    assert!(!err.contains("E701"), "{err}");
    let n = drics::modules::STD_MODULES.len();
    assert!(
        err.contains(&format!("{n} file(s) checked, 0 would be reformatted")),
        "{err}"
    );
    // From inside the directory too.
    let out = run(&root.join("src/std"), &["fmt", "--check", "regex.drc"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // A copy outside src/std is not std: E701, and --check exits 1.
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fmt-std");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("std")).unwrap();
    let regex = std::fs::read_to_string(root.join("src/std/regex.drc")).unwrap();
    std::fs::write(dir.join("std/regex.drc"), &regex).unwrap();
    std::fs::write(dir.join("ok.drc"), "fn main() uses Io {\n    print(1)\n}\n").unwrap();
    let out = run(&dir, &["fmt", "--check", "."]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("error[E701]"), "{err}");
    assert!(
        err.contains("1 file(s) not formatted because they do not parse"),
        "{err}"
    );
    // A std file that is not formatted is listed, and --check exits 1.
    std::fs::create_dir_all(dir.join("src/std")).unwrap();
    std::fs::write(
        dir.join("src/std/regex.drc"),
        regex.replacen("intrinsic fn ", "intrinsic  fn ", 1),
    )
    .unwrap();
    let out = run(&dir, &["fmt", "--check", "src/std"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "src/std/regex.drc\n");
}

/// L004 retired (0.9.15): `drics fmt` keeps a string inside `${...}` exactly as written, at
/// any depth, and its output parses to the same program (fmt checks that itself).
#[test]
fn fmt_round_trips_strings_inside_interpolations() {
    let src = "fn f(s: Str) -> Str {\n    \"<${s}>\"\n}\n\nfn main() uses Io {\n    let xs = [\"a\", \"b\"]\n    print(\"${xs.join(\", \")} ${f(\"in ${f(\"}\")}\")} ${\"\\\"q\\\"\"}\")\n}\n";
    assert_eq!(fmt(src), src);
    let messy = "fn main() uses Io {\nprint(\"${[\"a\",\"b\"].join(\", \")}\")\n}\n";
    let once = fmt(messy);
    assert_eq!(
        once,
        "fn main() uses Io {\n    print(\"${[\"a\",\"b\"].join(\", \")}\")\n}\n"
    );
    assert_eq!(fmt(&once), once);
}
