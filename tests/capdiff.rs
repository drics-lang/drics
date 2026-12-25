//! `drics capabilities FILE --diff REV` (RFC 0012, A.8, stage 0.9.(N+5)): every grant,
//! budget and `uses` that grew since a git commit, for CI.

use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(["-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write(dir: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

fn drics(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn app_toml(effects: &str, grant: &str) -> String {
    format!(
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [{effects}]\n\n[modules]\n\"*\" = [{effects}]\n\n[dependencies]\nutil = {{ path = \"../util\" }}\n\n[grants]\n\"util\" = [{grant}]\n"
    )
}

fn util_toml(effects: &str) -> String {
    format!(
        "[package]\nname = \"util\"\nversion = \"0.1.0\"\neffects = [{effects}]\n\n[modules]\n\"*\" = [{effects}]\n"
    )
}

const MAIN: &str = "import util\n\nfn main() uses Io {\n    print(util.twice(2))\n}\n\ntest \"pure\" {\n    expect util.twice(1) == 2\n}\n";
const UTIL: &str = "pub fn twice(x: Int) -> Int {\n    x * 2\n}\n";

fn root() -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join("capdiff");
    let _ = std::fs::remove_dir_all(&r);
    std::fs::create_dir_all(&r).unwrap();
    r
}

#[test]
fn capabilities_diff_lists_every_grant_budget_and_uses_that_grew_since_a_commit() {
    let r = root();
    git(&r, &["init", "-q"]);
    write(
        &r,
        &[
            ("app/drics.toml", &app_toml("\"Io\"", "")),
            ("app/main.drc", MAIN),
            ("util/drics.toml", &util_toml("")),
            ("util/lib.drc", UTIL),
        ],
    );
    let (code, _, err) = drics(&r, &["check", "app/main.drc"]);
    assert_eq!(code, 0, "{err}");
    git(&r, &["add", "-A"]);
    git(&r, &["commit", "-q", "-m", "one"]);

    // Nothing changed.
    let (code, out, err) = drics(&r, &["capabilities", "app/main.drc", "--diff", "HEAD"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.ends_with(":\nnothing grew\n"), "{out}");

    // The dependency starts printing, which its grant, its manifest and the program's
    // own drics.toml must all allow; and a new function reads files.
    write(
        &r,
        &[
            ("app/drics.toml", &app_toml("\"Io\", \"File\"", "\"Io\"")),
            (
                "app/main.drc",
                &format!(
                    "{}\nfn load(p: Str) -> Int uses File {{\n    match read_file(p) {{\n        Ok(t) => t.len(),\n        Err(_) => 0,\n    }}\n}}\n",
                    MAIN.replace("test \"pure\" {", "test \"pure\" uses Io {")
                ),
            ),
            ("util/drics.toml", &util_toml("\"Io\"")),
            (
                "util/lib.drc",
                "pub fn twice(x: Int) -> Int uses Io {\n    print(\"twice\")\n    x * 2\n}\n",
            ),
        ],
    );
    // The new effect of `util` is E271 until `drics update` records it.
    let (code, _, err) = drics(&r, &["capabilities", "app/main.drc", "--diff", "HEAD"]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E271]"), "{err}");
    let (code, _, err) = drics(&r, &["update", "app/main.drc"]);
    assert_eq!(code, 0, "{err}");
    let head = git(&r, &["rev-parse", "--short=7", "HEAD"]);
    let (code, out, err) = drics(&r, &["capabilities", "app/main.drc", "--diff", "HEAD"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(
        out,
        format!(
            "capabilities of app/main.drc since HEAD ({head}):\n  \
             grew    [modules] \"*\": + `File`\n  \
             grew    [package] effects: + `File`\n  \
             grew    `util` uses: + `Io`\n  \
             grew    fn main.load: + `File`  (new)\n  \
             grew    grant of `util`: + `Io`\n  \
             grew    test \"pure\" in main: + `Io`\n\
             6 grew: a person who reviews drics.toml approves this before it is merged\n"
        )
    );
    let (code, out, _) = drics(
        &r,
        &["capabilities", "app/main.drc", "--diff=HEAD", "--json"],
    );
    assert_eq!(code, 1);
    assert!(
        out.contains(
            "\"grew\":[{\"what\":\"[modules] \\\"*\\\"\",\"effects\":[\"File\"],\"new\":false},"
        ),
        "{out}"
    );
    assert!(out.ends_with("\"shrank\":[]}\n"), "{out}");

    // Once committed, taking the effect back out only shrinks, which passes.
    git(&r, &["add", "-A"]);
    git(&r, &["commit", "-q", "-m", "two"]);
    write(
        &r,
        &[
            ("app/drics.toml", &app_toml("\"Io\", \"File\"", "")),
            ("util/drics.toml", &util_toml("")),
            ("util/lib.drc", UTIL),
        ],
    );
    let (code, _, err) = drics(&r, &["update", "app/main.drc"]);
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = drics(&r, &["capabilities", "app/main.drc", "--diff", "HEAD"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        out,
        format!(
            "capabilities of app/main.drc since HEAD ({}):\n  \
             shrank  `util` uses: - `Io`\n  \
             shrank  grant of `util`: - `Io`\n\
             nothing grew\n",
            git(&r, &["rev-parse", "--short=7", "HEAD"])
        )
    );

    // A program that did not exist at the commit: everything it may do is new.
    write(
        &r,
        &[("solo/hello.drc", "fn main() uses Io {\n    print(1)\n}\n")],
    );
    let (code, out, _) = drics(&r, &["capabilities", "solo/hello.drc", "--diff", "HEAD"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("solo/hello.drc did not exist at ")
            && out.contains("  grew    fn main: + `Io`  (new)\n"),
        "{out}"
    );

    // A commit that does not exist, and --diff without one, are usage errors.
    let (code, _, err) = drics(&r, &["capabilities", "app/main.drc", "--diff", "nope"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("`nope` is not a commit of the repository"),
        "{err}"
    );
    let (code, _, err) = drics(&r, &["capabilities", "app/main.drc", "--diff"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("--diff needs a commit, such as `--diff origin/main`"),
        "{err}"
    );
    let (code, _, _) = drics(
        &r,
        &["capabilities", "app/main.drc", "--diff", "HEAD", "--deps"],
    );
    assert_eq!(code, 2);
    let _ = std::fs::remove_dir_all(&r);
}
