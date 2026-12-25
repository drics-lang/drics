//! Modules, imports and effect budgets (RFC 0009).
//!
//! One file is one module. `load` starts at the entry file, finds the program's root
//! (the nearest directory with a `drics.toml`, or the entry's directory), reads every
//! module the entry imports, directly or not, once each, and refuses a cycle (E603).
//! Then it resolves every qualified name (`cart.total`, `cart.Item`, `catalog.Missing`)
//! and checks privacy (E601, E602, E607), and builds **one** program in which every
//! top-level name `x` of a module `m` other than the entry is renamed `m.x`: a name
//! with a dot, which no identifier can be, so nothing clashes. The existing checker,
//! interpreter, `--prove`, `--props`, `fix` and holes work on that program unchanged
//! (RFC 0009, Section 14, step 4).
//!
//! All files share one offset space (`diag::SourceFile::multi`): the entry starts at
//! 0, so a program of one file gives exactly the offsets, and the output, of before.
//! A program of one file with no `import` and no `drics.toml` does not even come
//! here: it goes through `crate::frontend`, as before.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::ast::*;
use crate::builtins;
use crate::diag::{Diag, Edit, SourceFile, closest};
use crate::manifest::{Applied, Manifest};

/// Names reserved for standard-library modules (RFC 0009, [mod.builtins]; RFC 0003).
pub const STDLIB: &[&str] = &["http", "sql", "ui"];

/// The standard library (RFC 0011, 2.1 and 2.2): `import std.hex` loads the source of
/// `hex` here, embedded in the toolchain, before anything under the program's root.
pub const STD_MODULES: &[(&str, &str)] = &[
    ("base64", include_str!("std/base64.drc")),
    ("cli", include_str!("std/cli.drc")),
    ("crypto", include_str!("std/crypto.drc")),
    ("csv", include_str!("std/csv.drc")),
    ("fs", include_str!("std/fs.drc")),
    ("hash", include_str!("std/hash.drc")),
    ("hashmap", include_str!("std/hashmap.drc")),
    ("hex", include_str!("std/hex.drc")),
    ("http", include_str!("std/http.drc")),
    ("json", include_str!("std/json.drc")),
    ("path", include_str!("std/path.drc")),
    ("proc", include_str!("std/proc.drc")),
    ("random", include_str!("std/random.drc")),
    ("regex", include_str!("std/regex.drc")),
    ("tcp", include_str!("std/tcp.drc")),
    ("time", include_str!("std/time.drc")),
    ("url", include_str!("std/url.drc")),
];

/// The embedded source of the standard module `name` (`hex` for `std.hex`).
pub fn std_source(name: &str) -> Option<&'static str> {
    STD_MODULES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, s)| *s)
}

/// The standard modules as `import` names them: `std.hex`, for messages.
pub fn std_list() -> String {
    STD_MODULES
        .iter()
        .map(|(n, _)| format!("`std.{n}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A module name: a lowercase ASCII letter, then lowercase letters, digits and `_`,
/// and not a keyword.
pub fn is_module_name(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next().is_some_and(|c| c.is_ascii_lowercase())
        && cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !crate::lexer::is_keyword(s)
}

/// One module of a program.
#[derive(Debug)]
pub struct Module {
    /// The module path, such as `shop.cart`.
    pub path: String,
    /// The file name shown in messages: the entry as given, the others under the root.
    pub file: String,
    /// Its index in the program's `SourceFile`.
    pub index: usize,
    pub entry: bool,
    /// The module as parsed, with its own names; None if it did not parse.
    pub ast: Option<Program>,
    /// The modules it imports, by index in `Loaded::modules`.
    pub deps: Vec<usize>,
    /// The dependency package it belongs to, by index in `Loaded::packages`; None for a
    /// module of the program's own package or of the standard library.
    pub package: Option<usize>,
}

/// A dependency package (RFC 0012, A.1): a directory with its own `drics.toml`, imported
/// by its key. Its modules are `key` (its `lib.drc`) and `key.m` (its `m.drc`).
#[derive(Debug, Clone)]
pub struct Package {
    /// The name it is imported by, and the first segment of its modules' paths.
    pub key: String,
    /// Its directory, on disk and as shown: its `path`, or its copy under `vendor/`.
    pub root: PathBuf,
    pub shown: String,
    /// Its `path` from the program's root, as shown (`../text_utils`), even when it is
    /// read from `vendor/`: the lock's `source`.
    pub source: String,
    /// Its directory, canonical: the package's identity in this release.
    pub canon: PathBuf,
    /// Its `git` source, if it comes from one (read from the cache).
    pub git: Option<crate::manifest::Git>,
    pub manifest: Manifest,
    /// The package whose manifest names it; None for the program's own `drics.toml`.
    pub parent: Option<usize>,
    /// Its effective grant: what its parent grants it, within what the parent was granted
    /// (RFC 0012, [pkg.grant.transitive]).
    pub grant: Vec<String>,
    /// The line of the grant in the parent's manifest, if written.
    pub grant_line: Option<usize>,
}

/// A loaded program.
#[derive(Debug)]
pub struct Loaded {
    /// Every file of the program, the entry first, and `drics.toml` last if there is one.
    pub file: SourceFile,
    /// The program, with every module merged in, if every module parsed and resolved.
    pub prog: Option<Program>,
    pub diags: Vec<Diag>,
    /// The modules, in dependency order: each after the modules it imports, the entry
    /// last. Empty for a program of one file with no `drics.toml`.
    pub modules: Vec<Module>,
    pub manifest: Option<Manifest>,
    /// Where `drics.toml` is, as shown.
    pub manifest_file: Option<String>,
    /// The dependency packages, in the order they were first imported.
    pub packages: Vec<Package>,
    /// What `drics.lock` is and would be (RFC 0012, A.5); None without dependencies.
    pub lock: Option<crate::lock::Plan>,
}

impl Package {
    /// The lock's `source`: `path+../text_utils` or `git+URL#REV`.
    pub fn lock_source(&self) -> String {
        match &self.git {
            Some(g) => g.source(),
            None => format!("path+{}", self.source),
        }
    }
}

impl Loaded {
    /// True for a program of one file with no `drics.toml`: everything is as before
    /// modules.
    pub fn is_single(&self) -> bool {
        self.modules.is_empty()
    }

    /// The module whose file holds `offset`.
    pub fn module_at(&self, offset: usize) -> Option<&Module> {
        let i = self.file.file_index(offset);
        self.modules.iter().find(|m| m.index == i)
    }

    /// The budget of a module, if `drics.toml` gives one. A dependency's modules answer to
    /// their package's grant instead (E270).
    pub fn budget(&self, m: &Module) -> Option<Applied> {
        if m.package.is_some() {
            return None;
        }
        self.manifest.as_ref().and_then(|man| man.budget(&m.path))
    }
}

/// How `load` reads a module's file: from disk, or, for `drics fix`, from the texts
/// being fixed.
pub type Reader<'a> = &'a dyn Fn(&Path) -> std::io::Result<String>;

/// Loads, resolves and checks the program whose entry is `entry`. Fails only if the
/// entry itself cannot be read.
pub fn load(entry: &str) -> Result<Loaded, String> {
    load_with(entry, &|p: &Path| std::fs::read_to_string(p))
}

/// `load`, reading the files with `read`.
pub fn load_with(entry: &str, read: Reader) -> Result<Loaded, String> {
    load_opts(entry, read, true)
}

/// `load`, reading every dependency from its `path` even when `vendor/` exists: for
/// `drics vendor`, which writes `vendor/` from the sources.
pub fn load_sources(entry: &str) -> Result<Loaded, String> {
    load_opts(entry, &|p: &Path| std::fs::read_to_string(p), false)
}

fn load_opts(entry: &str, read: Reader, use_vendor: bool) -> Result<Loaded, String> {
    let entry_path = Path::new(entry);
    let text = read(entry_path).map_err(|e| format!("cannot read {entry}: {e}"))?;
    let dir = match entry_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let found = find_root(&dir);
    if found.is_none() {
        match crate::parser::parse_program(&text) {
            Ok(p) if p.imports.is_empty() => return Ok(single(entry, text)),
            // An `import` in the wrong place (E604) is a program of modules.
            Err(d) if d.code != "E604" => return Ok(single(entry, text)),
            _ => {}
        }
    }
    let (root, manifest_path) = match found {
        Some((r, m)) => (r, Some(m)),
        None => (dir.clone(), None),
    };
    let entry_rel = relative_to(entry_path, &root)
        .unwrap_or_else(|| PathBuf::from(entry_path.file_name().unwrap_or_default()));
    // The dependencies are needed while the imports are read, before the manifest has its
    // place among the files; its diagnostics come from the second reading, below.
    let root_deps = manifest_path
        .as_ref()
        .and_then(|mp| std::fs::read_to_string(mp).ok())
        .map(|t| crate::manifest::parse(&t, 0).0)
        .unwrap_or_default();
    // With `vendor/drics-vendor.lock`, dependencies are read only from `vendor/` (RFC
    // 0012, A.7 [pkg.vendor]).
    let mut early = vec![];
    let vendor = match crate::lock::read_vendor(&root).filter(|_| use_vendor) {
        None => None,
        Some(Ok(hashes)) => Some((root.join("vendor"), hashes)),
        Some(Err(why)) => {
            early.push(
                Diag::error(
                    "E275",
                    format!("vendor/drics-vendor.lock cannot be read: {why}"),
                    0,
                )
                .with_fix("run `drics vendor` again, or remove vendor/"),
            );
            None
        }
    };
    let mut st = State {
        root: root.clone(),
        root_manifest: root_deps,
        vendor,
        packages: vec![],
        has_manifest: manifest_path.is_some(),
        all: String::new(),
        files: vec![],
        mods: vec![],
        by_path: HashMap::new(),
        order: vec![],
        stack: vec![],
        diags: early,
        read,
        known: None,
    };
    let entry_mod = module_path_of(&entry_rel);
    let idx = st.add_module(entry_mod, entry.to_string(), text, true);
    if st.mods[idx].ast.is_some() {
        st.visit(idx);
    } else {
        st.order.push(idx);
    }
    // The manifest is a file of the program too, so its diagnostics have a place.
    let mut manifest = None;
    let mut manifest_file = None;
    if let Some(mp) = &manifest_path {
        let shown = show_under(&root, Path::new("drics.toml"));
        match std::fs::read_to_string(mp) {
            Ok(t) => {
                let base = st.add_file(shown.clone(), t.clone());
                let (m, ds) = crate::manifest::parse(&t, base);
                st.diags.extend(ds);
                // E613: a dependency key that is also a module or directory of the package.
                for d in &m.deps {
                    if root.join(&d.key).exists() || root.join(format!("{}.drc", d.key)).exists() {
                        st.diags.push(
                            Diag::error(
                                "E613",
                                format!("`{}` is both a dependency and a local module", d.key),
                                d.at,
                            )
                            .with_fix(format!(
                                "rename the local `{}` module or directory, so `import {}` has one meaning",
                                d.key, d.key
                            )),
                        );
                    }
                }
                manifest = Some(m);
                manifest_file = Some(shown);
            }
            Err(e) => st.diags.push(Diag::error(
                "E612",
                format!("drics.toml: cannot read {shown}: {e}"),
                0,
            )),
        }
    }
    let State {
        all,
        files,
        mods,
        order,
        diags,
        packages,
        ..
    } = st;
    // The modules in dependency order.
    let mut index_of = vec![0; mods.len()];
    for (k, i) in order.iter().enumerate() {
        index_of[*i] = k;
    }
    let mut slots: Vec<Option<Module>> = mods.into_iter().map(Some).collect();
    let mut modules: Vec<Module> = order.iter().map(|i| slots[*i].take().unwrap()).collect();
    for m in &mut modules {
        for d in &mut m.deps {
            *d = index_of[*d];
        }
    }
    let file = SourceFile::multi(files);
    debug_assert_eq!(file.text, all);
    let mut out = Loaded {
        file,
        prog: None,
        diags,
        modules,
        manifest,
        manifest_file,
        packages,
        lock: None,
    };
    if out.diags.iter().any(|d| d.is_error()) {
        return Ok(out);
    }
    resolve(&mut out, &root);
    Ok(out)
}

/// The `intrinsic fn` declarations of the standard library that do not agree with
/// `builtins::FUNCTIONS`, which is the trusted list (RFC 0011, 2.3): CI requires none.
pub fn intrinsic_mismatches() -> Vec<String> {
    let mut out = vec![];
    for (name, src) in STD_MODULES {
        let prog = match crate::parser::parse_std_at(src, 0, src.len()) {
            Ok(p) => p,
            Err(d) => {
                out.push(format!("std.{name}: {}", d.msg));
                continue;
            }
        };
        for f in &prog.intrinsics {
            let uses: Vec<&str> = f.uses.iter().map(|(u, _)| u.as_str()).collect();
            if let Some(d) = builtins::derived(&f.name) {
                if d.module != *name || d.arity != f.params.len() || !uses.is_empty() {
                    out.push(format!(
                        "std.{name}: `{}` is not the derived intrinsic of DERIVED",
                        f.name
                    ));
                }
                continue;
            }
            match builtins::function(&f.name) {
                None => out.push(format!("std.{name}: `{}` is not in FUNCTIONS", f.name)),
                Some(b)
                    if b.arity != f.params.len()
                        || b.effect.into_iter().collect::<Vec<_>>() != uses =>
                {
                    out.push(format!(
                        "std.{name}: `{}` has another arity or effect than in FUNCTIONS",
                        f.name
                    ))
                }
                Some(_) => {}
            }
        }
    }
    out
}

/// E600 for `import std.x` when the standard library has no module `x`.
fn missing_std(imp: &Import) -> Diag {
    let path = imp.dotted();
    let name = imp.path[1..].join(".");
    let mut d = Diag::error(
        "E600",
        format!("cannot find module `{path}`: the standard library has no module `{name}`"),
        imp.at,
    );
    if let Some(c) = closest(&name, STD_MODULES.iter().map(|(n, _)| *n)) {
        d = d.with_fix(format!("did you mean `import std.{c}`?"));
    }
    d.with_note(format!("the standard modules are {}", std_list()))
}

/// A program of one file with no `drics.toml`: exactly as before modules.
fn single(entry: &str, text: String) -> Loaded {
    let (prog, diags) = crate::frontend(&text);
    Loaded {
        file: SourceFile::new(entry, text),
        prog,
        diags,
        modules: vec![],
        manifest: None,
        manifest_file: None,
        packages: vec![],
        lock: None,
    }
}

/// The root of a program whose entry is in `dir`: the nearest directory, from `dir`
/// up, with a `drics.toml`, as shown, and the manifest's path. None if there is none.
pub(crate) fn find_root(dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let canon = dir.canonicalize().ok()?;
    for (k, anc) in canon.ancestors().enumerate() {
        let m = anc.join("drics.toml");
        if m.is_file() {
            // Show the root the way the entry was given, when the path allows it.
            let mut shown = dir.to_path_buf();
            let normal = dir
                .components()
                .filter(|c| matches!(c, Component::Normal(_)))
                .count();
            let plain = dir
                .components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
            if k == 0 {
                return Some((shown, m));
            }
            if plain && normal >= k {
                for _ in 0..k {
                    shown.pop();
                }
                if shown.as_os_str().is_empty() {
                    shown = PathBuf::from(".");
                }
                return Some((shown, m));
            }
            return Some((anc.to_path_buf(), m));
        }
    }
    None
}

/// `path` relative to `root`, comparing canonical paths.
fn relative_to(path: &Path, root: &Path) -> Option<PathBuf> {
    let p = path.canonicalize().ok()?;
    let r = root.canonicalize().ok()?;
    p.strip_prefix(&r).ok().map(|x| x.to_path_buf())
}

/// The module path of a file under the root: `a/b/c.drc` is `a.b.c`.
fn module_path_of(rel: &Path) -> String {
    let mut segs: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if let Some(last) = segs.last_mut()
        && let Some(stem) = last.strip_suffix(".drc")
    {
        *last = stem.to_string();
    }
    segs.join(".")
}

/// A file under the root, as shown in messages.
fn show_under(root: &Path, rel: &Path) -> String {
    if root == Path::new(".") {
        rel.to_string_lossy().into_owned()
    } else {
        root.join(rel).to_string_lossy().into_owned()
    }
}

/// The 1-based line of `offset` in the file that starts at `base` of `all`.
fn line_in(all: &str, base: usize, offset: usize) -> usize {
    all[base..offset.min(all.len())].matches('\n').count() + 1
}

struct State<'r> {
    root: PathBuf,
    /// The program's own manifest, read early for its `[dependencies]` and `[grants]`.
    root_manifest: Manifest,
    packages: Vec<Package>,
    /// `vendor/` and the hashes of `vendor/drics-vendor.lock`, when builds read from it.
    vendor: Option<(PathBuf, std::collections::BTreeMap<String, String>)>,
    has_manifest: bool,
    all: String,
    files: Vec<(String, String)>,
    mods: Vec<Module>,
    by_path: HashMap<String, usize>,
    order: Vec<usize>,
    stack: Vec<usize>,
    diags: Vec<Diag>,
    read: Reader<'r>,
    /// The module paths of every `.drc` file under the root, read when first needed.
    known: Option<Vec<String>>,
}

impl State<'_> {
    /// Adds a file to the offset space, as `SourceFile::multi` lays it out, and
    /// returns where it starts.
    fn add_file(&mut self, name: String, text: String) -> usize {
        if !self.all.is_empty() && !self.all.ends_with('\n') {
            self.all.push('\n');
        }
        let base = self.all.len();
        self.all.push_str(&text);
        self.files.push((name, text));
        base
    }

    fn add_module(&mut self, path: String, file: String, text: String, entry: bool) -> usize {
        let len = text.len();
        let std_lib = path.starts_with("std.");
        let base = self.add_file(file.clone(), text);
        let parsed = if std_lib {
            crate::parser::parse_std_at(&self.all, base, base + len)
        } else {
            crate::parser::parse_file_at(&self.all, base, base + len)
        };
        let ast = match parsed {
            Ok(mut p) => {
                // The derived intrinsics are private functions of their module, with no
                // body: the checker reads their signatures, `derive.rs` writes them.
                for f in &p.intrinsics {
                    if builtins::derived(&f.name).is_some() {
                        let mut g = f.clone();
                        g.intrinsic = true;
                        p.fns.push(g);
                    }
                }
                Some(p)
            }
            Err(d) => {
                self.diags.push(d);
                None
            }
        };
        self.mods.push(Module {
            path: path.clone(),
            file,
            index: self.files.len() - 1,
            entry,
            ast,
            deps: vec![],
            package: None,
        });
        let i = self.mods.len() - 1;
        self.by_path.insert(path, i);
        i
    }

    fn base_of(&self, i: usize) -> usize {
        let mut base = 0;
        for (k, (_, t)) in self.files.iter().enumerate() {
            if k == self.mods[i].index {
                return base;
            }
            base += t.len();
            if !t.ends_with('\n') {
                base += 1;
            }
        }
        base
    }

    fn known_modules(&mut self) -> &[String] {
        if self.known.is_none() {
            let mut out = vec![];
            scan(&self.root, &self.root, 0, &mut out);
            out.sort();
            self.known = Some(out);
        }
        self.known.as_deref().unwrap_or(&[])
    }

    /// The package `p` that `dep` of package `parent` names (None: the program's own
    /// manifest), loading its `drics.toml` the first time; or the diagnostic, at `at`.
    fn package_for(
        &mut self,
        parent: Option<usize>,
        dep: &crate::manifest::Dep,
        at: Span,
    ) -> Result<usize, Diag> {
        let (base, base_source, man_name) = match parent {
            None => (self.root.clone(), String::new(), "drics.toml".to_string()),
            Some(p) => (
                self.packages[p].root.clone(),
                format!("{}/", self.packages[p].source),
                format!("{}/drics.toml", self.packages[p].shown),
            ),
        };
        // A package from git has only its own files in the cache, so its dependencies
        // come from git too.
        if let Some(p) = parent
            && self.packages[p].git.is_some()
            && dep.git.is_none()
        {
            return Err(Diag::error(
                "E282",
                format!(
                    "`{}` comes from git, so its dependency `{}` must come from git too, not from a `path`",
                    self.packages[p].key, dep.key
                ),
                at,
            )
            .with_note(format!("{man_name}, line {}", dep.line))
            .with_fix("ask the package's authors to name the dependency by `git` and `rev`"));
        }
        let source = match &dep.git {
            Some(g) => g.source(),
            None => tidy(&format!("{base_source}{}", dep.path.trim_end_matches('/'))),
        };
        let mut vendored = None;
        let (dir, shown) = match (&self.vendor, &dep.git) {
            (None, Some(g)) => match crate::fetch::get(g) {
                Ok(d) => (d, format!("{}@{}", dep.key, &g.rev[..7])),
                Err(crate::fetch::Miss::Offline) => {
                    return Err(Diag::error(
                        "E280",
                        format!(
                            "`{}` ({} at {}) is not in the cache, and this command does not use the network",
                            dep.key, g.url, &g.rev[..7]
                        ),
                        at,
                    )
                    .with_note("`--offline`, `drics lsp` and `drics mcp` never fetch (RFC 0012, A.7)")
                    .with_fix("run `drics fetch FILE` with the network, or `drics vendor`"));
                }
                Err(crate::fetch::Miss::Failed(why)) => {
                    return Err(Diag::error(
                        "E600",
                        format!(
                            "cannot fetch the package `{}` from {} at {}: {why}",
                            dep.key,
                            g.url,
                            &g.rev[..7]
                        ),
                        at,
                    )
                    .with_note(format!("{man_name}, line {}", dep.line))
                    .with_fix("check the URL and the commit, and that `git` can reach it"));
                }
            },
            (None, None) => (base.join(&dep.path), source.clone()),
            (Some((vdir, hashes)), _) => {
                let prefix = format!("{}@", dep.key);
                let Some((id, hash)) = hashes.iter().find(|(k, _)| k.starts_with(&prefix)) else {
                    return Err(Diag::error(
                        "E280",
                        format!("`{}` is not in vendor/, which builds read dependencies from", dep.key),
                        at,
                    )
                    .with_note("vendor/drics-vendor.lock does not list it")
                    .with_fix("run `drics vendor` to copy it in, or remove vendor/ to read it from its `path`"));
                };
                vendored = Some((id.clone(), hash.clone()));
                (vdir.join(id), format!("vendor/{id}"))
            }
        };
        let not_found = |what: String| {
            Diag::error(
                "E600",
                format!("cannot find the package `{}`: {what}", dep.key),
                at,
            )
            .with_note(format!(
                "{man_name}, line {}, gives `{} = {{ path = \"{}\" }}`",
                dep.line, dep.key, dep.path
            ))
            .with_fix("fix the `path`, or put the package there")
        };
        let Ok(canon) = dir.canonicalize() else {
            return Err(not_found(format!("there is no directory `{shown}`")));
        };
        let (pgrant, pline) = {
            let man = match parent {
                None => &self.root_manifest,
                Some(p) => &self.packages[p].manifest,
            };
            match man.grant(&dep.key) {
                Some(g) => (g.effects.clone(), Some(g.line)),
                None => (vec![], None),
            }
        };
        // Within what the parent was granted.
        let grant: Vec<String> = match parent {
            None => pgrant,
            Some(p) => pgrant
                .into_iter()
                .filter(|e| self.packages[p].grant.contains(e))
                .collect(),
        };
        if let Some(q) = self.packages.iter().position(|k| k.canon == canon) {
            if self.packages[q].key != dep.key {
                return Err(Diag::error(
                    "E286",
                    format!(
                        "the package at `{shown}` is imported under two names, `{}` and `{}`",
                        self.packages[q].key, dep.key
                    ),
                    at,
                )
                .with_fix("use one name for it"));
            }
            // Reached on another path: it gets only what every path grants it.
            let g = &mut self.packages[q].grant;
            g.retain(|e| grant.contains(e));
            return Ok(q);
        }
        if let Some(k) = self.packages.iter().find(|k| k.key == dep.key) {
            return Err(Diag::error(
                "E612",
                format!(
                    "two different packages are imported as `{}`: `{}` and `{shown}`",
                    dep.key, k.shown
                ),
                at,
            )
            .with_note("one program has one package for each name")
            .with_fix("use the same directory for both, or rename one dependency"));
        }
        // A vendored package is checked against its hash every time it is read (RFC
        // 0012, A.7 [pkg.cache]).
        if let Some((id, hash)) = &vendored {
            let now =
                crate::drcpkg::files(&dir).map(|f| crate::drcpkg::hash(&crate::drcpkg::pack(&f)));
            if now.as_ref() != Ok(hash) {
                return Err(Diag::error(
                    "E275",
                    format!(
                        "`{id}`: vendor/{id} does not match its hash in vendor/drics-vendor.lock"
                    ),
                    at,
                )
                .with_note("something changed the copy after `drics vendor` wrote it")
                .with_fix("run `drics vendor` again from the sources, and review the difference"));
            }
        }
        let mp = dir.join("drics.toml");
        let Ok(text) = (self.read)(&mp) else {
            return Err(not_found(format!(
                "`{shown}` has no drics.toml, so it is not a package"
            )));
        };
        let man_shown = format!("{shown}/drics.toml");
        let mbase = self.add_file(man_shown, text.clone());
        let (man, ds) = crate::manifest::parse(&text, mbase);
        self.diags.extend(ds);
        if let Some(name) = &man.name
            && name != &dep.key
        {
            self.diags.push(
                Diag::error(
                    "E282",
                    format!(
                        "the package at `{shown}` is named `{name}`, not `{}`",
                        dep.key
                    ),
                    at,
                )
                .with_note("a dependency is imported by its package's name")
                .with_fix(match &dep.git {
                    Some(g) => format!(
                        "write `{name} = {{ git = \"{}\", rev = \"{}\" }}`, and import it as `{name}`",
                        g.url, g.rev
                    ),
                    None => format!(
                        "write `{name} = {{ path = \"{}\" }}`, and import it as `{name}`",
                        dep.path
                    ),
                }),
            );
        }
        self.packages.push(Package {
            key: dep.key.clone(),
            root: dir,
            shown,
            source,
            canon,
            git: dep.git.clone(),
            manifest: man,
            parent,
            grant,
            grant_line: pline,
        });
        Ok(self.packages.len() - 1)
    }

    /// The imports of module `i` with their paths as the program names them: a
    /// dependency's key loads that package; inside a package, a module of its own is
    /// `key.m`. Each with the file to read and its name as shown, and the package.
    fn place_imports(&mut self, i: usize) -> Vec<(Import, Option<Place>)> {
        let own = self.mods[i].package;
        let mut imports = self.mods[i]
            .ast
            .as_ref()
            .map(|p| p.imports.clone())
            .unwrap_or_default();
        let deps = match own {
            None => self.root_manifest.deps.clone(),
            Some(p) => self.packages[p].manifest.deps.clone(),
        };
        let mut out = vec![];
        for imp in imports.iter_mut() {
            let first = imp.path[0].clone();
            if first == "std" {
                out.push((imp.clone(), None));
                continue;
            }
            let rest: Vec<String> = imp.path[1..].to_vec();
            if let Some(dep) = deps.iter().find(|d| d.key == first) {
                let q = match self.package_for(own, dep, imp.at) {
                    Ok(q) => q,
                    Err(d) => {
                        self.diags.push(d);
                        continue;
                    }
                };
                let pk = &self.packages[q];
                let rel: PathBuf = if rest.is_empty() {
                    PathBuf::from("lib.drc")
                } else {
                    rest.iter().collect::<PathBuf>().with_extension("drc")
                };
                let shown = format!("{}/{}", pk.shown, rel.to_string_lossy().replace('\\', "/"));
                let disk = pk.root.join(&rel);
                let alias = imp.alias.clone().or_else(|| Some(imp.name().to_string()));
                let mut path = vec![pk.key.clone()];
                path.extend(rest);
                imp.path = path;
                imp.alias = alias.filter(|a| Some(a) != imp.path.last());
                out.push((imp.clone(), Some((disk, shown, Some(q)))));
            } else if let Some(p) = own {
                let pk = &self.packages[p];
                let rel: PathBuf = imp.path.iter().collect::<PathBuf>().with_extension("drc");
                let shown = format!("{}/{}", pk.shown, rel.to_string_lossy().replace('\\', "/"));
                let disk = pk.root.join(&rel);
                let alias = imp.alias.clone().or_else(|| Some(imp.name().to_string()));
                let mut path = vec![pk.key.clone()];
                path.extend(imp.path.iter().cloned());
                imp.path = path;
                imp.alias = alias.filter(|a| Some(a) != imp.path.last());
                out.push((imp.clone(), Some((disk, shown, Some(p)))));
            } else {
                out.push((imp.clone(), None));
            }
        }
        if let Some(ast) = self.mods[i].ast.as_mut() {
            ast.imports = imports;
        }
        out
    }

    /// Loads the imports of module `i`, depth first.
    fn visit(&mut self, i: usize) {
        self.stack.push(i);
        let mut imports = self.place_imports(i);
        imports.sort_by_key(|(imp, _)| imp.dotted());
        for (imp, place) in imports {
            let path = imp.dotted();
            if let Some(&j) = self.by_path.get(&path) {
                if let Some(pos) = self.stack.iter().position(|k| *k == j) {
                    self.cycle(i, j, pos, &imp);
                } else if !self.mods[i].deps.contains(&j) {
                    self.mods[i].deps.push(j);
                }
                continue;
            }
            if place.is_none()
                && let Some(d) = self.bad_import(&imp)
            {
                self.diags.push(d);
                continue;
            }
            let rel: PathBuf = imp.path.iter().collect::<PathBuf>().with_extension("drc");
            let package = place.as_ref().and_then(|(_, _, q)| *q);
            let (text, shown) = if let Some((disk, shown, _)) = &place {
                match (self.read)(disk) {
                    Ok(t) => (t, shown.clone()),
                    Err(_) => {
                        let pk = &self.packages[package.unwrap_or(0)];
                        let what = if imp.path.len() == 1 {
                            format!(
                                "the package `{}` has no `lib.drc`, which `import {}` loads",
                                pk.key, pk.key
                            )
                        } else {
                            format!("there is no file `{shown}`")
                        };
                        self.diags.push(
                            Diag::error(
                                "E600",
                                format!("cannot find module `{path}`: {what}"),
                                imp.at,
                            )
                            .with_fix("fix the import, or add the file to the package"),
                        );
                        continue;
                    }
                }
            } else if imp.path[0] == "std" {
                match imp
                    .path
                    .get(1)
                    .and_then(|n| std_source(n))
                    .filter(|_| imp.path.len() == 2)
                {
                    Some(t) => (t.to_string(), format!("<std>/{}.drc", imp.path[1])),
                    None => {
                        self.diags.push(missing_std(&imp));
                        continue;
                    }
                }
            } else {
                let disk = self.root.join(&rel);
                match (self.read)(&disk) {
                    Ok(t) => (t, show_under(&self.root, &rel)),
                    Err(_) => {
                        let d = self.missing(&imp, &rel);
                        self.diags.push(d);
                        continue;
                    }
                }
            };
            let j = self.add_module(path.clone(), shown, text, false);
            self.mods[j].package = package;
            self.mods[i].deps.push(j);
            let Some(ast) = &self.mods[j].ast else {
                self.order.push(j);
                continue;
            };
            if let Some(m) = ast.fns.iter().find(|f| f.name == "main") {
                let line = line_in(&self.all, self.base_of(j), m.at);
                self.diags.push(
                    Diag::error(
                        "E609",
                        format!("module `{path}` declares `main`, so it is a program and cannot be imported"),
                        imp.at,
                    )
                    .with_note(format!("`fn main` is at {} line {line}", self.mods[j].file))
                    .with_fix("move the code you need into a module without `main`, and import that module from both"),
                );
            }
            self.visit(j);
        }
        self.stack.pop();
        self.order.push(i);
    }

    /// E608 and E613: an import whose path cannot name a module of the program.
    fn bad_import(&mut self, imp: &Import) -> Option<Diag> {
        if let Some(seg) = imp.path.iter().find(|s| !is_module_name(s)) {
            let suggestion: String = seg
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() {
                        c.to_ascii_lowercase()
                    } else {
                        '_'
                    }
                })
                .collect();
            let suggestion = if suggestion.starts_with(|c: char| c.is_ascii_lowercase()) {
                if crate::lexer::is_keyword(&suggestion) {
                    format!("{suggestion}_")
                } else {
                    suggestion
                }
            } else {
                format!("m_{suggestion}")
            };
            return Some(
                Diag::error(
                    "E608",
                    format!("`{seg}.drc` is not a valid module name: names are lowercase letters, digits and `_`, and not a keyword"),
                    imp.at,
                )
                .with_fix(format!("rename it to `{suggestion}.drc`, and import it as `{suggestion}`")),
            );
        }
        let first = imp.path[0].as_str();
        if first == "std" && (self.root.join("std").exists() || self.root.join("std.drc").exists())
        {
            return Some(
                Diag::error(
                    "E613",
                    "`std` is both a local module and the standard library",
                    imp.at,
                )
                .with_note("`std` is the one top-level name the standard library reserves (RFC 0011)")
                .with_fix("rename the local `std` module or directory, so `import std.<name>` has one meaning"),
            );
        }
        if STDLIB.contains(&first) {
            let local =
                self.root.join(first).exists() || self.root.join(format!("{first}.drc")).exists();
            let mut d = Diag::error(
                "E613",
                if local {
                    format!("`{first}` is both a local module and a standard-library module")
                } else {
                    format!(
                        "`{first}` is a standard-library module, which this prototype does not have yet"
                    )
                },
                imp.at,
            );
            d = if local {
                d.with_fix(format!(
                    "rename the local module, such as `my_{first}`, so `import {first}` has one meaning"
                ))
            } else {
                d.with_note(
                    "the names http, sql and ui are reserved for the standard library (RFC 0003)",
                )
            };
            return Some(d);
        }
        None
    }

    /// E600, with the nearest module under the root.
    fn missing(&mut self, imp: &Import, rel: &Path) -> Diag {
        let path = imp.dotted();
        let root = self.root.to_string_lossy().into_owned();
        let has_manifest = self.has_manifest;
        let known: Vec<String> = self.known_modules().to_vec();
        let mut d = Diag::error(
            "E600",
            format!(
                "cannot find module `{path}`: there is no file `{}` under `{root}`",
                rel.to_string_lossy()
            ),
            imp.at,
        );
        // `import pricing.line_total`: an item, not a module.
        let item_of = imp.path.split_last().and_then(|(last, rest)| {
            let module = rest.join(".");
            known.contains(&module).then(|| (module, last.clone()))
        });
        let item = item_of.is_some();
        if let Some((module, item)) = item_of {
            d = d
                .with_note("an import names a module, never an item of one")
                .with_fix(format!(
                    "write `import {module}`, and use `{}.{item}`",
                    module.rsplit('.').next().unwrap_or(&module)
                ));
        } else if let Some(c) = closest(&path, known.iter().map(|s| s.as_str())) {
            d = d.with_fix(format!("did you mean `import {c}`?"));
        } else if !known.is_empty() {
            let list: Vec<String> = known.iter().take(8).map(|k| format!("`{k}`")).collect();
            d = d.with_note(format!(
                "the modules under the root are {}",
                list.join(", ")
            ));
        }
        if !has_manifest && !item {
            d = d.with_note(
                "with no drics.toml, the root is the entry file's directory; a drics.toml in a directory above makes that the root",
            );
        }
        d
    }

    /// E603: module `i` imports `j`, which is on the stack at `pos`.
    fn cycle(&mut self, i: usize, j: usize, pos: usize, imp: &Import) {
        let ring: Vec<usize> = self.stack[pos..].to_vec();
        let mut names: Vec<String> = ring.iter().map(|k| self.mods[*k].path.clone()).collect();
        names.push(self.mods[j].path.clone());
        let mut d = Diag::error(
            "E603",
            format!("these modules import each other: {}", names.join(" → ")),
            imp.at,
        );
        // The other edges of the ring, as notes.
        for w in ring.windows(2) {
            let (a, b) = (w[0], w[1]);
            let to = self.mods[b].path.clone();
            if let Some(ast) = &self.mods[a].ast
                && let Some(edge) = ast.imports.iter().find(|x| x.dotted() == to)
            {
                let line = line_in(&self.all, self.base_of(a), edge.at);
                d = d.with_note(format!("{} line {line} imports {to}", self.mods[a].file));
            }
        }
        // What module `i` uses from `j`: the items to move.
        let mut items = BTreeSet::new();
        if let Some(ast) = &self.mods[i].ast {
            uses_of(ast, imp.name(), &mut items);
        }
        let what = if items.is_empty() {
            "what both need".to_string()
        } else {
            let list: Vec<String> = items.iter().map(|x| format!("`{x}`")).collect();
            format!("what both need (here {})", list.join(", "))
        };
        d = d.with_fix(format!(
            "move {what} into a new module, such as `model`, and import it from both"
        ));
        self.diags.push(d);
    }
}

/// Where an import of a package's module is read: the file on disk, its name as shown,
/// and the package.
type Place = (PathBuf, String, Option<usize>);

/// A `/`-separated path as shown, with `x/..` and `.` segments taken out:
/// `../mid/../leaf` is `../leaf`.
fn tidy(path: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for seg in path.split('/') {
        match seg {
            "" | "." if !out.is_empty() => {}
            ".." if out.last().is_some_and(|l| *l != "..") => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    if out.is_empty() {
        ".".to_string()
    } else {
        out.join("/")
    }
}

/// The module paths of a package's own `.drc` files: those under `root`, a few levels
/// deep, outside `vendor/` and outside any directory with a `drics.toml` of its own (another
/// package), sorted.
pub fn package_modules(root: &Path) -> Vec<String> {
    let mut out = vec![];
    scan(root, root, 0, &mut out);
    out.retain(|m| {
        let segs: Vec<&str> = m.split('.').collect();
        (1..segs.len()).all(|i| !root.join(segs[..i].join("/")).join("drics.toml").is_file())
    });
    out.sort();
    out.dedup();
    out
}

/// The module paths of the `.drc` files under `dir`, a few levels deep.
fn scan(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') && name != "target" && !p.join("drics-vendor.lock").is_file()
            {
                scan(root, &p, depth + 1, out);
            }
        } else if p.extension().is_some_and(|x| x == "drc")
            && let Ok(rel) = p.strip_prefix(root)
        {
            let m = module_path_of(rel);
            if m.split('.').all(is_module_name) {
                out.push(m);
            }
        }
    }
}

/// The names that a module uses from the import bound to `alias`: `alias.x`.
fn uses_of(prog: &Program, alias: &str, out: &mut BTreeSet<String>) {
    let ty = |t: &TypeRef, out: &mut BTreeSet<String>| {
        fn go(t: &TypeRef, alias: &str, out: &mut BTreeSet<String>) {
            if let Some(rest) = t.name.strip_prefix(alias).and_then(|r| r.strip_prefix('.')) {
                out.insert(rest.to_string());
            }
            for a in &t.args {
                go(a, alias, out);
            }
        }
        go(t, alias, out)
    };
    for f in &prog.fns {
        for p in &f.params {
            ty(&p.ty, out);
        }
        if let Some(r) = &f.ret {
            ty(r, out);
        }
    }
    for t in &prog.types {
        for (_, ft) in &t.fields {
            ty(ft, out);
        }
    }
    for e in &prog.enums {
        for v in &e.variants {
            for ft in &v.fields {
                ty(ft, out);
            }
        }
    }
    let mut visit = |e: &Expr| match &e.kind {
        ExprKind::Method { recv, name, .. } | ExprKind::Field { recv, name, .. } => {
            if matches!(&recv.kind, ExprKind::Var(a) if a == alias) {
                out.insert(name.clone());
            }
        }
        ExprKind::StructLit { name, .. } => {
            if let Some(rest) = name.strip_prefix(alias).and_then(|r| r.strip_prefix('.')) {
                out.insert(rest.to_string());
            }
        }
        _ => {}
    };
    for f in &prog.fns {
        for c in f.requires.iter().chain(&f.ensures) {
            each_expr(&c.expr, &mut visit);
        }
        each_in_block(&f.body, &mut visit);
    }
    for t in &prog.tests {
        each_in_block(&t.body, &mut visit);
    }
}

fn each_in_block<'e>(b: &'e Block, f: &mut dyn FnMut(&'e Expr)) {
    for s in b {
        match s {
            Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => each_expr(value, f),
            Stmt::Assign { target, value, .. } => {
                each_expr(target, f);
                each_expr(value, f);
            }
            Stmt::Return { value: Some(v), .. } => each_expr(v, f),
            Stmt::While { cond, body } => {
                each_expr(cond, f);
                each_in_block(body, f);
            }
            Stmt::For { iter, body, .. } => {
                each_expr(iter, f);
                each_in_block(body, f);
            }
            Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => {
                each_expr(expr, f)
            }
            _ => {}
        }
    }
}

/// Every expression in `e`, outermost first.
fn each_expr<'e>(e: &'e Expr, f: &mut dyn FnMut(&'e Expr)) {
    f(e);
    match &e.kind {
        ExprKind::Block(b) => each_in_block(b, f),
        ExprKind::If { cond, then, els } => {
            each_expr(cond, f);
            each_in_block(then, f);
            if let Some(b) = els {
                each_in_block(b, f);
            }
        }
        ExprKind::Lambda(l) => each_in_block(&l.body, f),
        _ => crate::sandbox::walk_children(e, &mut |c| each_expr(c, f)),
    }
}

// ---------- resolution ----------

/// What a qualified name must be.
#[derive(Clone, Copy, PartialEq)]
enum Want {
    /// A type in a type: a record or an enum.
    Type,
    /// A record, in a record literal.
    Record,
    /// A variant, in a pattern.
    Variant,
    /// A function or a variant, in an expression.
    Value,
}

/// A module's top-level items, by their own names.
#[derive(Default)]
struct Table {
    /// name → (pub, offset)
    fns: HashMap<String, (bool, Span)>,
    records: HashMap<String, (bool, Span)>,
    enums: HashMap<String, (bool, Span)>,
    /// variant → (the enum, pub, offset)
    variants: HashMap<String, (String, bool, Span)>,
}

impl Table {
    fn of(p: &Program) -> Table {
        let mut t = Table::default();
        for f in &p.fns {
            t.fns.entry(f.name.clone()).or_insert((f.is_pub, f.at));
        }
        for r in &p.types {
            t.records.entry(r.name.clone()).or_insert((r.is_pub, r.at));
        }
        for e in &p.enums {
            t.enums.entry(e.name.clone()).or_insert((e.is_pub, e.at));
            for v in &e.variants {
                t.variants
                    .entry(v.name.clone())
                    .or_insert((e.name.clone(), e.is_pub, v.at));
            }
        }
        t
    }

    /// The item `name` of the kind wanted: (what it is, the name to make public, pub,
    /// offset of its declaration).
    fn lookup(&self, name: &str, want: Want) -> Option<(&'static str, String, bool, Span)> {
        let fnx = || {
            self.fns
                .get(name)
                .map(|(p, a)| ("fn", name.to_string(), *p, *a))
        };
        let rec = || {
            self.records
                .get(name)
                .map(|(p, a)| ("type", name.to_string(), *p, *a))
        };
        let en = || {
            self.enums
                .get(name)
                .map(|(p, a)| ("enum", name.to_string(), *p, *a))
        };
        let var = || {
            self.variants.get(name).map(|(e, p, _)| {
                let at = self.enums.get(e).map_or(0, |x| x.1);
                ("variant", e.clone(), *p, at)
            })
        };
        match want {
            Want::Type => rec().or_else(en),
            Want::Record => rec(),
            Want::Variant => var(),
            Want::Value => fnx().or_else(var),
        }
    }

    /// The public names of the kind wanted, for "did you mean".
    fn public(&self, want: Want) -> Vec<&str> {
        fn pick(m: &HashMap<String, (bool, Span)>) -> Vec<&str> {
            m.iter()
                .filter(|(_, (p, _))| *p)
                .map(|(n, _)| n.as_str())
                .collect()
        }
        let vars = || -> Vec<&str> {
            self.variants
                .iter()
                .filter(|(_, (_, p, _))| *p)
                .map(|(n, _)| n.as_str())
                .collect()
        };
        let mut out = match want {
            Want::Type => {
                let mut v = pick(&self.records);
                v.extend(pick(&self.enums));
                v
            }
            Want::Record => pick(&self.records),
            Want::Variant => vars(),
            Want::Value => {
                let mut v = pick(&self.fns);
                v.extend(vars());
                v
            }
        };
        out.sort();
        out
    }

    fn is_value(&self, name: &str) -> bool {
        self.fns.contains_key(name) || self.variants.contains_key(name)
    }

    fn is_type(&self, name: &str) -> bool {
        self.records.contains_key(name) || self.enums.contains_key(name)
    }
}

/// Built-in names, which a module never renames, so that the checker reports a
/// clash with them as it does in one file. Other built-in functions are not here: a
/// module's own function of that name shadows the built-in and is renamed as usual.
fn builtin_name(name: &str) -> bool {
    builtins::is_constructor(name)
        || builtins::TYPES.iter().any(|(n, _)| *n == name)
        || matches!(
            name,
            "Ok" | "Err" | "Some" | "None" | "Fn" | "Tuple" | "main"
        )
}

/// Where an offset is: its file as shown, and its line.
struct Places<'a> {
    file: &'a SourceFile,
}

impl Places<'_> {
    fn at(&self, offset: usize) -> (String, usize) {
        (
            self.file.file_name(offset).to_string(),
            self.file.line_col(offset).0,
        )
    }
}

/// Resolves every module and builds the merged program, then checks it.
fn resolve(out: &mut Loaded, root: &Path) {
    let tables: Vec<Table> = out
        .modules
        .iter()
        .map(|m| m.ast.as_ref().map(Table::of).unwrap_or_default())
        .collect();
    let places = Places { file: &out.file };
    let mut merged = Program::default();
    let mut diags = vec![];
    for (i, m) in out.modules.iter().enumerate() {
        let Some(ast) = &m.ast else { continue };
        let (_, base, text) = out.file.file(m.index);
        let mut r = Resolver {
            me: &m.path,
            entry: m.entry,
            table: &tables[i],
            tables: &tables,
            modules: &out.modules,
            aliases: HashMap::new(),
            imports: &ast.imports,
            used: HashSet::new(),
            locals: vec![],
            shadows: vec![],
            module_uses: vec![],
            tparams: vec![],
            owner: String::new(),
            src: &out.file.text,
            root,
            insert_at: import_insert_at(ast, &out.file.text, base, text.len()),
            places: &places,
            diags: vec![],
        };
        r.bind_imports(i);
        interface(ast, &tables[i], &m.path, &mut r.diags);
        let mut p = Program {
            imports: vec![],
            types: ast.types.clone(),
            enums: ast.enums.clone(),
            fns: ast.fns.clone(),
            tests: ast.tests.clone(),
            intrinsics: vec![],
            float_sums: Default::default(),
            data_args: Default::default(),
        };
        r.program(&mut p);
        r.report_shadows();
        r.unused();
        diags.extend(r.diags);
        merged.types.extend(p.types);
        merged.enums.extend(p.enums);
        merged.fns.extend(p.fns);
        // The standard library is tested with the toolchain, not with each program.
        if !m.path.starts_with("std.") {
            merged.tests.extend(p.tests);
        }
    }
    let errors = diags.iter().any(|d: &Diag| d.is_error());
    out.diags.extend(diags);
    if errors {
        return;
    }
    let mut checked = crate::check(&merged);
    if !checked.iter().any(|d| d.is_error()) {
        checked.extend(crate::lost::check(&merged, &out.file.text));
    }
    // The `Data` bound at run time: a copy of each `Data`-generic function for each type it
    // is used at (RFC 0011, 4.1). Only a program that checks gets them.
    if !checked.iter().any(|d| d.is_error()) {
        checked.extend(crate::derive::derive(&mut merged));
    }
    // `DRICS_JSON=reference`: std.json's Drics code instead of its Rust fast path (stdjson.rs).
    if crate::stdjson::reference_requested() {
        crate::stdjson::use_reference(&mut merged);
    }
    out.diags.extend(checked);
    std_call_names(out);
    out.prog = Some(merged);
    if out.manifest.is_some() {
        budgets(out);
        dependency_grants(out);
        out.lock = crate::lock::plan(out, root);
    } else {
        e003_across(out, None);
    }
    keep_hole_imports(out);
    written_names(out);
}

/// E015's `call-std-function` (0.9.15) names the module as `regex.f(...)`: here, where each
/// module's imports are known, the call takes the name the call's own module binds (`rx` for
/// `import std.regex as rx`), and the edit is dropped when that module does not import it.
fn std_call_names(out: &mut Loaded) {
    // The imports that an edit below needs, by file: W600 must not delete them.
    let mut needed: Vec<(usize, String)> = vec![];
    for i in 0..out.diags.len() {
        let d = &out.diags[i];
        if d.code != "E015"
            || d.edit.as_ref().is_none_or(|f| f.id != "call-std-function")
                && !d
                    .fix
                    .as_deref()
                    .is_some_and(|f| f.contains(", not a method: call `"))
        {
            continue;
        }
        let Some(m) = d
            .fix
            .as_deref()
            .and_then(|f| f.split("`std.").nth(1))
            .and_then(|r| r.split('`').next())
            .map(str::to_string)
        else {
            continue;
        };
        let bound = out
            .module_at(d.at)
            .and_then(|md| md.ast.as_ref())
            .and_then(|ast| {
                ast.imports
                    .iter()
                    .find(|imp| imp.dotted() == format!("std.{m}"))
                    .map(|imp| imp.name().to_string())
            });
        let d = &mut out.diags[i];
        match bound {
            Some(name) if name == m => needed.push((out.file.file_index(d.at), m)),
            Some(name) => {
                needed.push((out.file.file_index(d.at), m.clone()));
                if let Some(f) = &mut d.edit {
                    for e in &mut f.edits {
                        if let Some(rest) = e.text.strip_prefix(&format!("{m}.")) {
                            e.text = format!("{name}.{rest}");
                        }
                    }
                }
                d.fix = d
                    .fix
                    .take()
                    .map(|f| f.replace(&format!("call `{m}."), &format!("call `{name}.")));
            }
            None if d
                .fix
                .as_deref()
                .is_some_and(|f| f.contains(&format!("(after `import std.{m}`)"))) => {}
            None => {
                d.edit = None;
                d.fix = d.fix.take().map(|f| {
                    let c = format!("`{m}.");
                    match f.find(&c) {
                        Some(k) => {
                            let close = f[k + 1..].find('`').map_or(f.len(), |j| k + 2 + j);
                            format!("{} (after `import std.{m}`){}", &f[..close], &f[close..])
                        }
                        None => f,
                    }
                });
            }
        }
    }
    for d in &mut out.diags {
        if d.code != "W600" || d.edit.is_none() {
            continue;
        }
        let file = out.file.file_index(d.at);
        let Some(path) = d.msg.split('`').nth(1) else {
            continue;
        };
        if needed
            .iter()
            .any(|(f, m)| *f == file && path == format!("std.{m}"))
        {
            d.edit = None;
            d.fix = Some(
                "delete the line, unless you call its function as E015's fix says, which needs it"
                    .into(),
            );
        }
    }
}

/// W600 keeps no edit for an import that a hole's suggestion in the same file needs
/// (0.9.4, erratum E56). A suggestion is not a use, so the import is still reported,
/// but deleting it would break the fix of the hole.
fn keep_hole_imports(out: &mut Loaded) {
    // Each hole: its file, its name and the suggestions of its fix, in full paths.
    let holes: Vec<(usize, String, Vec<String>)> = out
        .diags
        .iter()
        .filter(|d| d.code == "E031")
        .map(|d| {
            let name = d.msg.split('`').nth(1).unwrap_or("?").to_string();
            let fix = d.fix.as_deref().unwrap_or("");
            let list = fix.split(" one of ").nth(1).unwrap_or(fix);
            let sugg = list
                .split('`')
                .skip(1)
                .step_by(2)
                .map(String::from)
                .collect();
            (out.file.file_index(d.at), name, sugg)
        })
        .collect();
    if holes.is_empty() {
        return;
    }
    for d in &mut out.diags {
        if d.code != "W600" || d.edit.is_none() {
            continue;
        }
        let Some(path) = d.msg.split('`').nth(1) else {
            continue;
        };
        let file = out.file.file_index(d.at);
        let found = holes
            .iter()
            .filter(|h| h.0 == file)
            .find_map(|(_, name, sugg)| {
                sugg.iter()
                    .find(|s| names_module(s, path))
                    .map(|s| (name.clone(), s.clone()))
            });
        if let Some((hole, sugg)) = found {
            d.edit = None;
            d.fix = Some(format!(
                "delete the line, unless you fill the hole `{hole}` with `{sugg}`, which needs it"
            ));
            d.notes.push(format!(
                "`drics fix` keeps the import while the hole `{hole}` can be filled with `{sugg}`"
            ));
        }
    }
}

/// True if `code` names an item of the module `path` as `path.x`.
fn names_module(code: &str, path: &str) -> bool {
    let pat = format!("{path}.");
    code.match_indices(&pat).any(|(k, _)| {
        !code[..k]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
    })
}

/// The merged program names an item `x` of module `shop.cart` as `shop.cart.x`. In a
/// diagnostic about module `m`, a name is shown, and an edit writes it, as it is
/// written in `m`: an item of `m` itself as `x`, an item of an import as
/// `alias.x`.
fn written_names(out: &mut Loaded) {
    let maps: Vec<(usize, Vec<(String, String)>)> = out
        .modules
        .iter()
        .map(|m| {
            let mut map: Vec<(String, String)> = vec![];
            if !m.entry {
                map.push((format!("{}.", m.path), String::new()));
            }
            if let Some(ast) = &m.ast {
                for imp in &ast.imports {
                    let (path, name) = (imp.dotted(), imp.name().to_string());
                    if path != name {
                        map.push((format!("{path}."), format!("{name}.")));
                    }
                }
            }
            // The longest paths first, so `shop.cart.` goes before `cart.`.
            map.sort_by_key(|(a, _)| std::cmp::Reverse(a.len()));
            (m.index, map)
        })
        .collect();
    for d in &mut out.diags {
        let i = out.file.file_index(d.at);
        let Some((_, map)) = maps.iter().find(|(k, _)| *k == i) else {
            continue;
        };
        if map.is_empty() {
            continue;
        }
        d.msg = rename_in(&d.msg, map);
        if let Some(f) = &d.fix {
            d.fix = Some(rename_in(f, map));
        }
        for n in &mut d.notes {
            *n = rename_in(n, map);
        }
        if let Some(fix) = d.edit.as_mut() {
            for e in &mut fix.edits {
                e.text = rename_in(&e.text, map);
            }
        }
    }
}

/// Replaces each `from` of `map` with its `to`, where `from` starts a name: at the
/// start of the text or after a character that cannot be part of a name or path.
fn rename_in(text: &str, map: &[(String, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < text.len() {
        let starts_name = i == 0 || {
            let c = bytes[i - 1];
            !(c.is_ascii_alphanumeric() || c == b'_' || c == b'.')
        };
        if starts_name
            && let Some((from, to)) = map.iter().find(|(f, _)| text[i..].starts_with(f.as_str()))
        {
            out.push_str(to);
            i += from.len();
            continue;
        }
        let c = text[i..].chars().next().unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// Where a fix inserts a new `import` line: after the last import, or at the start of
/// the line of the first declaration.
fn import_insert_at(p: &Program, all: &str, base: usize, len: usize) -> usize {
    let line_end = |at: usize| all[at..].find('\n').map_or(all.len(), |k| at + k + 1);
    let line_start = |at: usize| all[..at].rfind('\n').map_or(0, |k| k + 1).max(base);
    if let Some(last) = p.imports.last() {
        return line_end(last.end);
    }
    let first = p
        .fns
        .iter()
        .map(|f| f.at)
        .chain(p.types.iter().map(|t| t.at))
        .chain(p.enums.iter().map(|e| e.at))
        .chain(p.tests.iter().map(|t| t.at))
        .min()
        .unwrap_or(base + len);
    line_start(first)
}

/// E607: a `pub` item's interface mentions a private item of its own module.
fn interface(p: &Program, own: &Table, path: &str, diags: &mut Vec<Diag>) {
    let private_type = |n: &str| -> Option<&'static str> {
        match (own.records.get(n), own.enums.get(n)) {
            (Some((false, _)), _) => Some("type"),
            (_, Some((false, _))) => Some("enum"),
            _ => None,
        }
    };
    let mut report = |kind: &str, name: &str, kind2: &str, other: &str, place: &str, at: Span| {
        diags.push(
            Diag::error(
                "E607",
                format!("`pub {kind} {name}` mentions the private {kind2} `{other}` in its {place}"),
                at,
            )
            .with_note(format!("code that imports `{path}` must be able to name everything in the interface of `{name}`"))
            .with_fix(format!("make `{other}` public: `pub {kind2} {other}`")),
        );
    };
    fn types_in<'t>(t: &'t TypeRef, tparams: &[&str], out: &mut Vec<&'t str>) {
        if !tparams.contains(&t.name.as_str()) {
            out.push(&t.name);
        }
        for a in &t.args {
            types_in(a, tparams, out);
        }
    }
    for f in p.fns.iter().filter(|f| f.is_pub) {
        let tps: Vec<&str> = f.type_params.iter().map(|t| t.name.as_str()).collect();
        let mut places: Vec<(String, &TypeRef)> = f
            .params
            .iter()
            .map(|prm| (format!("parameter `{}`", prm.name), &prm.ty))
            .collect();
        if let Some(r) = &f.ret {
            places.push(("return type".into(), r));
        }
        let mut done = HashSet::new();
        for (place, t) in places {
            let mut names = vec![];
            types_in(t, &tps, &mut names);
            for n in names {
                if let Some(k) = private_type(n)
                    && done.insert(n.to_string())
                {
                    report("fn", &f.name, k, n, &place, t.at);
                }
            }
        }
        let params: Vec<&str> = f.params.iter().map(|p| p.name.as_str()).collect();
        for (clause, list) in [("`requires`", &f.requires), ("`ensures`", &f.ensures)] {
            for c in list {
                let mut found: Vec<(&'static str, String, Span)> = vec![];
                each_expr(&c.expr, &mut |e| match &e.kind {
                    ExprKind::Call { name, .. } | ExprKind::Var(name)
                        if !params.contains(&name.as_str()) =>
                    {
                        if let Some((false, _)) = own.fns.get(name) {
                            found.push(("fn", name.clone(), e.at));
                        } else if let Some((en, false, _)) = own.variants.get(name) {
                            found.push(("enum", en.clone(), e.at));
                        }
                    }
                    ExprKind::StructLit { name, .. } => {
                        if let Some(k) = private_type(name) {
                            found.push((k, name.clone(), e.at));
                        }
                    }
                    _ => {}
                });
                for (k, n, at) in found {
                    if done.insert(n.clone()) {
                        report("fn", &f.name, k, &n, clause, at);
                    }
                }
            }
        }
    }
    for t in p.types.iter().filter(|t| t.is_pub) {
        let tps: Vec<&str> = t.type_params.iter().map(|t| t.name.as_str()).collect();
        for (fname, ft) in &t.fields {
            let mut names = vec![];
            types_in(ft, &tps, &mut names);
            for n in names {
                if let Some(k) = private_type(n) {
                    report("type", &t.name, k, n, &format!("field `{fname}`"), ft.at);
                }
            }
        }
    }
    for e in p.enums.iter().filter(|e| e.is_pub) {
        let tps: Vec<&str> = e.type_params.iter().map(|t| t.name.as_str()).collect();
        for v in &e.variants {
            for ft in &v.fields {
                let mut names = vec![];
                types_in(ft, &tps, &mut names);
                for n in names {
                    if let Some(k) = private_type(n) {
                        report(
                            "enum",
                            &e.name,
                            k,
                            n,
                            &format!("variant `{}`", v.name),
                            ft.at,
                        );
                    }
                }
            }
        }
    }
}

/// A name of this file that is also an import name.
struct Shadow {
    name: String,
    path: String,
    /// "function", "type", or "parameter of fn `f`" and the like.
    what: String,
    at: Span,
    /// Where it is ambiguous: always for a function or type of the file; for a local,
    /// the first `name.x` in its scope, where `name.x` could mean either.
    dot_at: Option<Span>,
}

struct Resolver<'a> {
    /// This module's path.
    me: &'a str,
    entry: bool,
    table: &'a Table,
    tables: &'a [Table],
    modules: &'a [Module],
    /// import name → (module index, where the import is)
    aliases: HashMap<String, (usize, Span)>,
    imports: &'a [Import],
    used: HashSet<String>,
    /// The local names in scope; a name that is also an import name points to its
    /// entry in `shadows`.
    locals: Vec<HashMap<String, Option<usize>>>,
    /// Names that are both an import name and something else of this file (E606).
    shadows: Vec<Shadow>,
    /// Where an import name is used as a module (`codes.` in `codes.find(x)`), for the
    /// E606 edit that renames the import.
    module_uses: Vec<(String, Span)>,
    tparams: Vec<HashSet<String>>,
    /// The declaration being resolved, for E606: "fn `checkout`".
    owner: String,
    src: &'a str,
    root: &'a Path,
    /// Where a new `import` line goes.
    insert_at: usize,
    places: &'a Places<'a>,
    diags: Vec<Diag>,
}

impl Resolver<'_> {
    /// The import names, with E605 for two imports that bind one name.
    fn bind_imports(&mut self, i: usize) {
        let mut paths: HashMap<String, Span> = HashMap::new();
        for imp in self.imports {
            let path = imp.dotted();
            let name = imp.name().to_string();
            let Some(j) = self.modules[i]
                .deps
                .iter()
                .copied()
                .find(|j| self.modules[*j].path == path)
            else {
                continue;
            };
            if paths.contains_key(&path) {
                self.diags.push(
                    Diag::error("E605", format!("module `{path}` is imported twice"), imp.at)
                        .with_fix("delete the repeated line"),
                );
                continue;
            }
            paths.insert(path.clone(), imp.at);
            if let Some((other, _)) = self.aliases.get(&name) {
                let other_path = &self.modules[*other].path;
                self.diags.push(
                    Diag::error(
                        "E605",
                        format!("two imports bind the name `{name}`: `{other_path}` and `{path}`"),
                        imp.at,
                    )
                    .with_fix(format!(
                        "add `as NAME` to one of them, as in `import {path} as {}_{name}`",
                        imp.path.first().map(|s| s.as_str()).unwrap_or("other")
                    )),
                );
                continue;
            }
            // E606: the import name is also a top-level item of this file.
            let what = if self.table.fns.contains_key(&name) {
                Some("function")
            } else if self.table.is_type(&name) {
                Some("type")
            } else {
                None
            };
            if let Some(w) = what {
                self.shadows.push(Shadow {
                    name: name.clone(),
                    path: path.clone(),
                    what: w.to_string(),
                    at: imp.at,
                    dot_at: Some(imp.at),
                });
            }
            self.aliases.insert(name, (j, imp.at));
        }
    }

    fn e606(&self, name: &str, path: &str, what: &str, at: Span) -> Diag {
        Diag::error(
            "E606",
            format!("`{name}` is the imported module `{path}`, and also a {what} in this file"),
            at,
        )
        .with_note(
            "an import name has one meaning in its whole file, so `m.x` always reads the same",
        )
        .with_fix(format!(
            "rename the {}, or `import {path} as {name}_mod`",
            what.split(" of ").next().unwrap_or(what)
        ))
    }

    /// E606 for every name that is ambiguous: a function or type named like an import,
    /// or a local named like one and used with `.` where both are visible (0.9.1: a
    /// local that is never used with `.` cannot be misread, so it is allowed). The edit
    /// renames the import, `import shop.codes as codes_mod`, and its uses in this file;
    /// a `name.x` in the local's scope already means the local, so nothing else changes.
    fn report_shadows(&mut self) {
        for sh in std::mem::take(&mut self.shadows) {
            let Some(dot) = sh.dot_at else { continue };
            let mut d = self.e606(&sh.name, &sh.path, &sh.what, sh.at);
            if dot != sh.at {
                d = d.with_note(format!(
                    "`{0}.…` is used where both are visible, so it could mean either; inside its scope `{0}` is the {1}",
                    sh.name,
                    sh.what.split(" of ").next().unwrap_or(&sh.what)
                ));
            }
            let new = format!("{}_mod", sh.name);
            let imp = self
                .imports
                .iter()
                .find(|i| i.alias.is_none() && i.name() == sh.name && i.dotted() == sh.path);
            let free = !self.src.contains(&new) && !self.aliases.contains_key(&new);
            if let (Some(imp), true) = (imp, free) {
                let mut edits = vec![Edit::insert(imp.end, format!(" as {new}"))];
                for (n, at) in &self.module_uses {
                    if *n == sh.name {
                        edits.push(Edit::replace(*at, at + n.len(), &new));
                    }
                }
                d = d.with_edit("rename-import", edits);
            }
            self.diags.push(d);
        }
    }

    /// W600 for every import that nothing uses, with the edit that deletes its line.
    fn unused(&mut self) {
        for imp in self.imports {
            let name = imp.name();
            if self.used.contains(name) || !self.aliases.contains_key(name) {
                continue;
            }
            if self.aliases.get(name).map(|a| a.1) != Some(imp.at) {
                continue;
            }
            let start = self.src[..imp.at].rfind('\n').map_or(0, |k| k + 1);
            let end = self.src[imp.end..]
                .find('\n')
                .map_or(self.src.len(), |k| imp.end + k + 1);
            let whole_line = self.src[start..imp.at].trim().is_empty()
                && self.src[imp.end..end].trim().is_empty();
            let mut d = Diag::warning(
                "W600",
                format!("the import of `{}` is not used", imp.dotted()),
                imp.at,
            )
            .with_fix("delete the line");
            if whole_line {
                d = d.with_edit("remove-import", vec![Edit::replace(start, end, "")]);
            }
            self.diags.push(d);
        }
    }

    fn rename_own(&self, name: &str) -> String {
        if self.entry || builtin_name(name) {
            name.to_string()
        } else {
            format!("{}.{name}", self.me)
        }
    }

    /// A variant's name in the merged program. Unlike a type, a variant named after a
    /// built-in type (`Bool(Bool)`) is renamed like any other item, so that `m.Bool` from
    /// another module finds it (programs/DOGFOOD.md, F5); the constructors stay as they are.
    fn rename_variant(&self, name: &str) -> String {
        if builtins::TYPES.iter().any(|(n, _)| *n == name) && !builtins::is_constructor(name) {
            if self.entry {
                name.to_string()
            } else {
                format!("{}.{name}", self.me)
            }
        } else {
            self.rename_own(name)
        }
    }

    fn is_local(&self, name: &str) -> bool {
        self.locals.iter().any(|s| s.contains_key(name))
    }

    /// The innermost local `name`, if it is also an import name: its entry in `shadows`.
    fn shadow_of(&self, name: &str) -> Option<usize> {
        self.locals
            .iter()
            .rev()
            .find_map(|s| s.get(name))
            .copied()?
    }

    /// `recv.x` on a local that is also an import name: E606, at its first such use.
    fn dotted_use(&mut self, recv: &Expr) {
        if let ExprKind::Var(n) = &recv.kind
            && let Some(i) = self.shadow_of(n)
        {
            self.shadows[i].dot_at.get_or_insert(recv.at);
        }
    }

    fn is_tparam(&self, name: &str) -> bool {
        self.tparams.iter().any(|s| s.contains(name))
    }

    fn declare(&mut self, name: &str, what: &str, at: Span) {
        let mut shadow = None;
        if let Some((m, _)) = self.aliases.get(name) {
            shadow = Some(self.shadows.len());
            self.shadows.push(Shadow {
                name: name.to_string(),
                path: self.modules[*m].path.clone(),
                what: format!("{what} of {}", self.owner),
                at,
                dot_at: None,
            });
        }
        if let Some(s) = self.locals.last_mut() {
            s.insert(name.to_string(), shadow);
        }
    }

    /// True if a module `path` exists under the root.
    fn module_exists(&self, path: &str) -> bool {
        if let Some(name) = path.strip_prefix("std.") {
            return std_source(name).is_some();
        }
        let rel: PathBuf = path.split('.').collect::<PathBuf>().with_extension("drc");
        path.split('.').all(is_module_name) && self.root.join(rel).is_file()
    }

    /// True if the dotted name `q` (the part before the last `.`) names a module: an
    /// import name, an imported path, or a module under the root.
    fn is_module_ish(&self, q: &str) -> bool {
        let first = q.split('.').next().unwrap_or(q);
        q == self.me
            || self.aliases.contains_key(q)
            || self.aliases.contains_key(first)
            || self.imports.iter().any(|i| i.dotted() == q)
            || self.module_exists(q)
    }

    /// Resolves `prefix.last`, written at `at`, to the merged program's name.
    fn qualified(&mut self, written: &str, at: Span, want: Want) -> String {
        let Some((prefix, last)) = written.rsplit_once('.') else {
            return written.to_string();
        };
        if let Some(&(m, _)) = self.aliases.get(prefix) {
            self.used.insert(prefix.to_string());
            if self.src[at..].starts_with(&format!("{prefix}.")) {
                self.module_uses.push((prefix.to_string(), at));
            }
            return self.member(m, prefix, last, at, want);
        }
        // E615: the full path, written as Python would.
        if let Some(imp) = self
            .imports
            .iter()
            .find(|i| i.dotted() == prefix && i.name() != prefix)
        {
            let name = imp.name().to_string();
            self.used.insert(name.clone());
            let mut d = Diag::error(
                "E615",
                format!("after `import {prefix}`, the module is called `{name}`"),
                at,
            )
            .with_note(format!("an import binds one name, the last part of the path or the name after `as`: write `{name}.{last}`"))
            .with_fix(format!("write `{name}.{last}`"));
            if self.src[at..].starts_with(&format!("{prefix}.")) {
                d = d.with_edit(
                    "module-name",
                    vec![Edit::replace(at, at + prefix.len(), &name)],
                );
            }
            self.diags.push(d);
            return written.to_string();
        }
        let first = prefix.split('.').next().unwrap_or(prefix);
        if let Some(&(m, _)) = self.aliases.get(first) {
            self.used.insert(first.to_string());
            let path = self.modules[m].path.clone();
            let second = prefix[first.len()..].trim_start_matches('.');
            let second = second.split('.').next().unwrap_or(second);
            self.diags.push(
                Diag::error("E601", format!("module `{path}` has no `{second}`"), at)
                    .with_note(format!(
                        "a module's imports are not re-exported: to use `{second}`, import it in this file"
                    )),
            );
            return written.to_string();
        }
        // The module's own name: its items are written bare.
        if prefix == self.me {
            let mut d = Diag::error(
                "E616",
                format!("`{prefix}` is this module: write `{last}` without the module name"),
                at,
            )
            .with_fix(format!("write `{last}`"));
            if self.src[at..].starts_with(&format!("{prefix}.")) {
                d = d.with_edit(
                    "own-module-name",
                    vec![Edit::replace(at, at + prefix.len() + 1, "")],
                );
            }
            self.diags.push(d);
            return written.to_string();
        }
        // Not imported at all.
        let mut d = Diag::error("E616", format!("`{prefix}` is not an imported module"), at)
            .with_fix(format!("add `import {prefix}` at the top of the file"));
        if self.module_exists(prefix) && prefix.split('.').all(is_module_name) {
            d = d.with_edit(
                "add-import",
                vec![Edit::insert(self.insert_at, format!("import {prefix}\n"))],
            );
        }
        self.diags.push(d);
        written.to_string()
    }

    /// The item `last` of module `m`, imported as `alias`: E601 if it has none, E602
    /// if it is private.
    fn member(&mut self, m: usize, alias: &str, last: &str, at: Span, want: Want) -> String {
        let path = self.modules[m].path.clone();
        // `hashmap.HashMap()` makes an empty map, like `Map()` (RFC 0013 stage 2): the type
        // is the record that `std.hashmap` declares, called as a constructor.
        if want == Want::Value && path == "std.hashmap" && last == "HashMap" {
            return crate::types::HASHMAP.to_string();
        }
        let t = &self.tables[m];
        match t.lookup(last, want) {
            Some((kind, decl_name, is_pub, decl_at)) => {
                if !is_pub {
                    let (file, line) = self.places.at(decl_at);
                    let what = if kind == "variant" {
                        format!("variant `{last}`")
                    } else {
                        format!("{kind} `{last}`")
                    };
                    let decl_kind = if kind == "variant" { "enum" } else { kind };
                    self.diags.push(
                        Diag::error(
                            "E602",
                            format!("{what} is private to module `{path}`"),
                            at,
                        )
                        .with_fix(format!(
                            "make it public: `pub {decl_kind} {decl_name}` in {file}, line {line}"
                        )),
                    );
                }
                format!("{path}.{last}")
            }
            None => {
                let public = t.public(want);
                let mut d = Diag::error("E601", format!("module `{path}` has no `{last}`"), at);
                if let Some(c) = closest(last, public.iter().copied()) {
                    d = d.with_fix(format!("did you mean `{alias}.{c}`?"));
                } else if !public.is_empty() {
                    let list: Vec<String> = public.iter().map(|n| format!("`{n}`")).collect();
                    d = d.with_note(format!(
                        "the public items of `{path}` are {}",
                        list.join(", ")
                    ));
                } else {
                    d = d.with_note(format!("module `{path}` has no public items of this kind"));
                }
                self.diags.push(d);
                format!("{path}.{last}")
            }
        }
    }

    /// `a`, `a.b`: the dotted name of a chain of plain names that starts with a name
    /// which is neither a local nor an item of this module.
    fn qualifier(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Var(a) if !self.is_local(a) && !self.table.is_value(a) => Some(a.clone()),
            ExprKind::Field { recv, name, .. } => {
                self.qualifier(recv).map(|q| format!("{q}.{name}"))
            }
            _ => None,
        }
    }

    fn type_name(&mut self, name: &str, at: Span, want: Want) -> String {
        if name.contains('.') {
            self.qualified(name, at, want)
        } else if !self.is_tparam(name) && self.table.is_type(name) {
            self.rename_own(name)
        } else {
            name.to_string()
        }
    }

    fn ty(&mut self, t: &mut TypeRef) {
        for a in &mut t.args {
            self.ty(a);
        }
        t.name = self.type_name(&t.name.clone(), t.at, Want::Type);
    }

    fn program(&mut self, p: &mut Program) {
        for t in &mut p.types {
            self.tparams
                .push(t.type_params.iter().map(|x| x.name.clone()).collect());
            for (_, ft) in &mut t.fields {
                self.ty(ft);
            }
            self.tparams.pop();
            t.name = self.rename_own(&t.name);
        }
        for e in &mut p.enums {
            self.tparams
                .push(e.type_params.iter().map(|x| x.name.clone()).collect());
            for v in &mut e.variants {
                for ft in &mut v.fields {
                    self.ty(ft);
                }
                v.name = self.rename_variant(&v.name);
            }
            self.tparams.pop();
            e.name = self.rename_own(&e.name);
        }
        for f in &mut p.fns {
            self.owner = format!("fn `{}`", f.name);
            self.tparams
                .push(f.type_params.iter().map(|x| x.name.clone()).collect());
            for prm in &mut f.params {
                self.ty(&mut prm.ty);
            }
            if let Some(r) = &mut f.ret {
                self.ty(r);
            }
            self.locals.push(HashMap::new());
            for prm in &f.params {
                self.declare(&prm.name, "parameter", prm.at);
            }
            for c in f.requires.iter_mut().chain(f.ensures.iter_mut()) {
                self.expr(&mut c.expr);
            }
            self.block(&mut f.body);
            self.locals.pop();
            self.tparams.pop();
            f.name = self.rename_own(&f.name);
        }
        for t in &mut p.tests {
            if !self.entry {
                t.name = format!("{}: {}", self.me, t.name);
                t.qualified = true;
            }
            self.owner = t.label();
            self.block(&mut t.body);
        }
    }

    fn block(&mut self, b: &mut Block) {
        self.locals.push(HashMap::new());
        for s in b.iter_mut() {
            self.stmt(s);
        }
        self.locals.pop();
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match s {
            Stmt::Let {
                name,
                ty,
                value,
                name_at,
                ..
            } => {
                self.expr(value);
                if let Some(t) = ty {
                    self.ty(t);
                }
                let (n, at) = (name.clone(), *name_at);
                self.declare(&n, "variable", at);
            }
            Stmt::LetPat { pat, value, at } => {
                self.expr(value);
                let at = *at;
                self.pat(pat, at);
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.expr(v);
                }
            }
            Stmt::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            Stmt::For {
                var,
                pat,
                iter,
                body,
                at,
            } => {
                self.expr(iter);
                self.locals.push(HashMap::new());
                let at = *at;
                if var != FOR_ITEM {
                    let v = var.clone();
                    self.declare(&v, "loop variable", at);
                }
                if let Some(p) = pat {
                    self.pat(p, at);
                }
                self.block(body);
                self.locals.pop();
            }
            Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => self.expr(expr),
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }

    fn pat(&mut self, p: &mut Pat, at: Span) {
        match p {
            Pat::Bind(n) => {
                let n = n.clone();
                self.declare(&n, "pattern variable", at);
            }
            Pat::Ok(inner) | Pat::Err(inner) | Pat::Some(inner) => self.pat(inner, at),
            Pat::Variant(name, subs, vat) => {
                let vat = *vat;
                for s in subs.iter_mut() {
                    self.pat(s, vat);
                }
                *name = if name.contains('.') {
                    self.qualified(&name.clone(), vat, Want::Variant)
                } else if self.table.variants.contains_key(name.as_str()) {
                    self.rename_variant(name)
                } else {
                    name.clone()
                };
            }
            Pat::Or(alts, a) | Pat::Tuple(alts, a) => {
                let a = *a;
                for x in alts {
                    self.pat(x, a);
                }
            }
            Pat::Wild | Pat::Int(_) | Pat::Str(_) | Pat::Bool(_) | Pat::None => {}
        }
    }

    fn own_value(&self, name: &str) -> Option<String> {
        if self.is_local(name) || !self.table.is_value(name) {
            None
        } else if self.table.variants.contains_key(name) && !self.table.fns.contains_key(name) {
            Some(self.rename_variant(name))
        } else {
            Some(self.rename_own(name))
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        let at = e.at;
        match &mut e.kind {
            ExprKind::Var(n) => {
                if let Some(r) = self.own_value(n) {
                    *n = r;
                }
            }
            ExprKind::Call { name, args } => {
                for a in args.iter_mut() {
                    self.expr(a);
                }
                if let Some(r) = self.own_value(name) {
                    *name = r;
                } else if self.me == "std.hashmap" && name == "HashMap" && !self.is_local(name) {
                    *name = crate::types::HASHMAP.to_string();
                }
            }
            ExprKind::StructLit { name, fields } => {
                for (_, v, _) in fields.iter_mut() {
                    self.expr(v);
                }
                *name = if name.contains('.') {
                    self.qualified(&name.clone(), at, Want::Record)
                } else if self.table.records.contains_key(name.as_str()) {
                    self.rename_own(name)
                } else {
                    name.clone()
                };
            }
            ExprKind::Method {
                recv, name, args, ..
            } => {
                if let Some(q) = self.qualifier(recv)
                    && !self.is_module_ish(&q)
                    && std_source(&q).is_some()
                {
                    // `hex.encode(b)` without `import std.hex` (RFC 0011, E703).
                    self.diags.push(
                        Diag::error(
                            "E703",
                            format!("`{q}` is a standard module but is not imported"),
                            recv.at,
                        )
                        .with_fix(format!("add `import std.{q}` at the top of the file"))
                        .with_edit(
                            "add-import",
                            vec![Edit::insert(self.insert_at, format!("import std.{q}\n"))],
                        ),
                    );
                    return;
                }
                if let Some(q) = self.qualifier(recv)
                    && self.is_module_ish(&q)
                {
                    let full = format!("{q}.{name}");
                    let resolved = self.qualified(&full, recv.at, Want::Value);
                    let mut args = std::mem::take(args);
                    for a in args.iter_mut() {
                        self.expr(a);
                    }
                    e.kind = ExprKind::Call {
                        name: resolved,
                        args,
                    };
                    return;
                }
                self.dotted_use(recv);
                self.expr(recv);
                for a in args.iter_mut() {
                    self.expr(a);
                }
            }
            ExprKind::Field { recv, name, .. } => {
                if let Some(q) = self.qualifier(recv)
                    && self.is_module_ish(&q)
                {
                    let full = format!("{q}.{name}");
                    let resolved = self.qualified(&full, recv.at, Want::Value);
                    e.kind = ExprKind::Var(resolved);
                    return;
                }
                self.dotted_use(recv);
                self.expr(recv);
            }
            ExprKind::Lambda(l) => {
                let l = Arc::make_mut(l);
                self.locals.push(HashMap::new());
                for p in l.params.iter_mut() {
                    if let Some(t) = &mut p.ty {
                        self.ty(t);
                    }
                }
                for p in &l.params {
                    self.declare(&p.name, "parameter", p.at);
                }
                if let Some(r) = &mut l.ret {
                    self.ty(r);
                }
                self.block(&mut l.body);
                self.locals.pop();
            }
            ExprKind::Match { scrut, arms } => {
                self.expr(scrut);
                for arm in arms.iter_mut() {
                    self.locals.push(HashMap::new());
                    let a = arm.at;
                    self.pat(&mut arm.pat, a);
                    self.expr(&mut arm.body);
                    self.locals.pop();
                }
            }
            ExprKind::Block(b) => self.block(b),
            ExprKind::If { cond, then, els } => {
                self.expr(cond);
                self.block(then);
                if let Some(b) = els {
                    self.block(b);
                }
            }
            ExprKind::Tuple(items) | ExprKind::List(items) => {
                for x in items {
                    self.expr(x);
                }
            }
            ExprKind::Str(pieces) => {
                for p in pieces {
                    if let StrPiece::Expr(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Index { recv, index } => {
                self.expr(recv);
                self.expr(index);
            }
            ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => self.expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Apply { callee, args } => {
                self.expr(callee);
                for a in args {
                    self.expr(a);
                }
            }
            ExprKind::Unit
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Hole(_) => {}
        }
    }
}

// ---------- effect budgets ----------

/// How a budget reads in a message: "may not use effects (drics.toml, line 6)".
fn budget_words(b: &Applied, manifest: &str) -> String {
    let source = if b.package {
        format!("the package's `effects`, {manifest} line {}", b.line)
    } else {
        format!("{manifest}, line {}", b.line)
    };
    if b.effects.is_empty() {
        format!("may not use effects ({source})")
    } else {
        let list: Vec<String> = b.effects.iter().map(|e| format!("`{e}`")).collect();
        format!("may only use {} ({source})", list.join(", "))
    }
}

/// E610, E611 and W601 (RFC 0009, 7.3), and E003's fix across module boundaries
/// (7.1): an E003 whose edit would add an effect that the module's budget does not
/// allow becomes E610, with no edit; one whose edit changes the `pub` signature of
/// a module other than the entry becomes `likely`.
fn budgets(out: &mut Loaded) {
    let Some(man) = out.manifest.clone() else {
        return;
    };
    let manifest = "drics.toml".to_string();
    // E611: a budget wider than the package's effects.
    if let Some((pkg, _)) = &man.effects {
        for b in &man.budgets {
            for e in &b.effects {
                if !pkg.contains(e) {
                    out.diags.push(
                        Diag::error(
                            "E611",
                            format!("the budget of `{}` allows `{e}`, which the package's `effects` does not", b.pattern),
                            b.at,
                        )
                        .with_fix(format!("remove `{e}` from the budget, or add it to `[package] effects`")),
                    );
                }
            }
        }
    }
    // W601: a budget that matches no module under the root.
    let mut known = vec![];
    let root = out
        .manifest_file
        .as_deref()
        .map(|f| {
            Path::new(f)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf()
        })
        .unwrap_or_else(|| PathBuf::from("."));
    scan(&root, &root, 0, &mut known);
    known.extend(out.modules.iter().map(|m| m.path.clone()));
    for b in &man.budgets {
        if !known.iter().any(|k| b.matches(k)) {
            out.diags.push(
                Diag::warning(
                    "W601",
                    format!(
                        "drics.toml gives a budget to `{}`, which matches no module",
                        b.pattern
                    ),
                    b.at,
                )
                .with_fix("remove the entry, or fix the module path"),
            );
        }
    }
    e003_across(out, Some(&man));
    // E617: a test's `uses` goes past the package's `effects` (0.9.4, erratum E52).
    if let Some((pkg, line)) = &man.effects {
        for m in out.modules.iter().filter(|m| m.package.is_none()) {
            let Some(ast) = &m.ast else { continue };
            for t in &ast.tests {
                for (effect, at) in &t.uses {
                    if builtins::is_effect_var(effect) || pkg.contains(effect) {
                        continue;
                    }
                    let label = if m.entry {
                        t.label()
                    } else {
                        format!("test {}: {}", m.path, t.name)
                    };
                    out.diags.push(
                        Diag::error(
                            "E617",
                            format!(
                                "{label} uses `{effect}`, which the package's `effects` does not allow ({manifest}, line {line})"
                            ),
                            *at,
                        )
                        .with_fix(format!(
                            "remove `{effect}` from the test's `uses`, or add it to `[package] effects` in drics.toml"
                        )),
                    );
                }
            }
        }
    }
    // E610 for every label written in a module, tests aside.
    let mut found = vec![];
    for m in &out.modules {
        let (Some(ast), Some(b)) = (&m.ast, out.budget(m)) else {
            continue;
        };
        for (what, effect, at) in labels(ast) {
            if builtins::is_effect_var(&effect) || b.effects.contains(&effect) {
                continue;
            }
            found.push((m.path.clone(), b.clone(), what, effect, at));
        }
    }
    found.sort_by_key(|f| f.4);
    let mut seen = HashSet::new();
    for (path, b, what, effect, at) in found {
        if !seen.insert((at, effect.clone())) {
            continue;
        }
        let words = budget_words(&b, &manifest);
        let allowed = allowed_in(out, &effect);
        let mut d = Diag::error(
            "E610",
            format!("module `{path}` {words}, but {what} uses `{effect}`"),
            at,
        )
        .with_fix(keep_out(&effect, &path, &allowed));
        if let Some(chain) = chain_for(out, &what, &effect, &path) {
            d = d.with_note(format!("`{effect}` is used by: {chain}"));
        }
        out.diags.push(d);
    }
}

/// E270 (RFC 0012, [pkg.check]): every effect label written in a dependency's modules is
/// within its effective grant. The diagnostic names the function and, where the sandbox
/// can tell, the call path, as E610 does. No edit: only a person widens a grant.
fn dependency_grants(out: &mut Loaded) {
    let mut found = vec![];
    for m in &out.modules {
        let (Some(ast), Some(q)) = (&m.ast, m.package) else {
            continue;
        };
        let pk = &out.packages[q];
        for (what, effect, at) in labels(ast) {
            if builtins::is_effect_var(&effect) || pk.grant.contains(&effect) {
                continue;
            }
            found.push((q, m.path.clone(), what, effect, at));
        }
    }
    found.sort_by_key(|f| f.4);
    let mut seen = HashSet::new();
    for (q, path, what, effect, at) in found {
        if !seen.insert((at, effect.clone())) {
            continue;
        }
        let pk = &out.packages[q];
        let by = match pk.parent {
            None => "drics.toml".to_string(),
            Some(p) => format!("`{}`'s drics.toml", out.packages[p].key),
        };
        let granted = if pk.grant.is_empty() {
            "nothing".to_string()
        } else {
            let l: Vec<String> = pk.grant.iter().map(|e| format!("`{e}`")).collect();
            format!("only {}", l.join(", "))
        };
        let mut d = Diag::error(
            "E270",
            format!(
                "dependency `{}` uses `{effect}` in {what} (module `{path}`), but {by} grants it {granted}",
                pk.key
            ),
            at,
        );
        if let Some(line) = pk.grant_line {
            d = d.with_note(format!("the grant is on line {line} of {by}"));
        }
        if pk.parent.is_some() {
            d = d.with_note("a package can pass on only what it was granted itself (RFC 0012, [pkg.grant.transitive])");
        }
        if let Some(chain) = chain_for(out, &what, &effect, &path) {
            d = d.with_note(format!("`{effect}` is used by: {chain}"));
        }
        d = d.with_fix(format!(
            "choose another package, or, after reviewing it, add `{effect}` to `\"{}\"` in [grants] yourself: no tool widens a grant",
            pk.key
        ));
        out.diags.push(d);
    }
}

/// E003's edit across module boundaries (RFC 0009, 7.1): with a budget that does not
/// allow the effect, the diagnostic becomes E610, with no edit; an edit to the `pub`
/// signature of a module other than the entry is `likely`.
fn e003_across(out: &mut Loaded, man: Option<&Manifest>) {
    let manifest = "drics.toml".to_string();
    let prog = out.prog.take();
    if let Some(p) = &prog {
        let mut diags = std::mem::take(&mut out.diags);
        for d in diags.iter_mut() {
            if d.code != "E003" {
                continue;
            }
            let Some(fix) = &d.edit else { continue };
            let Some(pos) = fix.edits.first().map(|e| e.start) else {
                continue;
            };
            let effect = d
                .msg
                .split("uses effect `")
                .nth(1)
                .and_then(|r| r.split('`').next())
                .unwrap_or("")
                .to_string();
            let Some(m) = out.module_at(pos) else {
                continue;
            };
            if let Some(b) = man
                .and_then(|man| man.budget(&m.path))
                .filter(|_| m.package.is_none())
                && !b.effects.contains(&effect)
            {
                let what = d.msg.split(", but ").next().unwrap_or(&d.msg).to_string();
                let words = budget_words(&b, &manifest);
                let allowed = allowed_in(out, &effect);
                let mut e610 = Diag::error(
                    "E610",
                    format!("module `{}` {words}, but {what}", m.path),
                    d.at,
                );
                // A test may use any effect the package allows, but it must declare it:
                // the fix is E003's, `uses` on the test (0.9.1).
                // Only an effect the package allows (0.9.4, erratum E52): for another,
                // the change is to drics.toml, with no edit.
                let pkg_allows = man
                    .and_then(|man| man.effects.as_ref())
                    .is_none_or(|(pkg, _)| pkg.contains(&effect));
                if what.starts_with("test ") && pkg_allows {
                    e610 = e610.with_fix(format!(
                        "add `uses {effect}` to the test: tests may use effects their module may not, but must declare them"
                    ));
                    e610.edit = d.edit.take();
                } else if what.starts_with("test ") {
                    e610 = e610.with_fix(format!(
                        "add `{effect}` to `[package] effects` in drics.toml, then `uses {effect}` to the test: a test may use only effects the package allows. Changing drics.toml is a change the owner of the package reviews"
                    ));
                } else {
                    e610 = e610.with_fix(keep_out(&effect, &m.path, &allowed));
                }
                *d = e610;
                continue;
            }
            // A `pub` function of a module other than the entry: its signature is
            // that module's interface, so the edit is `likely`. The edit belongs to the
            // nearest function or test declared above it: a test written after a `pub fn`
            // is not part of the interface (0.9.4, erratum E53).
            let near_fn = p.fns.iter().filter(|f| f.at <= pos).max_by_key(|f| f.at);
            let near_test = p.tests.iter().filter(|t| t.at <= pos).map(|t| t.at).max();
            let in_pub =
                !m.entry && near_fn.is_some_and(|f| f.is_pub && near_test.is_none_or(|t| t < f.at));
            if in_pub && let Some(f) = d.edit.as_mut() {
                f.likely = true;
                d.notes.push(format!(
                    "the edit changes a `pub` signature of module `{}`, so `drics fix` makes it only with `--likely`",
                    m.path
                ));
            }
        }
        out.diags = diags;
    }
    out.prog = prog;
}

/// The modules of the program whose budget allows `effect`.
fn allowed_in(out: &Loaded, effect: &str) -> Vec<String> {
    out.modules
        .iter()
        .filter(|m| match out.budget(m) {
            Some(b) => b.effects.iter().any(|e| e == effect),
            None => true,
        })
        .map(|m| m.path.clone())
        .collect()
}

fn keep_out(effect: &str, path: &str, allowed: &[String]) -> String {
    let here = match allowed {
        [] => String::new(),
        [one] => format!(" (here `{one}`)"),
        many => {
            let list: Vec<String> = many.iter().map(|m| format!("`{m}`")).collect();
            format!(" (here {})", list.join(" or "))
        }
    };
    format!(
        "keep the `{effect}` code out of `{path}`: do it in a module that may use `{effect}`{here} and pass the value in. Changing the budget is a change to drics.toml, which the owner of the package reviews"
    )
}

/// The call path that makes fn `name` of module `path` use `effect`.
pub(crate) fn chain_for(out: &Loaded, what: &str, effect: &str, path: &str) -> Option<String> {
    let name = what.strip_prefix("fn `")?.strip_suffix('`')?;
    let prog = out.prog.as_ref()?;
    let m = out.modules.iter().find(|m| m.path == path)?;
    let internal = if m.entry {
        name.to_string()
    } else {
        format!("{path}.{name}")
    };
    let needs = crate::sandbox::needs_of(prog, &internal)?;
    let n = needs.iter().find(|n| n.effect == effect)?;
    Some(crate::sandbox::show_path(&n.path, |at| {
        out.file.line_col(at).0
    }))
}

/// Every effect label written in a module, tests aside: (what, effect, where).
pub(crate) fn labels(p: &Program) -> Vec<(String, String, Span)> {
    let mut out = vec![];
    fn in_type(t: &TypeRef, what: &str, out: &mut Vec<(String, String, Span)>) {
        for u in &t.uses {
            out.push((what.to_string(), u.clone(), t.at));
        }
        for a in &t.args {
            in_type(a, what, out);
        }
    }
    for f in &p.fns {
        let what = format!("fn `{}`", f.name);
        for (u, at) in &f.uses {
            out.push((what.clone(), u.clone(), *at));
        }
        for prm in &f.params {
            in_type(
                &prm.ty,
                &format!("the parameter `{}` of fn `{}`", prm.name, f.name),
                &mut out,
            );
        }
        if let Some(r) = &f.ret {
            in_type(r, &format!("the return type of fn `{}`", f.name), &mut out);
        }
        let lam = format!("a function literal in fn `{}`", f.name);
        let mut found = vec![];
        each_in_block(&f.body, &mut |e| {
            if let ExprKind::Lambda(l) = &e.kind {
                for (u, at) in &l.uses {
                    found.push((lam.clone(), u.clone(), *at));
                }
                for prm in &l.params {
                    if let Some(t) = &prm.ty {
                        let mut v = vec![];
                        in_type(t, &lam, &mut v);
                        found.extend(v);
                    }
                }
                if let Some(t) = &l.ret {
                    let mut v = vec![];
                    in_type(t, &lam, &mut v);
                    found.extend(v);
                }
            }
        });
        let mut lets = vec![];
        let let_what = format!("a `let` in fn `{}`", f.name);
        lets_in(&f.body, &let_what, &mut lets);
        out.extend(found);
        out.extend(lets);
    }
    for t in &p.types {
        for (name, ft) in &t.fields {
            in_type(
                ft,
                &format!("the field `{name}` of type `{}`", t.name),
                &mut out,
            );
        }
    }
    for e in &p.enums {
        for v in &e.variants {
            for ft in &v.fields {
                in_type(
                    ft,
                    &format!("the variant `{}` of enum `{}`", v.name, e.name),
                    &mut out,
                );
            }
        }
    }
    out
}

/// Effects written in the types of `let` statements.
fn lets_in(b: &Block, what: &str, out: &mut Vec<(String, String, Span)>) {
    fn in_type(t: &TypeRef, what: &str, out: &mut Vec<(String, String, Span)>) {
        for u in &t.uses {
            out.push((what.to_string(), u.clone(), t.at));
        }
        for a in &t.args {
            in_type(a, what, out);
        }
    }
    for s in b {
        match s {
            Stmt::Let { ty: Some(t), .. } => in_type(t, what, out),
            Stmt::While { body, .. } | Stmt::For { body, .. } => lets_in(body, what, out),
            _ => {}
        }
    }
    each_in_block(b, &mut |e| match &e.kind {
        ExprKind::Block(inner) => {
            for s in inner {
                if let Stmt::Let { ty: Some(t), .. } = s {
                    in_type(t, what, out);
                }
            }
        }
        ExprKind::Lambda(l) => {
            for s in &l.body {
                if let Stmt::Let { ty: Some(t), .. } = s {
                    in_type(t, what, out);
                }
            }
        }
        _ => {}
    });
}

// ---------- the per-module view of `drics capabilities` ----------

/// One row of the per-module table of `drics capabilities` (RFC 0009, 7.2).
pub struct ModuleCaps {
    pub path: String,
    pub file: String,
    pub budget: Option<Applied>,
    /// The effects its functions declare, sorted.
    pub declares: Vec<String>,
    /// The effect variables its functions pass on, with the functions.
    pub passes_on: Vec<(String, Vec<String>)>,
    /// Each function: name, pub, its `uses`.
    pub functions: Vec<(String, bool, Vec<String>)>,
}

/// The per-module table of a loaded program.
pub fn module_caps(l: &Loaded) -> Vec<ModuleCaps> {
    l.modules
        .iter()
        .map(|m| {
            let mut declares = BTreeSet::new();
            let mut vars: Vec<(String, Vec<String>)> = vec![];
            let mut functions = vec![];
            if let Some(ast) = &m.ast {
                for f in &ast.fns {
                    let uses: Vec<String> = f.uses.iter().map(|(u, _)| u.clone()).collect();
                    for u in &uses {
                        if builtins::is_effect_var(u) {
                            match vars.iter_mut().find(|(v, _)| v == u) {
                                Some((_, fs)) => fs.push(f.name.clone()),
                                None => vars.push((u.clone(), vec![f.name.clone()])),
                            }
                        } else {
                            declares.insert(u.clone());
                        }
                    }
                    functions.push((f.name.clone(), f.is_pub, uses));
                }
            }
            ModuleCaps {
                path: m.path.clone(),
                file: m.file.clone(),
                budget: l.budget(m),
                declares: declares.into_iter().collect(),
                passes_on: vars,
                functions,
            }
        })
        .collect()
}

/// For `drics test`: the modules' parsed source, so tools can find a module by path.
pub fn find<'l>(l: &'l Loaded, path: &str) -> Option<&'l Module> {
    l.modules.iter().find(|m| m.path == path)
}
