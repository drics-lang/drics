//! `drics semver OLD NEW` (RFC 0012, A.4): the API diff of two versions of one package, and
//! the version number the changes need. `drics publish` will refuse a version that is too
//! small with the same check (E288).
//!
//! The API of a package is every `pub` item of its own modules (not of its dependencies or
//! of the standard library). Each change is one of:
//!
//! - **major**: an item removed (or no longer `pub`, or renamed); a parameter, return or
//!   field type changed; type parameters changed; **an effect added to `uses`**; a
//!   `requires` added (stronger) or an `ensures` dropped (weaker); a field or a variant
//!   added to or removed from a `pub` type, which callers build and match;
//! - **minor**: a new `pub` item; an effect dropped; a `requires` dropped (weaker); an
//!   `ensures` added (stronger);
//! - **patch**: anything else that changed the package's source, such as a body.
//!
//! Contracts are compared as written (syntactically): a clause written differently counts
//! as one dropped and one added, which can only make the verdict stricter. Type parameters
//! are compared by position, so renaming `T` to `U` is no change.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use crate::ast::*;
use crate::diag::{Diag, json_str};
use crate::modules::Loaded;

/// How large a change is, in semantic-version terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bump {
    Patch,
    Minor,
    Major,
}

impl Bump {
    pub fn word(self) -> &'static str {
        match self {
            Bump::Patch => "patch",
            Bump::Minor => "minor",
            Bump::Major => "major",
        }
    }
}

/// One change to the API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub bump: Bump,
    /// The module, as its users import it: `csvquery` or `csvquery.sheet`.
    pub module: String,
    /// The item: `fn run`, `type Table`, `enum Shape`.
    pub item: String,
    /// What happened to it, as a sentence that follows the item.
    pub what: String,
}

impl Change {
    pub fn text(&self) -> String {
        format!("{}: {} {}", self.module, self.item, self.what)
    }
}

/// A `pub` item, reduced to what its users depend on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    Fn {
        names: Vec<String>,
        bounds: Vec<Vec<String>>,
        params: Vec<String>,
        ret: String,
        uses: Vec<String>,
        requires: Vec<String>,
        ensures: Vec<String>,
    },
    Type {
        names: Vec<String>,
        bounds: Vec<Vec<String>>,
        fields: Vec<(String, String)>,
    },
    Enum {
        names: Vec<String>,
        bounds: Vec<Vec<String>>,
        variants: Vec<(String, String)>,
    },
}

impl Entry {
    fn kind(&self) -> &'static str {
        match self {
            Entry::Fn { .. } => "fn",
            Entry::Type { .. } => "type",
            Entry::Enum { .. } => "enum",
        }
    }
}

/// The API of one version of a package.
#[derive(Debug, Default)]
pub struct Api {
    pub name: String,
    pub version: String,
    /// By (module, name): types and enums share one name space, functions another.
    items: BTreeMap<(String, String), Entry>,
    /// Each module's source text, to tell a patch from no change at all.
    texts: BTreeMap<String, String>,
}

/// A type as written, with each type parameter replaced by its position (`$0`, `$1`).
fn ty(t: &TypeRef, tps: &[String]) -> String {
    let name = match tps.iter().position(|p| *p == t.name) {
        Some(i) if t.args.is_empty() => format!("${i}"),
        _ => t.name.clone(),
    };
    let args: Vec<String> = t.args.iter().map(|a| ty(a, tps)).collect();
    if t.is_fn() {
        let (ret, ps) = args.split_last().unwrap();
        let mut s = format!("Fn({}) -> {ret}", ps.join(", "));
        if !t.uses.is_empty() {
            s.push_str(&format!(" uses {}", t.uses.join(", ")));
        }
        return s;
    }
    if args.is_empty() {
        name
    } else {
        format!("{name}<{}>", args.join(", "))
    }
}

/// The type parameters' names, and each one's bounds, sorted.
fn tparams(ps: &[TypeParam]) -> (Vec<Vec<String>>, Vec<String>) {
    let names = ps.iter().map(|p| p.name.clone()).collect();
    let bounds = ps
        .iter()
        .map(|p| {
            let mut bs: Vec<String> = p.bounds.iter().map(|(b, _)| b.clone()).collect();
            bs.sort();
            bs.dedup();
            bs
        })
        .collect();
    (bounds, names)
}

/// `<T: Ord, U>`.
fn tparams_text(bounds: &[Vec<String>], names: &[String]) -> String {
    let parts: Vec<String> = names
        .iter()
        .zip(bounds)
        .map(|(n, b)| {
            if b.is_empty() {
                n.clone()
            } else {
                format!("{n}: {}", b.join(" + "))
            }
        })
        .collect();
    format!("<{}>", parts.join(", "))
}

/// The changes to an item's type parameters: a different number is major, an added bound
/// is major (fewer types are accepted), a dropped bound minor.
fn tparam_changes(
    (b0, n0): (&[Vec<String>], &[String]),
    (b1, n1): (&[Vec<String>], &[String]),
    out: &mut Vec<(Bump, String)>,
) {
    if b0.len() != b1.len() {
        let show = |b: &[Vec<String>], n: &[String]| {
            if b.is_empty() {
                "none".to_string()
            } else {
                format!("`{}`", tparams_text(b, n))
            }
        };
        out.push((
            Bump::Major,
            format!(
                "changes its type parameters from {} to {}",
                show(b0, n0),
                show(b1, n1)
            ),
        ));
        return;
    }
    for (i, (x, y)) in b0.iter().zip(b1).enumerate() {
        for b in y.iter().filter(|b| !x.contains(b)) {
            out.push((
                Bump::Major,
                format!("adds the bound `{b}` to its type parameter `{}`", n1[i]),
            ));
        }
        for b in x.iter().filter(|b| !y.contains(b)) {
            out.push((
                Bump::Minor,
                format!("drops the bound `{b}` from its type parameter `{}`", n1[i]),
            ));
        }
    }
}

/// Shows a type written with positions using the new version's own parameter names.
fn named(s: &str, names: &[String]) -> String {
    let mut out = s.to_string();
    for (i, n) in names.iter().enumerate().rev() {
        out = out.replace(&format!("${i}"), n);
    }
    out
}

fn add_program(api: &mut Api, module: &str, p: &Program) {
    for f in p.fns.iter().filter(|f| f.is_pub) {
        let (tp, names) = tparams(&f.type_params);
        let mut uses: Vec<String> = f.uses.iter().map(|(u, _)| u.clone()).collect();
        uses.sort();
        uses.dedup();
        api.items.insert(
            (module.to_string(), format!("fn {}", f.name)),
            Entry::Fn {
                names: names.clone(),
                bounds: tp,
                params: f.params.iter().map(|x| ty(&x.ty, &names)).collect(),
                ret: f
                    .ret
                    .as_ref()
                    .map(|r| ty(r, &names))
                    .unwrap_or_else(|| "Unit".into()),
                uses,
                requires: f.requires.iter().map(|c| c.text.clone()).collect(),
                ensures: f.ensures.iter().map(|c| c.text.clone()).collect(),
            },
        );
    }
    for t in p.types.iter().filter(|t| t.is_pub) {
        let (tp, names) = tparams(&t.type_params);
        api.items.insert(
            (module.to_string(), format!("type {}", t.name)),
            Entry::Type {
                names: names.clone(),
                bounds: tp,
                fields: t
                    .fields
                    .iter()
                    .map(|(n, x)| (n.clone(), ty(x, &names)))
                    .collect(),
            },
        );
    }
    for e in p.enums.iter().filter(|e| e.is_pub) {
        let (tp, names) = tparams(&e.type_params);
        api.items.insert(
            (module.to_string(), format!("type {}", e.name)),
            Entry::Enum {
                names: names.clone(),
                bounds: tp,
                variants: e
                    .variants
                    .iter()
                    .map(|v| {
                        let fs: Vec<String> = v.fields.iter().map(|x| ty(x, &names)).collect();
                        (v.name.clone(), fs.join(", "))
                    })
                    .collect(),
            },
        );
    }
}

/// The API of a loaded package: its own modules' `pub` items, the ones `loaded` reached.
pub fn api(loaded: &Loaded) -> Result<Api, String> {
    let man = loaded
        .manifest
        .as_ref()
        .ok_or("it has no drics.toml, so it is not a package")?;
    let mut out = Api {
        name: man.name.clone().unwrap_or_default(),
        version: man.version.clone().unwrap_or_default(),
        ..Api::default()
    };
    add_loaded(&mut out, loaded);
    Ok(out)
}

/// Adds the package's own modules of `loaded` that `api` does not have yet. The package's
/// `lib.drc` is shown by the package's name, its `m.drc` as `name.m`, as users import them.
fn add_loaded(api: &mut Api, loaded: &Loaded) {
    for m in &loaded.modules {
        let (file, _, text) = loaded.file.file(m.index);
        if m.package.is_some() || file.starts_with("<std>") {
            continue;
        }
        let module = if m.path == "lib" {
            api.name.clone()
        } else {
            format!("{}.{}", api.name, m.path)
        };
        if api.texts.contains_key(&module) {
            continue;
        }
        api.texts.insert(module.clone(), text.to_string());
        if let Some(p) = &m.ast {
            add_program(api, &module, p);
        }
    }
}

/// Loads a package and checks it; the diagnostics are printed if it does not check.
fn checked(path: &str) -> Result<Loaded, String> {
    let loaded = crate::modules::load(path)?;
    if loaded.diags.iter().any(|d| d.is_error()) {
        eprintln!(
            "{}",
            crate::testrun::render(&loaded.diags, &loaded.file, false)
        );
        return Err(format!(
            "{path} does not check, so its API cannot be compared"
        ));
    }
    Ok(loaded)
}

/// The whole API of the package whose `lib.drc` (or other entry) is `entry`: every module
/// of the package, including those its entry does not import, which users can still
/// import (`geo.shape`). Also gives the entry's load, for messages about its drics.toml.
pub fn api_of(entry: &str) -> Result<(Loaded, Api), String> {
    let loaded = checked(entry)?;
    let mut out = api(&loaded).map_err(|e| format!("{entry}: {e}"))?;
    let root = loaded
        .manifest_file
        .as_deref()
        .and_then(|m| std::path::Path::new(m).parent())
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    for m in crate::modules::package_modules(&root) {
        let shown = if m == "lib" {
            out.name.clone()
        } else {
            format!("{}.{m}", out.name)
        };
        if out.texts.contains_key(&shown) {
            continue;
        }
        let file = root.join(format!("{}.drc", m.replace('.', "/")));
        let more = checked(&file.to_string_lossy())?;
        add_loaded(&mut out, &more);
    }
    Ok((loaded, out))
}

fn list(xs: &[String]) -> String {
    xs.iter()
        .map(|x| format!("`{x}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn params_text(ps: &[String]) -> String {
    format!("({})", ps.join(", "))
}

/// What changed in one item that both versions have. Types are compared with type
/// parameters by position and shown with each version's own names.
fn item_changes(old: &Entry, new: &Entry, out: &mut Vec<(Bump, String)>) {
    use Bump::*;
    match (old, new) {
        (
            Entry::Fn {
                names: n0,
                bounds: t0,
                params: p0,
                ret: r0,
                uses: u0,
                requires: q0,
                ensures: e0,
            },
            Entry::Fn {
                names: n1,
                bounds: t1,
                params: p1,
                ret: r1,
                uses: u1,
                requires: q1,
                ensures: e1,
            },
        ) => {
            tparam_changes((t0, n0), (t1, n1), out);
            if p0 != p1 {
                out.push((
                    Major,
                    format!(
                        "changes its parameter types from `{}` to `{}`",
                        named(&params_text(p0), n0),
                        named(&params_text(p1), n1)
                    ),
                ));
            }
            if r0 != r1 {
                out.push((
                    Major,
                    format!(
                        "changes its return type from `{}` to `{}`",
                        named(r0, n0),
                        named(r1, n1)
                    ),
                ));
            }
            let gained: Vec<String> = u1.iter().filter(|u| !u0.contains(u)).cloned().collect();
            let dropped: Vec<String> = u0.iter().filter(|u| !u1.contains(u)).cloned().collect();
            if !gained.is_empty() {
                let s = if gained.len() == 1 { "" } else { "s" };
                out.push((Major, format!("gains the effect{s} {}", list(&gained))));
            }
            if !dropped.is_empty() {
                let s = if dropped.len() == 1 { "" } else { "s" };
                out.push((Minor, format!("drops the effect{s} {}", list(&dropped))));
            }
            for q in q1.iter().filter(|q| !q0.contains(q)) {
                out.push((Major, format!("gains `requires {q}` (stronger)")));
            }
            for q in q0.iter().filter(|q| !q1.contains(q)) {
                out.push((Minor, format!("drops `requires {q}` (weaker)")));
            }
            for e in e0.iter().filter(|e| !e1.contains(e)) {
                out.push((Major, format!("drops `ensures {e}` (weaker)")));
            }
            for e in e1.iter().filter(|e| !e0.contains(e)) {
                out.push((Minor, format!("gains `ensures {e}` (stronger)")));
            }
        }
        (
            Entry::Type {
                names: n0,
                bounds: t0,
                fields: f0,
            },
            Entry::Type {
                names: n1,
                bounds: t1,
                fields: f1,
            },
        )
        | (
            Entry::Enum {
                names: n0,
                bounds: t0,
                variants: f0,
            },
            Entry::Enum {
                names: n1,
                bounds: t1,
                variants: f1,
            },
        ) => {
            let what = if matches!(old, Entry::Type { .. }) {
                "field"
            } else {
                "variant"
            };
            tparam_changes((t0, n0), (t1, n1), out);
            let m0: BTreeMap<&String, &String> = f0.iter().map(|(n, t)| (n, t)).collect();
            let m1: BTreeMap<&String, &String> = f1.iter().map(|(n, t)| (n, t)).collect();
            for (n, t) in &m0 {
                match m1.get(n) {
                    None => out.push((Major, format!("loses the {what} `{n}`"))),
                    Some(t1) if t1 != t => {
                        let (a, b) = (named(t, n0), named(t1, n1));
                        out.push((
                            Major,
                            if what == "field" {
                                format!("changes the field `{n}` from `{a}` to `{b}`")
                            } else {
                                format!("changes the variant `{n}` from `{n}({a})` to `{n}({b})`")
                            },
                        ))
                    }
                    _ => {}
                }
            }
            for n in m1.keys().filter(|n| !m0.contains_key(*n)) {
                let by = if what == "field" { "build" } else { "match" };
                out.push((
                    Major,
                    format!("gains the {what} `{n}` (code that can {by} it must change)"),
                ));
            }
        }
        _ => out.push((
            Major,
            format!("changes from a `{}` to an `{}`", old.kind(), new.kind()),
        )),
    }
}

/// Every change from `old` to `new`, the largest first, then by module and item.
pub fn diff(old: &Api, new: &Api) -> Vec<Change> {
    let mut out = vec![];
    let keys: BTreeSet<&(String, String)> = old.items.keys().chain(new.items.keys()).collect();
    for key in keys {
        let (module, item) = key;
        let mut found = vec![];
        match (old.items.get(key), new.items.get(key)) {
            (Some(_), None) => {
                let gone = if new.texts.contains_key(module) {
                    "is removed, or no longer `pub`"
                } else {
                    "is removed with its module"
                };
                found.push((Bump::Major, gone.to_string()));
            }
            (None, Some(_)) => found.push((Bump::Minor, "is new".to_string())),
            (Some(a), Some(b)) => item_changes(a, b, &mut found),
            (None, None) => {}
        }
        for (bump, what) in found {
            out.push(Change {
                bump,
                module: module.clone(),
                item: item.clone(),
                what,
            });
        }
    }
    if out.is_empty() {
        let modules: BTreeSet<&String> = old.texts.keys().chain(new.texts.keys()).collect();
        for m in modules {
            if old.texts.get(m) != new.texts.get(m) {
                out.push(Change {
                    bump: Bump::Patch,
                    module: m.clone(),
                    item: "the module".into(),
                    what: "changes, but none of its `pub` signatures do".into(),
                });
            }
        }
    }
    out.sort_by(|a, b| {
        b.bump
            .cmp(&a.bump)
            .then_with(|| (&a.module, &a.item).cmp(&(&b.module, &b.item)))
    });
    out
}

/// `1.2.3` (and any `-pre` or `+build` part, which is ignored) as three numbers.
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    let r = (it.next()??, it.next()??, it.next()??);
    it.next().is_none().then_some(r)
}

/// The smallest version after `old` that a change of size `bump` allows. For `0.y.z` the
/// minor counts as the major, as in Cargo (RFC 0012, A.1): a major change needs `0.(y+1).0`
/// and a minor one `0.y.(z+1)`.
pub fn needed(old: (u64, u64, u64), bump: Bump) -> (u64, u64, u64) {
    let (a, b, c) = old;
    match (bump, a) {
        (Bump::Major, 0) => (0, b + 1, 0),
        (Bump::Major, _) => (a + 1, 0, 0),
        (Bump::Minor, 0) | (Bump::Patch, _) => (a, b, c + 1),
        (Bump::Minor, _) => (a, b + 1, 0),
    }
}

/// True if `new` is a large enough step from `old` for a change of size `bump`.
pub fn allows(old: (u64, u64, u64), new: (u64, u64, u64), bump: Bump) -> bool {
    let at_least = needed(old, bump);
    // Within the same compatibility line, any later version will do; a step to a later
    // line (a new major, or a new minor of 0.y) allows every change.
    let line = |v: (u64, u64, u64)| if v.0 == 0 { (0, v.1) } else { (v.0, 0) };
    if line(new) > line(old) {
        return true;
    }
    line(new) == line(at_least) && new >= at_least
}

fn show((a, b, c): (u64, u64, u64)) -> String {
    format!("{a}.{b}.{c}")
}

/// Where `version = "..."` is in a loaded package's drics.toml, as an offset into its
/// `SourceFile`.
fn version_at(loaded: &Loaded) -> usize {
    let last = loaded.file.len().saturating_sub(1);
    let (_, base, text) = loaded.file.file(last);
    let mut off = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("version") {
            return base + off + (line.len() - line.trim_start().len());
        }
        off += line.len();
    }
    base
}

/// `drics semver OLD NEW [--json]`: prints the API diff of two versions of one package,
/// each named by its entry file, and the version the changes need. Exit 1 (E288) if the
/// version in NEW's drics.toml is too small; 2 if either cannot be read or checked.
pub fn command(old: &str, new: &str, json: bool) -> ExitCode {
    let ((_, a), (nl, b)) = match (api_of(old), api_of(new)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if a.name != b.name {
        eprintln!(
            "error: drics semver compares two versions of one package, but these are `{}` and `{}`",
            a.name, b.name
        );
        return ExitCode::from(2);
    }
    let (Some(va), Some(vb)) = (parse_version(&a.version), parse_version(&b.version)) else {
        eprintln!("error: both drics.toml files need a version, such as \"0.1.0\"");
        return ExitCode::from(2);
    };
    let changes = diff(&a, &b);
    let bump = changes.iter().map(|c| c.bump).max();
    let need = bump.map(|k| needed(va, k));
    let ok = match bump {
        None => true,
        Some(k) => allows(va, vb, k),
    };
    let diag = (!ok).then(|| {
        let k = bump.unwrap();
        let first = changes.iter().find(|c| c.bump == k).unwrap();
        let line = if va.0 == 0 && k == Bump::Major {
            " (for 0.y.z, the minor counts as the major)"
        } else {
            ""
        };
        Diag::error(
            "E288",
            format!(
                "version {} is too small: {} is a {} change, which needs {} or later{line}",
                b.version,
                first.text(),
                k.word(),
                show(need.unwrap()),
            ),
            version_at(&nl),
        )
        .with_note(format!(
            "{} change(s) since {} {}; `drics semver` lists them all",
            changes.len(),
            a.name,
            a.version
        ))
        .with_fix(format!("version = \"{}\"", show(need.unwrap())))
    });
    if json {
        let cs: Vec<String> = changes
            .iter()
            .map(|c| {
                format!(
                    "{{\"bump\":{},\"module\":{},\"item\":{},\"change\":{}}}",
                    json_str(c.bump.word()),
                    json_str(&c.module),
                    json_str(&c.item),
                    json_str(&c.what)
                )
            })
            .collect();
        let ds: Vec<Diag> = diag.iter().cloned().collect();
        println!(
            "{{\"package\":{},\"old\":{},\"new\":{},\"needs\":{},\"at_least\":{},\"ok\":{ok},\"changes\":[{}],\"diagnostics\":{}}}",
            json_str(&a.name),
            json_str(&a.version),
            json_str(&b.version),
            bump.map(|k| json_str(k.word()))
                .unwrap_or_else(|| "null".into()),
            need.map(|v| json_str(&show(v)))
                .unwrap_or_else(|| "null".into()),
            cs.join(","),
            crate::diag::render_json(&ds, &nl.file)
                .strip_prefix("{\"diagnostics\":")
                .and_then(|r| r.strip_suffix('}'))
                .unwrap_or("[]")
        );
    } else {
        println!("{} {} -> {}", a.name, a.version, b.version);
        for c in &changes {
            println!("  {:<5}  {}", c.bump.word(), c.text());
        }
        match (bump, need) {
            (Some(k), Some(v)) => println!(
                "a {} change: it needs {} or later, and drics.toml says {}",
                k.word(),
                show(v),
                b.version
            ),
            _ => println!("no change"),
        }
        if let Some(d) = &diag {
            eprintln!("{}", crate::diag::render_human(d, &nl.file));
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needed_and_allows_follow_cargo_for_zero_majors() {
        assert_eq!(needed((1, 4, 2), Bump::Major), (2, 0, 0));
        assert_eq!(needed((1, 4, 2), Bump::Minor), (1, 5, 0));
        assert_eq!(needed((1, 4, 2), Bump::Patch), (1, 4, 3));
        assert_eq!(needed((0, 3, 1), Bump::Major), (0, 4, 0));
        assert_eq!(needed((0, 3, 1), Bump::Minor), (0, 3, 2));
        assert!(allows((1, 4, 2), (2, 0, 0), Bump::Major));
        assert!(!allows((1, 4, 2), (1, 9, 0), Bump::Major));
        assert!(allows((1, 4, 2), (1, 4, 9), Bump::Patch));
        assert!(!allows((1, 4, 2), (1, 4, 9), Bump::Minor));
        assert!(!allows((1, 4, 2), (1, 4, 2), Bump::Patch));
        assert!(!allows((1, 4, 2), (1, 3, 0), Bump::Patch));
        assert!(allows((0, 3, 1), (0, 4, 0), Bump::Major));
        assert!(allows((0, 3, 1), (1, 0, 0), Bump::Major));
        assert!(!allows((0, 3, 1), (0, 3, 5), Bump::Major));
        assert!(allows((0, 3, 1), (0, 3, 2), Bump::Minor));
        assert_eq!(parse_version("1.2.3-rc.1"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.2"), None);
    }
}
