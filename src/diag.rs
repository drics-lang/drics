//! Diagnostics: errors and warnings, rendered for humans or as JSON for tools and AI.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct Diag {
    pub severity: Severity,
    pub code: &'static str,
    pub msg: String,
    /// Byte offset into the source file.
    pub at: usize,
    pub fix: Option<String>,
    pub notes: Vec<String>,
    /// A machine-applicable fix: set only when the edit is mechanical and certain.
    pub edit: Option<Box<Fix>>,
    /// The span and structured data, which most diagnostics do not have; boxed, so
    /// that `Diag` stays small. See `span()` and `with_extra`.
    pub aux: Option<Box<Aux>>,
}

/// The parts of a diagnostic that most do not have.
#[derive(Debug, Clone, Default)]
pub struct Aux {
    /// The code the diagnostic is about, as byte offsets `start..end`, when known.
    pub span: Option<(u32, u32)>,
    /// More structured data for `--json`: a key and a JSON value, such as the
    /// `"hole"` object of E031.
    pub extra: Option<(&'static str, String)>,
    /// The Drics call stack of a run-time error (0.9.25), when the engine kept it.
    pub stack: Option<Stack>,
}

/// The call stack of a run-time error (0.9.25, PRODUCTION.md Sections 5 and 8, "symbolized
/// traces on abort"): the innermost `STACK_SHOWN` frames, innermost first, each a function
/// and the place in it (a byte offset, as `Diag::at`): where it failed, for the innermost,
/// else where it called the frame above it. `more` counts the frames left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stack {
    pub frames: Vec<(String, usize)>,
    pub more: usize,
}

/// How many frames of a call stack are kept and shown; deeper ones are counted.
pub const STACK_SHOWN: usize = 50;

impl Stack {
    /// The number of frames, shown or not.
    pub fn depth(&self) -> usize {
        self.frames.len() + self.more
    }

    /// The text `render_human` adds: nothing for a stack of one frame, whose place the
    /// diagnostic already shows.
    pub fn render(&self, f: &SourceFile) -> String {
        if self.depth() < 2 {
            return String::new();
        }
        let mut s = String::from("stack (innermost first):\n");
        for (name, at) in &self.frames {
            let (line, col) = f.line_col(*at);
            s.push_str(&format!("  {name} at {}:{line}:{col}\n", f.file_name(*at)));
        }
        if self.more > 0 {
            s.push_str(&format!("  … and {} more\n", self.more));
        }
        s
    }

    /// The `"stack"` and `"stack_more"` of `--json`.
    pub fn json(&self, f: &SourceFile) -> String {
        let frames: Vec<String> = self
            .frames
            .iter()
            .map(|(name, at)| {
                let (line, col) = f.line_col(*at);
                format!(
                    "{{\"function\":{},\"file\":{},\"line\":{line},\"column\":{col}}}",
                    json_str(name),
                    json_str(f.file_name(*at))
                )
            })
            .collect();
        format!(
            "\"stack\":[{}],\"stack_more\":{}",
            frames.join(","),
            self.more
        )
    }
}

/// A fix that a tool can apply without asking (RFC 0007, section 3). `id` is stable:
/// tools may match on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub id: &'static str,
    pub edits: Vec<Edit>,
    /// A `likely` fix (RFC 0009, 7.1): one good edit, such as one that changes the
    /// `pub` signature of another module, which `drics fix` applies only with
    /// `--likely`. Most fixes are `machine`, and certain.
    pub likely: bool,
}

/// Replace the bytes `start..end` of the source with `text`. An insertion has
/// `start == end`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl Edit {
    pub fn insert(at: usize, text: impl Into<String>) -> Self {
        Edit {
            start: at,
            end: at,
            text: text.into(),
        }
    }

    pub fn replace(start: usize, end: usize, text: impl Into<String>) -> Self {
        Edit {
            start,
            end,
            text: text.into(),
        }
    }
}

impl Diag {
    pub fn error(code: &'static str, msg: impl Into<String>, at: usize) -> Self {
        Diag {
            severity: Severity::Error,
            code,
            msg: msg.into(),
            at,
            fix: None,
            notes: vec![],
            edit: None,
            aux: None,
        }
    }

    pub fn warning(code: &'static str, msg: impl Into<String>, at: usize) -> Self {
        Diag {
            severity: Severity::Warning,
            code,
            msg: msg.into(),
            at,
            fix: None,
            notes: vec![],
            edit: None,
            aux: None,
        }
    }

    pub fn with_fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = Some(fix.into());
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// Attaches a machine-applicable fix.
    pub fn with_edit(mut self, id: &'static str, edits: Vec<Edit>) -> Self {
        self.edit = Some(Box::new(Fix {
            id,
            edits,
            likely: false,
        }));
        self
    }

    /// Attaches structured data for `--json`, as `"key": json`.
    pub fn with_extra(mut self, key: &'static str, json: String) -> Self {
        self.aux.get_or_insert_with(Box::default).extra = Some((key, json));
        self
    }

    /// The code the diagnostic is about, as byte offsets `start..end`, when known.
    pub fn span(&self) -> Option<(u32, u32)> {
        self.aux.as_ref().and_then(|a| a.span)
    }

    pub fn set_span(&mut self, start: usize, end: usize) {
        self.aux.get_or_insert_with(Box::default).span = Some((start as u32, end as u32));
    }

    /// The call stack of a run-time error, if the engine kept it.
    pub fn stack(&self) -> Option<&Stack> {
        self.aux.as_ref().and_then(|a| a.stack.as_ref())
    }

    pub fn set_stack(&mut self, stack: Stack) {
        self.aux.get_or_insert_with(Box::default).stack = Some(stack);
    }

    /// The structured data for `--json`, if any.
    pub fn extra(&self) -> Option<&(&'static str, String)> {
        self.aux.as_ref().and_then(|a| a.extra.as_ref())
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

/// The source of a program: one file, or several laid out one after another in one
/// offset space, as rustc does (RFC 0009, step 1). File `k` starts after the end of
/// file `k-1`, so a byte offset (`Diag::at`) names one place in one file. `text` is
/// the whole space, so `text[a..b]` is the source of any span. With one file,
/// everything is as before: the file starts at 0.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// The name of the first file, the entry of the program.
    pub name: String,
    pub text: String,
    line_starts: Vec<usize>,
    parts: Vec<Part>,
}

#[derive(Debug, Clone)]
struct Part {
    base: usize,
    len: usize,
    name: String,
    /// The index in `line_starts` of the file's first line.
    line0: usize,
}

impl SourceFile {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self::multi(vec![(name.into(), text.into())])
    }

    /// Several files in one offset space, the first being the entry. A file that does
    /// not end with a line break is followed by one, so every file starts a line.
    pub fn multi(files: Vec<(String, String)>) -> Self {
        let mut text = String::new();
        let mut parts: Vec<Part> = vec![];
        let mut line_starts = vec![0];
        for (name, t) in files {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
                line_starts.push(text.len());
            }
            let base = text.len();
            parts.push(Part {
                base,
                len: t.len(),
                name,
                line0: line_starts.len() - 1,
            });
            for (i, b) in t.bytes().enumerate() {
                if b == b'\n' {
                    line_starts.push(base + i + 1);
                }
            }
            text.push_str(&t);
        }
        SourceFile {
            name: parts.first().map(|p| p.name.clone()).unwrap_or_default(),
            text,
            line_starts,
            parts,
        }
    }

    /// The number of files.
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// The `i`th file: its name, its start offset and its text.
    pub fn file(&self, i: usize) -> (&str, usize, &str) {
        let p = &self.parts[i];
        (&p.name, p.base, &self.text[p.base..p.base + p.len])
    }

    /// The index of the file that holds `offset`.
    pub fn file_index(&self, offset: usize) -> usize {
        self.parts
            .partition_point(|p| p.base <= offset)
            .saturating_sub(1)
    }

    /// The name of the file that holds `offset`.
    pub fn file_name(&self, offset: usize) -> &str {
        &self.parts[self.file_index(offset)].name
    }

    /// 1-based line and column (column counted in characters), in the file that
    /// holds `offset`.
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.text.len());
        let line = match self.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let start = self.line_starts[line];
        let col = self.text[start..offset].chars().count() + 1;
        let line0 = self.parts[self.file_index(offset)].line0;
        (line - line0 + 1, col)
    }

    /// The text of the line that holds `offset`, without its line break.
    pub fn line_at(&self, offset: usize) -> &str {
        let offset = offset.min(self.text.len());
        let line = match self.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        self.global_line(line + 1)
    }

    fn global_line(&self, line: usize) -> &str {
        let start = self.line_starts[line - 1];
        let end = self
            .line_starts
            .get(line)
            .copied()
            .unwrap_or(self.text.len());
        self.text[start..end].trim_end_matches(['\n', '\r'])
    }

    /// The text of line `line` (from 1) of the entry file.
    pub fn line_text(&self, line: usize) -> &str {
        self.global_line(line)
    }
}

pub fn render_human(d: &Diag, f: &SourceFile) -> String {
    let (line, col) = f.line_col(d.at);
    let kind = match d.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    let src_line = f.line_at(d.at);
    let gutter = line.to_string().len();
    let pad = " ".repeat(gutter);
    let caret_pad: String = src_line
        .chars()
        .take(col - 1)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let mut s = format!(
        "{kind}[{}]: {}\n{pad}--> {}:{line}:{col}\n{pad} |\n{line} | {src_line}\n{pad} | {caret_pad}^\n",
        d.code,
        d.msg,
        f.file_name(d.at)
    );
    for n in &d.notes {
        s.push_str(&format!("{pad} = note: {n}\n"));
    }
    if let Some(fix) = &d.fix {
        s.push_str(&format!("{pad} = fix: {fix}\n"));
    }
    if let Some(st) = d.stack() {
        s.push_str(&st.render(f));
    }
    s
}

pub fn render_json(ds: &[Diag], f: &SourceFile) -> String {
    render_json_with(ds, f, &[])
}

/// JSON diagnostics, where `extra[i]`, if present, is a JSON object added to the `i`th
/// diagnostic as `"counterexample"` (`--props`, RFC 0008).
pub fn render_json_with(ds: &[Diag], f: &SourceFile, extra: &[Option<&str>]) -> String {
    let items: Vec<String> = ds
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let (line, col) = f.line_col(d.at);
            let sev = if d.is_error() { "error" } else { "warning" };
            let fix = match &d.fix {
                Some(x) => json_str(x),
                None => "null".to_string(),
            };
            let notes: Vec<String> = d.notes.iter().map(|n| json_str(n)).collect();
            let mut cx = match extra.get(i).copied().flatten() {
                Some(c) => format!(",\"counterexample\":{c}"),
                None => String::new(),
            };
            if let Some(x) = d.extra() {
                cx.push_str(&format!(",{}:{}", json_str(x.0), x.1));
            }
            if let Some(st) = d.stack() {
                cx.push(',');
                cx.push_str(&st.json(f));
            }
            format!(
                "{{\"severity\":\"{sev}\",\"code\":\"{}\",\"message\":{},\"file\":{},\"line\":{line},\"column\":{col},\"fix\":{fix},\"notes\":[{}],\"edit\":{}{cx}}}",
                d.code,
                json_str(&d.msg),
                json_str(f.file_name(d.at)),
                notes.join(","),
                edit_json(d.edit.as_deref(), f)
            )
        })
        .collect();
    format!("{{\"diagnostics\":[{}]}}", items.join(","))
}

/// A machine-applicable fix as JSON: `{"fix_id", "edits": [{"line", "column",
/// "end_line", "end_column", "replacement"}]}`, or `null`. Lines and columns count
/// from 1, columns in characters; the end is just past the replaced text.
pub fn edit_json(fix: Option<&Fix>, f: &SourceFile) -> String {
    let Some(fix) = fix else {
        return "null".into();
    };
    let edits: Vec<String> = fix
        .edits
        .iter()
        .map(|e| {
            let (l, c) = f.line_col(e.start);
            let (el, ec) = f.line_col(e.end);
            // A program of several files (RFC 0009) says which file each edit is in.
            let file = if f.len() > 1 {
                format!("\"file\":{},", json_str(f.file_name(e.start)))
            } else {
                String::new()
            };
            format!(
                "{{{file}\"line\":{l},\"column\":{c},\"end_line\":{el},\"end_column\":{ec},\"replacement\":{}}}",
                json_str(&e.text)
            )
        })
        .collect();
    let likely = if fix.likely {
        ",\"applicability\":\"likely\""
    } else {
        ""
    };
    format!(
        "{{\"fix_id\":{},\"edits\":[{}]{likely}}}",
        json_str(fix.id),
        edits.join(",")
    )
}

pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Edit distance, used to suggest names for typos.
pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

pub fn closest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let limit = ((name.chars().count() + 1) / 3).max(1);
    candidates
        .into_iter()
        .map(|c| (levenshtein(name, c), c))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, c)| c)
}

/// Like `closest`, but only when one candidate is nearer than every other, so a
/// "did you mean" can be applied without asking. Two candidates at the same distance
/// are ambiguous, and give `None`.
pub fn closest_unique<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let limit = ((name.chars().count() + 1) / 3).max(1);
    let mut scored: Vec<(usize, &str)> = candidates
        .into_iter()
        .map(|c| (levenshtein(name, c), c))
        .filter(|(d, _)| *d <= limit)
        .collect();
    scored.sort();
    scored.dedup();
    match scored.as_slice() {
        [(_, only)] => Some(only),
        [(a, best), (b, _), ..] if a < b => Some(best),
        _ => None,
    }
}

impl Diag {
    /// Adds the edit that replaces the name `from` at `at` with `to`, if `to` is the
    /// only close candidate (see `closest_unique`).
    pub fn with_rename(self, at: usize, from: &str, to: Option<&str>) -> Self {
        match to {
            Some(to) if to != from => {
                self.with_edit("rename", vec![Edit::replace(at, at + from.len(), to)])
            }
            _ => self,
        }
    }
}
