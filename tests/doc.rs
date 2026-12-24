//! Tests for the tools of 0.9.22 (PRODUCTION.md, Section 8): `drics doc`, doc tests
//! (`drics test --doc`), and `drics test --filter`, `--list`, `-j`, `--coverage` and their JSON.

use std::path::{Path, PathBuf};
use std::process::Command;

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Runs `drics ARGS` in `cwd`: the exit code, stdout and stderr.
fn drics(cwd: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(cwd)
        .args(args)
        .env_remove("DRICS_ENGINE")
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

const LIB: &str = r#"//! Shapes and their areas.
//!
//! ```drics
//! expect shapes.area(shapes.Square(2)) == 4
//! ```

/// A shape with whole-number sides.
pub enum Shape {
    Square(Int),
    Rect(Int, Int),
}

/// A point on the grid.
pub type Point {
    x: Int,
    y: Int,
}

/// The area of `s`.
///
/// - never negative
///
/// ```drics
/// expect shapes.area(shapes.Rect(2, 3)) == 6
/// ```
pub fn area(s: Shape) -> Int {
    match s {
        Square(n) => n * n,
        Rect(w, h) => w * h,
    }
}

/// Prints the area, which must be at most `limit`.
pub fn show(s: Shape, limit: Int) -> Int uses Io
    requires limit >= 0
    ensures result <= limit
{
    let a = area(s)
    print("${a}")
    a
}

/// Not part of the API.
fn helper() -> Int {
    1
}
"#;

/// A simple structure check of an HTML page: the doctype, then tags that open and close in
/// order (void elements excepted), and no stray `<` or `&` in the text.
fn well_formed(html: &str) -> Result<(), String> {
    let body = html.strip_prefix("<!DOCTYPE html>\n").ok_or("no doctype")?;
    let mut stack: Vec<String> = vec![];
    let mut rest = body;
    while let Some(i) = rest.find(['<', '&']) {
        let after = &rest[i..];
        if let Some(entity) = after.strip_prefix('&') {
            let ok = ["amp;", "lt;", "gt;", "quot;"]
                .iter()
                .any(|e| entity.starts_with(e));
            if !ok {
                return Err(format!("a bare `&` at {:?}", &after[..after.len().min(20)]));
            }
            rest = entity;
            continue;
        }
        let end = after.find('>').ok_or("an unclosed tag")?;
        let tag = &after[1..end];
        if tag.contains('<') {
            return Err(format!("a `<` inside a tag: {tag}"));
        }
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        if let Some(closing) = tag.strip_prefix('/') {
            let closing = closing.trim();
            match stack.pop() {
                Some(open) if open == closing => {}
                other => return Err(format!("`</{closing}>` closes {other:?}")),
            }
        } else if !["meta", "br", "hr", "img", "link"].contains(&name.as_str()) {
            stack.push(name);
        }
        rest = &after[end + 1..];
    }
    if stack.is_empty() {
        Ok(())
    } else {
        Err(format!("never closed: {stack:?}"))
    }
}

#[test]
fn doc_writes_html_and_markdown_of_pub_items_with_effects_and_contracts() {
    let d = dir("doc_pages");
    std::fs::write(d.join("shapes.drc"), LIB).unwrap();
    let (code, _, err) = drics(&d, &["doc", "shapes.drc", "-o", "out"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(
        err.contains("1 module(s), 4 item(s): wrote 2 file(s) to out"),
        "{err}"
    );
    let html = std::fs::read_to_string(d.join("out/shapes.html")).unwrap();
    let index = std::fs::read_to_string(d.join("out/index.html")).unwrap();
    for page in [&html, &index] {
        well_formed(page).unwrap_or_else(|e| panic!("{e}\n{page}"));
        assert!(!page.contains("<script"), "no JavaScript");
    }
    assert!(index.contains("<a href=\"shapes.html\"><code>shapes</code></a>"));
    assert!(index.contains("Shapes and their areas."));
    // Every pub item, in source order, and nothing private.
    let order: Vec<usize> = [
        "id=\"enum-shape\"",
        "id=\"type-point\"",
        "id=\"fn-area\"",
        "id=\"fn-show\"",
    ]
    .iter()
    .map(|a| html.find(a).unwrap_or_else(|| panic!("{a}")))
    .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    assert!(!html.contains("helper") && !html.contains("Not part of the API"));
    // The signature with its effects and contracts, escaped.
    assert!(html.contains(
        "<pre><code class=\"language-drics\">pub fn show(s: Shape, limit: Int) -&gt; Int uses Io\n    requires limit &gt;= 0\n    ensures result &lt;= limit</code></pre>"
    ), "{html}");
    assert!(html.contains(
        "<p>Effects: Io. Contracts: 1 <code>requires</code>, 1 <code>ensures</code>. Line 34.</p>"
    ));
    assert!(html.contains("<p>Effects: pure. Line 26.</p>"));
    assert!(html.contains("<ul>\n<li>never negative</li>\n</ul>"));
    assert!(html.contains("<p>The area of <code>s</code>.</p>"));

    let (code, _, err) = drics(&d, &["doc", "shapes.drc", "--format", "md", "-o", "out"]);
    assert_eq!(code, Some(0), "{err}");
    let md = std::fs::read_to_string(d.join("out/shapes.md")).unwrap();
    assert!(md.starts_with("[Index](index.md)\n\n# Module `shapes`\n\nShapes and their areas.\n"));
    assert!(md.contains("- [fn `area`](#fn-area): The area of `s`.\n"));
    assert!(md.contains(
        "## fn `show`\n\n```drics\npub fn show(s: Shape, limit: Int) -> Int uses Io\n    requires limit >= 0\n    ensures result <= limit\n```\n\nEffects: Io. Contracts: 1 `requires`, 1 `ensures`. Line 34.\n"
    ), "{md}");
    assert!(md.contains("## enum `Shape`\n\n```drics\npub enum Shape {\n    Square(Int),\n    Rect(Int, Int),\n}\n```"));
    assert!(md.contains(
        "## type `Point`\n\n```drics\npub type Point {\n    x: Int,\n    y: Int,\n}\n```"
    ));
    assert!(!md.contains("helper"));
    let index = std::fs::read_to_string(d.join("out/index.md")).unwrap();
    assert!(index.contains("| [`shapes`](shapes.md) | Shapes and their areas. |"));

    // A bad format is a usage error; a program that does not check is not documented.
    assert_eq!(
        drics(&d, &["doc", "shapes.drc", "--format", "pdf"]).0,
        Some(2)
    );
    std::fs::write(d.join("bad.drc"), "pub fn f() -> Int { true }\n").unwrap();
    let (code, _, err) = drics(&d, &["doc", "bad.drc", "-o", "out"]);
    assert_eq!(code, Some(1));
    assert!(
        err.contains("bad.drc does not check, so it was not documented"),
        "{err}"
    );
    assert_eq!(drics(&d, &["doc", "shapes.drc", "--json"]).0, Some(2));
}

#[test]
fn doc_tests_pass_and_fail_with_lines_of_the_documented_file() {
    let d = dir("doc_tests");
    std::fs::write(d.join("shapes.drc"), LIB).unwrap();
    let (code, out, err) = drics(&d, &["test", "shapes.drc", "--doc", "--verbose"]);
    assert_eq!(
        (code, out.as_str()),
        (
            Some(0),
            "doc shapes ... ok\ndoc shapes.area ... ok\n\n2 passed, 0 failed\n"
        ),
        "{err}"
    );
    // A wrong example fails, and its error points at its line in the documented file.
    let bad = LIB.replace("Rect(2, 3)) == 6", "Rect(2, 3)) == 7");
    std::fs::write(d.join("shapes.drc"), &bad).unwrap();
    let (code, out, err) = drics(&d, &["test", "shapes.drc", "--doc"]);
    assert_eq!(code, Some(1));
    assert_eq!(out, "doc shapes.area ... FAILED\n\n1 passed, 1 failed\n");
    assert!(
        err.contains("error[R008]: expect failed: shapes.area(shapes.Rect(2, 3)) == 7"),
        "{err}"
    );
    assert!(err.contains("--> shapes.drc:24:5"), "{err}");
    // A block that does not check fails too; `no-run` blocks are only checked.
    let src = "/// ```drics no-run\n/// let n: Int = m.f(\"x\")\n/// ```\npub fn f(n: Int) -> Int {\n    n\n}\n\n/// ```drics no-run\n/// expect m.g() == 0\n/// ```\npub fn g() -> Int {\n    1\n}\n";
    std::fs::write(d.join("m.drc"), src).unwrap();
    let (code, out, err) = drics(&d, &["test", "m.drc", "--doc", "--verbose"]);
    assert_eq!(code, Some(1));
    assert_eq!(
        out,
        "doc m.f ... FAILED\ndoc m.g ... ok\n\n1 passed, 1 failed\n"
    );
    // Its fence is on line 1, which leaves no room above the code for the doc test's own
    // `import` and `test` lines, so the lines are the doc test's, and the file says so.
    assert!(
        err.contains("error[E101]") && err.contains("--> m.drc (doc test at line 1):3:22"),
        "{err}"
    );
    // An example that needs an effect gets `uses` for it, without saying so.
    let src = "/// ```drics\n/// expect m.now_ms() >= 0\n/// ```\npub fn now_ms() -> Int uses Clock {\n    0\n}\n";
    std::fs::write(d.join("m.drc"), src).unwrap();
    let (code, out, err) = drics(&d, &["test", "m.drc", "--doc"]);
    assert_eq!(
        (code, out.as_str()),
        (Some(0), "1 passed, 0 failed\n"),
        "{err}"
    );
    // --doc takes only its own options.
    let (code, _, err) = drics(&d, &["test", "m.drc", "--doc", "--props"]);
    assert_eq!(code, Some(2));
    assert!(
        err.contains("`drics test --doc` does not take --props"),
        "{err}"
    );
}

#[test]
fn every_doc_test_of_the_standard_library_passes() {
    let d = dir("doc_std");
    let (code, out, err) = drics(&d, &["test", "std", "--doc"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.ends_with(" passed, 0 failed\n"), "{out}");
    let (code, out, _) = drics(&d, &["test", "std.hex", "--doc", "--list"]);
    assert_eq!(code, Some(0));
    assert_eq!(out, "doc std.hex\ndoc std.hex.encode\ndoc std.hex.decode\n");
    assert_eq!(drics(&d, &["test", "std.nope", "--doc"]).0, Some(2));
}

#[test]
fn docs_api_is_the_documentation_of_the_standard_library() {
    // docs/api/ must be what `drics doc std` writes, in both formats (docs/api/check_api.py).
    let api = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/api");
    let ms: Vec<_> = drics::modules::STD_MODULES
        .iter()
        .filter_map(|(n, _)| drics::doc::std_module(n))
        .collect();
    assert_eq!(ms.len(), drics::modules::STD_MODULES.len());
    for md in [false, true] {
        for (name, text) in drics::doc::pages(&ms, md) {
            let have = std::fs::read_to_string(api.join(&name)).unwrap_or_default();
            assert!(
                have == text,
                "docs/api/{name} is out of date: run `drics doc std -o docs/api && drics doc std --format md -o docs/api`"
            );
        }
    }
    // Every pub item of the standard library has a doc comment.
    for m in &ms {
        for i in &m.items {
            assert!(
                !i.doc.is_empty(),
                "{}.{} has no doc comment",
                m.name,
                i.name
            );
        }
    }
}

const TESTS: &str = r#"fn add(a: Int, b: Int) -> Int {
    a + b
}

fn sign(n: Int) -> Str {
    if n > 0 {
        return "positive"
    }
    match n {
        0 => "zero",
        _ => "negative",
    }
}

fn unused() -> Int {
    let x = 1
    x + 1
}

test "add" { expect add(1, 2) == 3 }
test "sign positive" { expect sign(5) == "positive" }
test "sign zero" { expect sign(0) == "zero" }
test "fails" { expect add(2, 2) == 5 }
"#;

#[test]
fn test_filter_and_list() {
    let d = dir("test_filter");
    std::fs::write(d.join("t.drc"), TESTS).unwrap();
    let (code, out, _) = drics(&d, &["test", "t.drc", "--list"]);
    assert_eq!(
        (code, out.as_str()),
        (
            Some(0),
            "test add\ntest sign positive\ntest sign zero\ntest fails\n"
        )
    );
    let (_, out, _) = drics(&d, &["test", "t.drc", "--list", "--filter", "sign"]);
    assert_eq!(out, "test sign positive\ntest sign zero\n");
    let (code, out, _) = drics(&d, &["test", "t.drc", "--filter", "sign", "--verbose"]);
    assert_eq!(
        (code, out.as_str()),
        (
            Some(0),
            "test sign positive ... ok\ntest sign zero ... ok\n\n2 passed, 0 failed, 2 filtered out\n"
        )
    );
    let (code, out, _) = drics(&d, &["test", "t.drc", "--filter", "nothing"]);
    assert_eq!(
        (code, out.as_str()),
        (Some(0), "0 passed, 0 failed, 4 filtered out\n")
    );
    let (code, out, _) = drics(&d, &["test", "t.drc", "--filter", "fail"]);
    assert_eq!(code, Some(1));
    assert_eq!(
        out,
        "test fails ... FAILED\n\n0 passed, 1 failed, 3 filtered out\n"
    );
    // JSON: the list as one object, with each test's line.
    let (_, out, _) = drics(
        &d,
        &["test", "t.drc", "--list", "--json", "--filter", "zero"],
    );
    assert_eq!(
        out,
        "{\"tests\":[{\"kind\":\"test\",\"name\":\"sign zero\",\"file\":\"t.drc\",\"line\":22}]}\n"
    );
    let (code, _, err) = drics(&d, &["test", "t.drc", "--list", "--props"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("--list cannot go with --props"), "{err}");
    let (code, _, err) = drics(&d, &["run", "t.drc", "--filter", "x"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("`drics run` does not take --filter"), "{err}");
}

#[test]
fn parallel_runs_match_serial_runs_in_order() {
    let d = dir("test_parallel");
    // Tests that take different times, that print, draw from `Random`, sleep on the fake
    // clock and fail: every run prints the same, in the order written.
    let mut src = String::from("import std.random\nimport std.time\n\n");
    for i in 0..24 {
        let spin = (24 - i) * 2000;
        src.push_str(&format!(
            "test \"t{i:02}\" uses Io, Random, Clock {{\n    let mut s = 0\n    for k in range(0, {spin}) {{\n        s += k % 7\n    }}\n    print(\"t{i}\")\n    let start = time.now()\n    time.sleep(time.seconds(5))\n    expect time.since(start, time.now()) == time.seconds(5)\n    expect time.format_rfc3339(start) == \"2026-12-24T00:00:00Z\"\n    print(\"${{random.int(0, 1000000)}}\")\n    expect s >= 0 and {i} % 5 != 3\n}}\n\n"
        ));
    }
    std::fs::write(d.join("p.drc"), &src).unwrap();
    let clock = ["--clock", "2026-12-24T00:00:00Z"];
    let run = |extra: &[&str]| {
        let mut args = vec!["test", "p.drc", "--verbose"];
        args.extend_from_slice(&clock);
        args.extend_from_slice(extra);
        drics(&d, &args)
    };
    let serial = run(&["-j", "1"]);
    assert_eq!(serial.0, Some(1));
    assert!(
        serial.1.ends_with("\n19 passed, 5 failed\n"),
        "{}",
        serial.1
    );
    assert!(
        serial.1.starts_with(
            "test t00 ... ok\ntest t01 ... ok\ntest t02 ... ok\ntest t03 ... FAILED\n"
        )
    );
    for extra in [&["-j", "8"][..], &["-j4"], &[]] {
        for _ in 0..3 {
            assert_eq!(run(extra), serial, "{extra:?}");
        }
    }
    // Each test has its own seed: a test draws the same alone as after the others.
    let src = "import std.random\n\ntest \"a\" uses Random { expect random.int(0, 1000000) == -1 }\ntest \"b\" uses Random { expect random.int(0, 1000000) == -1 }\n";
    std::fs::write(d.join("s.drc"), src).unwrap();
    let lefts = |extra: &[&str]| {
        let mut args = vec!["test", "s.drc"];
        args.extend_from_slice(extra);
        let err = drics(&d, &args).2;
        err.lines()
            .filter(|l| l.contains("note: left:"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let both = lefts(&["-j", "1"]);
    assert_eq!(both.len(), 2);
    assert_eq!(both[0], both[1]);
    assert_eq!(lefts(&["--filter", "b"]), vec![both[0].clone()]);
    assert_eq!(drics(&d, &["test", "p.drc", "-j", "0"]).0, Some(2));
    assert_eq!(drics(&d, &["test", "p.drc", "-j", "x"]).0, Some(2));
}

#[test]
fn coverage_counts_statements_per_function_and_file() {
    let d = dir("test_coverage");
    std::fs::write(d.join("t.drc"), TESTS).unwrap();
    let (code, out, _) = drics(&d, &["test", "t.drc", "--coverage", "--filter", "i"]);
    assert_eq!(code, Some(1));
    // `add` 1 statement; `sign` 5 (the `if`, the `return`, the `match` and its two arms);
    // `unused` 2. "sign positive" and "sign zero" never reach the `_` arm (line 11);
    // "fails" runs `add`.
    assert_eq!(
        out,
        "test fails ... FAILED\n\n2 passed, 1 failed, 1 filtered out\n\ncoverage (statements, run on the tree-walker): 5 of 8 (62.5%)\n  t.drc: 5 of 8 (62.5%)\n    add (line 1): 1 of 1 (100.0%)\n    sign (line 5): 4 of 5 (80.0%), not run: line 11\n    unused (line 15): 0 of 2 (0.0%), not run: lines 16, 17\n"
    );
    // The same numbers on every engine setting and with any number of threads.
    for j in ["1", "3"] {
        let (_, o, _) = drics(
            &d,
            &["test", "t.drc", "--coverage", "--filter", "i", "-j", j],
        );
        assert_eq!(o, out);
    }
    // A test of a std function counts nothing of std.
    std::fs::write(
        d.join("h.drc"),
        "import std.hex\n\nfn twice(s: Str) -> Str {\n    hex.encode(s.bytes()) + hex.encode(s.bytes())\n}\n\ntest \"t\" { expect twice(\"a\") == \"6161\" }\n",
    )
    .unwrap();
    let (code, out, _) = drics(&d, &["test", "h.drc", "--coverage"]);
    assert_eq!(code, Some(0));
    assert!(out.ends_with("coverage (statements, run on the tree-walker): 1 of 1 (100.0%)\n  h.drc: 1 of 1 (100.0%)\n    twice (line 3): 1 of 1 (100.0%)\n"), "{out}");
}

#[test]
fn coverage_writes_lcov_and_json() {
    let d = dir("test_lcov");
    std::fs::write(d.join("t.drc"), TESTS).unwrap();
    let (code, _, err) = drics(&d, &["test", "t.drc", "--coverage-out", "t.lcov"]);
    assert_eq!(code, Some(1));
    assert!(
        err.contains("wrote the lcov coverage of 1 file(s) to t.lcov"),
        "{err}"
    );
    let lcov = std::fs::read_to_string(d.join("t.lcov")).unwrap();
    assert_eq!(
        lcov,
        "TN:\nSF:t.drc\nFN:1,add\nFN:5,sign\nFN:15,unused\nFNDA:2,add\nFNDA:2,sign\nFNDA:0,unused\nFNF:3\nFNH:2\nDA:2,2\nDA:6,2\nDA:7,1\nDA:9,1\nDA:10,1\nDA:11,0\nDA:16,0\nDA:17,0\nLF:8\nLH:5\nend_of_record\n"
    );
    // The lcov grammar: each record from `TN:` or `SF:` to `end_of_record`, keys it knows.
    for line in lcov.lines() {
        let key = line.split(':').next().unwrap_or("");
        assert!(
            [
                "TN",
                "SF",
                "FN",
                "FNDA",
                "FNF",
                "FNH",
                "DA",
                "LF",
                "LH",
                "end_of_record"
            ]
            .contains(&key),
            "{line}"
        );
    }
    let (_, out, _) = drics(&d, &["test", "t.drc", "--coverage", "--json"]);
    let last = out.lines().last().unwrap_or("");
    assert_eq!(
        last,
        "{\"coverage\":{\"unit\":\"statement\",\"engine\":\"tree\",\"statements\":8,\"covered\":5,\"files\":[{\"file\":\"t.drc\",\"statements\":8,\"covered\":5,\"functions\":[{\"name\":\"add\",\"line\":1,\"calls\":2,\"statements\":1,\"covered\":1,\"missed_lines\":[]},{\"name\":\"sign\",\"line\":5,\"calls\":2,\"statements\":5,\"covered\":4,\"missed_lines\":[11]},{\"name\":\"unused\",\"line\":15,\"calls\":0,\"statements\":2,\"covered\":0,\"missed_lines\":[16,17]}]}]}}"
    );
    // The lines before it are as without --coverage.
    let (_, plain, _) = drics(&d, &["test", "t.drc", "--json"]);
    assert!(out.starts_with(&plain), "{out}");
    let (_, out, _) = drics(&d, &["test", "t.drc", "--doc", "--coverage"]);
    assert!(out.is_empty());
}
