//! The program behind an editor buffer: loaded with the real loader and checker
//! (`modules::load_with`, RFC 0009), reading open buffers instead of the files on
//! disk, and its diagnostics and fixes in LSP terms. Nothing here runs program code
//! or writes a file.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::diag::{Diag, SourceFile};
use crate::modules::Loaded;

use super::pos::{Enc, end_pos, to_pos};

/// An open buffer.
#[derive(Debug, Clone)]
pub struct Doc {
    pub text: String,
    pub version: i64,
}

/// The open buffers, by URI.
pub type Docs = BTreeMap<String, Doc>;

/// A range of positions in one file: (line, column) to (line, column), 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Range {
    pub start: (u32, u32),
    pub end: (u32, u32),
}

/// A diagnostic in LSP terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LDiag {
    pub uri: String,
    pub range: Range,
    pub error: bool,
    pub code: &'static str,
    pub message: String,
    pub notes: Vec<String>,
    /// The advice in words (`fix` in `--json`).
    pub advice: Option<String>,
    pub fix: Option<LFix>,
}

/// A diagnostic's machine edits, each in its own file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LFix {
    pub id: &'static str,
    pub likely: bool,
    pub edits: Vec<(String, Range, String)>,
}

/// A loaded program, and the URI of each of its files.
pub struct Analysis {
    pub loaded: Loaded,
    pub uris: Vec<String>,
    /// The entry as given to the loader: a path, or the URI of a buffer that is not
    /// a file.
    pub entry: String,
}

// ---------- URIs ----------

/// The path of a `file:` URI.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let mut bytes = vec![];
    let raw = rest.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' {
            let hex = rest.get(i + 1..i + 3)?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            bytes.push(raw[i]);
            i += 1;
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    // `file:///C:/x` is `C:/x` on Windows.
    let b = path.as_bytes();
    if cfg!(windows) && b.len() >= 3 && b[2] == b':' && b[1].is_ascii_alphabetic() {
        return Some(PathBuf::from(&path[1..]));
    }
    Some(PathBuf::from(path))
}

/// The `file:` URI of a path.
pub fn path_to_uri(p: &Path) -> String {
    let mut text = p.to_string_lossy().replace('\\', "/");
    if let Some(rest) = text.strip_prefix("//?/") {
        text = rest.to_string();
    }
    if !text.starts_with('/') {
        text.insert(0, '/');
    }
    let mut out = String::from("file://");
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A path as a key: the canonical path when the file exists.
pub fn canon(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// True for a buffer the server checks: a `.drc` file, or a buffer with no file.
pub fn is_drics(uri: &str) -> bool {
    match uri_to_path(uri) {
        Some(p) => p.extension().is_some_and(|e| e == "drc"),
        None => !uri.starts_with("file:"),
    }
}

// ---------- loading ----------

/// The open buffers that are files, by canonical path.
fn overlay(docs: &Docs) -> HashMap<PathBuf, (&str, &str)> {
    docs.iter()
        .filter_map(|(u, d)| uri_to_path(u).map(|p| (canon(&p), (u.as_str(), d.text.as_str()))))
        .collect()
}

/// Loads and checks the program whose entry is the buffer `uri`, with `replace` in
/// place of its text if given. Every other module is read from its open buffer, or
/// from disk.
pub fn analyze(docs: &Docs, uri: &str, replace: Option<&str>) -> Option<Analysis> {
    let text = match replace {
        Some(t) => t.to_string(),
        None => docs.get(uri)?.text.clone(),
    };
    let Some(path) = uri_to_path(uri) else {
        let (prog, diags) = crate::frontend(&text);
        let loaded = Loaded {
            file: SourceFile::new(uri, text),
            prog,
            diags,
            modules: vec![],
            manifest: None,
            manifest_file: None,
            packages: vec![],
            lock: None,
        };
        return Some(Analysis {
            loaded,
            uris: vec![uri.to_string()],
            entry: uri.to_string(),
        });
    };
    let over = overlay(docs);
    let own = canon(&path);
    let read = |p: &Path| -> std::io::Result<String> {
        let k = canon(p);
        if k == own {
            return Ok(text.clone());
        }
        match over.get(&k) {
            Some((_, t)) => Ok(t.to_string()),
            None => std::fs::read_to_string(p),
        }
    };
    let entry = path.to_string_lossy().into_owned();
    let loaded = crate::modules::load_with(&entry, &read).ok()?;
    let uris = (0..loaded.file.len())
        .map(|i| {
            if i == 0 {
                return uri.to_string();
            }
            let (name, _, _) = loaded.file.file(i);
            let k = canon(Path::new(name));
            match over.get(&k) {
                Some((u, _)) => u.to_string(),
                None => path_to_uri(&k),
            }
        })
        .collect();
    Some(Analysis {
        loaded,
        uris,
        entry,
    })
}

impl Analysis {
    /// The file that holds a global offset, and the offset within it.
    pub fn local(&self, offset: usize) -> (usize, usize) {
        let f = &self.loaded.file;
        let i = f.file_index(offset);
        let (_, base, text) = f.file(i);
        (i, offset.saturating_sub(base).min(text.len()))
    }

    pub fn text(&self, file: usize) -> &str {
        self.loaded.file.file(file).2
    }

    pub fn base(&self, file: usize) -> usize {
        self.loaded.file.file(file).1
    }

    /// The range of global offsets `start..end`, in the file of `start`.
    pub fn range(&self, start: usize, end: usize, enc: Enc) -> (usize, Range) {
        let (i, s) = self.local(start);
        let text = self.text(i);
        let e = end.saturating_sub(self.base(i)).clamp(s, text.len());
        (
            i,
            Range {
                start: to_pos(text, s, enc),
                end: to_pos(text, e, enc),
            },
        )
    }

    /// Every diagnostic of the program, in LSP terms.
    pub fn diagnostics(&self, enc: Enc) -> Vec<LDiag> {
        self.loaded
            .diags
            .iter()
            .map(|d| self.ldiag(d, enc))
            .collect()
    }

    fn ldiag(&self, d: &Diag, enc: Enc) -> LDiag {
        let end = match d.span() {
            Some((_, e)) if e as usize > d.at => e as usize,
            _ => word_end(&self.loaded.file.text, d.at),
        };
        let (file, range) = self.range(d.at, end, enc);
        let fix = d.edit.as_deref().map(|f| LFix {
            id: f.id,
            likely: f.likely,
            edits: f
                .edits
                .iter()
                .map(|e| {
                    let (fi, r) = self.range(e.start, e.end, enc);
                    (self.uris[fi].clone(), r, e.text.clone())
                })
                .collect(),
        });
        LDiag {
            uri: self.uris[file].clone(),
            range,
            error: d.is_error(),
            code: d.code,
            message: d.msg.clone(),
            notes: d.notes.clone(),
            advice: d.fix.clone(),
            fix,
        }
    }

    /// The edits of every safe fix, as `drics fix` (without `--likely`) would apply
    /// them, to the buffers: each changed file replaced as a whole.
    pub fn fix_all(&self, docs: &Docs, enc: Enc) -> Vec<(String, Range, String)> {
        let whole = |uri: &str, before: &str, after: String| {
            (
                uri.to_string(),
                Range {
                    start: (0, 0),
                    end: end_pos(before, enc),
                },
                after,
            )
        };
        if self.loaded.is_single() {
            let before = self.text(0);
            let out = crate::fix::fix_source(before, None);
            if out.applied.is_empty() || out.text == before {
                return vec![];
            }
            return vec![whole(&self.uris[0], before, out.text)];
        }
        let over = overlay(docs);
        let read = |p: &Path| -> std::io::Result<String> {
            match over.get(&canon(p)) {
                Some((_, t)) => Ok(t.to_string()),
                None => std::fs::read_to_string(p),
            }
        };
        let out = crate::fix::fix_program_with(&self.entry, None, false, &read);
        out.changed
            .into_iter()
            .filter_map(|(name, before, after)| {
                let i =
                    (0..self.loaded.file.len()).find(|i| self.loaded.file.file(*i).0 == name)?;
                Some(whole(&self.uris[i], &before, after))
            })
            .collect()
    }
}

/// The end of the word that starts at `at`, or of the one character there.
fn word_end(text: &str, at: usize) -> usize {
    let Some(rest) = text.get(at..) else {
        return at;
    };
    let word: usize = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .map(char::len_utf8)
        .sum();
    if word > 0 {
        return at + word;
    }
    match rest.chars().next() {
        Some(c) if c != '\n' && c != '\r' => at + c.len_utf8(),
        _ => at,
    }
}
