//! `drics capabilities FILE --diff REV` (RFC 0012, A.8): every grant, budget and `uses` that
//! grew since a git commit. CI runs it so that each widening of what a program may do is a
//! separate, visible event, which a person approves, not a side effect of a code change.
//!
//! What is compared, each as a set of effects under a label:
//!
//! - `[package] effects` and each `[modules]` budget of the program's own drics.toml;
//! - the effective grant of each dependency (`grant of \`csv\``), and what its code uses
//!   (`\`csv\` uses`);
//! - the `uses` of each function and test of the program's own modules.
//!
//! An effect under a label that did not have it (a new label included) grew; one gone
//! shrank. Effect variables (`uses e`) are left out: what they pass on is the caller's.
//! The old version is read from git: the commit's `.drc`, `drics.toml` and `drics.lock`
//! files are copied into a fresh directory, which is removed afterwards.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use crate::builtins::is_effect_var;
use crate::diag::json_str;
use crate::modules::Loaded;

/// Effects by label, as described above.
pub type Caps = BTreeMap<String, BTreeSet<String>>;

fn effects<'a>(it: impl IntoIterator<Item = &'a String>) -> BTreeSet<String> {
    it.into_iter()
        .filter(|e| !is_effect_var(e))
        .cloned()
        .collect()
}

/// The capabilities of a loaded program.
pub fn caps(l: &Loaded) -> Caps {
    let mut out = Caps::new();
    if let Some(m) = &l.manifest {
        if let Some((es, _)) = &m.effects {
            out.insert("[package] effects".into(), effects(es));
        }
        for b in &m.budgets {
            out.insert(format!("[modules] \"{}\"", b.pattern), effects(&b.effects));
        }
    }
    for row in crate::lock::deps_report(l) {
        let name = match &row.via {
            Some(v) => format!("`{}` (through `{v}`)", row.name),
            None => format!("`{}`", row.name),
        };
        out.insert(format!("grant of {name}"), effects(&row.grant));
        out.insert(format!("{name} uses"), effects(&row.uses));
    }
    let mut add_prog = |module: &str, p: &crate::ast::Program| {
        let at = |n: &str| {
            if module.is_empty() {
                n.to_string()
            } else {
                format!("{module}.{n}")
            }
        };
        for f in &p.fns {
            let label = format!("fn {}", at(&f.name));
            out.insert(label, effects(f.uses.iter().map(|(u, _)| u)));
        }
        for t in &p.tests {
            let label = if module.is_empty() {
                format!("test \"{}\"", t.name)
            } else {
                format!("test \"{}\" in {module}", t.name)
            };
            out.insert(label, effects(t.uses.iter().map(|(u, _)| u)));
        }
    };
    if l.is_single() {
        if let Some(p) = &l.prog {
            add_prog("", p);
        }
    } else {
        for m in &l.modules {
            let (file, _, _) = l.file.file(m.index);
            if m.package.is_some() || file.starts_with("<std>") {
                continue;
            }
            if let Some(p) = &m.ast {
                add_prog(&m.path, p);
            }
        }
    }
    out
}

/// One label whose effects changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delta {
    pub what: String,
    pub effects: Vec<String>,
    /// True if the label is new (the old version did not have it).
    pub new: bool,
}

/// What grew, and what shrank, from `old` to `new`.
pub fn diff(old: &Caps, new: &Caps) -> (Vec<Delta>, Vec<Delta>) {
    let none = BTreeSet::new();
    let mut grew = vec![];
    let mut shrank = vec![];
    for (k, es) in new {
        let was = old.get(k);
        let more: Vec<String> = es.difference(was.unwrap_or(&none)).cloned().collect();
        if !more.is_empty() {
            grew.push(Delta {
                what: k.clone(),
                effects: more,
                new: was.is_none(),
            });
        }
    }
    for (k, es) in old {
        let less: Vec<String> = es
            .difference(new.get(k).unwrap_or(&none))
            .cloned()
            .collect();
        if !less.is_empty() {
            shrank.push(Delta {
                what: k.clone(),
                effects: less,
                new: false,
            });
        }
    }
    (grew, shrank)
}

fn git(dir: &Path) -> Command {
    let mut c = crate::fetch::base_command();
    c.arg("-C").arg(dir);
    c
}

fn run(c: Command, what: &str) -> Result<Vec<u8>, String> {
    crate::fetch::run(c, what)
}

/// A directory removed when dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// True for the files the loader reads: modules, manifests and locks.
fn wanted(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.ends_with(".drc") || name == "drics.toml" || name == "drics.lock"
}

/// A path from `git ls-tree` that stays inside the directory it is written under.
fn safe(path: &str) -> bool {
    !path.is_empty()
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// Copies the files the loader reads, from commit `rev` of the repository at `top`, into
/// `into`. Returns the full commit.
fn materialize(top: &Path, rev: &str, into: &Path) -> Result<String, String> {
    let mut c = git(top);
    c.args(["rev-parse", "--verify", "--quiet", "--end-of-options"])
        .arg(format!("{rev}^{{commit}}"));
    let commit = run(c, &format!("finding the commit `{rev}`")).map_err(|_| {
        format!(
            "`{rev}` is not a commit of the repository at {}",
            top.display()
        )
    })?;
    let commit = String::from_utf8_lossy(&commit).trim().to_string();
    let mut c = git(top);
    c.args(["ls-tree", "-r", "-z", "--full-tree", &commit]);
    let listing = run(c, "listing the commit")?;
    let mut files = vec![];
    for rec in listing.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let rec = String::from_utf8_lossy(rec);
        let Some((meta, path)) = rec.split_once('\t') else {
            continue;
        };
        let parts: Vec<&str> = meta.split(' ').collect();
        if parts.len() == 3 && parts[1] == "blob" && parts[0].starts_with("100") && wanted(path) {
            if !safe(path) {
                return Err(format!("the commit has a file with a bad path: {path}"));
            }
            files.push((parts[2].to_string(), path.to_string()));
        }
    }
    // One `git cat-file --batch` for every file.
    let mut c = git(top);
    c.args(["cat-file", "--batch"]).stdin(Stdio::piped());
    let mut child = c
        .spawn()
        .map_err(|e| format!("cannot run `git` ({e}): --diff reads the old version with git"))?;
    let mut input = child.stdin.take().unwrap();
    let ids: String = files.iter().map(|(id, _)| format!("{id}\n")).collect();
    let writer = std::thread::spawn(move || {
        let _ = input.write_all(ids.as_bytes());
    });
    let mut out = vec![];
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut out)
        .map_err(|e| format!("reading the commit's files: {e}"))?;
    let _ = writer.join();
    let _ = child.wait();
    let mut at = 0;
    for (_, path) in &files {
        let nl = out[at..]
            .iter()
            .position(|b| *b == b'\n')
            .ok_or("git cat-file stopped early")?;
        let header = String::from_utf8_lossy(&out[at..at + nl]).to_string();
        let size: usize = header
            .rsplit(' ')
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("git cat-file: `{header}`"))?;
        let start = at + nl + 1;
        let end = start + size;
        if end > out.len() {
            return Err("git cat-file stopped early".into());
        }
        let dest = into.join(path);
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        std::fs::write(&dest, &out[start..end]).map_err(|e| format!("{}: {e}", dest.display()))?;
        at = end + 1;
    }
    Ok(commit)
}

/// The capabilities of the program whose entry is `entry`, as it was at commit `rev`:
/// the full commit, and None if the entry did not exist then.
fn old_caps(entry: &str, rev: &str) -> Result<(String, Option<Caps>), String> {
    let path = std::fs::canonicalize(entry).map_err(|e| format!("cannot read {entry}: {e}"))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut c = git(dir);
    c.args(["rev-parse", "--show-toplevel"]);
    let top = run(c, "finding the repository").map_err(|_| {
        format!("{entry} is not in a git repository, so --diff has nothing to compare with")
    })?;
    let top = String::from_utf8_lossy(&top).trim().to_string();
    let top = std::fs::canonicalize(&top).map_err(|e| format!("{top}: {e}"))?;
    let rel = path
        .strip_prefix(&top)
        .map_err(|_| format!("{entry} is not under {}", top.display()))?
        .to_path_buf();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let scratch =
        Scratch(std::env::temp_dir().join(format!("drics-diff-{}-{nanos}", std::process::id())));
    std::fs::create_dir_all(&scratch.0).map_err(|e| format!("{}: {e}", scratch.0.display()))?;
    let commit = materialize(&top, rev, &scratch.0)?;
    let old_entry = scratch.0.join(&rel);
    if !old_entry.is_file() {
        return Ok((commit, None));
    }
    let loaded = crate::modules::load(&old_entry.to_string_lossy())?;
    Ok((commit, Some(caps(&loaded))))
}

fn list(es: &[String]) -> String {
    es.iter()
        .map(|e| format!("`{e}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `drics capabilities FILE --diff REV [--json]`, with `now` the capabilities of FILE as it
/// is, after it checked: prints what grew and what shrank since REV. Exit 1 if anything grew.
pub fn command(entry: &str, now: &Caps, rev: &str, json: bool) -> ExitCode {
    let (commit, old) = match old_caps(entry, rev) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let short = &commit[..commit.len().min(7)];
    let (grew, shrank) = diff(old.as_ref().unwrap_or(&Caps::new()), now);
    if json {
        let ds = |v: &[Delta]| {
            v.iter()
                .map(|d| {
                    let es: Vec<String> = d.effects.iter().map(|e| json_str(e)).collect();
                    format!(
                        "{{\"what\":{},\"effects\":[{}],\"new\":{}}}",
                        json_str(&d.what),
                        es.join(","),
                        d.new
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        println!(
            "{{\"since\":{},\"commit\":{},\"existed\":{},\"grew\":[{}],\"shrank\":[{}]}}",
            json_str(rev),
            json_str(&commit),
            old.is_some(),
            ds(&grew),
            ds(&shrank)
        );
    } else {
        println!("capabilities of {entry} since {rev} ({short}):");
        if old.is_none() {
            println!("  {entry} did not exist at {short}: everything it may do is new");
        }
        for d in &grew {
            let new = if d.new { "  (new)" } else { "" };
            println!("  grew    {}: + {}{new}", d.what, list(&d.effects));
        }
        for d in &shrank {
            println!("  shrank  {}: - {}", d.what, list(&d.effects));
        }
        if grew.is_empty() {
            println!("nothing grew");
        } else {
            println!(
                "{} grew: a person who reviews drics.toml approves this before it is merged",
                grew.len()
            );
        }
    }
    if grew.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
