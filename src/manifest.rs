//! `drics.toml`, the package manifest (RFC 0009, section 9): the small part of TOML
//! that modules need, read by hand as `json.rs` reads JSON, so the crate keeps no
//! dependencies.
//!
//! ```toml
//! [package]
//! name = "shop"            # required: a module name
//! version = "0.1.0"        # required: a semantic version
//! effects = ["Io", "File"] # optional: the most any module may use
//! edition = "2026"         # optional: the edition (COMPATIBILITY.md §4); the first when absent
//!
//! [modules]                # optional: effect budgets (RFC 0009, 7.3)
//! "pricing" = []
//! "report.*" = []
//! "*" = []
//!
//! [dependencies]         # RFC 0012, A.1: local packages, by `path`, or a git commit
//! text_utils = { path = "../text_utils" }
//! csv = { git = "https://example.org/csv.git", rev = "<40 hex digits>" }
//!
//! [grants]                 # RFC 0012, A.1: what each dependency may do
//! "text_utils" = []
//! ```
//!
//! The grammar read: `# comments`, `[table]` lines, and `key = value` lines, where a key
//! is a bare word or a quoted string, and a value is a string, a list of strings (which
//! may span lines) or, under `[dependencies]`, an inline table `{ ... }`. Offsets in the
//! diagnostics are `base` plus the byte offset in the manifest, so the manifest can be
//! one of the files of a `diag::SourceFile`.

use crate::builtins;
use crate::diag::{Diag, Edit, closest};

/// The manifest, as far as the prototype reads it.
#[derive(Debug, Clone, Default)]
pub struct Manifest {
    pub name: Option<String>,
    pub version: Option<String>,
    /// The package's `effects`, and the line it is on.
    pub effects: Option<(Vec<String>, usize)>,
    /// The `[modules]` budgets, in the order written.
    pub budgets: Vec<Budget>,
    /// The package's `edition`, and the offset in the manifest of its value's opening
    /// `"` (COMPATIBILITY.md §4.3). None means the first edition.
    pub edition: Option<(String, usize)>,
    /// `[dependencies]` that name a source this release reads (RFC 0012, A.1).
    pub deps: Vec<Dep>,
    /// `[grants]`, in the order written.
    pub grants: Vec<Grant>,
}

/// One entry of `[dependencies]`: `text_utils = { path = "../text_utils" }`.
#[derive(Debug, Clone)]
pub struct Dep {
    /// The name the package is imported by.
    pub key: String,
    /// The `path`, as written, relative to the manifest's directory; empty for a git
    /// source.
    pub path: String,
    /// A `git` source: the URL and the full 40-digit commit in `rev`.
    pub git: Option<Git>,
    /// The offset of the key, and its line (from 1).
    pub at: usize,
    pub line: usize,
}

/// A `git` source (RFC 0012, A.1): `{ git = "https://...", rev = "<40 hex digits>" }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Git {
    pub url: String,
    pub rev: String,
}

impl Git {
    /// The lock's `source`: `git+URL#REV`.
    pub fn source(&self) -> String {
        format!("git+{}#{}", self.url, self.rev)
    }
}

/// True for a full commit: 40 lowercase hex digits.
pub fn is_commit(rev: &str) -> bool {
    rev.len() == 40
        && rev
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Why a git URL is refused, if it is: only `https://`, `ssh://` and `file://`, so no
/// argument to `git` and no transport that runs commands (`ext::`).
pub fn bad_git_url(url: &str) -> Option<&'static str> {
    if !["https://", "ssh://", "file://"]
        .iter()
        .any(|s| url.starts_with(s))
    {
        return Some("a git URL starts with `https://`, `ssh://` or `file://`");
    }
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\\')
    {
        return Some("a git URL has no spaces, quotes, backslashes or control characters");
    }
    None
}

/// One entry of `[grants]`: `"text_utils" = []`.
#[derive(Debug, Clone)]
pub struct Grant {
    pub key: String,
    /// The effects granted, as labels (`Net`); narrowed forms are refused for now.
    pub effects: Vec<String>,
    pub at: usize,
    pub line: usize,
}

impl Manifest {
    /// The grant of dependency `key`, if written.
    pub fn grant(&self, key: &str) -> Option<&Grant> {
        self.grants.iter().find(|g| g.key == key)
    }
}

/// One entry of `[modules]`: `"pricing" = []`.
#[derive(Debug, Clone)]
pub struct Budget {
    /// `pricing`, `report.*` or `*`.
    pub pattern: String,
    pub effects: Vec<String>,
    /// The line (from 1) and the offset of the entry.
    pub line: usize,
    pub at: usize,
}

impl Budget {
    /// True if the pattern matches the module path.
    pub fn matches(&self, path: &str) -> bool {
        match self.pattern.strip_suffix('*') {
            Some("") => true,
            Some(prefix) => path.starts_with(prefix),
            None => self.pattern == path,
        }
    }

    /// How specific the pattern is: an exact path beats every prefix, and a longer
    /// prefix a shorter one; `*` is the least specific.
    fn rank(&self) -> (bool, usize) {
        (!self.pattern.ends_with('*'), self.pattern.len())
    }
}

/// The budget that applies to a module, and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub effects: Vec<String>,
    /// The line of `drics.toml` it was written on.
    pub line: usize,
    /// True when it is the package's `effects`, because no `[modules]` entry matched.
    pub package: bool,
}

impl Manifest {
    /// The budget of module `path` (RFC 0009, [mod.budget.which]): the most specific
    /// matching `[modules]` entry, else the package's `effects`, else none. A standard
    /// module (`std.fs`) has none here: it is the toolchain's, not the package's, so `"*"`
    /// does not match it, and its effects are fixed by the toolchain (RFC 0011, 3.2). The
    /// package's own module that calls it answers to the budget instead.
    pub fn budget(&self, path: &str) -> Option<Applied> {
        if path.starts_with("std.") {
            return None;
        }
        let best = self
            .budgets
            .iter()
            .filter(|b| b.matches(path))
            .max_by_key(|b| b.rank());
        match (best, &self.effects) {
            (Some(b), _) => Some(Applied {
                effects: b.effects.clone(),
                line: b.line,
                package: false,
            }),
            (None, Some((e, line))) => Some(Applied {
                effects: e.clone(),
                line: *line,
                package: true,
            }),
            (None, None) => None,
        }
    }
}

const TABLES: &[&str] = &["package", "modules", "dependencies", "grants"];
/// The keys of a dependency's inline table (RFC 0012, A.1); this release reads `path`, and `git` with `rev`.
const DEP_KEYS: &[&str] = &[
    "path", "git", "rev", "version", "registry", "package", "tag", "branch",
];
const PACKAGE_KEYS: &[&str] = &["name", "version", "effects", "edition"];

/// A value as read.
enum Value {
    Str(String),
    List(Vec<(String, usize)>),
    /// An inline table: (key, value, offset of the key).
    Table(Vec<(String, Value, usize)>),
}

struct Reader<'a> {
    text: &'a str,
    pos: usize,
    base: usize,
    diags: Vec<Diag>,
}

/// Why a value could not be read: it is TOML of another kind, or it is not TOML.
enum Bad {
    Kind,
    /// The message, its offset, and the fix.
    Syntax(String, usize, String),
}

/// Reads a manifest. Problems are E612 errors, at `base` plus their offset.
pub fn parse(text: &str, base: usize) -> (Manifest, Vec<Diag>) {
    let mut r = Reader {
        text,
        pos: 0,
        base,
        diags: vec![],
    };
    let mut m = Manifest::default();
    // Every key of `[dependencies]`, read without errors or not.
    let mut written: Vec<String> = vec![];
    let mut table: Option<String> = None;
    let mut seen_package = false;
    let mut keys_seen: Vec<(String, String)> = vec![];
    // Where a new `[grants]` line goes: the start of the line after `[grants]`.
    let mut grants_at: Option<usize> = None;
    loop {
        r.skip_blank();
        if r.pos >= text.len() {
            break;
        }
        let line_at = r.pos;
        if r.peek() == Some('[') {
            r.pos += 1;
            let start = r.pos;
            while r.peek().is_some_and(|c| c != ']' && c != '\n') {
                r.pos += 1;
            }
            let name = text[start..r.pos].trim().to_string();
            if r.peek() == Some(']') {
                r.pos += 1;
            }
            r.end_of_line();
            if !TABLES.contains(&name.as_str()) {
                r.error_with_closest(
                    format!("drics.toml: unknown table `[{name}]`"),
                    line_at,
                    &name,
                    TABLES,
                );
                table = Some(String::new());
                continue;
            }
            seen_package |= name == "package";
            if name == "grants" && grants_at.is_none() {
                grants_at = Some((r.pos + 1).min(text.len()));
            }
            table = Some(name);
            continue;
        }
        let Some((key, key_at)) = r.key() else {
            r.error("drics.toml: expected `key = value`".to_string(), line_at);
            r.skip_line();
            continue;
        };
        r.skip_spaces();
        if r.peek() != Some('=') {
            r.error(format!("drics.toml: expected `=` after `{key}`"), key_at);
            r.skip_line();
            continue;
        }
        r.pos += 1;
        r.skip_spaces();
        let value_at = r.pos;
        let value = match r.value() {
            Ok(v) => v,
            Err(Bad::Kind) => {
                r.error(
                    format!(
                        "drics.toml: the value of `{key}` must be a string or a list of strings"
                    ),
                    value_at,
                );
                r.skip_line();
                continue;
            }
            Err(Bad::Syntax(msg, at, fix)) => {
                // A TOML syntax error is not a value of the wrong kind (programs/DOGFOOD.md,
                // F13): say what is wrong with the text, where it is.
                r.diags.push(
                    Diag::error(
                        "E612",
                        format!("drics.toml: TOML syntax error in the value of `{key}`: {msg}"),
                        base + at,
                    )
                    .with_fix(fix),
                );
                r.skip_line();
                continue;
            }
        };
        r.end_of_line();
        let table_name = table.clone().unwrap_or_default();
        if keys_seen.contains(&(table_name.clone(), key.clone())) {
            r.error(format!("drics.toml: `{key}` is given twice"), key_at);
            continue;
        }
        keys_seen.push((table_name.clone(), key.clone()));
        let line = text[..key_at].matches('\n').count() + 1;
        match table.as_deref() {
            None => r.error(
                format!("drics.toml: `{key}` must be under a table, such as `[package]`"),
                key_at,
            ),
            Some("") => {} // under an unknown table, already reported
            Some("package") => match (key.as_str(), value) {
                ("name", Value::Str(s)) => {
                    if !crate::modules::is_module_name(&s) {
                        r.error(
                            format!("drics.toml: bad package name `{s}`: names are lowercase letters, digits and `_`, and not a keyword"),
                            value_at,
                        );
                    }
                    m.name = Some(s);
                }
                ("version", Value::Str(s)) => {
                    if !is_version(&s) {
                        let mut d = Diag::error(
                            "E612",
                            format!("drics.toml: bad version `{s}`"),
                            base + value_at,
                        );
                        d = d.with_fix("write a semantic version, such as \"0.1.0\"");
                        r.diags.push(d);
                    }
                    m.version = Some(s);
                }
                ("effects", Value::List(items)) => {
                    let effects = r.effects(items);
                    m.effects = Some((effects, line));
                }
                ("edition", Value::Str(s)) => {
                    if !crate::fix::is_edition(&s) {
                        r.diags.push(
                            Diag::error(
                                "E612",
                                format!(
                                    "drics.toml: unknown edition `{s}`; the editions are {}",
                                    crate::fix::edition_list()
                                ),
                                base + value_at,
                            )
                            .with_fix(format!(
                                "write `edition = \"{}\"`",
                                crate::fix::CURRENT_EDITION
                            )),
                        );
                    }
                    m.edition = Some((s, value_at));
                }
                ("name" | "version" | "edition", _) => {
                    r.error(format!("drics.toml: `{key}` must be a string"), value_at)
                }
                ("effects", _) => r.error(
                    "drics.toml: `effects` must be a list, such as [\"Io\", \"File\"]".into(),
                    value_at,
                ),
                _ => r.error_with_closest(
                    format!("drics.toml: unknown key `{key}` in `[package]`"),
                    key_at,
                    &key,
                    PACKAGE_KEYS,
                ),
            },
            Some("modules") => {
                if !is_pattern(&key) {
                    let mut d = Diag::error(
                        "E612",
                        format!("drics.toml: bad module pattern `{key}`"),
                        base + key_at,
                    );
                    d = d.with_fix(
                        "write a module path (`pricing`, `report.text`), a path and `.*` (`report.*`), or `*`",
                    );
                    r.diags.push(d);
                    continue;
                }
                match value {
                    Value::List(items) => {
                        let effects = r.effects(items);
                        m.budgets.push(Budget {
                            pattern: key,
                            effects,
                            line,
                            at: base + key_at,
                        });
                    }
                    _ => r.error(
                        format!("drics.toml: the budget of `{key}` must be a list of effects, such as [] or [\"File\"]"),
                        value_at,
                    ),
                }
            }
            Some("dependencies") => {
                written.push(key.clone());
                if let Some(d) = r.dependency(&key, key_at, line, value) {
                    m.deps.push(d);
                }
            }
            Some(_) => match value {
                // `[grants]`
                Value::List(items) => {
                    let effects = r.grant_effects(&key, items);
                    m.grants.push(Grant {
                        key,
                        effects,
                        at: base + key_at,
                        line,
                    });
                }
                _ => r.diags.push(
                    Diag::error(
                        "E274",
                        format!("drics.toml: the grant of `{key}` must be a list of effects"),
                        base + value_at,
                    )
                    .with_fix(format!(
                        "write `\"{key}\" = []` to grant nothing, or a list such as [\"File\"]"
                    )),
                ),
            },
        }
    }
    grant_checks(&mut m, &mut r.diags, text, base, grants_at, &written);
    if !seen_package {
        r.diags.push(
            Diag::error("E612", "drics.toml: there is no `[package]` table", base)
                .with_fix("add `[package]` with `name = \"...\"` and `version = \"0.1.0\"`"),
        );
    } else {
        for (k, v) in [("name", &m.name), ("version", &m.version)] {
            if v.is_none() {
                r.diags.push(
                    Diag::error(
                        "E612",
                        format!("drics.toml: `[package]` has no `{k}`"),
                        base,
                    )
                    .with_fix(if k == "name" {
                        "add `name = \"...\"`, a lowercase module name"
                    } else {
                        "add `version = \"0.1.0\"`"
                    }),
                );
            }
        }
    }
    (m, r.diags)
}

/// E281, E274 and E270, which need the whole manifest: every dependency has a grant, every
/// grant names a dependency, and no grant is wider than the package's own `effects`.
fn grant_checks(
    m: &mut Manifest,
    diags: &mut Vec<Diag>,
    text: &str,
    base: usize,
    grants_at: Option<usize>,
    written: &[String],
) {
    for d in &m.deps {
        if m.grant(&d.key).is_some() {
            continue;
        }
        let line = format!("\"{}\" = []\n", d.key);
        let edit = match grants_at {
            Some(at) => Edit::insert(base + at, line),
            None => {
                let nl = if text.is_empty() || text.ends_with('\n') {
                    ""
                } else {
                    "\n"
                };
                Edit::insert(base + text.len(), format!("{nl}\n[grants]\n{line}"))
            }
        };
        diags.push(
            Diag::error(
                "E281",
                format!("dependency `{}` has no entry in `[grants]`", d.key),
                d.at,
            )
            .with_note("every dependency's grant is written down, so that a reviewer reads it; `[]` grants nothing")
            .with_fix(format!("add `\"{}\" = []` under `[grants]` (pure: it grants nothing)", d.key))
            .with_edit("add-grant", vec![edit]),
        );
    }
    // A dependency written with an error has that error; its grant is not one more.
    let keys: Vec<&str> = written.iter().map(|k| k.as_str()).collect();
    for g in &m.grants {
        if keys.contains(&g.key.as_str()) {
            continue;
        }
        let mut d = Diag::error(
            "E274",
            format!("drics.toml: the grant `\"{}\"` names no dependency", g.key),
            g.at,
        );
        d = match closest(&g.key, keys.iter().copied()) {
            Some(c) => d.with_fix(format!("did you mean `\"{c}\"`?")),
            None => d.with_fix("remove the line, or add the dependency to `[dependencies]`"),
        };
        diags.push(d);
    }
    if let Some((pkg, line)) = &m.effects {
        for g in &m.grants {
            for e in g.effects.iter().filter(|e| !pkg.contains(e)) {
                diags.push(
                    Diag::error(
                        "E270",
                        format!("the grant of `{}` allows `{e}`, which the package's `effects` does not (drics.toml, line {line})", g.key),
                        g.at,
                    )
                    .with_note(format!("the package itself may not use `{e}`, so it cannot pass it on"))
                    .with_fix(format!("remove `{e}` from the grant, or add it to `[package] effects`")),
                );
            }
        }
    }
}

/// The text of a manifest with its package on `edition`: the value of `edition`
/// replaced, or `edition = "..."` added after the `[package]` line. The rest is kept as
/// written, comments too.
pub fn with_edition(text: &str, edition: &str) -> String {
    let (m, _) = parse(text, 0);
    let value = format!("\"{edition}\"");
    if let Some((old, at)) = &m.edition {
        let end = (at + old.len() + 2).min(text.len());
        if text.get(*at..end) == Some(format!("\"{old}\"").as_str()) {
            return format!("{}{value}{}", &text[..*at], &text[end..]);
        }
    }
    let mut out = String::new();
    let mut added = false;
    for line in text.split_inclusive('\n') {
        out.push_str(line);
        if !added && line.trim() == "[package]" {
            if !line.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&format!("edition = {value}\n"));
            added = true;
        }
    }
    out
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    fn error(&mut self, msg: String, at: usize) {
        self.diags.push(Diag::error("E612", msg, self.base + at));
    }

    fn error_with_closest(&mut self, msg: String, at: usize, word: &str, among: &[&str]) {
        let mut d = Diag::error("E612", msg, self.base + at);
        if let Some(c) = closest(word, among.iter().copied()) {
            d = d.with_fix(format!("did you mean `{c}`?"));
        } else {
            let list: Vec<String> = among.iter().map(|w| format!("`{w}`")).collect();
            d = d.with_note(format!("the prototype reads {}", list.join(", ")));
        }
        self.diags.push(d);
    }

    fn skip_spaces(&mut self) {
        while self.peek().is_some_and(|c| c == ' ' || c == '\t') {
            self.pos += 1;
        }
    }

    /// Skips spaces, line breaks and comments.
    fn skip_blank(&mut self) {
        loop {
            match self.peek() {
                Some(' ' | '\t' | '\r' | '\n') => self.pos += 1,
                Some('#') => self.skip_line(),
                _ => break,
            }
        }
    }

    fn skip_line(&mut self) {
        while self.peek().is_some_and(|c| c != '\n') {
            self.pos += 1;
        }
    }

    /// After a value: only spaces and a comment may follow on the line.
    fn end_of_line(&mut self) {
        self.skip_spaces();
        match self.peek() {
            None | Some('\n' | '\r' | '#') => self.skip_line(),
            Some(_) => {
                let at = self.pos;
                self.error("drics.toml: unexpected text after the value".into(), at);
                self.skip_line();
            }
        }
    }

    fn key(&mut self) -> Option<(String, usize)> {
        let at = self.pos;
        if self.peek() == Some('"') {
            return self.string().map(|s| (s, at));
        }
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            self.pos += 1;
        }
        (self.pos > at).then(|| (self.text[at..self.pos].to_string(), at))
    }

    fn string(&mut self) -> Option<String> {
        if self.peek() != Some('"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.pos += c.len_utf8();
            match c {
                '"' => return Some(out),
                '\\' => {
                    let e = self.peek()?;
                    self.pos += e.len_utf8();
                    out.push(match e {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                }
                '\n' => return None,
                c => out.push(c),
            }
        }
        None
    }

    /// A string, a list of strings or an inline table; `Bad::Kind` for another TOML value
    /// (a number, a boolean), and `Bad::Syntax` for text that is not TOML.
    fn value(&mut self) -> Result<Value, Bad> {
        let Some(c) = self.peek() else {
            let at = self.pos;
            return Err(Bad::Syntax(
                "there is no value after `=`".into(),
                at,
                "write a string, such as \"0.1.0\", or a list, such as [\"Io\"]".into(),
            ));
        };
        match c {
            '"' => self.string_or_bad().map(Value::Str),
            '[' => {
                let open = self.pos;
                self.pos += 1;
                let mut items = vec![];
                loop {
                    self.skip_blank();
                    let at = self.pos;
                    let Some(c) = self.peek() else {
                        return Err(Bad::Syntax(
                            "the list is not closed".into(),
                            open,
                            "add `]` at the end of the list".into(),
                        ));
                    };
                    match c {
                        ']' => {
                            self.pos += 1;
                            return Ok(Value::List(items));
                        }
                        '"' => {
                            items.push((self.string_or_bad()?, at));
                            let end = self.pos;
                            self.skip_blank();
                            let at = self.pos;
                            match self.peek() {
                                Some(',') => self.pos += 1,
                                Some(']') => {}
                                None => {
                                    return Err(Bad::Syntax(
                                        "the list is not closed".into(),
                                        open,
                                        "add `]` at the end of the list".into(),
                                    ));
                                }
                                Some(c) => {
                                    let fix = if c == '"' && at == end {
                                        "remove the stray `\"`".to_string()
                                    } else {
                                        "add `,` between the items of the list".to_string()
                                    };
                                    return Err(Bad::Syntax(
                                        format!(
                                            "expected `,` or `]` after a list item, found `{c}`"
                                        ),
                                        at,
                                        fix,
                                    ));
                                }
                            }
                        }
                        c if c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '[' | '{') => {
                            return Err(Bad::Kind);
                        }
                        c => {
                            return Err(Bad::Syntax(
                                format!("unexpected `{c}` in a list"),
                                at,
                                "write the items as strings, such as [\"Io\", \"File\"]".into(),
                            ));
                        }
                    }
                }
            }
            '{' => {
                // An inline table, as in `[dependencies]`: `{ key = value, ... }` on one line.
                let open = self.pos;
                self.pos += 1;
                let unclosed = || {
                    Bad::Syntax(
                        "the inline table is not closed on its line".into(),
                        open,
                        "add `}` at the end of the table".into(),
                    )
                };
                let mut kv = vec![];
                loop {
                    self.skip_spaces();
                    match self.peek() {
                        None | Some('\n' | '\r') => return Err(unclosed()),
                        Some('}') => {
                            self.pos += 1;
                            return Ok(Value::Table(kv));
                        }
                        _ => {}
                    }
                    let Some((k, k_at)) = self.key() else {
                        let at = self.pos;
                        return Err(Bad::Syntax(
                            "expected `key = value` in the inline table".into(),
                            at,
                            "write it as { path = \"../name\" }".into(),
                        ));
                    };
                    self.skip_spaces();
                    if self.peek() != Some('=') {
                        let at = self.pos;
                        return Err(Bad::Syntax(
                            format!("expected `=` after `{k}`"),
                            at,
                            "write it as { path = \"../name\" }".into(),
                        ));
                    }
                    self.pos += 1;
                    self.skip_spaces();
                    if self.peek() == Some('{') {
                        return Err(Bad::Kind);
                    }
                    let v = self.value()?;
                    kv.push((k, v, k_at));
                    self.skip_spaces();
                    match self.peek() {
                        Some(',') => self.pos += 1,
                        Some('}') => {}
                        None | Some('\n' | '\r') => return Err(unclosed()),
                        Some(c) => {
                            let at = self.pos;
                            return Err(Bad::Syntax(
                                format!("expected `,` or `}}` in the inline table, found `{c}`"),
                                at,
                                "add `,` between the entries".into(),
                            ));
                        }
                    }
                }
            }
            c if c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '\'') => Err(Bad::Kind),
            c => {
                let at = self.pos;
                Err(Bad::Syntax(
                    format!("unexpected `{c}`"),
                    at,
                    "write a string, such as \"0.1.0\", or a list, such as [\"Io\"]".into(),
                ))
            }
        }
    }

    /// A string, or the syntax error of one that is not closed on its line.
    fn string_or_bad(&mut self) -> Result<String, Bad> {
        let at = self.pos;
        self.string().ok_or_else(|| {
            Bad::Syntax(
                "the string is not closed on its line".into(),
                at,
                "add a closing `\"`".into(),
            )
        })
    }

    /// A `git` dependency: a URL this release fetches, and a full commit (E284 for a tag,
    /// a branch or a short commit: tags can be moved).
    fn git_dependency(
        &mut self,
        key: &str,
        at: usize,
        line: usize,
        kv: &[(String, Value, usize)],
    ) -> Option<Dep> {
        let get = |name: &str| {
            kv.iter().find_map(|(k, v, _)| match v {
                Value::Str(s) if k == name => Some(s.clone()),
                _ => None,
            })
        };
        let url = get("git").unwrap_or_default();
        if let Some(why) = bad_git_url(&url) {
            self.diags.push(
                Diag::error(
                    "E282",
                    format!("drics.toml: the git URL `{url}` of the dependency `{key}` is refused: {why}"),
                    at,
                )
                .with_note("drics runs the system's `git` with the URL as an argument, so only these forms are accepted")
                .with_fix("write the repository's `https://` URL"),
            );
            return None;
        }
        let moved = ["tag", "branch"]
            .into_iter()
            .find(|k| kv.iter().any(|(n, _, _)| n == k));
        let rev = get("rev");
        let why = match (moved, rev.as_deref()) {
            (Some(k), _) => Some(format!("a `{k}` can be moved")),
            (None, None) => Some("it has no `rev`".to_string()),
            (None, Some(r)) if !is_commit(r) => Some(format!(
                "`rev = \"{r}\"` is not a full commit: tags and branches can be moved, and a short commit can match more than one"
            )),
            _ => None,
        };
        if let Some(why) = why {
            self.diags.push(
                Diag::error(
                    "E284",
                    format!("drics.toml: the git dependency `{key}` must name a full 40-digit commit in `rev`: {why}"),
                    at,
                )
                .with_note("a moved tag is how the boltdb-go backdoor hid for three years (RFC 0012, A.9)")
                .with_fix(format!("find the commit with `git ls-remote {url}`, and write `rev = \"<40 hex digits>\"`")),
            );
            return None;
        }
        Some(Dep {
            key: key.to_string(),
            path: String::new(),
            git: Some(Git {
                url,
                rev: rev.unwrap_or_default(),
            }),
            at,
            line,
        })
    }

    /// An entry of `[dependencies]`: a `path` source, or the diagnostic for the others.
    fn dependency(&mut self, key: &str, key_at: usize, line: usize, value: Value) -> Option<Dep> {
        let at = self.base + key_at;
        if !crate::modules::is_module_name(key) {
            self.diags.push(
                Diag::error(
                    "E612",
                    format!("drics.toml: bad dependency name `{key}`: it is the name the package is imported by, so lowercase letters, digits and `_`, and not a keyword"),
                    at,
                ),
            );
            return None;
        }
        let later = |what: &str| {
            Diag::error(
                "E612",
                format!("drics.toml: {what} dependencies are not supported yet (`{key}`)"),
                at,
            )
            .with_note("this release reads local dependencies, by `path` or `git` (RFC 0012, A.1); registry sources come in a later release")
            .with_fix(format!("use a local copy: `{key} = {{ path = \"../{key}\" }}`"))
        };
        let kv = match value {
            Value::Str(v) if is_version(&v) => {
                self.diags.push(later("registry"));
                return None;
            }
            Value::Str(v) => {
                self.diags.push(
                    Diag::error(
                        "E282",
                        format!("drics.toml: malformed version `{v}` for `{key}`"),
                        at,
                    )
                    .with_note("a version is a minimum: \"1.4.2\" means at least 1.4.2, below 2.0.0; there are no `^`, `~`, `*` or ranges")
                    .with_fix("write a full version, such as \"1.4.2\""),
                );
                return None;
            }
            Value::List(_) => {
                self.diags.push(
                    Diag::error(
                        "E282",
                        format!("drics.toml: the dependency `{key}` must be a version or an inline table"),
                        at,
                    )
                    .with_fix(format!("write `{key} = {{ path = \"../{key}\" }}`")),
                );
                return None;
            }
            Value::Table(kv) => kv,
        };
        let mut bad = false;
        for (k, _, k_at) in &kv {
            if DEP_KEYS.contains(&k.as_str()) {
                continue;
            }
            bad = true;
            let mut d = Diag::error(
                "E282",
                format!("drics.toml: unknown key `{k}` in the dependency `{key}`"),
                self.base + k_at,
            );
            d = if k == "effects" || k == "net" {
                d.with_note("what a dependency may do is written in `[grants]` (RFC 0012, A.1)")
                    .with_fix(format!("remove `{k}` here, and write the grant as `\"{key}\" = [...]` under `[grants]`"))
            } else if let Some(c) = closest(k, DEP_KEYS.iter().copied()) {
                d.with_fix(format!("did you mean `{c}`?"))
            } else {
                d
            };
            self.diags.push(d);
        }
        if bad {
            return None;
        }
        let get = |name: &str| {
            kv.iter().find_map(|(k, v, _)| match v {
                Value::Str(s) if k == name => Some(s.clone()),
                _ => None,
            })
        };
        let has = |name: &str| kv.iter().any(|(k, _, _)| k == name);
        let sources = ["path", "git", "version"].iter().filter(|s| has(s)).count();
        if sources != 1 {
            let what = if sources == 0 {
                "has no source"
            } else {
                "has more than one source"
            };
            self.diags.push(
                Diag::error("E282", format!("drics.toml: the dependency `{key}` {what}"), at)
                    .with_note("a dependency comes from exactly one source: `path`, `git` with `rev`, or a `version` from a registry")
                    .with_fix(format!("write `{key} = {{ path = \"../{key}\" }}`")),
            );
            return None;
        }
        if has("git") {
            return self.git_dependency(key, at, line, &kv);
        }
        if has("rev") || has("tag") || has("branch") {
            let k = ["rev", "tag", "branch"]
                .into_iter()
                .find(|k| has(k))
                .unwrap_or("rev");
            self.diags.push(
                Diag::error(
                    "E282",
                    format!("drics.toml: `{k}` in the dependency `{key}` goes with `git`"),
                    at,
                )
                .with_fix(format!(
                    "write `{key} = {{ git = \"https://...\", rev = \"<commit>\" }}`"
                )),
            );
            return None;
        }
        if has("version") || has("registry") || has("package") {
            self.diags.push(later("registry"));
            return None;
        }
        match get("path").filter(|p| !p.is_empty()) {
            Some(path) => Some(Dep {
                key: key.to_string(),
                path,
                git: None,
                at,
                line,
            }),
            None => {
                self.diags.push(
                    Diag::error(
                        "E282",
                        format!("drics.toml: the `path` of the dependency `{key}` must be a non-empty string"),
                        at,
                    )
                    .with_fix(format!("write `{key} = {{ path = \"../{key}\" }}`")),
                );
                None
            }
        }
    }

    /// The effects of a grant: labels only for now (E274 for a narrowed or unknown one).
    fn grant_effects(&mut self, key: &str, items: Vec<(String, usize)>) -> Vec<String> {
        let known: Vec<&str> = builtins::EFFECTS.iter().map(|(n, _)| *n).collect();
        let mut out = vec![];
        for (e, at) in items {
            let at = self.base + at;
            if let Some((label, _)) = e.split_once(':') {
                self.diags.push(
                    Diag::error(
                        "E274",
                        format!("drics.toml: the grant `{e}` of `{key}` is narrowed, which is not supported yet"),
                        at,
                    )
                    .with_note("this release checks a dependency's effects by label; narrowing a grant to hosts, paths or names needs the run-time narrowing of capabilities, which is not built yet")
                    .with_fix(format!("grant `\"{label}\"` after reviewing the package, or nothing")),
                );
                continue;
            }
            if known.contains(&e.as_str()) {
                if !out.contains(&e) {
                    out.push(e);
                }
                continue;
            }
            let mut d = Diag::error(
                "E274",
                format!("drics.toml: the grant of `{key}` names an unknown effect `{e}`"),
                at,
            );
            if let Some(c) = closest(&e, known.iter().copied()) {
                d = d.with_fix(format!("did you mean `{c}`?"));
            }
            self.diags.push(d);
        }
        out
    }

    /// The effects of a list, each checked against the known effects.
    fn effects(&mut self, items: Vec<(String, usize)>) -> Vec<String> {
        let known: Vec<&str> = builtins::EFFECTS.iter().map(|(n, _)| *n).collect();
        let mut out = vec![];
        for (e, at) in items {
            if known.contains(&e.as_str()) {
                if !out.contains(&e) {
                    out.push(e);
                }
            } else {
                self.error_with_closest(
                    format!("drics.toml: unknown effect `{e}`"),
                    at,
                    &e,
                    &known,
                );
            }
        }
        out
    }
}

/// `1.2.3`, with an optional `-pre` part.
fn is_version(s: &str) -> bool {
    let core = s.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// A `[modules]` key: `*`, a module path, or a module path and `.*`.
fn is_pattern(s: &str) -> bool {
    if s == "*" {
        return true;
    }
    let path = s.strip_suffix(".*").unwrap_or(s);
    !path.is_empty() && path.split('.').all(crate::modules::is_module_name)
}
