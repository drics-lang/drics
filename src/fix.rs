//! `drics fix`: applies the checker's machine-applicable fixes (RFC 0007, section 3),
//! in the manner of `dotnet format` and Roslyn code fixes.
//!
//! A diagnostic carries an edit only when the edit is mechanical and certain (see
//! `Diag::edit`). `drics fix` applies them in rounds, and keeps a round only if it
//! lowers the number of errors without adding an error code that was not there
//! before; otherwise it tries the fixes one at a time and keeps each one that helps.
//! So it never makes a file worse.

use std::process::ExitCode;

use crate::diag::{Diag, Edit, Fix, SourceFile, render_human};

/// At most this many rounds: a fix can uncover another (adding `uses Io` to a
/// function makes its caller need it too).
pub const MAX_ROUNDS: usize = 10;

/// Codes whose edits are applied only when asked for with `--code`: the edit is one
/// good choice, not the only one. E031 fills a hole with its one candidate of the
/// right type, which may still be the wrong value.
pub const OPT_IN: &[&str] = &["E031"];

/// What `fix_source` did.
#[derive(Debug, Default)]
pub struct Outcome {
    /// The fixed source.
    pub text: String,
    /// The fixes applied, in order: (code, fix id).
    pub applied: Vec<(&'static str, &'static str)>,
    pub rounds: usize,
}

/// Every diagnostic, warnings too: some fixes (W008, W600) are for warnings.
fn errors(text: &str) -> Vec<Diag> {
    // A file whose only imports are of the standard library, as after E703's fix, is
    // checked as a program of modules, so that the imports resolve.
    if let Ok(p) = crate::parser::parse_program(text)
        && !p.imports.is_empty()
        && p.imports.iter().all(|i| i.path[0] == "std")
    {
        let entry = std::env::temp_dir().join("drics-fix-entry.drc");
        let read = |path: &std::path::Path| {
            if path == entry {
                Ok(text.to_string())
            } else {
                std::fs::read_to_string(path)
            }
        };
        if let Ok(l) = crate::modules::load_with(&entry.to_string_lossy(), &read) {
            return l.diags;
        }
    }
    crate::frontend(text).1
}

/// Applies non-overlapping fixes, all edits of a fix or none of it. Returns the new
/// text and the fixes that were applied.
fn apply<'d>(text: &str, fixes: &[(&'d Diag, &'d Fix)]) -> (String, Vec<&'d Diag>) {
    let mut taken: Vec<&Edit> = vec![];
    let mut used = vec![];
    for (d, fix) in fixes {
        // Two edits at one place would run together (two insertions of `uses`), or
        // fight; the second waits for the next round.
        let clash = fix.edits.iter().any(|e| {
            taken
                .iter()
                .any(|t| e.start < t.end.max(t.start + 1) && t.start < e.end.max(e.start + 1))
        });
        let valid = fix.edits.iter().all(|e| {
            e.start <= e.end
                && e.end <= text.len()
                && text.is_char_boundary(e.start)
                && text.is_char_boundary(e.end)
        });
        if clash || !valid {
            continue;
        }
        taken.extend(fix.edits.iter());
        used.push(*d);
    }
    taken.sort_by_key(|e| std::cmp::Reverse(e.start));
    let mut out = text.to_string();
    for e in taken {
        out.replace_range(e.start..e.end, &e.text);
    }
    (out, used)
}

/// True if `after` is better than `before`: fewer errors, and no new error code.
/// A lexer or parser error stops the checker at the first one, so there fixing it
/// helps when the first syntax error is gone or comes later in the file.
fn helps(before: &[Diag], after: &[Diag]) -> bool {
    let syntax = |d: &&Diag| d.code.starts_with('L') || d.code.starts_with('P');
    if let Some(b) = before.iter().find(syntax) {
        return match after.iter().find(syntax) {
            None => true,
            Some(a) => a.at > b.at,
        };
    }
    after.len() < before.len()
        && after
            .iter()
            .all(|a| before.iter().any(|b| b.code == a.code))
}

/// Applies every safe fix (or only those for diagnostics with code `only`), round
/// after round, until nothing changes or `MAX_ROUNDS` rounds have run.
pub fn fix_source(text: &str, only: Option<&str>) -> Outcome {
    let mut out = Outcome {
        text: text.to_string(),
        ..Outcome::default()
    };
    for _ in 0..MAX_ROUNDS {
        let before = errors(&out.text);
        let fixes: Vec<(&Diag, &Fix)> = before
            .iter()
            .filter(|d| match only {
                Some(c) => d.code == c,
                None => !OPT_IN.contains(&d.code),
            })
            .filter_map(|d| d.edit.as_deref().map(|f| (d, f)))
            .collect();
        if fixes.is_empty() {
            break;
        }
        let mut changed = false;
        let (all, used) = apply(&out.text, &fixes);
        if helps(&before, &errors(&all)) {
            out.text = all;
            out.applied.extend(used.iter().map(|d| (d.code, fix_id(d))));
            changed = true;
        } else {
            // One at a time, keeping each that helps.
            for (d, fix) in &fixes {
                let current = errors(&out.text);
                // An earlier fix in this round may have moved the text.
                if !current
                    .iter()
                    .any(|c| c.code == d.code && c.msg == d.msg && c.edit.as_deref() == Some(*fix))
                {
                    continue;
                }
                let (one, used) = apply(&out.text, &[(*d, *fix)]);
                if !used.is_empty() && helps(&current, &errors(&one)) {
                    out.text = one;
                    out.applied.push((d.code, fix.id));
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
        out.rounds += 1;
    }
    out
}

fn fix_id(d: &Diag) -> &'static str {
    d.edit.as_ref().map(|f| f.id).unwrap_or("")
}

/// A unified diff of two texts, line by line, with three lines of context.
pub fn unified_diff(name: &str, a: &str, b: &str) -> String {
    unified_diff_labeled(name, &format!("{name} (fixed)"), a, b)
}

/// A unified diff with its own names for the two sides.
pub fn unified_diff_labeled(a_name: &str, b_name: &str, a: &str, b: &str) -> String {
    let x: Vec<&str> = a.lines().collect();
    let y: Vec<&str> = b.lines().collect();
    let (n, m) = (x.len(), y.len());
    // Longest common subsequence, from the end.
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if x[i] == y[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    // The edit script: (' ' | '-' | '+', line in a, line in b, text).
    let mut ops: Vec<(char, usize, usize, &str)> = vec![];
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && x[i] == y[j] {
            ops.push((' ', i, j, x[i]));
            i += 1;
            j += 1;
        } else if i < n && (j == m || lcs[i + 1][j] >= lcs[i][j + 1]) {
            ops.push(('-', i, j, x[i]));
            i += 1;
        } else {
            ops.push(('+', i, j, y[j]));
            j += 1;
        }
    }
    let changes: Vec<usize> = (0..ops.len()).filter(|k| ops[*k].0 != ' ').collect();
    if changes.is_empty() {
        return String::new();
    }
    let mut out = format!("--- {a_name}\n+++ {b_name}\n");
    let ctx = 3;
    let mut k = 0;
    while k < changes.len() {
        let start = changes[k].saturating_sub(ctx);
        let mut end = (changes[k] + ctx + 1).min(ops.len());
        while k + 1 < changes.len() && changes[k + 1] <= end + ctx {
            k += 1;
            end = (changes[k] + ctx + 1).min(ops.len());
        }
        let hunk = &ops[start..end];
        let a_start = hunk[0].1;
        let b_start = hunk[0].2;
        let a_len = hunk.iter().filter(|o| o.0 != '+').count();
        let b_len = hunk.iter().filter(|o| o.0 != '-').count();
        let at = |s: usize, len: usize| if len == 0 { s } else { s + 1 };
        out.push_str(&format!(
            "@@ -{},{a_len} +{},{b_len} @@\n",
            at(a_start, a_len),
            at(b_start, b_len)
        ));
        for (op, _, _, text) in hunk {
            out.push_str(&format!("{op}{text}\n"));
        }
        k += 1;
    }
    out
}

// ---------- a program of several modules (RFC 0009, 8.5) ----------

/// A file name as a key: without a leading `./`.
fn key(p: &str) -> String {
    p.trim_start_matches("./").to_string()
}

/// What `fix_program` did.
#[derive(Debug, Default)]
pub struct ProgramOutcome {
    /// Each module file whose text changed: (name, before, after).
    pub changed: Vec<(String, String, String)>,
    pub applied: Vec<(&'static str, &'static str)>,
    pub rounds: usize,
}

/// The program of `entry` as `modules::load` sees it, with the texts in `texts` in
/// place of the files of those names.
fn load_over(
    entry: &str,
    texts: &std::collections::HashMap<String, String>,
    base: crate::modules::Reader,
) -> Option<crate::modules::Loaded> {
    let read = |p: &std::path::Path| -> std::io::Result<String> {
        match texts.get(&key(&p.to_string_lossy())) {
            Some(t) => Ok(t.clone()),
            None => base(p),
        }
    };
    crate::modules::load_with(entry, &read).ok()
}

/// Applies non-overlapping fixes to the files of a program: the selection is
/// `apply`'s, over the whole offset space, and each edit goes to its own file.
/// Returns the new text of each file, by index, and the fixes applied.
fn apply_files<'d>(
    file: &SourceFile,
    fixes: &[(&'d Diag, &'d Fix)],
) -> (Vec<String>, Vec<&'d Diag>) {
    let (_, used) = apply(&file.text, fixes);
    let mut per: Vec<Vec<Edit>> = vec![vec![]; file.len()];
    for d in &used {
        if let Some(f) = d.edit.as_deref() {
            for e in &f.edits {
                let i = file.file_index(e.start);
                let (_, base, _) = file.file(i);
                per[i].push(Edit::replace(e.start - base, e.end - base, e.text.clone()));
            }
        }
    }
    let texts = (0..file.len())
        .map(|i| {
            let (_, _, t) = file.file(i);
            let mut edits = std::mem::take(&mut per[i]);
            edits.sort_by_key(|e| std::cmp::Reverse(e.start));
            let mut out = t.to_string();
            for e in edits {
                if e.end <= out.len() {
                    out.replace_range(e.start..e.end, &e.text);
                }
            }
            out
        })
        .collect();
    (texts, used)
}

/// `fix_source` for a program of several modules: every module's file can change,
/// and a round is kept only if it helps the whole program. `likely` also applies the
/// `likely` fixes, such as an E003 edit to another module's `pub` signature.
pub fn fix_program(entry: &str, only: Option<&str>, likely: bool) -> ProgramOutcome {
    fix_program_with(entry, only, likely, &|p| std::fs::read_to_string(p))
}

/// `fix_program`, reading the files with `read` instead of from disk: `drics lsp`
/// passes the editor's unsaved buffers (RFC 0012, B.1). Nothing is written.
pub fn fix_program_with(
    entry: &str,
    only: Option<&str>,
    likely: bool,
    read: crate::modules::Reader,
) -> ProgramOutcome {
    use std::collections::HashMap;
    let mut texts: HashMap<String, String> = HashMap::new();
    let mut out = ProgramOutcome::default();
    let Some(first) = load_over(entry, &texts, read) else {
        return out;
    };
    // Only the modules' files are fixed, never drics.toml.
    let module_files: Vec<usize> = first.modules.iter().map(|m| m.index).collect();
    let originals: Vec<(String, String)> = module_files
        .iter()
        .map(|i| {
            let (n, _, t) = first.file.file(*i);
            (n.to_string(), t.to_string())
        })
        .collect();
    let commit = |texts: &mut HashMap<String, String>, file: &SourceFile, new: Vec<String>| {
        for i in &module_files {
            if let Some(t) = new.get(*i) {
                let (n, _, _) = file.file(*i);
                texts.insert(key(n), t.clone());
            }
        }
    };
    let errors_of = |texts: &HashMap<String, String>| -> Vec<Diag> {
        load_over(entry, texts, read)
            .map(|l| l.diags)
            .unwrap_or_default()
    };
    for _ in 0..MAX_ROUNDS {
        let Some(now) = load_over(entry, &texts, read) else {
            break;
        };
        let before = now.diags.clone();
        let in_module = |d: &Diag| {
            d.edit.as_deref().is_some_and(|f| {
                f.edits
                    .iter()
                    .all(|e| module_files.contains(&now.file.file_index(e.start)))
            })
        };
        let fixes: Vec<(&Diag, &Fix)> = before
            .iter()
            .filter(|d| match only {
                Some(c) => d.code == c,
                None => !OPT_IN.contains(&d.code),
            })
            .filter(|d| in_module(d))
            .filter_map(|d| d.edit.as_deref().map(|f| (d, f)))
            .filter(|(_, f)| likely || !f.likely)
            .collect();
        if fixes.is_empty() {
            break;
        }
        let mut changed = false;
        let (all, used) = apply_files(&now.file, &fixes);
        let mut trial = texts.clone();
        commit(&mut trial, &now.file, all);
        if helps(&before, &errors_of(&trial)) {
            texts = trial;
            out.applied.extend(used.iter().map(|d| (d.code, fix_id(d))));
            changed = true;
        } else {
            for (d, fix) in &fixes {
                let Some(cur) = load_over(entry, &texts, read) else {
                    break;
                };
                let Some(same) = cur.diags.iter().find(|c| {
                    c.code == d.code && c.msg == d.msg && c.edit.as_deref() == Some(*fix)
                }) else {
                    continue;
                };
                let one = [(same, same.edit.as_deref().unwrap())];
                let (new, used) = apply_files(&cur.file, &one);
                let mut trial = texts.clone();
                commit(&mut trial, &cur.file, new);
                if !used.is_empty() && helps(&cur.diags, &errors_of(&trial)) {
                    texts = trial;
                    out.applied.push((d.code, fix.id));
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
        out.rounds += 1;
    }
    for (name, before) in originals {
        if let Some(after) = texts.get(&key(&name))
            && *after != before
        {
            out.changed.push((name, before, after.clone()));
        }
    }
    out
}

/// `drics fix` on a program of several modules.
fn command_program(
    entry: &str,
    code: Option<&str>,
    dry_run: bool,
    check: bool,
    likely: bool,
) -> ExitCode {
    let out = fix_program(entry, code, likely);
    let n = out.applied.len();
    if dry_run || check {
        for (name, a, b) in &out.changed {
            print!("{}", unified_diff(name, a, b));
        }
        if n == 0 {
            eprintln!("{entry}: nothing to fix");
            return ExitCode::SUCCESS;
        }
        eprintln!("{entry}: {n} fix(es) would be applied");
        return if check {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }
    for (name, _, after) in &out.changed {
        if let Err(e) = std::fs::write(name, after) {
            eprintln!("error: cannot write {name}: {e}");
            return ExitCode::from(2);
        }
    }
    report_applied(&out.applied);
    let Ok(l) = crate::modules::load(entry) else {
        return ExitCode::from(2);
    };
    for d in &l.diags {
        eprintln!("{}", render_human(d, &l.file));
    }
    let left = l.diags.iter().filter(|d| d.is_error()).count();
    if left == 0 {
        eprintln!("{entry}: ok ({n} fix(es) applied)");
        ExitCode::SUCCESS
    } else {
        eprintln!("{entry}: {n} fix(es) applied, {left} error(s) left to fix by hand");
        ExitCode::FAILURE
    }
}

fn report_applied(applied: &[(&'static str, &'static str)]) {
    let mut counts: Vec<(&str, &str, usize)> = vec![];
    for (c, id) in applied {
        match counts.iter_mut().find(|(a, b, _)| a == c && b == id) {
            Some(e) => e.2 += 1,
            None => counts.push((c, id, 1)),
        }
    }
    for (c, id, k) in &counts {
        eprintln!("fixed {k} x {c} ({id})");
    }
}

/// `drics fix <file> [--code CODE] [--dry-run] [--check] [--likely]`.
pub fn command(
    path: &str,
    code: Option<&str>,
    dry_run: bool,
    check: bool,
    likely: bool,
) -> ExitCode {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: cannot read {path}: {e}");
            return ExitCode::from(2);
        }
    };
    // A program of several modules, or one with a drics.toml (RFC 0009).
    if crate::modules::load(path).is_ok_and(|l| !l.is_single()) {
        return command_program(path, code, dry_run, check, likely);
    }
    let out = fix_source(&text, code);
    let n = out.applied.len();
    if dry_run || check {
        print!("{}", unified_diff(path, &text, &out.text));
        if n == 0 {
            eprintln!("{path}: nothing to fix");
            return ExitCode::SUCCESS;
        }
        eprintln!("{path}: {n} fix(es) would be applied");
        return if check {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }
    if n > 0
        && let Err(e) = std::fs::write(path, &out.text)
    {
        eprintln!("error: cannot write {path}: {e}");
        return ExitCode::from(2);
    }
    report_applied(&out.applied);
    // Check again, and show what is left.
    let file = SourceFile::new(path, out.text);
    let diags = errors(&file.text);
    for d in &diags {
        eprintln!("{}", render_human(d, &file));
    }
    let left = diags.iter().filter(|d| d.is_error()).count();
    if left == 0 {
        eprintln!("{path}: ok ({n} fix(es) applied)");
        ExitCode::SUCCESS
    } else {
        eprintln!("{path}: {n} fix(es) applied, {left} error(s) left to fix by hand");
        ExitCode::FAILURE
    }
}
