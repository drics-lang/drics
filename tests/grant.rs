//! `drics grant` (RFC 0012, A.6, stage 0.9.(N+5)): the only command that widens a grant, for
//! people at a terminal.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn setup(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&r);
    let files = [
        (
            "app/drics.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n\n[modules]\n\"*\" = [\"Io\"]\n\n[dependencies]\nutil = { path = \"../util\" }\n\n[grants]\n\"util\" = []\n",
        ),
        (
            "app/main.drc",
            "import util\n\nfn main() uses Io {\n    util.say(\"hi\")\n}\n",
        ),
        (
            "util/drics.toml",
            "[package]\nname = \"util\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n\n[modules]\n\"*\" = [\"Io\"]\n",
        ),
        (
            "util/lib.drc",
            "pub fn say(s: Str) uses Io {\n    print(s)\n}\n",
        ),
    ];
    for (n, t) in files {
        let p = r.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
    r
}

#[test]
fn drics_grant_refuses_when_standard_input_is_not_a_terminal() {
    let r = setup("grant-pipe");
    let before = std::fs::read_to_string(r.join("app/drics.toml")).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(&r)
        .args(["grant", "app/main.drc", "util", "Io"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The answer is there, but it does not come from a terminal.
    use std::io::Write;
    child.stdin.take().unwrap().write_all(b"util\n").unwrap();
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(
        err.starts_with("error: drics grant is for people: it asks for the answer at a terminal, and standard input is not one, so drics.toml is unchanged\n"),
        "{err}"
    );
    assert!(
        err.contains("they run `drics grant app/main.drc util Io` themselves"),
        "{err}"
    );
    assert_eq!(
        std::fs::read_to_string(r.join("app/drics.toml")).unwrap(),
        before
    );
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn widen_rewrites_the_grant_line_or_adds_one() {
    let text = "[package]\nname = \"app\"\n\n[dependencies]\nutil = { path = \"../util\" }\n\n[grants]\n\"util\" = [\"Io\"]  # reviewed\n";
    let (man, _) = drics::manifest::parse(text, 0);
    let to = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        drics::grant::widen(text, &man, "util", &to(&["Io", "Net"])).unwrap(),
        text.replace(
            "\"util\" = [\"Io\"]  # reviewed\n",
            "\"util\" = [\"Io\", \"Net\"]\n"
        )
    );
    // Line endings are kept.
    let crlf = text.replace('\n', "\r\n");
    let (man2, _) = drics::manifest::parse(&crlf, 0);
    assert!(
        drics::grant::widen(&crlf, &man2, "util", &to(&["Io", "Net"]))
            .unwrap()
            .ends_with("\"util\" = [\"Io\", \"Net\"]\r\n")
    );
    // No grant written yet: a line is added under [grants].
    let none =
        "[package]\nname = \"app\"\n\n[dependencies]\nutil = { path = \"../util\" }\n\n[grants]\n";
    let (man3, _) = drics::manifest::parse(none, 0);
    assert_eq!(
        drics::grant::widen(none, &man3, "util", &to(&["Io"])).unwrap(),
        format!("{none}\"util\" = [\"Io\"]\n")
    );
    // A grant over several lines is refused rather than rewritten in part.
    let multi = "[package]\nname = \"app\"\n\n[dependencies]\nutil = { path = \"../util\" }\n\n[grants]\n\"util\" = [\n  \"Io\",\n]\n";
    let (man4, _) = drics::manifest::parse(multi, 0);
    assert!(
        drics::grant::widen(multi, &man4, "util", &to(&["Io", "Net"]))
            .unwrap_err()
            .contains("spans several lines")
    );
}

/// At a terminal (a pseudo-terminal from util-linux `script`), the grant is widened only
/// when the dependency's name is typed.
#[cfg(target_os = "linux")]
#[test]
fn at_a_terminal_drics_grant_shows_the_uses_and_needs_the_name_typed() {
    let r = setup("grant-tty");
    let bin = env!("CARGO_BIN_EXE_drics");
    let run = |answer: &str| {
        let mut child = Command::new("script")
            .current_dir(&r)
            .args([
                "-qec",
                &format!("{bin} grant app/main.drc util Io"),
                "/dev/null",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("util-linux `script` runs");
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(answer.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
    };
    let out = run("nope\n");
    assert!(
        out.contains("  now:    \"util\" = []\n  after:  \"util\" = [\"Io\"]\n"),
        "{out}"
    );
    assert!(
        out.contains("    used by pub fn say (../util/lib.drc:1)\n"),
        "{out}"
    );
    assert!(
        out.contains("not confirmed: drics.toml is unchanged"),
        "{out}"
    );
    let toml = std::fs::read_to_string(r.join("app/drics.toml")).unwrap();
    assert!(toml.contains("\"util\" = []\n"), "{toml}");
    let out = run("util\n");
    assert!(
        out.contains("drics.toml: the grant of `util` is now [\"Io\"]"),
        "{out}"
    );
    let toml = std::fs::read_to_string(r.join("app/drics.toml")).unwrap();
    assert!(toml.contains("\"util\" = [\"Io\"]\n"), "{toml}");
    let _ = std::fs::remove_dir_all(&r);
}
