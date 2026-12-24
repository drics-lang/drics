//! Git sources, the cache and `--offline` (RFC 0012, A.1 and A.7; G3 row 11a, fifth step):
//! `{ git = URL, rev = COMMIT }`, E284 for anything but a full commit, the cache under
//! `DRICS_HOME`, E275 for a changed copy, E280 offline, `drics fetch` and `drics add --git`.
//! Every repository is made here with the system's `git`, under `target/tmp`, and fetched
//! by a `file://` URL, so nothing goes to the network.

use std::path::{Path, PathBuf};
use std::process::Command;

use drics::drcpkg::{self, TreeItem};
use drics::lock;

fn root(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("git")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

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

/// A repository in `dir` with `files` committed: the commit.
fn repo(dir: &Path, files: &[(&str, &str)]) -> String {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q"]);
    commit(dir, files)
}

/// `files` written and committed in the repository `dir`: the commit.
fn commit(dir: &Path, files: &[(&str, &str)]) -> String {
    write(dir, files);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "c"]);
    git(dir, &["rev-parse", "HEAD"])
}

/// The `file://` URL of a directory, with `/` on every system.
fn url(dir: &Path) -> String {
    let p = dir.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

const CSV_TOML: &str = "[package]\nname = \"csv\"\nversion = \"0.2.0\"\n";
const PURE: &str = "pub fn shout(s: Str) -> Str {\n    s.upper() + \"!\"\n}\n";
const WITH_NET: &str = "pub fn shout(s: Str) -> Str {\n    s.upper() + \"!\"\n}\n\npub fn get(url: Str) -> Result<Str, Str> uses Net {\n    Ok(url)\n}\n";
const MAIN: &str = "import csv\n\nfn main() uses Io {\n    print(csv.shout(\"hi\"))\n}\n";

fn app_toml(url: &str, rev: &str, grant: &str) -> String {
    format!(
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\ncsv = {{ git = \"{url}\", rev = \"{rev}\" }}\n\n[grants]\n\"csv\" = {grant}\n"
    )
}

/// `drics ARGS...` with the cache in `home`: (exit code, stdout, stderr).
fn drics(home: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(args)
        .env("DRICS_HOME", home)
        .output()
        .expect("drics runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).replace('\\', "/"),
    )
}

/// A repository `csv` with `lib`, and an application `app` that depends on its commit.
fn setup(name: &str, lib: &str, grant: &str) -> (PathBuf, String) {
    let dir = root(name);
    let rev = repo(
        &dir.join("csv"),
        &[
            ("drics.toml", CSV_TOML),
            ("lib.drc", lib),
            (".github/workflows/ci.yml", "not packed\n"),
            ("notes.txt", "not packed\n"),
        ],
    );
    write(
        &dir,
        &[
            (
                "app/drics.toml",
                &app_toml(&url(&dir.join("csv")), &rev, grant),
            ),
            ("app/main.drc", MAIN),
        ],
    );
    (dir, rev)
}

fn entry(dir: &Path) -> String {
    dir.join("app/main.drc").to_string_lossy().to_string()
}

#[test]
fn a_git_source_is_fetched_into_the_cache_locked_and_then_read_offline() {
    let (dir, rev) = setup("fetch", PURE, "[]");
    let home = dir.join("home");
    let main = entry(&dir);
    // Nothing is in the cache, and `--offline` never fetches: E280.
    let (code, _, err) = drics(&home, &["check", &main, "--offline"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains(&format!(
            "error[E280]: `csv` ({} at {}) is not in the cache, and this command does not use the network",
            url(&dir.join("csv")).replace('\\', "/"),
            &rev[..7]
        )),
        "{err}"
    );
    assert!(!home.join("src").exists(), "offline wrote nothing");
    // With the network (here a file:// URL), `run` fetches it, runs and writes the lock.
    let (code, out, err) = drics(&home, &["run", &main]);
    assert_eq!((code, out.as_str()), (0, "HI!\n"), "{err}");
    assert!(err.contains("drics.lock: written"), "{err}");
    let cached = home.join("src/git").join(&rev);
    assert!(cached.join("lib.drc").is_file());
    assert!(!cached.join("notes.txt").exists() && !cached.join(".github").exists());
    let text = std::fs::read_to_string(dir.join("app/drics.lock")).unwrap();
    let parsed = lock::parse(&text).unwrap();
    let e = &parsed.entries["csv@0.2.0"];
    assert_eq!(e.source, format!("git+{}#{rev}", url(&dir.join("csv"))));
    // The commit packs to the same archive as its checkout, and the archive is kept.
    let checkout = drcpkg::hash(&drcpkg::pack(&drcpkg::files(&dir.join("csv")).unwrap()));
    assert_eq!(e.hash, checkout);
    let hex = e.hash.trim_start_matches("sha256:");
    let archive = std::fs::read(home.join("archive/sha256").join(hex)).unwrap();
    assert_eq!(drcpkg::hash(&archive), e.hash);
    assert!(
        !home.join("tmp").read_dir().unwrap().any(|_| true),
        "the work directories are removed"
    );
    // Now it is in the cache: `--offline` works, and the lock does not change.
    let (code, out, err) = drics(&home, &["run", &main, "--offline", "--locked"]);
    assert_eq!((code, out.as_str()), (0, "HI!\n"), "{err}");
    // The library (as `drics lsp` and `drics mcp` load programs) never fetches: this
    // process's cache is the user's own, which does not have this new commit.
    let l = drics::modules::load(&main).unwrap();
    let codes: Vec<&str> = l
        .diags
        .iter()
        .filter(|d| d.is_error())
        .map(|d| d.code)
        .collect();
    assert_eq!(codes, vec!["E280"], "{:?}", l.diags);
}

#[test]
fn e284_a_git_source_names_a_full_commit() {
    let dir = root("e284");
    let u = "https://example.org/csv.git";
    let full = "3f9c1e0a6b2d4c8e9f1a2b3c4d5e6f708192a3b4";
    let cases = [
        (
            format!("csv = {{ git = \"{u}\", rev = \"3f9c1e0\" }}"),
            "E284",
            "drics.toml: the git dependency `csv` must name a full 40-digit commit in `rev`: `rev = \"3f9c1e0\"` is not a full commit: tags and branches can be moved, and a short commit can match more than one".to_string(),
        ),
        (
            format!("csv = {{ git = \"{u}\", rev = \"v1.4.2\" }}"),
            "E284",
            "drics.toml: the git dependency `csv` must name a full 40-digit commit in `rev`: `rev = \"v1.4.2\"` is not a full commit: tags and branches can be moved, and a short commit can match more than one".to_string(),
        ),
        (
            format!("csv = {{ git = \"{u}\", rev = \"{}\" }}", full.to_uppercase()),
            "E284",
            format!("drics.toml: the git dependency `csv` must name a full 40-digit commit in `rev`: `rev = \"{}\"` is not a full commit: tags and branches can be moved, and a short commit can match more than one", full.to_uppercase()),
        ),
        (
            format!("csv = {{ git = \"{u}\", tag = \"v1.4.2\" }}"),
            "E284",
            "drics.toml: the git dependency `csv` must name a full 40-digit commit in `rev`: a `tag` can be moved".to_string(),
        ),
        (
            format!("csv = {{ git = \"{u}\", branch = \"main\", rev = \"{full}\" }}"),
            "E284",
            "drics.toml: the git dependency `csv` must name a full 40-digit commit in `rev`: a `branch` can be moved".to_string(),
        ),
        (
            format!("csv = {{ git = \"{u}\" }}"),
            "E284",
            "drics.toml: the git dependency `csv` must name a full 40-digit commit in `rev`: it has no `rev`".to_string(),
        ),
        (
            format!("csv = {{ path = \"../csv\", rev = \"{full}\" }}"),
            "E282",
            "drics.toml: `rev` in the dependency `csv` goes with `git`".to_string(),
        ),
        (
            format!("csv = {{ git = \"ext::sh -c touch% /tmp/x\", rev = \"{full}\" }}"),
            "E282",
            "drics.toml: the git URL `ext::sh -c touch% /tmp/x` of the dependency `csv` is refused: a git URL starts with `https://`, `ssh://` or `file://`".to_string(),
        ),
        (
            format!("csv = {{ git = \"--upload-pack=touch\", rev = \"{full}\" }}"),
            "E282",
            "drics.toml: the git URL `--upload-pack=touch` of the dependency `csv` is refused: a git URL starts with `https://`, `ssh://` or `file://`".to_string(),
        ),
        (
            format!("csv = {{ git = \"http://example.org/csv.git\", rev = \"{full}\" }}"),
            "E282",
            "drics.toml: the git URL `http://example.org/csv.git` of the dependency `csv` is refused: a git URL starts with `https://`, `ssh://` or `file://`".to_string(),
        ),
        (
            format!("csv = {{ git = \"https://example.org/a b.git\", rev = \"{full}\" }}"),
            "E282",
            "drics.toml: the git URL `https://example.org/a b.git` of the dependency `csv` is refused: a git URL has no spaces, quotes, backslashes or control characters".to_string(),
        ),
    ];
    for (k, (line, code, msg)) in cases.iter().enumerate() {
        let app = dir.join(format!("app{k}"));
        write(
            &app,
            &[
                (
                    "drics.toml",
                    &format!(
                        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\n{line}\n\n[grants]\n\"csv\" = []\n"
                    ),
                ),
                ("main.drc", "fn main() {\n}\n"),
            ],
        );
        let l = drics::modules::load(&app.join("main.drc").to_string_lossy()).unwrap();
        let errors: Vec<_> = l.diags.iter().filter(|d| d.is_error()).collect();
        // One error: the grant of a dependency written with an error is not also E274.
        assert_eq!(errors.len(), 1, "{line}: {:?}", l.diags);
        assert_eq!(
            (errors[0].code, errors[0].msg.as_str()),
            (*code, msg.as_str()),
            "{line}"
        );
        assert!(errors[0].fix.is_some(), "{line}");
    }
}

#[test]
fn a_git_package_that_gains_net_in_a_new_commit_fails_with_e270_then_e271() {
    let (dir, rev1) = setup("gains", PURE, "[\"Net\"]");
    let home = dir.join("home");
    let main = entry(&dir);
    let csv = dir.join("csv");
    // Granted `Net` it does not use yet: locked with `uses = []`, and W279 says so.
    let (code, _, err) = drics(&home, &["check", &main]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("warning[W279]"), "{err}");
    let rev2 = commit(&csv, &[("lib.drc", WITH_NET)]);
    let toml = dir.join("app/drics.toml");
    // The new commit with a grant of nothing: E270, as for a path source.
    std::fs::write(&toml, app_toml(&url(&csv), &rev2, "[]")).unwrap();
    let (code, _, err) = drics(&home, &["check", &main]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("error[E270]: dependency `csv` uses `Net` in fn `get`"),
        "{err}"
    );
    // Within the grant: E271, because the lock says the package did not use it.
    std::fs::write(&toml, app_toml(&url(&csv), &rev2, "[\"Net\"]")).unwrap();
    let before = std::fs::read_to_string(dir.join("app/drics.lock")).unwrap();
    let (code, _, err) = drics(&home, &["check", &main]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("error[E271]: `csv` 0.2.0 uses `Net`"), "{err}");
    assert!(before.contains(&rev1));
    assert_eq!(
        std::fs::read_to_string(dir.join("app/drics.lock")).unwrap(),
        before,
        "the lock is kept"
    );
    // `drics update` is the review: the lock now names the new commit and `Net`.
    let (code, _, err) = drics(&home, &["update", &main, "csv"]);
    assert_eq!(code, 0, "{err}");
    let after = lock::parse(&std::fs::read_to_string(dir.join("app/drics.lock")).unwrap()).unwrap();
    let e = &after.entries["csv@0.2.0"];
    assert!(e.source.ends_with(&rev2), "{}", e.source);
    assert_eq!(e.uses, vec!["Net"]);
}

#[test]
fn e275_a_changed_copy_in_the_cache_is_refused_until_it_is_fetched_again() {
    let (dir, rev) = setup("e275", PURE, "[]");
    let home = dir.join("home");
    let main = entry(&dir);
    let (code, _, err) = drics(&home, &["check", &main]);
    assert_eq!(code, 0, "{err}");
    let cached = home.join("src/git").join(&rev);
    let lib = cached.join("lib.drc");
    std::fs::write(
        &lib,
        format!("{PURE}\npub fn more() -> Int {{\n    1\n}}\n"),
    )
    .unwrap();
    let (code, _, err) = drics(&home, &["check", &main, "--offline"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains(&format!(
            "error[E275]: `csv@0.2.0`: the copy of {} at {} in the cache does not match its hash in drics.lock",
            url(&dir.join("csv")),
            &rev[..7]
        )),
        "{err}"
    );
    // Deleting the copy and fetching again, as the fix says, gives the commit's files back.
    std::fs::remove_dir_all(&cached).unwrap();
    let (code, _, err) = drics(&home, &["check", &main, "--locked"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(std::fs::read_to_string(&lib).unwrap(), PURE);
}

#[test]
fn drics_fetch_fills_the_cache_and_a_missing_commit_is_e600() {
    let (dir, _) = setup("fetchcmd", PURE, "[]");
    let home = dir.join("home");
    let main = entry(&dir);
    let (code, _, err) = drics(&home, &["fetch", &main]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("1 git package(s) in the cache, 0 from a path"),
        "{err}"
    );
    assert!(
        !dir.join("app/drics.lock").exists(),
        "drics fetch writes only the cache"
    );
    let (code, out, err) = drics(&home, &["run", &main, "--offline"]);
    assert_eq!((code, out.as_str()), (0, "HI!\n"), "{err}");
    // A commit the repository does not have.
    let none = "0123456789abcdef0123456789abcdef01234567";
    std::fs::write(
        dir.join("app/drics.toml"),
        app_toml(&url(&dir.join("csv")), none, "[]"),
    )
    .unwrap();
    let (code, _, err) = drics(&home, &["check", &main]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains(&format!(
            "error[E600]: cannot fetch the package `csv` from {} at 0123456: the repository has no commit {none}",
            url(&dir.join("csv"))
        )),
        "{err}"
    );
    assert!(!home.join("src/git").join(none).exists());
}

#[test]
fn a_git_package_can_depend_only_on_git_packages() {
    let dir = root("gitpath");
    let rev = repo(
        &dir.join("csv"),
        &[
            (
                "drics.toml",
                "[package]\nname = \"csv\"\nversion = \"0.2.0\"\n\n[dependencies]\nleaf = { path = \"../leaf\" }\n\n[grants]\n\"leaf\" = []\n",
            ),
            (
                "lib.drc",
                "import leaf\n\npub fn shout(s: Str) -> Str {\n    leaf.up(s)\n}\n",
            ),
        ],
    );
    write(
        &dir,
        &[
            (
                "app/drics.toml",
                &app_toml(&url(&dir.join("csv")), &rev, "[]"),
            ),
            ("app/main.drc", MAIN),
            (
                "leaf/drics.toml",
                "[package]\nname = \"leaf\"\nversion = \"1.0.0\"\n",
            ),
            (
                "leaf/lib.drc",
                "pub fn up(s: Str) -> Str {\n    s.upper()\n}\n",
            ),
        ],
    );
    let (code, _, err) = drics(&dir.join("home"), &["check", &entry(&dir)]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("error[E282]: `csv` comes from git, so its dependency `leaf` must come from git too, not from a `path`"),
        "{err}"
    );
}

#[test]
fn drics_add_git_adds_a_pure_package_at_a_full_commit() {
    let dir = root("add");
    let csv = dir.join("csv");
    let rev = repo(&csv, &[("drics.toml", CSV_TOML), ("lib.drc", PURE)]);
    write(
        &dir,
        &[
            (
                "app/drics.toml",
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\n",
            ),
            ("app/main.drc", MAIN),
        ],
    );
    let home = dir.join("home");
    let main = entry(&dir);
    let u = url(&csv);
    // A tag, or no `--rev`, is refused before anything is fetched.
    let (code, _, err) = drics(&home, &["add", &main, "--git", &u, "--rev", "v1"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("drics add --git needs `--rev` with a full 40-digit commit (E284"),
        "{err}"
    );
    let (code, _, _) = drics(&home, &["add", &main, "--git", &u]);
    assert_eq!(code, 1);
    assert!(!home.join("src").exists());
    let (code, _, err) = drics(&home, &["add", &main, "--git", &u, "--path", "../csv"]);
    assert_eq!(code, 2, "{err}");
    // A full commit: fetched, checked, added with a grant of nothing.
    let (code, out, err) = drics(&home, &["add", &main, "--git", &u, "--rev", &rev]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        format!(
            "csv 0.2.0  (git {u} at {})\n  effects:  none (pure)\n",
            &rev[..7]
        )
    );
    let toml = std::fs::read_to_string(dir.join("app/drics.toml")).unwrap();
    assert!(
        toml.contains(&format!("csv = {{ git = \"{u}\", rev = \"{rev}\" }}")),
        "{toml}"
    );
    assert!(toml.contains("\"csv\" = []"), "{toml}");
    let (code, out, err) = drics(&home, &["run", &main, "--offline", "--locked"]);
    assert_eq!((code, out.as_str()), (0, "HI!\n"), "{err}");
}

#[test]
fn a_commit_packs_by_the_rules_of_a_checkout() {
    let file = |s: &'static str| TreeItem::File(Box::new(move || Ok(s.as_bytes().to_vec())));
    let never = || {
        TreeItem::File(Box::new(|| {
            Err("read a file that is not packed".to_string())
        }))
    };
    let items = vec![
        (
            "lib.drc".to_string(),
            file("pub fn a() -> Int {\r\n    1\r\n}\r\n"),
        ),
        ("drics.toml".to_string(), file(CSV_TOML)),
        ("data/t.csv".to_string(), file("a\r\n")),
        (".github/ci.yml".to_string(), never()),
        ("target/x.drc".to_string(), never()),
        ("vendor/y/lib.drc".to_string(), never()),
        ("notes.txt".to_string(), never()),
        ("tools".to_string(), TreeItem::Link),
        ("sub".to_string(), TreeItem::Submodule),
    ];
    let files = drcpkg::from_tree(items).unwrap();
    let paths: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(paths, vec!["data/t.csv", "drics.toml", "lib.drc"]);
    assert_eq!(
        files[2].1, b"pub fn a() -> Int {\n    1\n}\n",
        "text gets \\n"
    );
    assert_eq!(files[0].1, b"a\r\n", "data/ is kept as it is");
    // A link where a package file would be is refused, as on a checkout.
    let err = drcpkg::from_tree(vec![
        ("drics.toml".to_string(), file(CSV_TOML)),
        ("lib.drc".to_string(), TreeItem::Link),
    ])
    .unwrap_err();
    assert_eq!(err, "`lib.drc` is a symbolic link");
    let err = drcpkg::from_tree(vec![("lib.drc".to_string(), file(PURE))]).unwrap_err();
    assert_eq!(err, "it has no drics.toml");
}
