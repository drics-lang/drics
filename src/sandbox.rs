//! Effect sandboxes (RFC 0007, section 4): `drics run --allow Io,File:./data`.
//!
//! Two layers. Before anything runs, `check` computes the effects that `main` (or each
//! test) needs, from the checked program, and rejects the run if one is not granted
//! (E440), naming the call path that needs it. While the program runs, the built-ins
//! ask `Grants` again, and a denied access stops the program (R015). The second layer
//! is what enforces the narrow grants (`File:./data`, `Env:PORT`), whose values are
//! usually only known at run time.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};

use crate::ast::*;
use crate::builtins;
use crate::diag::{Diag, levenshtein};

/// Effects that can be narrowed, and what the narrowing names.
const SCOPED: &[(&str, &str)] = &[("File", "path"), ("Net", "host"), ("Env", "key")];

/// The two halves of `File` that a grant can narrow to (RFC 0011, 3.3): `File.read:PATH`
/// allows only reading under `PATH`, `File.write:PATH` only changing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Access {
    Read,
    Write,
}

impl Access {
    /// The grant's name: `File.read` or `File.write`.
    pub fn grant(self) -> &'static str {
        match self {
            Access::Read => "File.read",
            Access::Write => "File.write",
        }
    }

    /// How messages name it: "reading" or "writing" (E442 and R015).
    pub fn verb(self) -> &'static str {
        match self {
            Access::Read => "reading",
            Access::Write => "writing",
        }
    }
}

/// What each built-in with the `File` effect does to the paths it is given: the
/// argument positions that are paths, and whether each is read or changed. `rename`
/// changes both of its paths, since moving a file away changes where it was; `copy`
/// reads the first and changes the second. `temp_dir` has no path argument: it creates
/// a directory in the system's temporary directory, which must be writable.
pub fn file_access(name: &str) -> &'static [(usize, Access)] {
    use Access::{Read, Write};
    match name {
        "read_file" | "__fs_read_bytes" | "__fs_list" | "__fs_walk" | "__fs_stat"
        | "__fs_exists" => &[(0, Read)],
        "write_file" | "__fs_write_bytes" | "__fs_append" | "__fs_make_dir" | "__fs_remove"
        | "__fs_remove_tree" => &[(0, Write)],
        "__fs_rename" => &[(0, Write), (1, Write)],
        "__fs_copy" => &[(0, Read), (1, Write)],
        _ => &[],
    }
}

/// What a run may do. `None` for an effect means the whole effect; `Some(list)` means
/// only those paths, hosts or keys. `File.read:` and `File.write:` grants are kept
/// apart, in `narrow`; with only those, `File` is in `effects` with an empty list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grants {
    effects: BTreeMap<String, Option<Vec<String>>>,
    narrow: Vec<(Access, String)>,
}

/// A grant that cannot be read: E444.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantError {
    pub name: String,
    pub msg: String,
    pub fix: Option<String>,
}

impl GrantError {
    pub fn to_diag(&self) -> Diag {
        let mut d = Diag::error("E444", self.msg.clone(), 0);
        if let Some(f) = &self.fix {
            d = d.with_fix(f.clone());
        }
        d
    }
}

impl Grants {
    /// Reads `--allow` values: effects separated by commas, each optionally narrowed
    /// with `:`, as in `Io,File:./data,Env:PORT`. Several values add up.
    pub fn parse<'a>(specs: impl IntoIterator<Item = &'a str>) -> Result<Grants, GrantError> {
        let mut g = Grants::default();
        for spec in specs {
            for item in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let (name, scope) = match item.split_once(':') {
                    Some((n, s)) => (n.trim(), Some(s.trim())),
                    None => (item, None),
                };
                // `File.read:PATH` and `File.write:PATH` (RFC 0011, 3.3): a path is required.
                let access = match name {
                    "File.read" => Some(Access::Read),
                    "File.write" => Some(Access::Write),
                    _ => None,
                };
                if let Some(acc) = access {
                    match scope {
                        Some(s) if !s.is_empty() => {
                            // With the whole of `File` already granted, this adds nothing.
                            g.effects.entry("File".to_string()).or_insert(Some(vec![]));
                            g.narrow.push((acc, s.to_string()));
                        }
                        _ => {
                            return Err(GrantError {
                                name: item.to_string(),
                                msg: format!(
                                    "the sandbox policy has an unknown key or effect `{item}`"
                                ),
                                fix: Some(format!(
                                    "name a path after `{name}:`, as in `{name}:./data`; to grant every path, write `{name}:/`"
                                )),
                            });
                        }
                    }
                    continue;
                }
                if !builtins::EFFECTS.iter().any(|(e, _)| *e == name) {
                    // Effect names are short, so allow two edits (`Fiel` for `File`).
                    let fix = builtins::EFFECTS
                        .iter()
                        .map(|(e, _)| (levenshtein(&name.to_lowercase(), &e.to_lowercase()), *e))
                        .filter(|(d, _)| *d <= 2)
                        .min()
                        .map(|(_, s)| format!("did you mean `{s}`?"))
                        .or_else(|| Some(format!("the effects are {}", effect_list())));
                    return Err(GrantError {
                        name: name.to_string(),
                        msg: format!("the sandbox policy has an unknown key or effect `{name}`"),
                        fix,
                    });
                }
                match scope {
                    None => {
                        g.effects.insert(name.to_string(), None);
                    }
                    Some(s) => {
                        let Some((_, what)) = SCOPED.iter().find(|(e, _)| *e == name) else {
                            return Err(GrantError {
                                name: item.to_string(),
                                msg: format!(
                                    "the sandbox policy has an unknown key or effect `{item}`"
                                ),
                                fix: Some(format!(
                                    "`{name}` cannot be narrowed; only `File:path`, `File.read:path`, `File.write:path`, `Net:host` and `Env:key` can: write `{name}`"
                                )),
                            });
                        };
                        if s.is_empty() {
                            return Err(GrantError {
                                name: item.to_string(),
                                msg: format!(
                                    "the sandbox policy has an unknown key or effect `{item}`"
                                ),
                                fix: Some(format!(
                                    "name a {what} after the `:`, as in `{}`",
                                    example(name)
                                )),
                            });
                        }
                        match g.effects.entry(name.to_string()).or_insert(Some(vec![])) {
                            // The whole effect is already granted.
                            None => {}
                            Some(list) => list.push(s.to_string()),
                        }
                    }
                }
            }
        }
        Ok(g)
    }

    /// True if any part of `effect` is granted.
    pub fn has(&self, effect: &str) -> bool {
        self.effects.contains_key(effect)
    }

    /// The granted effects, as written in `--allow`, for messages.
    pub fn describe(&self) -> String {
        if self.effects.is_empty() {
            return "nothing".into();
        }
        let mut parts = vec![];
        for (e, scope) in &self.effects {
            match scope {
                None => parts.push(e.clone()),
                Some(list) => parts.extend(list.iter().map(|s| format!("{e}:{s}"))),
            }
            if e == "File" && scope.is_some() {
                parts.extend(
                    self.narrow
                        .iter()
                        .map(|(a, p)| format!("{}:{p}", a.grant())),
                );
            }
        }
        parts.join(",")
    }

    fn scope(&self, effect: &str) -> Option<&Option<Vec<String>>> {
        self.effects.get(effect)
    }

    /// True if `path` may be both read and written: `File` is granted whole, or the path
    /// is inside a granted directory. Paths are compared after resolving `.`, `..` and
    /// symbolic links, so `data/../secret` is not inside `data`.
    pub fn allows_path(&self, path: &str) -> bool {
        self.allows_file(path, Access::Read) && self.allows_file(path, Access::Write)
    }

    /// True if `path` may be read (or changed, for `Access::Write`): `File` is granted
    /// whole, or the path is inside a directory that `File:`, or the `File.read:` or
    /// `File.write:` of that access, grants. "Inside" is by whole components after
    /// resolving `.`, `..` and symbolic links: `File:/data` grants `/data` and
    /// `/data/x`, not `/database`, and a trailing `/` changes nothing.
    pub fn allows_file(&self, path: &str, access: Access) -> bool {
        match self.scope("File") {
            None => false,
            Some(None) => true,
            Some(Some(roots)) => {
                let p = resolve(Path::new(path));
                roots
                    .iter()
                    .chain(
                        self.narrow
                            .iter()
                            .filter(|(a, _)| *a == access)
                            .map(|(_, r)| r),
                    )
                    .any(|r| p.starts_with(resolve(Path::new(r))))
            }
        }
    }

    /// True if the run has `File.read:` or `File.write:` grants, so that messages about
    /// paths say whether the access was reading or writing.
    pub fn has_narrow_file(&self) -> bool {
        !self.narrow.is_empty() && self.scope("File") != Some(&None)
    }

    /// The `File` grants, for messages: the paths of `File:` as written, and with
    /// `File.read:` or `File.write:` grants, every grant in its full form.
    pub fn file_grants_shown(&self) -> String {
        if !self.has_narrow_file() {
            return self.scoped("File").join(", ");
        }
        let mut parts: Vec<String> = self
            .scoped("File")
            .iter()
            .map(|p| format!("File:{p}"))
            .collect();
        parts.extend(
            self.narrow
                .iter()
                .map(|(a, p)| format!("{}:{p}", a.grant())),
        );
        parts.join(", ")
    }

    /// The grant a fix suggests for `real` and `access`: `File:real`, or with narrow
    /// grants in the run, `File.read:real` or `File.write:real`.
    pub fn file_fix(&self, real: &str, access: Access) -> String {
        if self.has_narrow_file() {
            format!("{}:{real}", access.grant())
        } else {
            format!("File:{real}")
        }
    }

    /// True if the environment variable `key` may be read.
    pub fn allows_env(&self, key: &str) -> bool {
        match self.scope("Env") {
            None => false,
            Some(None) => true,
            Some(Some(keys)) => keys.iter().any(|k| k == key),
        }
    }

    /// True if `host` may be reached: the granted host itself or one of its subdomains.
    /// (No built-in uses `Net` yet; this is here so the grant means one thing from the
    /// start.)
    pub fn allows_host(&self, host: &str) -> bool {
        match self.scope("Net") {
            None => false,
            Some(None) => true,
            Some(Some(hosts)) => {
                let host = host.to_ascii_lowercase();
                hosts.iter().any(|h| {
                    let h = h.to_ascii_lowercase();
                    host == h || host.ends_with(&format!(".{h}"))
                })
            }
        }
    }

    /// The granted paths, hosts or keys of `effect`, for messages.
    pub fn scoped(&self, effect: &str) -> Vec<String> {
        match self.scope(effect) {
            Some(Some(list)) => list.clone(),
            _ => vec![],
        }
    }
}

fn effect_list() -> String {
    builtins::EFFECTS
        .iter()
        .map(|(e, _)| format!("`{e}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn example(effect: &str) -> &'static str {
    match effect {
        "File" => "File:./data",
        "Net" => "Net:example.com",
        _ => "Env:PORT",
    }
}

/// Where a path really points, for messages: `.`, `..` and symbolic links resolved, shown
/// relative to the current directory when it is inside it. A fix must never suggest
/// granting a path spelled with `..`, since that would grant whatever it leads to.
pub fn real_location(path: &str) -> String {
    let real = resolve(Path::new(path));
    let cwd = std::env::current_dir()
        .ok()
        .and_then(|d| std::fs::canonicalize(d).ok());
    match cwd.as_ref().and_then(|c| real.strip_prefix(c).ok()) {
        Some(rel) if rel.as_os_str().is_empty() => ".".to_string(),
        Some(rel) => rel.display().to_string(),
        None => real.display().to_string(),
    }
}

/// The path as written, plus where it really leads when that differs.
pub fn describe_path(path: &str) -> (String, String) {
    let real = real_location(path);
    let shown = if real == path.trim_start_matches("./") {
        format!("`{path}`")
    } else {
        format!("`{path}` (which leads to `{real}`)")
    };
    (shown, real)
}

/// An absolute path with `.` and `..` resolved, and symbolic links resolved for the
/// part of the path that exists. A link whose target does not exist yet is resolved
/// too: writing through it would create the target, so the target is what a grant must
/// cover (a broken link inside a granted directory cannot lead a write out of it).
pub fn resolve(path: &Path) -> PathBuf {
    resolve_at(path, 0)
}

/// The most broken links `resolve` follows in one path, as the kernel's limit on links.
const MAX_LINKS: usize = 40;

fn resolve_at(path: &Path, links: usize) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    // Resolve the way the operating system does: a `..` applies to the real
    // location of what precedes it, so symbolic links before a `..` are followed
    // first. Removing `..` as text first would let `link/../x` escape a grant
    // when `link` points outside it (erratum E39).
    let mut clean = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if let Ok(real) = std::fs::canonicalize(&clean) {
                    clean = real;
                }
                clean.pop();
            }
            other => clean.push(other.as_os_str()),
        }
    }
    // Resolve links in the longest part that exists, then add the rest back.
    let mut existing = clean.clone();
    let mut rest = vec![];
    loop {
        if let Ok(real) = std::fs::canonicalize(&existing) {
            let mut out = real;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return out;
        }
        // A broken link: what it names, with the rest of the path after it.
        if links < MAX_LINKS
            && std::fs::symlink_metadata(&existing).is_ok_and(|m| m.file_type().is_symlink())
            && let Ok(target) = std::fs::read_link(&existing)
        {
            let mut next = match existing.parent() {
                Some(parent) if target.is_relative() => parent.join(target),
                _ => target,
            };
            for part in rest.iter().rev() {
                next.push(part);
            }
            return resolve_at(&next, links + 1);
        }
        match (
            existing.file_name().map(|s| s.to_os_string()),
            existing.parent(),
        ) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                existing = parent.to_path_buf();
            }
            _ => return clean,
        }
    }
}

// ---------- what a program needs ----------

/// One step of a call path: the function or built-in called, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hop {
    pub name: String,
    pub at: Span,
}

/// An effect a root (`main` or a test) needs, with the call path to its first use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    pub effect: String,
    /// From the root to the built-in that uses the effect. The first hop is the root.
    pub path: Vec<Hop>,
}

/// What `main` and each test need.
#[derive(Debug, Default)]
pub struct Capabilities {
    /// `None` when the program has no `main`.
    pub main: Option<Vec<Need>>,
    pub tests: Vec<(String, Vec<Need>)>,
    /// Each test as messages name it (`TestDecl::label`), in the order of `tests`.
    pub test_labels: Vec<String>,
    /// How `main` uses `File`: reading, writing or both, so that `drics capabilities`
    /// can name the narrowest grant (`File.read:`, RFC 0011, 3.3). Empty without `File`.
    pub main_file: Vec<Access>,
    /// The same for each test, in the order of `tests`.
    pub tests_file: Vec<Vec<Access>>,
}

/// The uses in one body: built-ins with an effect, and references to user functions.
#[derive(Default)]
struct Body {
    builtin: Vec<(String, &'static str, Span)>,
    calls: Vec<(String, Span)>,
}

fn scan_block(b: &Block, fns: &HashMap<&str, &FnDecl>, out: &mut Body) {
    for s in b {
        scan_stmt(s, fns, out);
    }
}

fn scan_stmt(s: &Stmt, fns: &HashMap<&str, &FnDecl>, out: &mut Body) {
    match s {
        Stmt::LetPat { value, .. } | Stmt::Let { value, .. } => scan_expr(value, fns, out),
        Stmt::Assign { target, value, .. } => {
            scan_expr(target, fns, out);
            scan_expr(value, fns, out);
        }
        Stmt::Return { value, .. } => {
            if let Some(v) = value {
                scan_expr(v, fns, out);
            }
        }
        Stmt::While { cond, body } => {
            scan_expr(cond, fns, out);
            scan_block(body, fns, out);
        }
        Stmt::For { iter, body, .. } => {
            scan_expr(iter, fns, out);
            scan_block(body, fns, out);
        }
        Stmt::Expect { expr, .. } => scan_expr(expr, fns, out),
        Stmt::Break { .. } | Stmt::Continue { .. } => {}
        Stmt::Expr(e) | Stmt::Discard(e) => scan_expr(e, fns, out),
    }
}

fn reference(name: &str, at: Span, fns: &HashMap<&str, &FnDecl>, out: &mut Body) {
    if fns.contains_key(name) {
        out.calls.push((name.to_string(), at));
    } else if let Some(eff) = builtins::function(name).and_then(|b| b.effect) {
        out.builtin.push((name.to_string(), eff, at));
    }
}

fn scan_expr(e: &Expr, fns: &HashMap<&str, &FnDecl>, out: &mut Body) {
    match &e.kind {
        ExprKind::Unit
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Hole(_) => {}
        // A user function or an effectful built-in named as a value may be called later.
        ExprKind::Var(name) => reference(name, e.at, fns, out),
        ExprKind::Str(pieces) => {
            for p in pieces {
                if let StrPiece::Expr(x) = p {
                    scan_expr(x, fns, out);
                }
            }
        }
        ExprKind::Tuple(xs) | ExprKind::List(xs) => {
            for x in xs {
                scan_expr(x, fns, out);
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, x, _) in fields {
                scan_expr(x, fns, out);
            }
        }
        ExprKind::Call { name, args } => {
            reference(name, e.at, fns, out);
            for a in args {
                scan_expr(a, fns, out);
            }
        }
        ExprKind::Method { recv, args, .. } => {
            scan_expr(recv, fns, out);
            for a in args {
                scan_expr(a, fns, out);
            }
        }
        ExprKind::Field { recv, .. } => scan_expr(recv, fns, out),
        ExprKind::Index { recv, index } => {
            scan_expr(recv, fns, out);
            scan_expr(index, fns, out);
        }
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => scan_expr(expr, fns, out),
        ExprKind::Binary { left, right, .. } => {
            scan_expr(left, fns, out);
            scan_expr(right, fns, out);
        }
        ExprKind::If { cond, then, els } => {
            scan_expr(cond, fns, out);
            scan_block(then, fns, out);
            if let Some(b) = els {
                scan_block(b, fns, out);
            }
        }
        ExprKind::Match { scrut, arms } => {
            scan_expr(scrut, fns, out);
            for a in arms {
                scan_expr(&a.body, fns, out);
            }
        }
        ExprKind::Block(b) => scan_block(b, fns, out),
        // A function literal's body runs where the value is called, which is code that
        // this root reaches, so its uses count here.
        ExprKind::Lambda(l) => scan_block(&l.body, fns, out),
        ExprKind::Apply { callee, args } => {
            scan_expr(callee, fns, out);
            for a in args {
                scan_expr(a, fns, out);
            }
        }
    }
}

struct Graph<'p> {
    fns: HashMap<&'p str, &'p FnDecl>,
    bodies: HashMap<&'p str, Body>,
}

impl<'p> Graph<'p> {
    fn new(prog: &'p Program) -> Self {
        let fns: HashMap<&str, &FnDecl> = prog.fns.iter().map(|f| (f.name.as_str(), f)).collect();
        let mut bodies = HashMap::new();
        for f in &prog.fns {
            let mut b = Body::default();
            for c in f.requires.iter().chain(&f.ensures) {
                scan_expr(&c.expr, &fns, &mut b);
            }
            scan_block(&f.body, &fns, &mut b);
            bodies.insert(f.name.as_str(), b);
        }
        Graph { fns, bodies }
    }

    /// How the code reachable from `root` uses `File`: the accesses of every `File`
    /// built-in it can call (`file_access`), in order, each once.
    fn file_modes(&self, root: &Body) -> Vec<Access> {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut queue: Vec<&str> = vec![];
        let mut modes: BTreeSet<Access> = BTreeSet::new();
        let visit = |b: &Body, queue: &mut Vec<&'p str>, modes: &mut BTreeSet<Access>| {
            for (name, eff, _) in &b.builtin {
                if *eff == "File" {
                    modes.extend(file_access(name).iter().map(|(_, a)| *a));
                    if name == "__fs_temp_dir" {
                        modes.insert(Access::Write);
                    }
                }
            }
            for (name, _) in &b.calls {
                if let Some((k, _)) = self.fns.get_key_value(name.as_str()) {
                    queue.push(k);
                }
            }
        };
        visit(root, &mut queue, &mut modes);
        while let Some(f) = queue.pop() {
            if seen.insert(f) {
                visit(&self.bodies[f], &mut queue, &mut modes);
            }
        }
        modes.into_iter().collect()
    }

    /// The effects a root needs, each with the shortest call path to a use. `declared`
    /// is the root's checked `uses`: effects outside it cannot happen (effect safety),
    /// so they are left out even if a function literal that is never called mentions one.
    fn needs(&self, root_name: &str, root_at: Span, root: &Body, declared: &[String]) -> Vec<Need> {
        // Shortest path from the root to every reachable function (breadth first).
        let mut prev: HashMap<&str, (Option<&str>, Span)> = HashMap::new();
        let mut queue: VecDeque<&str> = VecDeque::new();
        for (name, at) in &root.calls {
            if let Some((k, _)) = self.fns.get_key_value(name.as_str())
                && !prev.contains_key(k)
            {
                prev.insert(k, (None, *at));
                queue.push_back(k);
            }
        }
        let mut order = vec![];
        while let Some(f) = queue.pop_front() {
            order.push(f);
            for (name, at) in &self.bodies[f].calls {
                if let Some((k, _)) = self.fns.get_key_value(name.as_str())
                    && !prev.contains_key(k)
                {
                    prev.insert(k, (Some(f), *at));
                    queue.push_back(k);
                }
            }
        }
        let path_to = |f: &str| -> Vec<Hop> {
            let mut hops = vec![];
            let mut cur = Some(f);
            while let Some(c) = cur {
                let (p, at) = prev[c];
                hops.push(Hop {
                    name: c.to_string(),
                    at,
                });
                cur = p;
            }
            hops.reverse();
            hops
        };
        let mut found: BTreeMap<String, Vec<Hop>> = BTreeMap::new();
        let mut add = |eff: &str, path: Vec<Hop>| {
            if !declared.iter().any(|d| d == eff) {
                return;
            }
            let better = match found.get(eff) {
                None => true,
                Some(p) => path.len() < p.len(),
            };
            if better {
                found.insert(eff.to_string(), path);
            }
        };
        let head = Hop {
            name: root_name.to_string(),
            at: root_at,
        };
        for (b, eff, at) in &root.builtin {
            add(
                eff,
                vec![
                    head.clone(),
                    Hop {
                        name: b.clone(),
                        at: *at,
                    },
                ],
            );
        }
        for f in &order {
            for (b, eff, at) in &self.bodies[f].builtin {
                let mut p = vec![head.clone()];
                p.extend(path_to(f));
                p.push(Hop {
                    name: b.clone(),
                    at: *at,
                });
                add(eff, p);
            }
        }
        found
            .into_iter()
            .map(|(effect, path)| Need { effect, path })
            .collect()
    }
}

/// What `main` and each test of a checked program need.
pub fn capabilities(prog: &Program) -> Capabilities {
    let g = Graph::new(prog);
    let main_decl = prog.fns.iter().find(|f| f.name == "main");
    let main = main_decl.map(|m| {
        let declared: Vec<String> = m.uses.iter().map(|(u, _)| u.clone()).collect();
        library_paths(g.needs("main", m.at, &g.bodies["main"], &declared))
    });
    let main_file = match main_decl {
        Some(m) if m.uses.iter().any(|(u, _)| u == "File") => g.file_modes(&g.bodies["main"]),
        _ => vec![],
    };
    let mut tests_file = vec![];
    let tests = prog
        .tests
        .iter()
        .map(|t| {
            let mut b = Body::default();
            scan_block(&t.body, &g.fns, &mut b);
            let declared: Vec<String> = t.uses.iter().map(|(u, _)| u.clone()).collect();
            tests_file.push(if declared.iter().any(|u| u == "File") {
                g.file_modes(&b)
            } else {
                vec![]
            });
            (
                t.name.clone(),
                library_paths(g.needs(&t.label(), t.at, &b, &declared)),
            )
        })
        .collect();
    let test_labels = prog.tests.iter().map(|t| t.label()).collect();
    Capabilities {
        main,
        tests,
        test_labels,
        main_file,
        tests_file,
    }
}

/// A call path that enters the standard library ends at the standard function the
/// program called, named as the program names it: `main → fs.list (line 4)`, not
/// `main → std.fs.list (line 4) → __fs_list (line 59)`.
fn library_paths(needs: Vec<Need>) -> Vec<Need> {
    needs
        .into_iter()
        .map(|mut n| {
            if let Some(k) = n
                .path
                .iter()
                .skip(1)
                .position(|h| h.name.starts_with("std."))
            {
                n.path.truncate(k + 2);
                let last = n.path.last_mut().unwrap();
                last.name = last.name["std.".len()..].to_string();
            }
            n
        })
        .collect()
}

/// The effects that function `name` needs, each with the shortest call path to a
/// use, from `name` (RFC 0009: E610's note). None if there is no such function.
pub fn needs_of(prog: &Program, name: &str) -> Option<Vec<Need>> {
    let g = Graph::new(prog);
    let f = g.fns.get(name)?;
    let declared: Vec<String> = f.uses.iter().map(|(u, _)| u.clone()).collect();
    Some(g.needs(name, f.at, &g.bodies[name], &declared))
}

/// A call path as text: `main → load (line 5) → read_file (line 9)`.
pub fn show_path(path: &[Hop], line: impl Fn(Span) -> usize) -> String {
    path.iter()
        .enumerate()
        .map(|(i, h)| {
            if i == 0 {
                h.name.clone()
            } else {
                format!("{} (line {})", h.name, line(h.at))
            }
        })
        .collect::<Vec<_>>()
        .join(" → ")
}

/// Which roots a sandboxed command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Roots {
    Main,
    Tests,
}

/// The static layer: every effect the roots need must be granted (E440), and literal
/// paths given to `read_file`, `write_file` and the functions of `std.fs` must be inside
/// the granted `File` paths for that access (E442).
pub fn check(
    prog: &Program,
    grants: &Grants,
    roots: Roots,
    line: impl Fn(Span) -> usize,
) -> Vec<Diag> {
    let caps = capabilities(prog);
    let mut list: Vec<Vec<Need>> = vec![];
    match roots {
        Roots::Main => list.extend(caps.main),
        Roots::Tests => list.extend(caps.tests.into_iter().map(|(_, n)| n)),
    }
    let mut diags = vec![];
    let mut seen = BTreeSet::new();
    for needs in &list {
        for n in needs {
            if grants.has(&n.effect) {
                continue;
            }
            let root = &n.path[0].name;
            if !seen.insert((root.clone(), n.effect.clone())) {
                continue;
            }
            let site = n.path.get(1).map(|h| h.at).unwrap_or(n.path[0].at);
            let last = n.path.last().unwrap();
            let mut with = grants.describe();
            with = if with == "nothing" {
                n.effect.clone()
            } else {
                format!("{with},{}", n.effect)
            };
            diags.push(
                Diag::error(
                    "E440",
                    format!(
                        "this program needs `{}`, which this run does not grant",
                        n.effect
                    ),
                    site,
                )
                .with_note(format!(
                    "`{}` is used by: {}",
                    n.effect,
                    show_path(&n.path, &line)
                ))
                .with_note(format!("granted: {}", grants.describe()))
                .with_fix(format!(
                    "re-run with `--allow {with}`, or remove the call to `{}` at line {}",
                    last.name,
                    line(last.at)
                )),
            );
        }
    }
    if !diags.is_empty() {
        return diags;
    }
    // Literal paths, in the roots and the functions they reach.
    if !grants.scoped("File").is_empty() || grants.has_narrow_file() {
        let g = Graph::new(prog);
        let mut lits = vec![];
        let mut queue: Vec<&str> = vec![];
        let mut root_bodies: Vec<&Block> = vec![];
        match roots {
            Roots::Main => queue.extend(
                prog.fns
                    .iter()
                    .filter(|f| f.name == "main")
                    .map(|f| f.name.as_str()),
            ),
            Roots::Tests => root_bodies.extend(prog.tests.iter().map(|t| &t.body)),
        }
        for b in &root_bodies {
            literal_paths(b, &g.fns, &mut lits);
            let mut body = Body::default();
            scan_block(b, &g.fns, &mut body);
            queue.extend(
                body.calls
                    .iter()
                    .filter_map(|(n, _)| g.fns.get_key_value(n.as_str()).map(|(k, _)| *k)),
            );
        }
        let mut reached: BTreeSet<&str> = BTreeSet::new();
        while let Some(f) = queue.pop() {
            if !reached.insert(f) {
                continue;
            }
            literal_paths(&g.fns[f].body, &g.fns, &mut lits);
            queue.extend(
                g.bodies[f]
                    .calls
                    .iter()
                    .filter_map(|(n, _)| g.fns.get_key_value(n.as_str()).map(|(k, _)| *k)),
            );
        }
        lits.sort_by_key(|(_, at, _, _)| *at);
        for (path, at, builtin, access) in lits {
            if !grants.allows_file(&path, access) {
                let (shown, real) = describe_path(&path);
                let mode = if grants.has_narrow_file() {
                    format!(" ({})", access.verb())
                } else {
                    String::new()
                };
                diags.push(
                    Diag::error(
                        "E442",
                        format!(
                            "the path {shown} at line {} is outside the granted `File` paths `{}`{mode}",
                            line(at),
                            grants.file_grants_shown()
                        ),
                        at,
                    )
                    .with_note(format!("`{builtin}` would be denied at run time (R015)"))
                    .with_fix(format!(
                        "change the path, or grant it with `--allow {}`",
                        grants.file_fix(&real, access)
                    )),
                );
            }
        }
    }
    diags
}

/// The first place where code of the program itself (not of the standard library)
/// calls a function that changes files: `write_file`, or a function of `std.fs` with a
/// path it writes (`fs.write_bytes`, `fs.remove`, ...), called or named as a value. For
/// `drics mcp`'s read-only rule (E447); the sandbox refuses the change anyway.
pub fn first_change(prog: &Program) -> Option<(String, Span)> {
    fn changes(name: &str) -> Option<String> {
        let inner = match name.strip_prefix("std.fs.") {
            Some(f) => format!("__fs_{f}"),
            None if builtins::function(name).is_some_and(|b| b.effect == Some("File")) => {
                name.to_string()
            }
            None => return None,
        };
        let writes = file_access(&inner).iter().any(|(_, a)| *a == Access::Write)
            || inner == "__fs_temp_dir";
        writes.then(|| builtins::public_name(&inner))
    }
    let mut found: Vec<(String, Span)> = vec![];
    let mut visit = |e: &Expr| {
        let name = match &e.kind {
            ExprKind::Call { name, .. } | ExprKind::Var(name) => name,
            _ => return,
        };
        if let Some(n) = changes(name) {
            found.push((n, e.at));
        }
    };
    fn walk(e: &Expr, f: &mut dyn FnMut(&Expr)) {
        f(e);
        walk_children(e, &mut |c| walk(c, f));
    }
    for f in prog.fns.iter().filter(|f| !f.name.starts_with("std.")) {
        for_each_expr(&f.body, &mut |e| walk(e, &mut visit));
    }
    for t in &prog.tests {
        for_each_expr(&t.body, &mut |e| walk(e, &mut visit));
    }
    found.into_iter().min_by_key(|(_, at)| *at)
}

/// A literal path, where it is, the function it is given to, and how that function uses it.
type Literal = (String, Span, String, Access);

/// `read_file("a.txt")`, `write_file("a.txt", ...)` and `fs.list("data")` (any function of
/// `std.fs`) with a plain string literal for a path. A user function of the same name
/// shadows the built-in, so its calls are skipped.
fn literal_paths(b: &Block, fns: &HashMap<&str, &FnDecl>, out: &mut Vec<Literal>) {
    fn expr(e: &Expr, fns: &HashMap<&str, &FnDecl>, out: &mut Vec<Literal>) {
        if let ExprKind::Call { name, args } = &e.kind {
            let target = if let Some(f) = name.strip_prefix("std.fs.") {
                Some((format!("fs.{f}"), format!("__fs_{f}")))
            } else if !fns.contains_key(name.as_str())
                && builtins::function(name).is_some_and(|b| b.effect == Some("File"))
            {
                Some((name.clone(), name.clone()))
            } else {
                None
            };
            if let Some((shown, inner)) = target {
                for (k, access) in file_access(&inner) {
                    if let Some(arg) = args.get(*k)
                        && let ExprKind::Str(pieces) = &arg.kind
                        && let [StrPiece::Lit(p)] = pieces.as_slice()
                    {
                        out.push((p.clone(), arg.at, shown.clone(), *access));
                    }
                }
            }
        }
        walk_children(e, &mut |c| expr(c, fns, out));
    }
    for_each_expr(b, &mut |e| expr(e, fns, out));
}

fn for_each_expr<'e>(b: &'e Block, f: &mut dyn FnMut(&'e Expr)) {
    for s in b {
        match s {
            Stmt::LetPat { value, .. } | Stmt::Let { value, .. } => f(value),
            Stmt::Assign { target, value, .. } => {
                f(target);
                f(value);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    f(v);
                }
            }
            Stmt::While { cond, body } => {
                f(cond);
                for_each_expr(body, f);
            }
            Stmt::For { iter, body, .. } => {
                f(iter);
                for_each_expr(body, f);
            }
            Stmt::Expect { expr, .. } => f(expr),
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Expr(e) | Stmt::Discard(e) => f(e),
        }
    }
}

/// Calls `f` on each direct sub-expression of `e`, including those in blocks.
pub fn walk_children<'e>(e: &'e Expr, f: &mut dyn FnMut(&'e Expr)) {
    match &e.kind {
        ExprKind::Unit
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Var(_)
        | ExprKind::Hole(_) => {}
        ExprKind::Str(pieces) => {
            for p in pieces {
                if let StrPiece::Expr(x) = p {
                    f(x);
                }
            }
        }
        ExprKind::Tuple(xs) | ExprKind::List(xs) => xs.iter().for_each(&mut *f),
        ExprKind::StructLit { fields, .. } => fields.iter().for_each(|(_, x, _)| f(x)),
        ExprKind::Call { args, .. } => args.iter().for_each(&mut *f),
        ExprKind::Method { recv, args, .. } => {
            f(recv);
            args.iter().for_each(&mut *f);
        }
        ExprKind::Field { recv, .. } => f(recv),
        ExprKind::Index { recv, index } => {
            f(recv);
            f(index);
        }
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => f(expr),
        ExprKind::Binary { left, right, .. } => {
            f(left);
            f(right);
        }
        ExprKind::If { cond, then, els } => {
            f(cond);
            for_each_expr(then, f);
            if let Some(b) = els {
                for_each_expr(b, f);
            }
        }
        ExprKind::Match { scrut, arms } => {
            f(scrut);
            arms.iter().for_each(|a| f(&a.body));
        }
        ExprKind::Block(b) => for_each_expr(b, f),
        ExprKind::Lambda(l) => for_each_expr(&l.body, f),
        ExprKind::Apply { callee, args } => {
            f(callee);
            args.iter().for_each(&mut *f);
        }
    }
}
