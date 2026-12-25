//! Git sources and the cache (RFC 0012, A.7 [pkg.cache], [pkg.offline], [pkg.fetch]).
//!
//! A `git` dependency names a full commit. The first time it is needed, `drics` runs the
//! system's `git` as a child process with fixed arguments: it fetches that one commit into
//! a new bare repository under the cache, lists the commit's tree and reads its files with
//! `git cat-file` (nothing is checked out, so no hook, filter or link is followed), packs
//! them by the rules of `.drcpkg`, and unpacks them into `~/.drics/src/git/<commit>/`, with
//! the archive under `~/.drics/archive/sha256/<hash>`. Every byte `git` returns is
//! untrusted until its hash matches drics.lock, which is checked every time the package is
//! read (E275, in `lock::plan`).
//!
//! Fetching is off unless the command turns it on ([`set_network`]): `check`, `run`, `test`,
//! `capabilities`, `build`, `vendor`, `update`, `add` and `fetch` do, unless `--offline`;
//! `drics lsp`, `drics mcp` and the library never open a connection.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::manifest::Git;

static NETWORK: AtomicBool = AtomicBool::new(false);

/// Lets this process fetch git sources that are not in the cache.
pub fn set_network(on: bool) {
    NETWORK.store(on, Ordering::SeqCst);
}

/// True when this process may fetch.
pub fn network() -> bool {
    NETWORK.load(Ordering::SeqCst)
}

/// The cache's directory: `DRICS_HOME` if set, else `.drics` in the home directory.
pub fn home() -> Option<PathBuf> {
    if let Some(h) = std::env::var_os("DRICS_HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    let h = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()))?;
    Some(PathBuf::from(h).join(".drics"))
}

/// Why a git source could not be had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Miss {
    /// Not in the cache, and this command does not fetch (E280).
    Offline,
    /// `git` failed, or what it returned is not a package (E600).
    Failed(String),
}

/// The directory of the commit's files in the cache, fetching it first if it is missing
/// and this process may.
pub fn get(git: &Git) -> Result<PathBuf, Miss> {
    let Some(home) = home() else {
        return Err(Miss::Failed(
            "neither DRICS_HOME nor HOME is set, so there is no cache".to_string(),
        ));
    };
    let dir = home.join("src").join("git").join(&git.rev);
    // The directory is renamed into place only once it is complete.
    if dir.is_dir() {
        return Ok(dir);
    }
    if !network() {
        return Err(Miss::Offline);
    }
    fetch(git, &home, &dir).map_err(Miss::Failed)?;
    Ok(dir)
}

fn fetch(git: &Git, home: &Path, dir: &Path) -> Result<(), String> {
    // Checked again here, so that a refused URL or rev never reaches `git`.
    if let Some(why) = crate::manifest::bad_git_url(&git.url) {
        return Err(why.to_string());
    }
    if !crate::manifest::is_commit(&git.rev) {
        return Err(format!("`{}` is not a full commit", git.rev));
    }
    let tmp = home.join("tmp");
    std::fs::create_dir_all(&tmp).map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
    let tag = format!("{}-{}", &git.rev[..12], std::process::id());
    let work = tmp.join(format!("{tag}.git"));
    let staging = tmp.join(format!("{tag}.src"));
    let _ = std::fs::remove_dir_all(&work);
    let _ = std::fs::remove_dir_all(&staging);
    let result = fetch_into(git, home, &work, &staging, dir);
    let _ = std::fs::remove_dir_all(&work);
    let _ = std::fs::remove_dir_all(&staging);
    result
}

fn fetch_into(
    git: &Git,
    home: &Path,
    work: &Path,
    staging: &Path,
    dir: &Path,
) -> Result<(), String> {
    let mut init = base_command();
    init.args(["init", "--quiet", "--bare", "--template="])
        .arg(work);
    run(init, "git init")?;
    let at = |args: &[&str]| {
        let mut c = base_command();
        c.arg("--git-dir").arg(work).args(args);
        c
    };
    // One commit, by its id; a server that does not give an unadvertised commit gets a
    // full fetch of its branches and tags instead, and the commit is looked for in that.
    let one = at(&[
        "fetch",
        "--quiet",
        "--no-tags",
        "--depth",
        "1",
        "--",
        &git.url,
        &git.rev,
    ]);
    if run(one, "git fetch").is_err() {
        let all = at(&[
            "fetch",
            "--quiet",
            "--no-tags",
            "--",
            &git.url,
            "+refs/heads/*:refs/fetched/heads/*",
            "+refs/tags/*:refs/fetched/tags/*",
        ]);
        run(all, "git fetch")?;
    }
    let kind = run(at(&["cat-file", "-t", &git.rev]), "git cat-file")
        .map_err(|_| format!("the repository has no commit {}", git.rev))?;
    if kind.trim_ascii() != b"commit" {
        return Err(format!("{} is not a commit", git.rev));
    }
    let tree = run(
        at(&["ls-tree", "-r", "-z", "--full-tree", &git.rev]),
        "git ls-tree",
    )?;
    let mut items = vec![];
    for entry in tree.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let text = std::str::from_utf8(entry)
            .map_err(|_| "a path in the commit is not UTF-8".to_string())?;
        let (meta, path) = text
            .split_once('\t')
            .ok_or_else(|| format!("cannot read git's tree entry `{text}`"))?;
        let mut parts = meta.split(' ');
        let (mode, oid) = (parts.next().unwrap_or(""), parts.nth(1).unwrap_or(""));
        if !oid.bytes().all(|b| b.is_ascii_hexdigit()) || oid.is_empty() {
            return Err(format!("cannot read git's tree entry `{text}`"));
        }
        let item = match mode {
            "120000" => crate::drcpkg::TreeItem::Link,
            "160000" => crate::drcpkg::TreeItem::Submodule,
            _ => {
                let c = at(&["cat-file", "blob", oid]);
                crate::drcpkg::TreeItem::File(Box::new(move || run(c, "git cat-file")))
            }
        };
        items.push((path.to_string(), item));
    }
    let files = crate::drcpkg::from_tree(items)
        .map_err(|why| format!("commit {} is not a package: {why}", &git.rev[..12]))?;
    let archive = crate::drcpkg::pack(&files);
    let hash = crate::drcpkg::hash(&archive);
    let adir = home.join("archive").join("sha256");
    let hex = hash.trim_start_matches("sha256:");
    std::fs::create_dir_all(&adir)
        .and_then(|_| std::fs::write(adir.join(hex), &archive))
        .map_err(|e| format!("cannot write the archive under {}: {e}", adir.display()))?;
    for (path, bytes) in &files {
        let p = staging.join(path);
        std::fs::create_dir_all(p.parent().unwrap_or(staging))
            .and_then(|_| std::fs::write(&p, bytes))
            .map_err(|e| format!("cannot write {}: {e}", p.display()))?;
    }
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    // Another process may have put the same commit in place meanwhile.
    if std::fs::rename(staging, dir).is_err() && !dir.is_dir() {
        return Err(format!("cannot move the files into {}", dir.display()));
    }
    Ok(())
}

/// `git`, with no terminal prompt, only the transports a manifest may name, and none of
/// the environment variables that would point it at another repository.
pub(crate) fn base_command() -> Command {
    let mut c = Command::new("git");
    c.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "https:ssh:file")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for v in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_COMMON_DIR",
        "GIT_NAMESPACE",
    ] {
        c.env_remove(v);
    }
    c
}

/// Runs `c`: its standard output, or the last line `git` wrote to standard error.
pub(crate) fn run(mut c: Command, what: &str) -> Result<Vec<u8>, String> {
    let out = c.output().map_err(|e| {
        format!("cannot run `git` ({e}): git sources use the system's git, so install it or use a `path` source")
    })?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let last = err
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    let last: String = last.trim().chars().take(200).collect();
    Err(format!("{what} failed: {last}"))
}
