//! `drics audit FILE` (RFC 0012, A.6, stage 0.9.(N+5)): for the locked versions of a
//! program's dependencies, the advisories of a local advisory file; every effect granted in
//! the tree; and the grants wider than what is used (W279). Writes nothing.
//!
//! The advisory file is `drics-advisories.toml` beside `drics.toml`, or the file given with
//! `--advisories FILE`. It is in the TOML subset of `drics.lock`:
//!
//! ```toml
//! advisories = 1
//!
//! ["DRICS-2026-0001"]
//! package = "util"
//! versions = ["0.1.0", "0.1.1"]      # exact versions; or
//! commits = ["<40 hex digits>"]      # git commits
//! status = "vulnerable"              # "yanked", "blocked" or "vulnerable"
//! reason = "reads any file it is given a path to"
//! fixed = "0.1.2"                    # optional: the version to move to
//! ```
//!
//! A locked package an advisory names is W277 (yanked), E278 (blocked) or W278
//! (vulnerable). The exit status is 1 if there is an error (E278, or the program does not
//! check), else 0; warnings do not fail the command.

use std::path::Path;
use std::process::ExitCode;

use crate::diag::{Diag, SourceFile, json_str, render_human};

/// The name of the advisory file beside `drics.toml`.
pub const FILE: &str = "drics-advisories.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Yanked,
    Blocked,
    Vulnerable,
}

/// One advisory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advisory {
    pub id: String,
    pub package: String,
    pub versions: Vec<String>,
    pub commits: Vec<String>,
    pub status: Status,
    pub reason: String,
    pub fixed: Option<String>,
    /// The offset of its `["ID"]` line in the file.
    pub at: usize,
}

/// Reads an advisory file.
pub fn parse(text: &str) -> Result<Vec<Advisory>, String> {
    let mut out: Vec<Advisory> = vec![];
    let mut status: Vec<Option<Status>> = vec![];
    let mut version = None;
    let mut off = 0;
    for (n, raw) in text.split_inclusive('\n').enumerate() {
        let at = off;
        off += raw.len();
        let line = raw.trim();
        let bad = |why: &str| format!("line {}: {why}", n + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(k) = line.strip_prefix("[\"").and_then(|r| r.strip_suffix("\"]")) {
            if k.is_empty() || k.contains('"') || out.iter().any(|a| a.id == k) {
                return Err(bad("a bad or repeated advisory id"));
            }
            out.push(Advisory {
                id: k.to_string(),
                package: String::new(),
                versions: vec![],
                commits: vec![],
                status: Status::Vulnerable,
                reason: String::new(),
                fixed: None,
                at: at + (raw.len() - raw.trim_start().len()),
            });
            status.push(None);
            continue;
        }
        // A comment after a value: `fixed = "0.1.2"  # the fix`.
        let line = match line.find(" #") {
            Some(i) if line[..i].matches('"').count() % 2 == 0 => line[..i].trim_end(),
            _ => line,
        };
        let Some((key, value)) = line.split_once(" = ") else {
            return Err(bad("expected `key = value`"));
        };
        let (key, value) = (key.trim(), value.trim());
        let string = || {
            value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .filter(|v| !v.contains('"'))
                .map(str::to_string)
                .ok_or_else(|| bad("expected a string"))
        };
        let strings = || -> Result<Vec<String>, String> {
            let inner = value
                .strip_prefix('[')
                .and_then(|v| v.strip_suffix(']'))
                .ok_or_else(|| bad("expected a list"))?;
            inner
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| {
                    s.strip_prefix('"')
                        .and_then(|v| v.strip_suffix('"'))
                        .filter(|v| !v.contains('"'))
                        .map(str::to_string)
                        .ok_or_else(|| bad("expected a list of strings"))
                })
                .collect()
        };
        let Some(a) = out.last_mut() else {
            match key {
                "advisories" => version = Some(value.to_string()),
                k => return Err(bad(&format!("unknown key `{k}`"))),
            }
            continue;
        };
        match key {
            "package" => a.package = string()?,
            "versions" => a.versions = strings()?,
            "commits" => a.commits = strings()?,
            "reason" => a.reason = string()?,
            "fixed" => a.fixed = Some(string()?),
            "status" => {
                *status.last_mut().unwrap() = Some(match string()?.as_str() {
                    "yanked" => Status::Yanked,
                    "blocked" => Status::Blocked,
                    "vulnerable" => Status::Vulnerable,
                    s => {
                        return Err(bad(&format!(
                            "status `{s}`: it is \"yanked\", \"blocked\" or \"vulnerable\""
                        )));
                    }
                })
            }
            k => return Err(bad(&format!("unknown key `{k}`"))),
        }
    }
    match version.as_deref() {
        Some("1") => {}
        Some(v) => {
            return Err(format!(
                "advisories version {v}, which this toolchain does not read"
            ));
        }
        None => return Err("there is no `advisories = 1`".into()),
    }
    for (a, s) in out.iter_mut().zip(&status) {
        let missing = |what: &str| format!("the advisory `{}` has no `{what}`", a.id);
        if a.package.is_empty() {
            return Err(missing("package"));
        }
        if a.versions.is_empty() && a.commits.is_empty() {
            return Err(format!(
                "the advisory `{}` names no `versions` and no `commits`",
                a.id
            ));
        }
        a.status = s.ok_or_else(|| missing("status"))?;
    }
    Ok(out)
}

/// One locked package: `name`, `version`, and its git commit if it comes from git.
#[derive(Debug, Clone)]
pub struct Locked {
    pub name: String,
    pub version: String,
    pub commit: Option<String>,
}

impl Locked {
    fn id(&self) -> String {
        match &self.commit {
            Some(c) => format!("{}@{} ({})", self.name, self.version, &c[..c.len().min(7)]),
            None => format!("{}@{}", self.name, self.version),
        }
    }
}

/// The locked packages of a lock's text.
pub fn locked(lock_text: &str) -> Result<Vec<Locked>, String> {
    let lock = crate::lock::parse(lock_text)?;
    Ok(lock
        .entries
        .iter()
        .map(|(key, e)| {
            let (name, version) = key.split_once('@').unwrap_or((key, ""));
            Locked {
                name: name.to_string(),
                version: version.to_string(),
                commit: e
                    .source
                    .strip_prefix("git+")
                    .and_then(|s| s.rsplit_once('#'))
                    .map(|(_, rev)| rev.to_string()),
            }
        })
        .collect())
}

/// The diagnostics of the advisories that name a locked package, at the advisory.
pub fn check(pkgs: &[Locked], advisories: &[Advisory]) -> Vec<Diag> {
    let mut out = vec![];
    for p in pkgs {
        for a in advisories.iter().filter(|a| a.package == p.name) {
            let hit = a.versions.contains(&p.version)
                || p.commit.as_ref().is_some_and(|c| a.commits.contains(c));
            if !hit {
                continue;
            }
            let move_to = |what: &str| match &a.fixed {
                Some(v) => format!("{what} `{}`, to {v} or later", p.name),
                None => format!("{what} `{}`", p.name),
            };
            let d = match a.status {
                Status::Yanked => Diag::warning(
                    "W277",
                    format!(
                        "drics.lock uses yanked `{}` ({}): {}",
                        p.id(),
                        a.id,
                        a.reason
                    ),
                    a.at,
                )
                .with_fix(move_to("run `drics update` for")),
                Status::Blocked => Diag::error(
                    "E278",
                    format!("`{}` is blocked ({}): {}", p.id(), a.id, a.reason),
                    a.at,
                )
                .with_note("a blocked version is malware or leaks a secret: do not build or run it")
                .with_fix(match &a.fixed {
                    Some(v) => format!(
                        "move `{}` to {v} or later, or remove the dependency",
                        p.name
                    ),
                    None => format!("remove the dependency `{}`", p.name),
                }),
                Status::Vulnerable => Diag::warning(
                    "W278",
                    format!(
                        "`{}` has a known vulnerability `{}`: {}",
                        p.id(),
                        a.id,
                        a.reason
                    ),
                    a.at,
                )
                .with_fix(move_to("run `drics update` for")),
            };
            out.push(d);
        }
    }
    out
}

/// `drics audit FILE [--advisories PATH] [--json]`.
pub fn command(path: &str, advisories: Option<&str>, json: bool) -> ExitCode {
    let loaded = match crate::modules::load(path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if loaded.diags.iter().any(|d| d.is_error()) {
        eprintln!(
            "{}",
            crate::testrun::render(&loaded.diags, &loaded.file, json)
        );
        eprintln!("error: {path} does not check, so it was not audited");
        return ExitCode::FAILURE;
    }
    let root = loaded
        .manifest_file
        .as_deref()
        .and_then(|m| Path::new(m).parent())
        .map(|p| p.to_path_buf());
    // The advisory file: the one given, else drics-advisories.toml beside drics.toml.
    let adv_path = match (advisories, &root) {
        (Some(p), _) => Some(p.to_string()),
        (None, Some(r)) if r.join(FILE).is_file() => Some(r.join(FILE).display().to_string()),
        _ => None,
    };
    let (adv_text, advs) = match &adv_path {
        None => (String::new(), vec![]),
        Some(p) => {
            let text = match std::fs::read_to_string(p) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("error: cannot read {p}: {e}");
                    return ExitCode::from(2);
                }
            };
            match parse(&text) {
                Ok(a) => (text, a),
                Err(e) => {
                    eprintln!("error: {p}: {e}");
                    return ExitCode::from(2);
                }
            }
        }
    };
    // The locked versions: drics.lock as it is, or as it would be written.
    let (lock_note, pkgs) = match &loaded.lock {
        None => (None, vec![]),
        Some(plan) => {
            let (text, note) = match &plan.old {
                Some(t) => (t.as_str(), None),
                None => (
                    plan.new.as_str(),
                    Some("drics.lock is missing: audited the lock it would write"),
                ),
            };
            match locked(text) {
                Ok(p) => (note, p),
                Err(e) => {
                    eprintln!("error: drics.lock: {e}");
                    return ExitCode::from(2);
                }
            }
        }
    };
    let found = check(&pkgs, &advs);
    let adv_file = SourceFile::new(adv_path.clone().unwrap_or_default(), adv_text);
    let rows = crate::lock::deps_report(&loaded);
    let wide: Vec<&Diag> = loaded.diags.iter().filter(|d| d.code == "W279").collect();
    let errors = found.iter().any(|d| d.is_error());
    if json {
        let ds = crate::diag::render_json(&found, &adv_file);
        let ds = ds
            .strip_prefix("{\"diagnostics\":")
            .and_then(|r| r.strip_suffix('}'))
            .unwrap_or("[]");
        let ws = crate::diag::render_json(
            &wide.iter().map(|d| (*d).clone()).collect::<Vec<_>>(),
            &loaded.file,
        );
        let ws = ws
            .strip_prefix("{\"diagnostics\":")
            .and_then(|r| r.strip_suffix('}'))
            .unwrap_or("[]");
        let gs: Vec<String> = rows
            .iter()
            .map(|r| {
                let g: Vec<String> = r.grant.iter().map(|e| json_str(e)).collect();
                let u: Vec<String> = r.uses.iter().map(|e| json_str(e)).collect();
                format!(
                    "{{\"package\":{},\"version\":{},\"grant\":[{}],\"uses\":[{}]}}",
                    json_str(&r.name),
                    json_str(&r.version),
                    g.join(","),
                    u.join(",")
                )
            })
            .collect();
        println!(
            "{{\"advisory_file\":{},\"packages\":{},\"advisories\":{ds},\"grants\":[{}],\"wider_than_used\":{ws},\"ok\":{}}}",
            adv_path
                .as_deref()
                .map(json_str)
                .unwrap_or_else(|| "null".into()),
            pkgs.len(),
            gs.join(","),
            !errors
        );
    } else {
        println!(
            "audit of {path}: {} locked package(s), advisories from {}",
            pkgs.len(),
            adv_path
                .as_deref()
                .unwrap_or("nowhere (no drics-advisories.toml)")
        );
        if let Some(n) = lock_note {
            println!("  {n}");
        }
        println!("advisories:{}", if found.is_empty() { " none" } else { "" });
        for d in &found {
            let kind = match d.code {
                "E278" => "blocked",
                "W277" => "yanked",
                _ => "vulnerable",
            };
            println!("  {kind:<10} {}", d.msg);
        }
        println!("granted effects:");
        if rows.is_empty() {
            println!("  no dependencies");
        }
        for r in &rows {
            let g = if r.grant.is_empty() {
                "pure (granted nothing)".to_string()
            } else {
                let mut s = r.grant.join(", ");
                if r.grant.iter().any(|e| e == "Unsafe") {
                    s.push_str("  <- Unsafe");
                }
                s
            };
            println!("  {}@{}  {g}", r.name, r.version);
        }
        println!(
            "grants wider than used: {}",
            if wide.is_empty() {
                "none".to_string()
            } else {
                wide.len().to_string()
            }
        );
        for d in &wide {
            println!("  {}", d.msg);
        }
        for d in &found {
            eprintln!("{}", render_human(d, &adv_file));
        }
    }
    if errors {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
