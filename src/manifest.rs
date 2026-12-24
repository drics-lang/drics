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
//! [dependencies]           # RFC 0003: parsed, and refused by the prototype
//! ```
//!
//! The grammar read: `# comments`, `[table]` lines, and `key = value` lines, where a key
//! is a bare word or a quoted string, and a value is a string, a list of strings (which
//! may span lines) or, under `[dependencies]`, an inline table `{ ... }`. Offsets in the
//! diagnostics are `base` plus the byte offset in the manifest, so the manifest can be
//! one of the files of a `diag::SourceFile`.

use crate::builtins;
use crate::diag::{Diag, closest};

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

const TABLES: &[&str] = &["package", "modules", "dependencies"];
const PACKAGE_KEYS: &[&str] = &["name", "version", "effects", "edition"];

/// A value as read.
enum Value {
    Str(String),
    List(Vec<(String, usize)>),
    Table,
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
    let mut table: Option<String> = None;
    let mut seen_package = false;
    let mut keys_seen: Vec<(String, String)> = vec![];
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
            Some(_) => {
                // `[dependencies]`: RFC 0003, not in the prototype.
                r.diags.push(
                    Diag::error(
                        "E612",
                        format!("drics.toml: dependencies are not supported yet (`{key}`)"),
                        base + key_at,
                    )
                    .with_note("the prototype loads only the modules under the program's root (RFC 0009, section 9)")
                    .with_fix("remove the entry, or copy the module's files under the root"),
                );
            }
        }
    }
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
                // An inline table, as in `[dependencies]`: read to its `}`.
                let open = self.pos;
                let mut depth = 0;
                while let Some(c) = self.peek() {
                    self.pos += c.len_utf8();
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                return Ok(Value::Table);
                            }
                        }
                        '"' => {
                            self.pos -= 1;
                            self.string_or_bad()?;
                        }
                        '\n' => break,
                        _ => {}
                    }
                }
                Err(Bad::Syntax(
                    "the inline table is not closed on its line".into(),
                    open,
                    "add `}` at the end of the table".into(),
                ))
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
