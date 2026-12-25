//! `drics add` and `drics remove` for path and git sources (RFC 0012, A.6).
//!
//! `drics add FILE --path DIR` checks the package in DIR and what its code and its own
//! dependencies use. A pure package is added at once: its `[dependencies]` line, `"name" = []`
//! in `[grants]` (which grants nothing, so a tool may write it) and the lock. A package that
//! needs effects is not added: the command prints what it uses and the exact lines a person
//! would write, and exits 1. No tool widens a grant. `drics remove FILE NAME` takes out the
//! dependency and its grant, unless the program still imports it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use crate::diag::{json_str, render_human};
use crate::manifest::Manifest;

/// What a package's code uses: each effect with the functions that declare it, as
/// (function, public, file under the package, line); its dependencies' needs included.
pub type Needs = BTreeMap<String, Vec<(String, bool, String, usize)>>;

/// The effects that the package in `dir`, and every package under it, write in their
/// code (RFC 0012, [pkg.uses]): every `.drc` file of the package is read, imported or not.
pub fn needs(dir: &Path) -> Result<Needs, String> {
    needs_of(dir, false)
}

/// `needs`, for a package from git (`from_git`) or from a path.
fn needs_of(dir: &Path, from_git: bool) -> Result<Needs, String> {
    let mut out = Needs::new();
    let mut seen = BTreeSet::new();
    walk(dir, "", from_git, &mut out, &mut seen)?;
    Ok(out)
}

fn walk(
    dir: &Path,
    shown: &str,
    from_git: bool,
    out: &mut Needs,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<(), String> {
    let canon = dir
        .canonicalize()
        .map_err(|e| format!("cannot read the package at `{}`: {e}", dir.display()))?;
    if !seen.insert(canon) {
        return Ok(());
    }
    let man = read_manifest(dir)?;
    for (path, bytes) in crate::drcpkg::files(dir)? {
        if !path.ends_with(".drc") {
            continue;
        }
        let text = String::from_utf8(bytes).map_err(|_| format!("`{shown}{path}` is not UTF-8"))?;
        let prog = crate::parser::parse_program(&text)
            .map_err(|d| format!("`{shown}{path}` does not parse: {}", d.msg))?;
        for f in &prog.fns {
            for (u, at) in &f.uses {
                if crate::builtins::is_effect_var(u) {
                    continue;
                }
                let line = text[..(*at).min(text.len())].matches('\n').count() + 1;
                out.entry(u.clone()).or_default().push((
                    f.name.clone(),
                    f.is_pub,
                    format!("{shown}{path}"),
                    line,
                ));
            }
        }
        // The other labels of [mod.budget.rule] (types, `let`s, function literals).
        for (what, u, _) in crate::modules::labels(&prog) {
            if crate::builtins::is_effect_var(&u) || what.starts_with("fn `") {
                continue;
            }
            out.entry(u).or_default();
        }
    }
    for d in &man.deps {
        match &d.git {
            Some(g) => {
                let sub = format!("{shown}{}@{}/", d.key, &g.rev[..7]);
                let gdir = crate::fetch::get(g).map_err(|m| match m {
                    crate::fetch::Miss::Offline => format!(
                        "`{}` ({} at {}) is not in the cache, and the network is off",
                        d.key,
                        g.url,
                        &g.rev[..7]
                    ),
                    crate::fetch::Miss::Failed(why) => {
                        format!("cannot fetch `{}` from {}: {why}", d.key, g.url)
                    }
                })?;
                walk(&gdir, &sub, true, out, seen)?;
            }
            None if from_git => {
                return Err(format!(
                    "`{shown}drics.toml` names `{}` by a `path`, but a package from git can have only git dependencies",
                    d.key
                ));
            }
            None => {
                let sub = format!("{shown}{}/", d.path.trim_end_matches('/'));
                walk(&dir.join(&d.path), &sub, false, out, seen)?;
            }
        }
    }
    Ok(())
}

fn read_manifest(dir: &Path) -> Result<Manifest, String> {
    let text = std::fs::read_to_string(dir.join("drics.toml")).map_err(|_| {
        format!(
            "`{}` has no drics.toml, so it is not a package",
            dir.display()
        )
    })?;
    let (m, diags) = crate::manifest::parse(&text, 0);
    if let Some(d) = diags.iter().find(|d| d.is_error()) {
        return Err(format!("its drics.toml: {}", d.msg));
    }
    Ok(m)
}

/// The path from directory `from` to `to`, both canonical, `/`-separated.
fn relative(from: &Path, to: &Path) -> String {
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = vec!["..".to_string(); a.len() - common];
    parts.extend(
        b[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// Whether a manifest line is the header of `table`, such as `[grants]  # reviewed`.
fn is_header(line: &str, table: &str) -> bool {
    let t = line.trim();
    t.strip_prefix(&format!("[{table}]"))
        .is_some_and(|rest| rest.trim().is_empty() || rest.trim_start().starts_with('#'))
}

/// `text` with `line` added right after the header of `table`, or with the table and
/// the line at the end if there is no such table.
pub(crate) fn insert(text: &str, table: &str, line: &str) -> String {
    let mut out = String::new();
    let mut done = false;
    for l in text.split_inclusive('\n') {
        out.push_str(l);
        if !done && is_header(l, table) {
            if !l.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(line);
            out.push('\n');
            done = true;
        }
    }
    if !done {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("\n[{table}]\n{line}\n"));
    }
    out
}

/// `text` without the lines numbered (from 1) in `lines`.
fn without_lines(text: &str, lines: &[usize]) -> String {
    text.split_inclusive('\n')
        .enumerate()
        .filter(|(i, _)| !lines.contains(&(i + 1)))
        .map(|(_, l)| l)
        .collect()
}

/// The program's root and manifest, for the entry `file`.
pub(crate) fn program_manifest(file: &str) -> Result<(PathBuf, PathBuf, String), String> {
    let p = Path::new(file);
    if !p.is_file() {
        return Err(format!("cannot read {file}"));
    }
    let dir = match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let Some((root, mp)) = crate::modules::find_root(&dir) else {
        return Err(format!(
            "{file} has no drics.toml: a program needs one for dependencies (`[package]` with `name` and `version`)"
        ));
    };
    let text = std::fs::read_to_string(&mp).map_err(|e| format!("cannot read drics.toml: {e}"))?;
    Ok((root, mp, text))
}

/// Loads the program from its sources and writes the lock; on errors, puts back the
/// manifest's old text and reports them.
pub(crate) fn recheck(file: &str, mp: &Path, old: &str) -> Result<Option<String>, String> {
    let loaded = crate::modules::load_sources(file)?;
    let errors: Vec<String> = loaded
        .diags
        .iter()
        .filter(|d| d.is_error())
        .map(|d| render_human(d, &loaded.file))
        .collect();
    if !errors.is_empty() {
        let _ = std::fs::write(mp, old);
        return Err(format!(
            "with the change the program does not check, so drics.toml is left as it was:\n{}",
            errors.join("\n")
        ));
    }
    crate::lock::settle(loaded.lock.as_ref(), false).map_err(|d| {
        let _ = std::fs::write(mp, old);
        d.msg
    })
}

/// Where `drics add` takes the package from.
#[derive(Debug, Clone)]
pub enum Source {
    /// `--path DIR`.
    Path(String),
    /// `--git URL --rev COMMIT` (the commit may be missing, which is refused).
    Git(String, Option<String>),
}

/// `drics add FILE --path DIR [--json]`, or `--git URL --rev COMMIT`.
pub fn add_command(file: &str, source: Option<Source>, name: Option<&str>, json: bool) -> ExitCode {
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    let Some(source) = source else {
        if let Some(n) = name {
            eprintln!(
                "error: registry dependencies are not supported yet (`{n}`): use `drics add {file} --path DIR` with a local copy, or `--git URL --rev COMMIT`"
            );
        } else {
            eprintln!(
                "error: drics add needs `--path DIR`, the directory of the package, or `--git URL --rev COMMIT`"
            );
        }
        return ExitCode::from(2);
    };
    let (root, mp, text) = match program_manifest(file) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    // The package's directory; for git, its copy in the cache.
    let (pdir, git) = match &source {
        Source::Path(dir) => (PathBuf::from(dir), None),
        Source::Git(url, rev) => {
            if let Some(why) = crate::manifest::bad_git_url(url) {
                return fail(format!("the git URL `{url}` is refused: {why}"));
            }
            let Some(rev) = rev.as_ref().filter(|r| crate::manifest::is_commit(r)) else {
                return fail(format!(
                    "drics add --git needs `--rev` with a full 40-digit commit (E284: tags and branches can be moved); find it with `git ls-remote {url}`"
                ));
            };
            let g = crate::manifest::Git {
                url: url.clone(),
                rev: rev.clone(),
            };
            match crate::fetch::get(&g) {
                Ok(d) => (d, Some(g)),
                Err(crate::fetch::Miss::Offline) => {
                    return fail(format!(
                        "{url} at {} is not in the cache, and `--offline` does not fetch",
                        &rev[..7]
                    ));
                }
                Err(crate::fetch::Miss::Failed(why)) => {
                    return fail(format!("cannot fetch {url} at {}: {why}", &rev[..7]));
                }
            }
        }
    };
    let pdir = pdir.as_path();
    let dir = pdir.to_string_lossy().to_string();
    let Ok(canon) = pdir.canonicalize() else {
        return fail(format!("there is no directory `{dir}`"));
    };
    let man = match read_manifest(pdir) {
        Ok(m) => m,
        Err(e) => return fail(format!("cannot add `{dir}`: {e}")),
    };
    let (Some(key), Some(version)) = (man.name.clone(), man.version.clone()) else {
        return fail(format!(
            "cannot add `{dir}`: its drics.toml has no `name` or `version`"
        ));
    };
    let (prog_man, _) = crate::manifest::parse(&text, 0);
    if prog_man.deps.iter().any(|d| d.key == key) {
        return fail(format!("`{key}` is already a dependency in drics.toml"));
    }
    if prog_man.name.as_deref() == Some(key.as_str()) {
        return fail(format!("the program's own package is named `{key}`"));
    }
    let Ok(root_canon) = root.canonicalize() else {
        return fail("cannot read the program's directory".to_string());
    };
    let rel = relative(&root_canon, &canon);
    if git.is_none() && (rel.contains('"') || rel.contains('\\')) {
        return fail(format!("the path `{rel}` cannot be written in drics.toml"));
    }
    // What drics.toml gets, the lock's source and how the package is shown.
    let (dep_line, lock_source, from) = match &git {
        Some(g) => (
            format!("{key} = {{ git = \"{}\", rev = \"{}\" }}", g.url, g.rev),
            g.source(),
            format!("git {} at {}", g.url, &g.rev[..7]),
        ),
        None => (
            format!("{key} = {{ path = \"{rel}\" }}"),
            format!("path+{rel}"),
            format!("path {rel}"),
        ),
    };
    // The package must check on its own, from its `lib.drc`.
    let lib = pdir.join("lib.drc");
    if !lib.is_file() {
        return fail(format!(
            "cannot add `{key}`: the package has no `lib.drc`, which `import {key}` loads"
        ));
    }
    match crate::modules::load_sources(&lib.to_string_lossy()) {
        Err(e) => return fail(e),
        Ok(l) => {
            let errors: Vec<String> = l
                .diags
                .iter()
                .filter(|d| d.is_error())
                .map(|d| render_human(d, &l.file))
                .collect();
            if !errors.is_empty() {
                return fail(format!(
                    "the package `{key}` does not check, so drics add did not add it:\n{}",
                    errors.join("\n")
                ));
            }
        }
    }
    let needs = match needs_of(pdir, git.is_some()) {
        Ok(n) => n,
        Err(e) => return fail(format!("cannot add `{key}`: {e}")),
    };
    let effects: Vec<String> = needs.keys().cloned().collect();
    if json {
        let fns: Vec<String> = needs
            .iter()
            .flat_map(|(e, fs)| {
                fs.iter().map(move |(f, p, file, line)| {
                    format!(
                        "{{\"effect\":{},\"function\":{},\"pub\":{p},\"file\":{},\"line\":{line}}}",
                        json_str(e),
                        json_str(f),
                        json_str(file)
                    )
                })
            })
            .collect();
        let list: Vec<String> = effects.iter().map(|e| json_str(e)).collect();
        println!(
            "{{\"name\":{},\"version\":{},\"source\":{},\"effects\":[{}],\"functions\":[{}],\"added\":{},\"needs_grant\":[{}]}}",
            json_str(&key),
            json_str(&version),
            json_str(&lock_source),
            list.join(","),
            fns.join(","),
            effects.is_empty(),
            list.join(",")
        );
    } else {
        println!("{key} {version}  ({from})");
        if effects.is_empty() {
            println!("  effects:  none (pure)");
        }
        for (e, fs) in &needs {
            let named: Vec<String> = fs
                .iter()
                .map(|(f, p, file, line)| {
                    format!("{}{f} ({file}:{line})", if *p { "pub fn " } else { "fn " })
                })
                .collect();
            let by = if named.is_empty() {
                "in a type or a function literal".to_string()
            } else {
                named.join(", ")
            };
            println!("  effects:  {e:<6} ← {by}");
        }
    }
    if !effects.is_empty() {
        let list: Vec<String> = effects.iter().map(|e| format!("\"{e}\"")).collect();
        eprintln!(
            "\n{key} needs effects, so drics add did not add it: no tool widens a grant. To add it, a person reviews the package and adds these lines to drics.toml:\n    [dependencies]  {dep_line}\n    [grants]        \"{key}\" = [{}]",
            list.join(", ")
        );
        return ExitCode::FAILURE;
    }
    let new = insert(&text, "dependencies", &dep_line);
    let new = insert(&new, "grants", &format!("\"{key}\" = []"));
    if let Err(e) = std::fs::write(&mp, &new) {
        return fail(format!("cannot write drics.toml: {e}"));
    }
    match recheck(file, &mp, &text) {
        Ok(msg) => {
            eprintln!(
                "added `{key}` {version} to drics.toml: pure, so its grant is `\"{key}\" = []`"
            );
            if let Some(m) = msg {
                eprintln!("{m}");
            }
            if root.join("vendor").join("drics-vendor.lock").is_file() {
                eprintln!("vendor/ does not have it yet: run `drics vendor {file}`");
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

/// `drics remove FILE NAME`.
pub fn remove_command(file: &str, key: &str) -> ExitCode {
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    let (root, mp, text) = match program_manifest(file) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let (man, _) = crate::manifest::parse(&text, 0);
    let Some(dep) = man.deps.iter().find(|d| d.key == key) else {
        let mut msg = format!("`{key}` is not a dependency in drics.toml");
        if let Some(c) = crate::diag::closest(key, man.deps.iter().map(|d| d.key.as_str())) {
            msg.push_str(&format!("; did you mean `{c}`?"));
        }
        return fail(msg);
    };
    let mut lines = vec![dep.line];
    if let Some(g) = man.grant(key) {
        lines.push(g.line);
    }
    let new = without_lines(&text, &lines);
    if let Err(e) = std::fs::write(&mp, &new) {
        return fail(format!("cannot write drics.toml: {e}"));
    }
    match recheck(file, &mp, &text) {
        Ok(msg) => {
            eprintln!("removed `{key}` and its grant from drics.toml");
            if let Some(m) = msg {
                eprintln!("{m}");
            }
            if root.join("vendor").join("drics-vendor.lock").is_file() {
                eprintln!("vendor/ still has it: run `drics vendor {file}`");
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e.replacen(
            "with the change the program does not check",
            &format!("the program still imports `{key}`: remove those imports first. Without it the program does not check"),
            1,
        )),
    }
}
