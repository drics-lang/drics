//! `drics add` and `drics remove` for path sources (RFC 0012, A.6; G3 row 11a). Each
//! program is written to its own directory under `target/tmp`, the application in `app/`
//! and the packages beside it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn program(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("add")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

/// `drics CMD app/main.drc ARGS...`: (exit code, stdout, stderr).
fn drics(dir: &Path, cmd: &str, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .arg(cmd)
        .arg(dir.join("app/main.drc"))
        .args(args)
        .output()
        .expect("drics runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).replace('\\', "/"),
        String::from_utf8_lossy(&out.stderr).replace('\\', "/"),
    )
}

fn manifest(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("app/drics.toml")).unwrap()
}

const APP: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n";
const MAIN: &str = "fn main() uses Io {\n    print(\"x\")\n}\n";
const USES: &str =
    "import text_utils\n\nfn main() uses Io {\n    print(text_utils.shout(\"x\"))\n}\n";

fn packages(name: &str) -> PathBuf {
    program(
        name,
        &[
            ("app/drics.toml", APP),
            ("app/main.drc", MAIN),
            (
                "text_utils/drics.toml",
                "[package]\nname = \"text_utils\"\nversion = \"0.1.0\"\n",
            ),
            (
                "text_utils/lib.drc",
                "import words\n\npub fn shout(s: Str) -> Str {\n    s.upper() + \"!\"\n}\n",
            ),
            (
                "text_utils/words.drc",
                "pub fn n(s: Str) -> Int {\n    s.split(\" \").len()\n}\n",
            ),
            (
                "logger/drics.toml",
                "[package]\nname = \"logger\"\nversion = \"0.3.0\"\n",
            ),
            ("logger/lib.drc", "pub fn info(s: Str) -> Str {\n    s\n}\n"),
            // Not imported by lib.drc, and still counted: every module of a package.
            (
                "logger/out.drc",
                "pub fn log(s: Str) uses Io {\n    print(s)\n}\n",
            ),
        ],
    )
}

#[test]
fn add_a_pure_package_writes_its_dependency_and_a_grant_of_nothing() {
    let dir = packages("add-pure");
    let pkg = dir.join("text_utils");
    let (code, out, err) = drics(&dir, "add", &["--path", pkg.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "text_utils 0.1.0  (path ../text_utils)\n  effects:  none (pure)\n"
    );
    assert!(
        err.contains(
            "added `text_utils` 0.1.0 to drics.toml: pure, so its grant is `\"text_utils\" = []`"
        ),
        "{err}"
    );
    assert_eq!(
        manifest(&dir),
        format!(
            "{APP}\n[dependencies]\ntext_utils = {{ path = \"../text_utils\" }}\n\n[grants]\n\"text_utils\" = []\n"
        )
    );
    // The program can import it now; the first check writes the lock.
    std::fs::write(dir.join("app/main.drc"), USES).unwrap();
    let (code, _, err) = drics(&dir, "run", &[]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("drics.lock: written"), "{err}");
    // A second time: refused, and drics.toml is unchanged.
    let before = manifest(&dir);
    let (code, _, err) = drics(&dir, "add", &["--path", pkg.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        err.contains("`text_utils` is already a dependency in drics.toml"),
        "{err}"
    );
    assert_eq!(manifest(&dir), before);
}

#[test]
fn add_goes_under_existing_tables() {
    let dir = packages("add-tables");
    let app = format!("{APP}\n[dependencies]  # local\n\n[grants]\n# reviewed by a person\n");
    std::fs::write(dir.join("app/drics.toml"), &app).unwrap();
    let pkg = dir.join("text_utils");
    let (code, _, err) = drics(&dir, "add", &["--path", pkg.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        manifest(&dir),
        format!(
            "{APP}\n[dependencies]  # local\ntext_utils = {{ path = \"../text_utils\" }}\n\n[grants]\n\"text_utils\" = []\n# reviewed by a person\n"
        )
    );
}

#[test]
fn add_never_adds_a_package_that_needs_effects_and_prints_the_lines_a_person_adds() {
    let dir = packages("add-effects");
    let pkg = dir.join("logger");
    let (code, out, err) = drics(&dir, "add", &["--path", pkg.to_str().unwrap()]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(
        out,
        "logger 0.3.0  (path ../logger)\n  effects:  Io     ← pub fn log (out.drc:1)\n"
    );
    assert!(
        err.contains("logger needs effects, so drics add did not add it: no tool widens a grant."),
        "{err}"
    );
    assert!(
        err.contains("    [dependencies]  logger = { path = \"../logger\" }\n"),
        "{err}"
    );
    assert!(
        err.contains("    [grants]        \"logger\" = [\"Io\"]"),
        "{err}"
    );
    assert_eq!(manifest(&dir), APP, "drics.toml is not touched");
    let (code, out, _) = drics(&dir, "add", &["--path", pkg.to_str().unwrap(), "--json"]);
    assert_eq!(code, 1);
    assert_eq!(
        out.trim(),
        "{\"name\":\"logger\",\"version\":\"0.3.0\",\"source\":\"path+../logger\",\"effects\":[\"Io\"],\"functions\":[{\"effect\":\"Io\",\"function\":\"log\",\"pub\":true,\"file\":\"out.drc\",\"line\":1}],\"added\":false,\"needs_grant\":[\"Io\"]}"
    );
}

#[test]
fn add_counts_what_the_packages_own_dependencies_use() {
    let dir = packages("add-deep");
    std::fs::write(
        dir.join("text_utils/drics.toml"),
        "[package]\nname = \"text_utils\"\nversion = \"0.1.0\"\n\n[dependencies]\nlogger = { path = \"../logger\" }\n\n[grants]\n\"logger\" = [\"Io\"]\n",
    )
    .unwrap();
    let pkg = dir.join("text_utils");
    let (code, out, err) = drics(&dir, "add", &["--path", pkg.to_str().unwrap()]);
    assert_eq!(code, 1, "{err}");
    assert!(
        out.contains("  effects:  Io     ← pub fn log (../logger/out.drc:1)"),
        "{out}"
    );
    assert_eq!(manifest(&dir), APP);
}

#[test]
fn add_refuses_what_is_not_a_checked_package() {
    let dir = packages("add-refused");
    // No directory, no drics.toml, no lib.drc, a package that does not check.
    let (code, _, err) = drics(&dir, "add", &["--path", "no/such/dir"]);
    assert_eq!(code, 1);
    assert!(err.contains("there is no directory `no/such/dir`"), "{err}");
    std::fs::create_dir_all(dir.join("bare")).unwrap();
    let bare = dir.join("bare");
    let (_, _, err) = drics(&dir, "add", &["--path", bare.to_str().unwrap()]);
    assert!(
        err.contains("has no drics.toml, so it is not a package"),
        "{err}"
    );
    std::fs::write(
        bare.join("drics.toml"),
        "[package]\nname = \"bare\"\nversion = \"1.0.0\"\n",
    )
    .unwrap();
    let (_, _, err) = drics(&dir, "add", &["--path", bare.to_str().unwrap()]);
    assert!(
        err.contains("cannot add `bare`: the package has no `lib.drc`, which `import bare` loads"),
        "{err}"
    );
    std::fs::write(bare.join("lib.drc"), "pub fn f() -> Int {\n    \"no\"\n}\n").unwrap();
    let (code, _, err) = drics(&dir, "add", &["--path", bare.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        err.contains("the package `bare` does not check, so drics add did not add it:"),
        "{err}"
    );
    assert!(err.contains("error[E"), "{err}");
    assert_eq!(manifest(&dir), APP);
    // A registry name, and a program with no drics.toml.
    let (code, _, err) = drics(&dir, "add", &["stripe"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("registry dependencies are not supported yet (`stripe`)"),
        "{err}"
    );
    let single = program("add-single", &[("app/main.drc", MAIN)]);
    let pkg = dir.join("text_utils");
    let (code, _, err) = drics(&single, "add", &["--path", pkg.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        err.contains("has no drics.toml: a program needs one for dependencies"),
        "{err}"
    );
}

#[test]
fn add_puts_drics_toml_back_when_the_program_would_not_check() {
    let dir = packages("add-revert");
    // A local module with the package's name: E613 after the edit, so the edit is undone.
    std::fs::write(
        dir.join("app/text_utils.drc"),
        "pub fn f() -> Int {\n    1\n}\n",
    )
    .unwrap();
    let pkg = dir.join("text_utils");
    let (code, _, err) = drics(&dir, "add", &["--path", pkg.to_str().unwrap()]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("with the change the program does not check, so drics.toml is left as it was"),
        "{err}"
    );
    assert!(err.contains("error[E613]"), "{err}");
    assert_eq!(manifest(&dir), APP);
}

#[test]
fn remove_takes_out_the_dependency_and_its_grant_unless_it_is_still_imported() {
    let dir = packages("remove");
    let pkg = dir.join("text_utils");
    assert_eq!(drics(&dir, "add", &["--path", pkg.to_str().unwrap()]).0, 0);
    std::fs::write(dir.join("app/main.drc"), USES).unwrap();
    assert_eq!(drics(&dir, "check", &[]).0, 0);
    let added = manifest(&dir);
    // Still imported: refused, and nothing changes.
    let (code, _, err) = drics(&dir, "remove", &["text_utils"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("the program still imports `text_utils`: remove those imports first."),
        "{err}"
    );
    assert!(err.contains("error[E600]"), "{err}");
    assert_eq!(manifest(&dir), added);
    // A name that is not a dependency.
    let (code, _, err) = drics(&dir, "remove", &["text_util"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("`text_util` is not a dependency in drics.toml; did you mean `text_utils`?"),
        "{err}"
    );
    // Not imported any more: removed, and the lock loses its entry.
    std::fs::write(dir.join("app/main.drc"), MAIN).unwrap();
    let (code, _, err) = drics(&dir, "remove", &["text_utils"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("removed `text_utils` and its grant from drics.toml"),
        "{err}"
    );
    assert!(
        err.contains("drics.lock: updated (text_utils@0.1.0: removed)"),
        "{err}"
    );
    assert_eq!(
        manifest(&dir),
        format!("{APP}\n[dependencies]\n\n[grants]\n")
    );
    let lock = std::fs::read_to_string(dir.join("app/drics.lock")).unwrap();
    assert!(!lock.contains("text_utils"), "{lock}");
}
