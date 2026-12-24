//! `drics.lock` and `.drcpkg` (RFC 0012, A.5 and A.7; G3 row 11a, second step): the
//! lock's entries, the archive and its hash, E271, E276, E289 and W279, `--locked` and
//! `drics update`. Each program is written to its own directory under `target/tmp`, the
//! application in `app/` and its dependencies beside it.

use std::path::{Path, PathBuf};
use std::process::Command;

use drics::drcpkg;
use drics::lock;
use drics::modules::Loaded;

fn program(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("lock")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

fn load(dir: &Path) -> Loaded {
    drics::modules::load(dir.join("app/main.drc").to_str().unwrap()).expect("the entry can be read")
}

fn codes(l: &Loaded) -> Vec<&'static str> {
    l.diags.iter().map(|d| d.code).collect()
}

/// `drics ARGS... app/main.drc`, from the directory: (exit code, stderr).
fn drics(dir: &Path, args: &[&str]) -> (i32, String) {
    let entry = dir.join("app/main.drc");
    let mut c = Command::new(env!("CARGO_BIN_EXE_drics"));
    c.arg(args[0]).arg(&entry).args(&args[1..]);
    let out = c.output().expect("drics runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).replace('\\', "/"),
    )
}

fn lock_text(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join("app/drics.lock")).ok()
}

const TOML: &str = "[package]\nname = \"text_utils\"\nversion = \"0.1.0\"\n";
const PURE: &str = "pub fn shout(s: Str) -> Str {\n    s.upper() + \"!\"\n}\n";
const WITH_IO: &str = "pub fn shout(s: Str) -> Str {\n    s.upper() + \"!\"\n}\n\npub fn log(s: Str) uses Io {\n    print(s)\n}\n";
const MAIN: &str =
    "import text_utils\n\nfn main() uses Io {\n    print(text_utils.shout(\"hi\"))\n}\n";

fn app(grant: &str) -> String {
    format!(
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\ntext_utils = {{ path = \"../text_utils\" }}\n\n[grants]\n\"text_utils\" = {grant}\n"
    )
}

fn simple(name: &str, grant: &str, lib: &str) -> PathBuf {
    program(
        name,
        &[
            ("app/drics.toml", &app(grant)),
            ("app/main.drc", MAIN),
            ("text_utils/drics.toml", TOML),
            ("text_utils/lib.drc", lib),
        ],
    )
}

#[test]
fn the_lock_records_each_package_with_its_hash_uses_and_deps() {
    let app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmid = { path = \"../mid\" }\n\n[grants]\n\"mid\" = [\"Io\"]\n";
    let mid = "[package]\nname = \"mid\"\nversion = \"0.2.0\"\n\n[dependencies]\nleaf = { path = \"../leaf\" }\n\n[grants]\n\"leaf\" = [\"Io\"]\n";
    let dir = program(
        "entries",
        &[
            ("app/drics.toml", app),
            (
                "app/main.drc",
                "import mid\n\nfn main() uses Io {\n    mid.hello()\n}\n",
            ),
            ("mid/drics.toml", mid),
            (
                "mid/lib.drc",
                "import leaf\n\npub fn hello() uses Io {\n    leaf.say(\"hello\")\n}\n",
            ),
            (
                "leaf/drics.toml",
                "[package]\nname = \"leaf\"\nversion = \"1.0.0\"\n",
            ),
            (
                "leaf/lib.drc",
                "pub fn say(s: Str) uses Io {\n    print(s)\n}\n\npub fn twice(f: Fn(Int) -> Int uses e, x: Int) -> Int uses e {\n    f(f(x))\n}\n",
            ),
        ],
    );
    let l = load(&dir);
    assert!(codes(&l).is_empty(), "{:?}", l.diags);
    let plan = l.lock.as_ref().expect("a plan");
    assert!(plan.old.is_none());
    assert!(lock_text(&dir).is_none(), "loading never writes the lock");
    let parsed = lock::parse(&plan.new).unwrap();
    assert_eq!(parsed.drics, env!("CARGO_PKG_VERSION"));
    let keys: Vec<&str> = parsed.entries.keys().map(|k| k.as_str()).collect();
    assert_eq!(keys, vec!["leaf@1.0.0", "mid@0.2.0"]);
    let mid = &parsed.entries["mid@0.2.0"];
    assert_eq!(mid.source, "path+../mid");
    assert_eq!(mid.uses, vec!["Io"]);
    assert_eq!(mid.deps, vec!["leaf@1.0.0"]);
    let leaf = &parsed.entries["leaf@1.0.0"];
    assert_eq!(leaf.source, "path+../leaf");
    // `uses e` passes on the caller's effects: it is not an effect of the package.
    assert_eq!(leaf.uses, vec!["Io"]);
    assert!(leaf.deps.is_empty());
    assert!(
        leaf.hash.starts_with("sha256:") && leaf.hash.len() == 7 + 64,
        "{}",
        leaf.hash
    );
    // The text is stable: rendering what was read gives it back.
    assert_eq!(lock::render(&parsed), plan.new);
    assert!(plan.new.starts_with(lock::HEADER));
}

#[test]
fn the_archive_is_deterministic_and_unpacks_to_its_files() {
    let dir = program(
        "archive",
        &[
            ("p/drics.toml", TOML),
            ("p/lib.drc", PURE),
            ("p/util/words.drc", "pub fn w() -> Int {\n    1\n}\n"),
            ("p/README.md", "# p\n"),
            ("p/LICENSE-APACHE", "license\n"),
            ("p/data/table.csv", "a,b\r\n1,2\r\n"),
            ("p/notes.txt", "not packed\n"),
            ("p/.git/config", "not packed\n"),
            ("p/target/x.drc", "not packed\n"),
        ],
    );
    let files = drcpkg::files(&dir.join("p")).unwrap();
    let paths: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(
        paths,
        vec![
            "LICENSE-APACHE",
            "README.md",
            "data/table.csv",
            "drics.toml",
            "lib.drc",
            "util/words.drc"
        ]
    );
    let archive = drcpkg::pack(&files);
    assert!(archive.starts_with(b"drcpkg 1\n"));
    assert_eq!(drcpkg::unpack(&archive).unwrap(), files);
    // `\r\n` in a text file packs as `\n` (a Windows checkout has the same hash); under
    // `data/` the bytes are kept.
    let before = drcpkg::hash(&archive);
    std::fs::write(dir.join("p/lib.drc"), PURE.replace('\n', "\r\n")).unwrap();
    let again = drcpkg::files(&dir.join("p")).unwrap();
    assert_eq!(drcpkg::hash(&drcpkg::pack(&again)), before);
    assert_eq!(again[2].1, b"a,b\r\n1,2\r\n");
    std::fs::write(dir.join("p/lib.drc"), WITH_IO).unwrap();
    let changed = drcpkg::files(&dir.join("p")).unwrap();
    assert_ne!(drcpkg::hash(&drcpkg::pack(&changed)), before);

    // Anything else is not an archive (E289).
    let one = |path: &str| {
        drcpkg::pack(&[
            ("drics.toml".to_string(), vec![]),
            (path.to_string(), vec![]),
        ])
    };
    let bad: Vec<(Vec<u8>, &str)> = vec![
        (b"zip".to_vec(), "it does not start with `drcpkg 1`"),
        (
            archive[..archive.len() - 1].to_vec(),
            "it ends in the middle of a file",
        ),
        (
            one("../x.drc"),
            "the path `../x.drc` has a `.` or `..` segment",
        ),
        (one("a\\b.drc"), "the path `a\\b.drc` has a `\\`"),
        (one("run.sh"), "`run.sh` is not a file a package may hold"),
        (one("/abs.drc"), "the path `/abs.drc` is absolute"),
        (
            drcpkg::pack(&[("lib.drc".to_string(), vec![])]),
            "it has no drics.toml",
        ),
        (
            drcpkg::pack(&[
                ("drics.toml".to_string(), vec![]),
                ("drics.toml".to_string(), vec![]),
            ]),
            "`drics.toml` is out of order or given twice",
        ),
        (
            drcpkg::pack(&[
                ("A.drc".to_string(), vec![]),
                ("a.drc".to_string(), vec![]),
                ("drics.toml".to_string(), vec![]),
            ]),
            "`A.drc` and `a.drc` differ only by case",
        ),
    ];
    for (bytes, why) in bad {
        assert_eq!(drcpkg::unpack(&bytes), Err(why.to_string()));
    }
}

#[test]
fn e289_a_package_that_cannot_be_packed() {
    let dir = simple("e289", "[]", PURE);
    std::fs::create_dir_all(dir.join("text_utils/data")).unwrap();
    std::fs::write(
        dir.join("text_utils/data/big.bin"),
        vec![0u8; drcpkg::LIMIT as usize + 1],
    )
    .unwrap();
    let l = load(&dir);
    let d = l.diags.iter().find(|d| d.code == "E289").expect("E289");
    assert!(
        d.msg
            .starts_with("cannot pack the package `text_utils` at `../text_utils`: its files are "),
        "{}",
        d.msg
    );
    assert!(d.msg.ends_with("over the limit of 10000000"), "{}", d.msg);
    assert_eq!(
        l.file.file_name(d.at).rsplit('/').next(),
        Some("drics.toml")
    );
    assert_eq!(l.file.line_col(d.at).0, 6);
    let (code, err) = drics(&dir, &["check"]);
    assert_eq!(code, 1, "{err}");
    assert!(lock_text(&dir).is_none());
}

#[test]
fn w279_a_grant_wider_than_what_is_used() {
    let dir = simple("w279", "[\"Io\", \"File\"]", WITH_IO);
    let l = load(&dir);
    assert_eq!(codes(&l), vec!["W279"]);
    let d = &l.diags[0];
    assert_eq!(
        d.msg,
        "the grant of `text_utils` allows `File`, which it does not use"
    );
    assert_eq!(
        d.fix.as_deref(),
        Some("narrow the grant to `\"text_utils\" = [\"Io\"]`")
    );
    assert_eq!(l.file.line_col(d.at).0, 9);
    // Exactly what is used: no warning.
    let dir = simple("w279-exact", "[\"Io\"]", WITH_IO);
    assert!(codes(&load(&dir)).is_empty());
}

#[test]
fn e271_new_code_that_gains_an_effect_stops_until_drics_update() {
    let dir = simple("e271", "[\"Io\"]", PURE);
    // The first check writes the lock, and says so.
    let (code, err) = drics(&dir, &["check"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("drics.lock: written"), "{err}");
    let first = lock_text(&dir).unwrap();
    assert!(first.contains("uses = []"), "{first}");
    // The package gains `Io`, inside its grant: E271, and the lock is kept.
    std::fs::write(dir.join("text_utils/lib.drc"), WITH_IO).unwrap();
    let l = load(&dir);
    assert_eq!(codes(&l), vec!["E271"]);
    let d = &l.diags[0];
    assert_eq!(
        d.msg,
        "`text_utils` 0.1.0 uses `Io`, which it did not when drics.lock was written"
    );
    assert_eq!(l.file.line_col(d.at).0, 5);
    assert_eq!(
        d.notes,
        vec![
            "new: fn `log` (../text_utils/lib.drc:5), used by: log → print (line 6)",
            "drics.lock records that text_utils@0.1.0 used nothing",
            "this is how most supply-chain attacks start: new code that gains an effect",
        ]
    );
    assert!(d.edit.is_none(), "no tool takes a new effect on its own");
    let (code, err) = drics(&dir, &["run"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("error[E271]"), "{err}");
    assert_eq!(lock_text(&dir).unwrap(), first);
    // `drics update` with the package's name is the person's review: it records `Io`.
    let (code, err) = drics(&dir, &["update", "text_utils"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("text_utils now uses `Io`: recorded in drics.lock"),
        "{err}"
    );
    assert!(lock_text(&dir).unwrap().contains("uses = [\"Io\"]"));
    let (code, err) = drics(&dir, &["check", "--locked"]);
    assert_eq!(code, 0, "{err}");
    // A name the program does not import is refused.
    let (code, err) = drics(&dir, &["update", "text_util"]);
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains("the program imports no dependency `text_util`"),
        "{err}"
    );
}

#[test]
fn e270_not_e271_when_the_new_effect_is_outside_the_grant_and_a_new_version_is_named() {
    let dir = simple("e271-version", "[]", PURE);
    assert_eq!(drics(&dir, &["check"]).0, 0);
    // Outside the grant: E270 says it, and no tool can take it (not `drics update`).
    std::fs::write(dir.join("text_utils/lib.drc"), WITH_IO).unwrap();
    assert_eq!(codes(&load(&dir)), vec!["E270"]);
    let (code, err) = drics(&dir, &["update"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("error[E270]"), "{err}");
    // Inside a widened grant, at a new version: E271 names both versions.
    std::fs::write(dir.join("app/drics.toml"), app("[\"Io\"]")).unwrap();
    std::fs::write(
        dir.join("text_utils/drics.toml"),
        TOML.replace("0.1.0", "0.2.0"),
    )
    .unwrap();
    let l = load(&dir);
    assert_eq!(codes(&l), vec!["E271"]);
    assert_eq!(
        l.diags[0].msg,
        "`text_utils` 0.2.0 uses `Io`, which 0.1.0 did not"
    );
    let (code, err) = drics(&dir, &["update"]);
    assert_eq!(code, 0, "{err}");
    let text = lock_text(&dir).unwrap();
    assert!(
        text.contains("[\"text_utils@0.2.0\"]") && !text.contains("0.1.0\"]"),
        "{text}"
    );
}

#[test]
fn e276_locked_fails_when_the_lock_is_missing_or_would_change() {
    let dir = simple("e276", "[]", PURE);
    let (code, err) = drics(&dir, &["check", "--locked"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("error[E276]: `--locked`: drics.lock is missing"),
        "{err}"
    );
    assert!(lock_text(&dir).is_none(), "--locked never writes");
    assert_eq!(drics(&dir, &["check"]).0, 0);
    // The same lock again: nothing to say.
    let (code, err) = drics(&dir, &["test", "--locked"]);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("drics.lock"), "{err}");
    // A change to the package's code changes its hash.
    std::fs::write(
        dir.join("text_utils/lib.drc"),
        PURE.replace("\"!\"", "\"!!\""),
    )
    .unwrap();
    let (code, err) = drics(&dir, &["run", "--locked"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains(
            "error[E276]: `--locked`: drics.lock would change (text_utils@0.1.0: new hash)"
        ),
        "{err}"
    );
    let (code, err) = drics(&dir, &["run"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("drics.lock: updated (text_utils@0.1.0: new hash)"),
        "{err}"
    );
    // A lock that cannot be read is written again, and `--locked` refuses it.
    std::fs::write(dir.join("app/drics.lock"), "lock = 2\n").unwrap();
    let (code, err) = drics(&dir, &["check", "--locked"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("would change (the old lock could not be read (lock version 2, which this toolchain does not read))"),
        "{err}"
    );
    assert_eq!(drics(&dir, &["check"]).0, 0);
    assert!(lock::parse(&lock_text(&dir).unwrap()).is_ok());
    // `--locked` is for the commands that check a program.
    let (code, err) = drics(&dir, &["fix", "--locked"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("`drics fix` does not take --locked"), "{err}");
}

/// `drics ARGS...` with stdout too: (exit code, stdout, stderr).
fn drics_out(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let entry = dir.join("app/main.drc");
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .arg(args[0])
        .arg(&entry)
        .args(&args[1..])
        .output()
        .expect("drics runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).replace('\\', "/"),
        String::from_utf8_lossy(&out.stderr).replace('\\', "/"),
    )
}

const MAIN_LOG: &str = "import text_utils\n\nfn main() uses Io {\n    print(text_utils.shout(\"hi\"))\n    text_utils.log(\"logged\")\n}\n";

#[test]
fn capabilities_deps_shows_each_dependency_its_grant_and_the_functions_that_use_effects() {
    let dir = simple("caps-deps", "[\"Io\"]", WITH_IO);
    std::fs::write(dir.join("app/main.drc"), MAIN_LOG).unwrap();
    let rows = drics::lock::deps_report(&load(&dir));
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!(
        (r.name.as_str(), r.version.as_str()),
        ("text_utils", "0.1.0")
    );
    assert_eq!(r.source, "path+../text_utils");
    assert_eq!(r.via, None);
    assert_eq!(r.grant, vec!["Io"]);
    assert_eq!(r.grant_at.as_ref().map(|g| g.1), Some(9));
    assert_eq!(r.uses, vec!["Io"]);
    assert_eq!(r.functions.len(), 1);
    let f = &r.functions[0];
    assert_eq!(
        (f.effect.as_str(), f.function.as_str(), f.public, f.line),
        ("Io", "log", true, 5)
    );
    assert_eq!(f.file.replace('\\', "/"), "../text_utils/lib.drc");
    let (code, out, err) = drics_out(&dir, &["capabilities", "--deps"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("  text_utils 0.1.0  (path+../text_utils)\n"),
        "{out}"
    );
    assert!(
        out.contains("    uses:    Io\n      Io     pub fn log (../text_utils/lib.drc:5)\n"),
        "{out}"
    );
    let (code, out, err) = drics_out(&dir, &["capabilities", "--deps", "--json"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out.trim(),
        "{\"dependencies\":[{\"name\":\"text_utils\",\"version\":\"0.1.0\",\"source\":\"path+../text_utils\",\"via\":null,\"grant\":[\"Io\"],\"uses\":[\"Io\"],\"functions\":[{\"effect\":\"Io\",\"function\":\"log\",\"pub\":true,\"file\":\"../text_utils/lib.drc\",\"line\":5}]}]}"
    );
    // A pure package says so; `--deps` is only for `capabilities`.
    let dir = simple("caps-pure", "[]", PURE);
    let (_, out, _) = drics_out(&dir, &["capabilities", "--deps"]);
    assert!(
        out.contains("    granted: nothing") && out.contains("    uses:    nothing (pure)"),
        "{out}"
    );
    let (code, _, err) = drics_out(&dir, &["check", "--deps"]);
    assert_eq!(code, 2);
    assert!(err.contains("`drics check` does not take --deps"), "{err}");
}

#[test]
fn vendor_copies_the_packages_and_builds_then_read_only_from_vendor() {
    let dir = simple("vendor", "[\"Io\"]", WITH_IO);
    std::fs::write(dir.join("app/main.drc"), MAIN_LOG).unwrap();
    std::fs::write(dir.join("text_utils/notes.txt"), "not packed\n").unwrap();
    let (code, err) = drics(&dir, &["vendor"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("drics.lock: written"), "{err}");
    assert!(
        err.contains("vendor/: 1 package(s) copied; builds now read them from vendor/"),
        "{err}"
    );
    let v = dir.join("app/vendor");
    assert!(v.join("text_utils@0.1.0/lib.drc").is_file());
    assert!(!v.join("text_utils@0.1.0/notes.txt").exists());
    let index = std::fs::read_to_string(v.join("drics-vendor.lock")).unwrap();
    let lock = lock::parse(&lock_text(&dir).unwrap()).unwrap();
    assert_eq!(
        index,
        format!(
            "{}\nvendor = 1\n\"text_utils@0.1.0\" = \"{}\"\n",
            lock::VENDOR_HEADER,
            lock.entries["text_utils@0.1.0"].hash
        )
    );
    // The source can go away: the build reads vendor/, and the lock is unchanged.
    std::fs::rename(dir.join("text_utils"), dir.join("moved")).unwrap();
    let l = load(&dir);
    assert!(codes(&l).is_empty(), "{:?}", l.diags);
    assert_eq!(l.packages[0].shown, "vendor/text_utils@0.1.0");
    assert_eq!(l.packages[0].source, "../text_utils");
    let (code, err) = drics(&dir, &["run", "--locked"]);
    assert_eq!(code, 0, "{err}");
    let (code, err) = drics(&dir, &["vendor", "--check"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("vendor/ matches drics.lock"), "{err}");
    // `drics fmt` on the program's directory leaves vendor/ alone.
    let files = drics::fmt::collect(&[dir.join("app").to_str().unwrap()]).unwrap();
    let files: Vec<String> = files.into_iter().map(|f| f.replace('\\', "/")).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].ends_with("/app/main.drc"), "{files:?}");
}

#[test]
fn e275_a_changed_vendor_copy_and_e280_a_package_vendor_does_not_have() {
    let dir = simple("e275", "[]", PURE);
    assert_eq!(drics(&dir, &["vendor"]).0, 0);
    let copy = dir.join("app/vendor/text_utils@0.1.0/lib.drc");
    std::fs::write(&copy, PURE.replace("\"!\"", "\"?\"")).unwrap();
    let l = load(&dir);
    assert_eq!(codes(&l), vec!["E275"]);
    assert_eq!(
        l.diags[0].msg,
        "`text_utils@0.1.0`: vendor/text_utils@0.1.0 does not match its hash in vendor/drics-vendor.lock"
    );
    assert_eq!(l.file.line_col(l.diags[0].at).0, 1, "at the import");
    let (code, err) = drics(&dir, &["vendor", "--check"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("error[E275]"), "{err}");
    // `drics vendor` again copies from the sources.
    assert_eq!(drics(&dir, &["vendor"]).0, 0);
    assert!(codes(&load(&dir)).is_empty());
    // A vendor/drics-vendor.lock that lists other packages than drics.lock.
    let index = dir.join("app/vendor/drics-vendor.lock");
    let text = std::fs::read_to_string(&index).unwrap();
    std::fs::write(&index, text.replace("text_utils@0.1.0", "text_utils@9.9.9")).unwrap();
    std::fs::rename(
        dir.join("app/vendor/text_utils@0.1.0"),
        dir.join("app/vendor/text_utils@9.9.9"),
    )
    .unwrap();
    let (code, err) = drics(&dir, &["vendor", "--check"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("error[E275]: vendor/ does not match drics.lock: text_utils@0.1.0 is missing or different; text_utils@9.9.9 is not in drics.lock"),
        "{err}"
    );
    // A dependency that vendor/ does not have: E280, at the import.
    std::fs::write(&index, format!("{}\nvendor = 1\n", lock::VENDOR_HEADER)).unwrap();
    let l = load(&dir);
    assert_eq!(codes(&l), vec!["E280"]);
    assert_eq!(
        l.diags[0].msg,
        "`text_utils` is not in vendor/, which builds read dependencies from"
    );
    // A vendor/ that drics vendor did not write is left alone.
    let other = simple("vendor-foreign", "[]", PURE);
    std::fs::create_dir_all(other.join("app/vendor")).unwrap();
    std::fs::write(other.join("app/vendor/mine.txt"), "keep\n").unwrap();
    let (code, err) = drics(&other, &["vendor"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("vendor/ exists and has no drics-vendor.lock"),
        "{err}"
    );
    assert!(other.join("app/vendor/mine.txt").is_file());
}

/// RFC 0012 stage 0.9.(N+4)'s exit checks: two programs of `programs/` split into a library
/// and an application (csvq and csvquery, jsonfmt and jsonshape), and the same committed
/// lock gives byte-identical output on every system CI runs (Linux and Windows, where git
/// may check the files out with `\r\n`).
#[test]
fn the_programs_split_into_packages_check_locked_with_the_same_output_everywhere() {
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_drics"))
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("drics runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let locks = ["programs/csvq/drics.lock", "programs/jsonfmt/drics.lock"];
    let before: Vec<Vec<u8>> = locks
        .iter()
        .map(|l| std::fs::read(root.join(l)).unwrap())
        .collect();
    assert_eq!(
        run(&["check", "programs/csvq/csvq.drc", "--locked"]),
        (0, String::new(), "programs/csvq/csvq.drc: ok\n".to_string())
    );
    assert_eq!(
        run(&["check", "programs/jsonfmt/jsonfmt.drc", "--locked"]),
        (
            0,
            String::new(),
            "programs/jsonfmt/jsonfmt.drc: ok\n".to_string()
        )
    );
    assert_eq!(
        run(&["capabilities", "programs/csvq/csvq.drc", "--deps", "--locked"]),
        (
            0,
            "dependencies of programs/csvq/csvq.drc:\n  csvquery 0.1.0  (path+../csvquery)\n    granted: nothing  (programs/csvq/drics.toml, line 10)\n    uses:    nothing (pure)\n".to_string(),
            String::new()
        )
    );
    assert_eq!(
        run(&["capabilities", "programs/jsonfmt/jsonfmt.drc", "--deps", "--json", "--locked"]),
        (
            0,
            "{\"dependencies\":[{\"name\":\"jsonshape\",\"version\":\"0.1.0\",\"source\":\"path+../jsonshape\",\"via\":null,\"grant\":[],\"uses\":[],\"functions\":[]}]}\n".to_string(),
            String::new()
        )
    );
    // The application's tests include its library's.
    let (code, _, err) = run(&["test", "programs/csvq/csvq.drc", "--locked"]);
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = run(&["test", "programs/jsonfmt/jsonfmt.drc", "--locked"]);
    assert_eq!(code, 0, "{out}{err}");
    let after: Vec<Vec<u8>> = locks
        .iter()
        .map(|l| std::fs::read(root.join(l)).unwrap())
        .collect();
    assert_eq!(before, after, "the committed locks are not rewritten");
}
