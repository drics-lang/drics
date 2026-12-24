//! Find references and rename (RFC 0012, B.1, 0.9.23): every place a local variable,
//! parameter, function, type, enum, variant or record field is written, across the
//! files of the program, found by resolving each word of the same spelling with the
//! lookup that hover and go to definition use, so a name means here what it means
//! there.
//!
//! A program has no single entry an editor knows of, so the server loads one program
//! from the buffer the cursor is in, and one from every other `.drc` file under the
//! program's root (open buffers first), and keeps those that contain the definition.
//!
//! A rename is refused, with the reason, when the new name is not a name or is a
//! keyword, changes the case of the first letter (which tells a variant or type from a
//! variable), is taken in the same scope or module, would shadow or be shadowed by
//! another name, or when the name is built in, in the standard library, a module, or
//! outside the program's root (a dependency). Last, the edited program is checked
//! again: a rename that adds an error is refused with that error.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::lexer::{Tok, is_keyword, lex};

use super::analysis::{
    Analysis, Doc, Docs, Range, analyze, canon, is_drics, path_to_uri, uri_to_path,
};
use super::nav::{
    Found, Item, Unit, decl_binds, ident, is, item, literal_field, lookup, record_literal_name,
    tokens, units, word_from,
};
use super::pos::Enc;

/// What a name is: where it is defined, as the URI of the file and the byte offset of the
/// name in it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    uri: String,
    start: usize,
    name: String,
    /// "function", "type", "enum", "variant", "field", or the kind of a local
    /// ("variable", "parameter", "loop variable", "pattern variable").
    what: &'static str,
}

impl Target {
    fn is_local(&self) -> bool {
        matches!(
            self.what,
            "variable" | "parameter" | "loop variable" | "pattern variable"
        )
    }
}

/// `R { a }`, short for `R { a: a }`: renaming the field writes `b: a`, renaming the
/// variable `a: b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Short {
    No,
    Field,
    Value,
}

/// A place where the target is written: global offsets in one analysis.
#[derive(Debug, Clone, Copy)]
struct Occ {
    file: usize,
    start: usize,
    end: usize,
    /// False when the word could be the target or another field of the same name.
    exact: bool,
    short: Short,
}

/// The candidates for the word at the global offset `off` of file `file`, and the
/// word's offsets; `Err` with the reason when it is a name that cannot be renamed.
type Resolved = Result<(Vec<Target>, (usize, usize)), String>;

fn resolve(an: &Analysis, docs: &Docs, us: &[Unit], file: usize, off: usize) -> Option<Resolved> {
    let lk = lookup(an, docs, us, file, off)?;
    let all = &an.loaded.file.text;
    let at = |f: usize, global: usize| (an.uris[f].clone(), global - an.base(f));
    let in_std = |u: &Unit| u.path == "std" || u.path.starts_with("std.");
    let word = &all[lk.word.0..lk.word.1];
    let targets = match lk.found {
        Found::Module(_) => {
            return Some(Err(format!(
                "`{word}` is a module; rename its file and its `import` lines instead"
            )));
        }
        Found::Builtin(f) => {
            return Some(Err(format!(
                "`{}` is built into Drics and cannot be renamed",
                f.name
            )));
        }
        Found::Item(ui, it) => {
            let u = &us[ui];
            if in_std(u) {
                return Some(Err(format!(
                    "`{}` is in the standard library (`{}`) and cannot be renamed",
                    it.name(),
                    u.path
                )));
            }
            let s = word_from(all, it.at(), it.name());
            let (uri, start) = at(u.file, s);
            let what = match it {
                Item::Fn(_) => "function",
                Item::Type(_) => "type",
                Item::Enum(_) => "enum",
                Item::Variant(..) => "variant",
            };
            vec![Target {
                uri,
                start,
                name: it.name().to_string(),
                what,
            }]
        }
        Found::Local(b) => {
            let (uri, start) = at(file, b.at);
            vec![Target {
                uri,
                start,
                name: b.name.clone(),
                what: b.kind,
            }]
        }
        Found::Field(name, cands) => {
            let mut out = vec![];
            for (ui, t) in cands {
                let u = &us[ui];
                if in_std(u) {
                    return Some(Err(format!(
                        "`{name}` is a field of `{}` in the standard library (`{}`) and cannot be renamed",
                        t.name, u.path
                    )));
                }
                let open = all[t.at..].find('{').map_or(t.at, |i| t.at + i);
                let (uri, start) = at(u.file, word_from(all, open, &name));
                out.push(Target {
                    uri,
                    start,
                    name: name.clone(),
                    what: "field",
                });
            }
            out
        }
    };
    Some(Ok((targets, lk.word)))
}

/// Every place `t` is written in the program of `an`.
fn occurrences(an: &Analysis, docs: &Docs, us: &[Unit], t: &Target) -> Vec<Occ> {
    let mut out = vec![];
    let mut done: Vec<usize> = vec![];
    for (cur, u) in us.iter().enumerate() {
        // A program of one file has a unit for each of its parts, all in file 0.
        if done.contains(&u.file) {
            continue;
        }
        done.push(u.file);
        let f = u.file;
        let toks = tokens(an.text(f), an.base(f));
        for (k, tok) in toks.iter().enumerate() {
            if ident(Some(tok)) != Some(t.name.as_str()) {
                continue;
            }
            let prev = k.checked_sub(1).and_then(|i| toks.get(i));
            let next = toks.get(k + 1);
            let shorthand = (is(prev, &Tok::LBrace) || is(prev, &Tok::Comma))
                && (is(next, &Tok::Comma) || is(next, &Tok::RBrace));
            let rec = if shorthand {
                record_literal_name(&toks, k)
                    .and_then(|r| literal_field(us, cur, &r, &t.name).map(|x| (r, x)))
            } else {
                None
            };
            if let Some((_, (ui, td))) = rec
                && t.what == "field"
            {
                let all = &an.loaded.file.text;
                let open = all[td.at..].find('{').map_or(td.at, |i| td.at + i);
                let s = word_from(all, open, &t.name);
                let file = us[ui].file;
                if an.uris[file] == t.uri && s - an.base(file) == t.start {
                    out.push(Occ {
                        file: f,
                        start: tok.start,
                        end: tok.end,
                        exact: true,
                        short: Short::Field,
                    });
                }
                continue;
            }
            let Some(Ok((cands, _))) = resolve(an, docs, us, f, tok.start) else {
                continue;
            };
            if !cands.contains(t) {
                continue;
            }
            out.push(Occ {
                file: f,
                start: tok.start,
                end: tok.end,
                exact: cands.len() == 1,
                short: if rec.is_some() {
                    Short::Value
                } else {
                    Short::No
                },
            });
        }
    }
    out
}

// ---------- the programs a name may be used in ----------

/// The most `.drc` files under a root that are loaded as entries.
const MAX_ENTRIES: usize = 200;

/// The root of the program of `path`: the nearest directory above with a `drics.toml`,
/// else the file's directory.
fn root_of(path: &Path) -> PathBuf {
    let dir = path.parent().unwrap_or(Path::new("."));
    for anc in dir.ancestors() {
        if anc.join("drics.toml").is_file() {
            return anc.to_path_buf();
        }
    }
    dir.to_path_buf()
}

/// The `.drc` files under `dir`, in a stable order, skipping hidden directories and
/// `target`.
fn drc_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if out.len() >= MAX_ENTRIES {
            return;
        }
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
        let name = name.unwrap_or_default();
        if p.is_dir() {
            if depth > 0 && !name.starts_with('.') && name != "target" {
                drc_files(&p, depth - 1, out);
            }
        } else if p.extension().is_some_and(|e| e == "drc") {
            out.push(p);
        }
    }
}

/// The program of the buffer `uri`, then those of the other `.drc` buffers and files
/// under its root, each with the URI of its entry and its text.
struct Programs {
    /// The entries: URI and text.
    entries: Vec<(String, String)>,
    root: Option<PathBuf>,
}

fn programs(docs: &Docs, uri: &str) -> Programs {
    let mut entries = vec![];
    let Some(doc) = docs.get(uri) else {
        return Programs {
            entries,
            root: None,
        };
    };
    entries.push((uri.to_string(), doc.text.clone()));
    let Some(path) = uri_to_path(uri) else {
        return Programs {
            entries,
            root: None,
        };
    };
    let root = canon(&root_of(&path));
    let mut seen = vec![canon(&path)];
    for (u, d) in docs {
        if u == uri || !is_drics(u) {
            continue;
        }
        if let Some(p) = uri_to_path(u)
            && canon(&p).starts_with(&root)
        {
            seen.push(canon(&p));
            entries.push((u.clone(), d.text.clone()));
        }
    }
    let mut files = vec![];
    drc_files(&root, 4, &mut files);
    for p in files {
        let k = canon(&p);
        if seen.contains(&k) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&p) {
            seen.push(k.clone());
            entries.push((path_to_uri(&k), text));
        }
    }
    Programs {
        entries,
        root: Some(root),
    }
}

/// The program loaded from an entry, with its text in place of the buffer's.
fn load(docs: &Docs, uri: &str, text: &str) -> Option<Analysis> {
    analyze(docs, uri, Some(text))
}

/// True when every file of the program parsed.
fn parsed(an: &Analysis) -> bool {
    if an.loaded.is_single() {
        an.loaded.prog.is_some()
    } else {
        an.loaded.modules.iter().all(|m| m.ast.is_some())
    }
}

/// A place in a file, as `file.drc:3`.
fn place(an: &Analysis, global: usize) -> String {
    let (f, _) = an.local(global);
    let name = an.loaded.file.file(f).0;
    let shown = Path::new(name)
        .file_name()
        .map_or(name.to_string(), |n| n.to_string_lossy().into_owned());
    format!("{shown}:{}", an.loaded.file.line_col(global).0)
}

/// What is at the cursor, for `prepareRename`: the word's range and the name, or the
/// reason it cannot be renamed. `Ok(None)` when there is no name there.
pub fn prepare(
    docs: &Docs,
    uri: &str,
    off: usize,
    enc: Enc,
) -> Result<Option<(Range, String)>, String> {
    let Some(an) = analyze(docs, uri, None).filter(|_| is_drics(uri)) else {
        return Ok(None);
    };
    let us = units(&an);
    match resolve(&an, docs, &us, 0, off) {
        None => Ok(None),
        Some(Err(why)) => Err(why),
        Some(Ok((cands, (a, b)))) => {
            let name = cands.first().map(|t| t.name.clone()).unwrap_or_default();
            Ok(Some((an.range(a, b, enc).1, name)))
        }
    }
}

/// The analyses that hold the target, with the places it is written in each.
type Holding = Vec<(Analysis, Vec<Occ>)>;

/// The target at the cursor, and every program that holds it with its occurrences.
fn gather(
    docs: &Docs,
    uri: &str,
    off: usize,
) -> Result<Option<(Vec<Target>, Holding, Programs)>, String> {
    if !is_drics(uri) {
        return Ok(None);
    }
    let progs = programs(docs, uri);
    let mut found: Holding = vec![];
    let mut targets = None;
    for (i, (u, text)) in progs.entries.iter().enumerate() {
        // A local is written only in its own function: the other programs are not loaded.
        if targets
            .as_ref()
            .is_some_and(|ts: &Vec<Target>| ts.iter().all(Target::is_local))
        {
            break;
        }
        let Some(an) = load(docs, u, text) else {
            continue;
        };
        if i == 0 {
            let us = units(&an);
            match resolve(&an, docs, &us, 0, off) {
                None => return Ok(None),
                Some(Err(why)) => return Err(why),
                Some(Ok((cands, _))) => targets = Some(cands),
            }
        }
        let Some(ts) = &targets else {
            return Ok(None);
        };

        if !ts.iter().any(|t| an.uris.contains(&t.uri)) {
            continue;
        }
        let occs = {
            let us = units(&an);
            ts.iter()
                .flat_map(|t| occurrences(&an, docs, &us, t))
                .collect()
        };
        found.push((an, occs));
    }
    Ok(targets.map(|t| (t, found, progs)))
}

/// Every place the name at the cursor is written, as (URI, range), sorted; the
/// definition too when `with_decl`.
pub fn references(
    docs: &Docs,
    uri: &str,
    off: usize,
    enc: Enc,
    with_decl: bool,
) -> Result<Vec<(String, Range)>, String> {
    let Some((targets, found, _)) = gather(docs, uri, off)? else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for (an, occs) in &found {
        for o in occs {
            let (f, r) = an.range(o.start, o.end, enc);
            let local = o.start - an.base(f);
            let decl = targets
                .iter()
                .any(|t| t.uri == an.uris[f] && t.start == local);
            if decl && !with_decl {
                continue;
            }
            out.push((an.uris[f].clone(), r));
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// The edits that rename the name at the cursor to `new`, as (URI, range, text), or the
/// reason the rename is refused.
pub fn rename(
    docs: &Docs,
    uri: &str,
    off: usize,
    new: &str,
    enc: Enc,
) -> Result<Vec<(String, Range, String)>, String> {
    let Some((targets, found, progs)) = gather(docs, uri, off)? else {
        return Err("there is no name to rename here".into());
    };
    let Some(t) = targets.first() else {
        return Err("there is no name to rename here".into());
    };
    let old = t.name.as_str();
    check_name(t, new)?;
    if new == old {
        return Ok(vec![]);
    }
    if targets.len() > 1 {
        let recs: Vec<String> = targets.iter().map(|t| t.uri.clone()).collect();
        return Err(format!(
            "`{old}` here could be the field of {} records; rename it where the record is declared, or give the variable a type",
            recs.len()
        ));
    }
    if let (Some(root), Some(p)) = (&progs.root, uri_to_path(&t.uri))
        && !canon(&p).starts_with(root)
    {
        return Err(format!(
            "`{old}` is defined outside the program's root, in a dependency, and cannot be renamed here"
        ));
    }
    // Edits by URI, as (local start, local end, text), and their LSP ranges.
    let mut by_uri: BTreeMap<String, Vec<(usize, usize, String, Range)>> = BTreeMap::new();
    for (an, occs) in &found {
        if !parsed(an) {
            return Err("a file of the program does not parse; fix its syntax errors first".into());
        }
        collisions(an, t, new, occs)?;
        for o in occs {
            if !o.exact {
                return Err(format!(
                    "`{old}` at {} could be this field or another field of the same name; give the variable a type, or rename by hand",
                    place(an, o.start)
                ));
            }
            let (f, r) = an.range(o.start, o.end, enc);
            let text = match o.short {
                Short::No => new.to_string(),
                Short::Field => format!("{new}: {old}"),
                Short::Value => format!("{old}: {new}"),
            };
            let base = an.base(f);
            let list = by_uri.entry(an.uris[f].clone()).or_default();
            if !list.iter().any(|(s, ..)| *s == o.start - base) {
                list.push((o.start - base, o.end - base, text, r));
            }
        }
    }
    recheck(docs, &progs, &found, &by_uri)?;
    let mut out = vec![];
    for (u, mut edits) in by_uri {
        edits.sort_by_key(|e| e.0);
        for (_, _, text, r) in edits {
            out.push((u.clone(), r, text));
        }
    }
    Ok(out)
}

/// The new name is a name, not a keyword, with the first letter's case of the old one.
fn check_name(t: &Target, new: &str) -> Result<(), String> {
    if is_keyword(new) {
        return Err(format!("`{new}` is a keyword"));
    }
    let one = matches!(
        lex(new, 0).as_deref(),
        Ok([tok, end]) if ident(Some(tok)) == Some(new) && end.tok == Tok::Eof
    );
    if !one || new.starts_with('$') {
        return Err(format!("`{new}` is not a name"));
    }
    let upper = |s: &str| s.starts_with(|c: char| c.is_uppercase());
    if upper(&t.name) != upper(new) {
        return Err(if upper(&t.name) {
            format!(
                "a {} is named with a capital letter; `{new}` starts with a small one",
                t.what
            )
        } else {
            format!(
                "a {} is named with a small letter; `{new}` starts with a capital one, as types and variants do",
                t.what
            )
        });
    }
    Ok(())
}

/// Built-in names a rename must not take: the prelude's variants and types.
const BUILTIN_NAMES: &[&str] = &[
    "Some", "None", "Ok", "Err", "Int", "Float", "Bool", "Str", "Bytes", "List", "Map", "Set",
    "Heap", "Option", "Result", "Fn", "Unit", "BigInt", "Tuple",
];

/// Refuses a rename that takes a name already used where the target is visible.
fn collisions(an: &Analysis, t: &Target, new: &str, occs: &[Occ]) -> Result<(), String> {
    let us = units(an);
    let all = &an.loaded.file.text;
    let Some(fi) = an.uris.iter().position(|u| *u == t.uri) else {
        return Ok(());
    };
    let Some(home) = us.iter().find(|u| u.file == fi) else {
        return Ok(());
    };
    let def = an.base(fi) + t.start;
    let taken_item = |u: &Unit| -> Option<String> {
        if let Some(it) = item(u.ast, new) {
            let what = match it {
                Item::Fn(_) => "a function",
                Item::Type(_) => "a type",
                Item::Enum(_) => "an enum",
                Item::Variant(..) => "a variant",
            };
            return Some(format!(
                "{what} (at {})",
                place(an, word_from(all, it.at(), new))
            ));
        }
        if u.ast.imports.iter().any(|i| i.name() == new) {
            return Some("the name of an imported module".into());
        }
        if crate::builtins::function(new).is_some() {
            return Some("a built-in function".into());
        }
        if BUILTIN_NAMES.contains(&new) {
            return Some("a built-in name".into());
        }
        None
    };
    if t.what == "field" {
        if let Some(td) = home.ast.types.iter().find(|td| {
            let open = all[td.at..].find('{').map_or(td.at, |i| td.at + i);
            word_from(all, open, &t.name) == def
        }) && td.fields.iter().any(|(f, _)| f == new)
        {
            return Err(format!("`{}` already has a field `{new}`", td.name));
        }
        return Ok(());
    }
    if t.is_local() {
        let toks = tokens(an.text(fi), an.base(fi));
        if let Some((_, binds)) = decl_binds(home, all, &toks, def)
            && let Some(b) = binds.iter().find(|b| b.name == new)
        {
            return Err(format!(
                "`{new}` is already a {} in this function (at {}); the rename would make one hide the other",
                b.kind,
                place(an, b.at)
            ));
        }
        if let Some(what) = taken_item(home) {
            return Err(format!("`{new}` is {what}; the {} would hide it", t.what));
        }
        return Ok(());
    }
    // An item: the name must be free in its module, and no local where it is used bare
    // may have the new name.
    if let Some(what) = taken_item(home) {
        return Err(format!("`{new}` is already {what} in this module"));
    }
    for o in occs {
        let Some(u) = us.iter().find(|u| u.file == o.file) else {
            continue;
        };
        let toks = tokens(an.text(o.file), an.base(o.file));
        let k = toks.iter().position(|x| x.start == o.start);
        let qualified = k.is_some_and(|k| k > 0 && is(toks.get(k - 1), &Tok::Dot));
        if qualified {
            continue;
        }
        if let Some((_, binds)) = decl_binds(u, all, &toks, o.start)
            && let Some(b) = binds.iter().find(|b| b.name == new)
        {
            return Err(format!(
                "the {} `{new}` at {} would hide the renamed {} used at {}",
                b.kind,
                place(an, b.at),
                t.what,
                place(an, o.start)
            ));
        }
    }
    Ok(())
}

/// Checks the renamed program again: a rename that adds an error is refused with it.
fn recheck(
    docs: &Docs,
    progs: &Programs,
    found: &Holding,
    by_uri: &BTreeMap<String, Vec<(usize, usize, String, Range)>>,
) -> Result<(), String> {
    // The text of every edited file, from its buffer or from disk.
    let mut after = docs.clone();
    for (u, edits) in by_uri {
        let before = match docs.get(u) {
            Some(d) => d.text.clone(),
            None => match progs.entries.iter().find(|(e, _)| e == u) {
                Some((_, t)) => t.clone(),
                None => match uri_to_path(u).and_then(|p| std::fs::read_to_string(p).ok()) {
                    Some(t) => t,
                    None => return Err(format!("cannot read {u}")),
                },
            },
        };
        let mut text = before;
        let mut es: Vec<&(usize, usize, String, Range)> = edits.iter().collect();
        es.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (s, e, t, _) in es {
            if *e > text.len() || *s > *e {
                return Err("the edits do not fit the file".into());
            }
            text.replace_range(*s..*e, t);
        }
        let version = docs.get(u).map_or(0, |d| d.version);
        after.insert(u.clone(), Doc { text, version });
    }
    let count = |an: &Analysis| -> BTreeMap<&'static str, usize> {
        let mut m = BTreeMap::new();
        for d in an.loaded.diags.iter().filter(|d| d.is_error()) {
            *m.entry(d.code).or_insert(0) += 1;
        }
        m
    };
    for (an, _) in found {
        let entry = &an.uris[0];
        let text = match after.get(entry) {
            Some(d) => d.text.clone(),
            None => match progs.entries.iter().find(|(e, _)| e == entry) {
                Some((_, t)) => t.clone(),
                None => continue,
            },
        };
        let Some(again) = load(&after, entry, &text) else {
            return Err("the renamed program cannot be loaded".into());
        };
        let (was, now) = (count(an), count(&again));
        for d in again.loaded.diags.iter().filter(|d| d.is_error()) {
            if now.get(d.code) > was.get(d.code) {
                return Err(format!(
                    "the rename would cause {}: {} ({})",
                    d.code,
                    d.msg,
                    place(&again, d.at)
                ));
            }
        }
    }
    Ok(())
}
