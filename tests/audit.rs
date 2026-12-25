//! `drics audit` (RFC 0012, A.6, stage 0.9.(N+5)): advisories from a local file for the
//! locked versions (W277, E278, W278), every granted effect, and grants wider than used.

use std::path::{Path, PathBuf};
use std::process::Command;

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

fn pkg(name: &str, version: &str, effects: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"{version}\"\neffects = [{effects}]\n\n[modules]\n\"*\" = [{effects}]\n"
    )
}

/// An application with two dependencies: `util` (pure code, granted `Io`) and `fmtx` (pure).
fn setup() -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join("audit");
    let _ = std::fs::remove_dir_all(&r);
    write(
        &r,
        &[
            (
                "app/drics.toml",
                &format!(
                    "{}\n[dependencies]\nutil = {{ path = \"../util\" }}\nfmtx = {{ path = \"../fmtx\" }}\n\n[grants]\n\"util\" = [\"Io\"]\n\"fmtx\" = []\n",
                    pkg("app", "0.1.0", "\"Io\"")
                ),
            ),
            (
                "app/main.drc",
                "import util\nimport fmtx\n\nfn main() uses Io {\n    print(fmtx.show(util.twice(2)))\n}\n",
            ),
            ("util/drics.toml", &pkg("util", "0.1.0", "\"Io\"")),
            (
                "util/lib.drc",
                "pub fn twice(x: Int) -> Int {\n    x * 2\n}\n",
            ),
            ("fmtx/drics.toml", &pkg("fmtx", "1.2.0", "")),
            (
                "fmtx/lib.drc",
                "pub fn show(x: Int) -> Str {\n    \"${x}\"\n}\n",
            ),
        ],
    );
    r
}

#[test]
fn audit_reports_advisories_for_locked_versions_granted_effects_and_wide_grants() {
    let r = setup();
    // No advisory file: the grants and W279 only.
    let (code, out, err) = drics(&r, &["audit", "app/main.drc"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        out,
        "audit of app/main.drc: 2 locked package(s), advisories from nowhere (no drics-advisories.toml)\n\
         \x20 drics.lock is missing: audited the lock it would write\n\
         advisories: none\n\
         granted effects:\n\
         \x20 util@0.1.0  Io\n\
         \x20 fmtx@1.2.0  pure (granted nothing)\n\
         grants wider than used: 1\n\
         \x20 the grant of `util` allows `Io`, which it does not use\n"
    );
    // The audit writes nothing.
    assert!(!r.join("app/drics.lock").exists());
    let (code, _, err) = drics(&r, &["check", "app/main.drc"]);
    assert_eq!(code, 0, "{err}");
    assert!(r.join("app/drics.lock").exists());

    // Yanked and vulnerable versions are warnings; a version not named is not reported.
    let advisories = "# advisories for tests\nadvisories = 1\n\n[\"DRICS-2026-0001\"]\npackage = \"util\"\nversions = [\"0.1.0\"]\nstatus = \"yanked\"\nreason = \"published by mistake\"\nfixed = \"0.1.1\"\n\n[\"DRICS-2026-0002\"]\npackage = \"fmtx\"\nversions = [\"1.2.0\", \"1.2.1\"]\nstatus = \"vulnerable\"  # a comment\nreason = \"slow on long input\"\n\n[\"DRICS-2026-0003\"]\npackage = \"fmtx\"\nversions = [\"1.1.0\"]\nstatus = \"blocked\"\nreason = \"an older release\"\n";
    write(&r, &[("app/drics-advisories.toml", advisories)]);
    let (code, out, err) = drics(&r, &["audit", "app/main.drc"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.starts_with("audit of app/main.drc: 2 locked package(s), advisories from app/drics-advisories.toml\nadvisories:\n  vulnerable `fmtx@1.2.0` has a known vulnerability `DRICS-2026-0002`: slow on long input\n  yanked     drics.lock uses yanked `util@0.1.0` (DRICS-2026-0001): published by mistake\n"),
        "{out}"
    );
    assert!(err.contains("warning[W277]"), "{err}");
    assert!(
        err.contains("= fix: run `drics update` for `util`, to 0.1.1 or later"),
        "{err}"
    );
    assert!(err.contains("warning[W278]"), "{err}");
    assert!(err.contains("app/drics-advisories.toml:"), "{err}");

    // A blocked version is E278, exit 1.
    write(
        &r,
        &[(
            "app/drics-advisories.toml",
            &advisories.replace("versions = [\"1.1.0\"]", "versions = [\"1.2.0\"]"),
        )],
    );
    let (code, out, err) = drics(&r, &["audit", "app/main.drc"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("  blocked    `fmtx@1.2.0` is blocked (DRICS-2026-0003): an older release\n"),
        "{out}"
    );
    assert!(err.contains("error[E278]"), "{err}");
    assert!(
        err.contains("a blocked version is malware or leaks a secret: do not build or run it"),
        "{err}"
    );
    assert!(err.contains("= fix: remove the dependency `fmtx`"), "{err}");
    let (code, out, _) = drics(&r, &["audit", "app/main.drc", "--json"]);
    assert_eq!(code, 1);
    assert!(
        out.starts_with(
            "{\"advisory_file\":\"app/drics-advisories.toml\",\"packages\":2,\"advisories\":[{"
        ),
        "{out}"
    );
    assert!(out.contains("\"code\":\"E278\""), "{out}");
    assert!(
        out.contains("\"grants\":[{\"package\":\"util\",\"version\":\"0.1.0\",\"grant\":[\"Io\"],\"uses\":[]},"),
        "{out}"
    );
    assert!(out.ends_with("\"ok\":false}\n"), "{out}");

    // --advisories names another file; a malformed file is exit 2.
    write(
        &r,
        &[(
            "other.toml",
            "advisories = 1\n\n[\"X-1\"]\npackage = \"util\"\nversions = [\"0.1.0\"]\nstatus = \"gone\"\n",
        )],
    );
    let (code, _, err) = drics(&r, &["audit", "app/main.drc", "--advisories", "other.toml"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("error: other.toml: line 6: status `gone`: it is \"yanked\", \"blocked\" or \"vulnerable\""),
        "{err}"
    );
    write(
        &r,
        &[(
            "other.toml",
            "[\"X-1\"]\npackage = \"util\"\nstatus = \"yanked\"\n",
        )],
    );
    let (code, _, err) = drics(&r, &["audit", "app/main.drc", "--advisories", "other.toml"]);
    assert_eq!(code, 2);
    assert!(err.contains("there is no `advisories = 1`"), "{err}");
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn an_advisory_can_name_a_git_commit() {
    let advs = drics::audit::parse(
        "advisories = 1\n[\"A-1\"]\npackage = \"csv\"\ncommits = [\"3e49fbe0c1d2a3b4c5d6e7f8091a2b3c4d5e6f70\"]\nstatus = \"blocked\"\nreason = \"malware\"\n",
    )
    .unwrap();
    let lock = "# drics.lock: generated by drics; commit it; do not edit\nlock = 1\ndrics = \"0.9.25\"\n\n[\"csv@0.2.0\"]\nsource = \"git+https://example.org/csv.git#3e49fbe0c1d2a3b4c5d6e7f8091a2b3c4d5e6f70\"\nhash = \"sha256:00\"\nuses = []\ndeps = []\n";
    let pkgs = drics::audit::locked(lock).unwrap();
    let ds = drics::audit::check(&pkgs, &advs);
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].code, "E278");
    assert_eq!(ds[0].msg, "`csv@0.2.0 (3e49fbe)` is blocked (A-1): malware");
    // An advisory with neither versions nor commits is refused.
    let e =
        drics::audit::parse("advisories = 1\n[\"A-2\"]\npackage = \"csv\"\nstatus = \"yanked\"\n")
            .unwrap_err();
    assert_eq!(e, "the advisory `A-2` names no `versions` and no `commits`");
}
