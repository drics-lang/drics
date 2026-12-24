//! `drics fix --edition YEAR` and the manifest's `edition` (COMPATIBILITY.md §4; G3 row
//! 12f), against the real binary. There is one edition, 2026, so on a real program the
//! migration is a no-op; the machinery itself is proved with a test-only edition in
//! `src/fix.rs`'s unit tests.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A fresh directory with these files.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fix-edition")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (path, body) in files {
        std::fs::write(dir.join(path), body).unwrap();
    }
    dir
}

fn drics(args: &[&str], file: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(args)
        .arg(file)
        .output()
        .unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

const MAIN: &str = "import util\n\nfn main() uses Io {\n    print(util.twice(2))\n}\n";
const UTIL: &str = "pub fn twice(n: Int) -> Int {\n    n * 2\n}\n";
const TOML: &str = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\n";

#[test]
fn fix_edition_2026_is_a_clean_no_op_on_a_lone_file_and_on_a_package() {
    let lone = project("lone", &[("one.drc", UTIL)]);
    let f = lone.join("one.drc");
    for args in [
        &["fix", "--edition", "2026"][..],
        &["fix", "--edition", "2026", "--check"][..],
        &["fix", "--edition", "2026", "--dry-run"][..],
    ] {
        let out = drics(args, &f);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", stderr(&out));
        assert!(out.stdout.is_empty(), "{args:?}: no diff");
        assert!(
            stderr(&out).ends_with("one.drc: already on edition 2026; nothing to migrate\n"),
            "{}",
            stderr(&out)
        );
    }
    assert_eq!(std::fs::read_to_string(&f).unwrap(), UTIL);
    // A package without `edition` is on the first edition: drics.toml is not touched.
    let pkg = project(
        "package",
        &[("drics.toml", TOML), ("main.drc", MAIN), ("util.drc", UTIL)],
    );
    let out = drics(
        &["fix", "--edition", "2026", "--check"],
        &pkg.join("main.drc"),
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let out = drics(&["fix", "--edition", "2026"], &pkg.join("main.drc"));
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stderr(&out).contains("already on edition 2026"));
    assert_eq!(
        std::fs::read_to_string(pkg.join("drics.toml")).unwrap(),
        TOML
    );
    assert_eq!(std::fs::read_to_string(pkg.join("util.drc")).unwrap(), UTIL);
}

#[test]
fn fix_edition_refuses_an_unknown_edition_and_the_flags_of_plain_fix() {
    let dir = project("refuse", &[("one.drc", UTIL)]);
    let f = dir.join("one.drc");
    let out = drics(&["fix", "--edition", "2030"], &f);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        stderr(&out),
        "error: unknown edition `2030`; the editions are 2026\n"
    );
    let out = drics(&["fix", "--edition", "2026", "--code", "E001"], &f);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("`drics fix --edition` does not take --code"),
        "{}",
        stderr(&out)
    );
    let out = drics(&["fix", "--edition", "2026", "--likely"], &f);
    assert_eq!(out.status.code(), Some(2));
    let out = drics(&["check", "--edition", "2026"], &f);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("`drics check` does not take --edition"),
        "{}",
        stderr(&out)
    );
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(["fix", "x.drc", "--edition"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("--edition needs a value"),
        "{}",
        stderr(&out)
    );
    assert_eq!(std::fs::read_to_string(&f).unwrap(), UTIL);
}

#[test]
fn drics_toml_takes_a_known_edition_and_names_the_editions_for_another() {
    let toml = |edition: &str| {
        format!("[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = {edition}\n")
    };
    let good = project(
        "good",
        &[
            ("drics.toml", &toml("\"2026\"")),
            ("main.drc", MAIN),
            ("util.drc", UTIL),
        ],
    );
    let out = drics(&["check"], &good.join("main.drc"));
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let out = drics(&["fix", "--edition", "2026"], &good.join("main.drc"));
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stderr(&out).contains("already on edition 2026"));

    let bad = project(
        "bad",
        &[
            ("drics.toml", &toml("\"2029\"")),
            ("main.drc", MAIN),
            ("util.drc", UTIL),
        ],
    );
    let out = drics(&["check", "--json"], &bad.join("main.drc"));
    assert_eq!(out.status.code(), Some(1));
    let json = String::from_utf8_lossy(&out.stdout);
    assert!(
        json.contains("\"code\":\"E612\",\"message\":\"drics.toml: unknown edition `2029`; the editions are 2026\""),
        "{json}"
    );
    assert!(
        json.contains("\"fix\":\"write `edition = \\\"2026\\\"`\""),
        "{json}"
    );
    // `drics fix --edition` will not guess from an edition it does not know.
    let out = drics(&["fix", "--edition", "2026"], &bad.join("main.drc"));
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("drics.toml names the unknown edition `2029`"),
        "{}",
        stderr(&out)
    );

    let number = project(
        "number",
        &[
            ("drics.toml", &toml("2026")),
            ("main.drc", MAIN),
            ("util.drc", UTIL),
        ],
    );
    let out = drics(&["check"], &number.join("main.drc"));
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("drics.toml: the value of `edition` must be a string"),
        "{}",
        stderr(&out)
    );
}
