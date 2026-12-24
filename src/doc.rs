//! `drics doc` and `drics test --doc` (PRODUCTION.md, Section 8: "API docs from comments, with
//! runnable examples that are tested"; 0.9.22).
//!
//! **Doc comments.** A doc comment is a run of lines that start with `///`, directly above a
//! top-level item (no blank line between); `//!` lines at the very top of a file document the
//! module. Both are ordinary `//` comments to the lexer, the checker and `drics fmt`, so no
//! program changes meaning. The text is Markdown: paragraphs, `- ` lists, `inline code` and
//! fenced code blocks.
//!
//! **Pages.** `drics doc` writes one page per module, and an index, as static HTML (no
//! JavaScript; readable without CSS) or Markdown (`--format md`). A page lists every `pub`
//! item in source order: functions with their signatures, effects and contracts, records with
//! their fields, enums with their variants.
//!
//! **Doc tests.** A fenced block tagged `drics` in a doc comment is a doc test, run by
//! `drics test FILE --doc`. The block is a program that imports the documented module
//! (`import M` is added unless the block has it), so it sees exactly the module's `pub` API,
//! as a user would. A block with a top-level `fn`, `test`, `type` or `enum` is a whole file,
//! whose `test` blocks are run; any other block is the body of one test, after its `import`
//! lines. A block tagged `drics no-run` is only checked. A doc test passes when its program
//! checks without errors and its tests pass. Lines in its diagnostics are the lines of the
//! documented file.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::ast::*;
use crate::diag::{SourceFile, json_str};
use crate::testrun::{self, Settings};

/// One documented item.
#[derive(Debug, Clone)]
pub struct Item {
    /// `fn`, `type` or `enum`.
    pub kind: &'static str,
    pub name: String,
    /// The declaration as Drics writes it, with contracts on their own lines.
    pub signature: String,
    /// For a function: its declared effects (empty: pure).
    pub effects: Option<Vec<String>>,
    pub doc: Doc,
    pub line: usize,
}

/// A doc comment: each line's text (after `///` and one space) and its line in the file.
#[derive(Debug, Clone, Default)]
pub struct Doc {
    pub lines: Vec<(usize, String)>,
    /// How many characters each line's prefix (`/// `) took, for the columns of doc tests.
    pub prefix: Vec<usize>,
}

impl Doc {
    pub fn text(&self) -> String {
        let ls: Vec<&str> = self.lines.iter().map(|(_, l)| l.as_str()).collect();
        ls.join("\n")
    }

    pub fn is_empty(&self) -> bool {
        self.lines.iter().all(|(_, l)| l.trim().is_empty())
    }

    /// The first paragraph, on one line.
    pub fn summary(&self) -> String {
        let mut words = vec![];
        for (_, l) in &self.lines {
            if l.trim().is_empty() || l.trim_start().starts_with("```") {
                break;
            }
            words.push(l.trim());
        }
        words.join(" ")
    }
}

/// The documentation of one module.
#[derive(Debug, Clone)]
pub struct ModuleDoc {
    /// The module as `import` names it: `std.hex`, `shop.cart`, or a file's stem.
    pub name: String,
    /// The file, as shown.
    pub file: String,
    pub doc: Doc,
    pub items: Vec<Item>,
    /// For a module of the program (not std): the directory `import` resolves from.
    pub root: Option<PathBuf>,
}

/// Strips a comment prefix (`///` or `//!`) and one space; the text and the prefix's width.
fn strip(line: &str, marker: &str) -> Option<(String, usize)> {
    let indent = line.len() - line.trim_start().len();
    let rest = line.trim_start().strip_prefix(marker)?;
    // `////` is an ordinary comment, as in Rust.
    if marker == "///" && rest.starts_with('/') {
        return None;
    }
    let (text, extra) = match rest.strip_prefix(' ') {
        Some(t) => (t, 1),
        None => (rest, 0),
    };
    Some((text.to_string(), indent + marker.len() + extra))
}

/// The `///` lines directly above the line holding `at` in `src`.
fn doc_above(src: &str, at: usize) -> Doc {
    let start = src[..at.min(src.len())].rfind('\n').map_or(0, |i| i + 1);
    let before: Vec<&str> = src[..start].lines().collect();
    let mut lines = vec![];
    let mut prefix = vec![];
    for (k, line) in before.iter().enumerate().rev() {
        match strip(line, "///") {
            Some((t, p)) => {
                lines.push((k + 1, t));
                prefix.push(p);
            }
            None => break,
        }
    }
    lines.reverse();
    prefix.reverse();
    Doc { lines, prefix }
}

/// The `//!` lines at the top of a file.
fn module_doc(src: &str) -> Doc {
    let mut d = Doc::default();
    for (k, line) in src.lines().enumerate() {
        match strip(line, "//!") {
            Some((t, p)) => {
                d.lines.push((k + 1, t));
                d.prefix.push(p);
            }
            None => break,
        }
    }
    d
}

fn type_params(ps: &[TypeParam]) -> String {
    if ps.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = ps
        .iter()
        .map(|p| {
            if p.bounds.is_empty() {
                p.name.clone()
            } else {
                let bs: Vec<&str> = p.bounds.iter().map(|(b, _)| b.as_str()).collect();
                format!("{}: {}", p.name, bs.join(" + "))
            }
        })
        .collect();
    format!("<{}>", parts.join(", "))
}

/// A function's declaration: `pub fn name<T>(a: A) -> R uses E`, then each `requires` and
/// `ensures` on a line of its own.
pub fn fn_signature(f: &FnDecl) -> String {
    let params: Vec<String> = f
        .params
        .iter()
        .map(|p| format!("{}: {}", p.name, p.ty))
        .collect();
    let mut s = format!(
        "pub fn {}{}({})",
        f.name,
        type_params(&f.type_params),
        params.join(", ")
    );
    if let Some(r) = &f.ret {
        s.push_str(&format!(" -> {r}"));
    }
    if !f.uses.is_empty() {
        let u: Vec<&str> = f.uses.iter().map(|(u, _)| u.as_str()).collect();
        s.push_str(&format!(" uses {}", u.join(", ")));
    }
    for c in &f.requires {
        s.push_str(&format!("\n    requires {}", c.text));
    }
    for c in &f.ensures {
        s.push_str(&format!("\n    ensures {}", c.text));
    }
    s
}

fn type_signature(t: &TypeDecl) -> String {
    let fs: Vec<String> = t
        .fields
        .iter()
        .map(|(n, ty)| format!("    {n}: {ty},"))
        .collect();
    format!(
        "pub type {}{} {{\n{}\n}}",
        t.name,
        type_params(&t.type_params),
        fs.join("\n")
    )
}

fn enum_signature(e: &EnumDecl) -> String {
    let vs: Vec<String> = e
        .variants
        .iter()
        .map(|v| {
            if v.fields.is_empty() {
                format!("    {},", v.name)
            } else {
                let fs: Vec<String> = v.fields.iter().map(|t| t.to_string()).collect();
                format!("    {}({}),", v.name, fs.join(", "))
            }
        })
        .collect();
    format!(
        "pub enum {}{} {{\n{}\n}}",
        e.name,
        type_params(&e.type_params),
        vs.join("\n")
    )
}

/// The documentation of a module whose own parse is `prog`, with spans in `src` counted
/// from `base` (a module of a program of several files).
pub fn module(
    name: &str,
    file: &str,
    src: &str,
    base: usize,
    prog: &Program,
    root: Option<PathBuf>,
) -> ModuleDoc {
    let line_of = |at: usize| src[..(at - base).min(src.len())].matches('\n').count() + 1;
    let mut items: Vec<(usize, Item)> = vec![];
    for f in prog.fns.iter().chain(&prog.intrinsics) {
        if f.is_pub {
            items.push((
                f.at,
                Item {
                    kind: "fn",
                    name: f.name.clone(),
                    signature: fn_signature(f),
                    effects: Some(f.uses.iter().map(|(u, _)| u.clone()).collect()),
                    doc: doc_above(src, f.at - base),
                    line: line_of(f.at),
                },
            ));
        }
    }
    for t in prog.types.iter().filter(|t| t.is_pub) {
        items.push((
            t.at,
            Item {
                kind: "type",
                name: t.name.clone(),
                signature: type_signature(t),
                effects: None,
                doc: doc_above(src, t.at - base),
                line: line_of(t.at),
            },
        ));
    }
    for e in prog.enums.iter().filter(|e| e.is_pub) {
        items.push((
            e.at,
            Item {
                kind: "enum",
                name: e.name.clone(),
                signature: enum_signature(e),
                effects: None,
                doc: doc_above(src, e.at - base),
                line: line_of(e.at),
            },
        ));
    }
    items.sort_by_key(|(at, _)| *at);
    ModuleDoc {
        name: name.to_string(),
        file: file.to_string(),
        doc: module_doc(src),
        items: items.into_iter().map(|(_, i)| i).collect(),
        root,
    }
}

/// The documentation of the standard module `name` (`hex` for `std.hex`).
pub fn std_module(name: &str) -> Option<ModuleDoc> {
    let src = crate::modules::std_source(name)?;
    let (prog, _) = crate::parser::parse_std_with_parens(src).ok()?;
    Some(module(
        &format!("std.{name}"),
        &format!("src/std/{name}.drc"),
        src,
        0,
        &prog,
        None,
    ))
}

/// What `drics doc` and `drics test --doc` were asked for: `std` (every standard module),
/// `std.NAME`, or the entry file of a program.
pub fn load_target(target: &str, json: bool) -> Result<Vec<ModuleDoc>, String> {
    if target == "std" {
        return Ok(crate::modules::STD_MODULES
            .iter()
            .filter_map(|(n, _)| std_module(n))
            .collect());
    }
    if let Some(n) = target.strip_prefix("std.") {
        return std_module(n).map(|m| vec![m]).ok_or_else(|| {
            format!(
                "there is no standard module `{target}`; the standard modules are {}",
                crate::modules::std_list()
            )
        });
    }
    let loaded = crate::modules::load(target)?;
    let errors = loaded.diags.iter().any(|d| d.is_error());
    if !loaded.diags.is_empty() {
        eprintln!("{}", testrun::render(&loaded.diags, &loaded.file, json));
    }
    if errors {
        return Err(format!("{target} does not check, so it was not documented"));
    }
    let dir = match Path::new(target).parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    if loaded.is_single() {
        let stem = Path::new(target)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = &loaded.file.text;
        let prog = crate::parser::parse_program(text).map_err(|d| d.msg)?;
        return Ok(vec![module(&stem, target, text, 0, &prog, Some(dir))]);
    }
    let mut out = vec![];
    for m in &loaded.modules {
        let (file, base, text) = loaded.file.file(m.index);
        if file.starts_with("<std>") {
            continue;
        }
        let Some(ast) = &m.ast else { continue };
        out.push(module(&m.path, file, text, base, ast, Some(dir.clone())));
    }
    Ok(out)
}

// ---------- rendering ----------

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}

/// Inline Markdown: `code` spans; everything else is text.
fn inline_html(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('`') {
        match rest[i + 1..].find('`') {
            Some(j) => {
                out.push_str(&esc(&rest[..i]));
                out.push_str(&format!("<code>{}</code>", esc(&rest[i + 1..i + 1 + j])));
                rest = &rest[i + 2 + j..];
            }
            None => break,
        }
    }
    out.push_str(&esc(rest));
    out
}

/// The Markdown of a doc comment as HTML: paragraphs, `- ` lists and fenced code.
fn md_html(text: &str) -> String {
    let mut out = String::new();
    let mut para: Vec<&str> = vec![];
    let mut list: Vec<String> = vec![];
    let mut code: Option<(String, Vec<&str>)> = None;
    fn flush(out: &mut String, para: &mut Vec<&str>, list: &mut Vec<String>) {
        if !para.is_empty() {
            let words: Vec<&str> = para.iter().map(|l| l.trim()).collect();
            out.push_str(&format!("<p>{}</p>\n", inline_html(&words.join(" "))));
            para.clear();
        }
        if !list.is_empty() {
            out.push_str("<ul>\n");
            for i in list.iter() {
                out.push_str(&format!("<li>{}</li>\n", inline_html(i)));
            }
            out.push_str("</ul>\n");
            list.clear();
        }
    }
    for line in text.lines() {
        if let Some((lang, body)) = &mut code {
            if line.trim_start().starts_with("```") {
                let class = if lang.is_empty() {
                    String::new()
                } else {
                    format!(" class=\"language-{}\"", esc(lang))
                };
                out.push_str(&format!(
                    "<pre><code{class}>{}</code></pre>\n",
                    esc(&body.join("\n"))
                ));
                code = None;
            } else {
                body.push(line);
            }
            continue;
        }
        let t = line.trim();
        if let Some(info) = t.strip_prefix("```") {
            flush(&mut out, &mut para, &mut list);
            let lang = info.split_whitespace().next().unwrap_or("").to_string();
            code = Some((lang, vec![]));
        } else if t.is_empty() {
            flush(&mut out, &mut para, &mut list);
        } else if let Some(item) = t.strip_prefix("- ") {
            if !para.is_empty() {
                let mut l = vec![];
                std::mem::swap(&mut l, &mut list);
                flush(&mut out, &mut para, &mut vec![]);
                list = l;
            }
            list.push(item.to_string());
        } else if !list.is_empty() && line.starts_with(' ') {
            // A list item continued on the next line.
            if let Some(last) = list.last_mut() {
                last.push(' ');
                last.push_str(t);
            }
        } else {
            if !list.is_empty() {
                flush(&mut out, &mut vec![], &mut list);
            }
            para.push(line);
        }
    }
    if let Some((_, body)) = code {
        out.push_str(&format!(
            "<pre><code>{}</code></pre>\n",
            esc(&body.join("\n"))
        ));
    }
    flush(&mut out, &mut para, &mut list);
    out
}

/// A doc comment's Markdown as written, with `drics no-run` fences shown as `drics`.
fn md_text(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|l| {
            let t = l.trim_start();
            if t.starts_with("```drics") {
                "```drics".to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    lines.join("\n")
}

fn anchor(i: &Item) -> String {
    format!("{}-{}", i.kind, i.name.to_lowercase())
}

fn effects_text(e: &[String]) -> String {
    if e.is_empty() {
        "pure".into()
    } else {
        e.join(", ")
    }
}

fn contracts_count(sig: &str) -> (usize, usize) {
    let r = sig
        .lines()
        .filter(|l| l.trim_start().starts_with("requires "))
        .count();
    let e = sig
        .lines()
        .filter(|l| l.trim_start().starts_with("ensures "))
        .count();
    (r, e)
}

const STYLE: &str = "body{font-family:system-ui,sans-serif;max-width:52rem;margin:2rem auto;padding:0 1rem;line-height:1.5}pre{background:#f4f4f4;padding:.6rem;overflow-x:auto}code{font-family:ui-monospace,monospace}h2{border-top:1px solid #ddd;padding-top:1rem}table{border-collapse:collapse}td,th{border:1px solid #ddd;padding:.2rem .5rem;text-align:left}";

fn html_page(title: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        esc(title)
    )
}

/// A module's page as HTML.
pub fn module_html(m: &ModuleDoc) -> String {
    let mut b = String::new();
    b.push_str("<nav><a href=\"index.html\">Index</a></nav>\n");
    b.push_str(&format!("<h1>Module <code>{}</code></h1>\n", esc(&m.name)));
    b.push_str(&md_html(&m.doc.text()));
    b.push_str(&format!("<p>Source: <code>{}</code></p>\n", esc(&m.file)));
    if !m.items.is_empty() {
        b.push_str("<h2 id=\"contents\">Contents</h2>\n<ul>\n");
        for i in &m.items {
            let s = i.doc.summary();
            b.push_str(&format!(
                "<li><a href=\"#{}\">{} <code>{}</code></a>{}</li>\n",
                anchor(i),
                i.kind,
                esc(&i.name),
                if s.is_empty() {
                    String::new()
                } else {
                    format!(": {}", inline_html(&s))
                }
            ));
        }
        b.push_str("</ul>\n");
    }
    for i in &m.items {
        b.push_str(&format!(
            "<h2 id=\"{}\">{} <code>{}</code></h2>\n",
            anchor(i),
            i.kind,
            esc(&i.name)
        ));
        b.push_str(&format!(
            "<pre><code class=\"language-drics\">{}</code></pre>\n",
            esc(&i.signature)
        ));
        if let Some(e) = &i.effects {
            let (r, n) = contracts_count(&i.signature);
            let mut line = format!("<p>Effects: {}", esc(&effects_text(e)));
            if r + n > 0 {
                line.push_str(&format!(
                    ". Contracts: {r} <code>requires</code>, {n} <code>ensures</code>"
                ));
            }
            line.push_str(&format!(". Line {}.</p>\n", i.line));
            b.push_str(&line);
        } else {
            b.push_str(&format!("<p>Line {}.</p>\n", i.line));
        }
        b.push_str(&md_html(&i.doc.text()));
    }
    html_page(&format!("{} - Drics API", m.name), &b)
}

/// A module's page as Markdown.
pub fn module_md(m: &ModuleDoc) -> String {
    let mut s = format!("[Index](index.md)\n\n# Module `{}`\n\n", m.name);
    if !m.doc.is_empty() {
        s.push_str(&md_text(&m.doc.text()));
        s.push_str("\n\n");
    }
    s.push_str(&format!("Source: `{}`\n\n", m.file));
    if !m.items.is_empty() {
        s.push_str("## Contents\n\n");
        for i in &m.items {
            let sum = i.doc.summary();
            s.push_str(&format!(
                "- [{} `{}`](#{}){}\n",
                i.kind,
                i.name,
                anchor(i),
                if sum.is_empty() {
                    String::new()
                } else {
                    format!(": {sum}")
                }
            ));
        }
        s.push('\n');
    }
    for i in &m.items {
        s.push_str(&format!(
            "<a id=\"{}\"></a>\n\n## {} `{}`\n\n```drics\n{}\n```\n\n",
            anchor(i),
            i.kind,
            i.name,
            i.signature
        ));
        if let Some(e) = &i.effects {
            let (r, n) = contracts_count(&i.signature);
            s.push_str(&format!("Effects: {}", effects_text(e)));
            if r + n > 0 {
                s.push_str(&format!(". Contracts: {r} `requires`, {n} `ensures`"));
            }
            s.push_str(&format!(". Line {}.\n\n", i.line));
        } else {
            s.push_str(&format!("Line {}.\n\n", i.line));
        }
        if !i.doc.is_empty() {
            s.push_str(&md_text(&i.doc.text()));
            s.push_str("\n\n");
        }
    }
    format!("{}\n", s.trim_end())
}

fn page_name(m: &ModuleDoc, ext: &str) -> String {
    format!("{}.{ext}", m.name)
}

/// A module's summary for the index, without a leading `NAME: ` that repeats its name.
fn module_summary(m: &ModuleDoc) -> String {
    let s = m.doc.summary();
    match s.strip_prefix(&format!("{}: ", m.name)) {
        Some(rest) => {
            let mut cs = rest.chars();
            cs.next()
                .map(|c| c.to_uppercase().collect::<String>() + cs.as_str())
                .unwrap_or_default()
        }
        None => s,
    }
}

/// The index page, as HTML.
pub fn index_html(ms: &[ModuleDoc]) -> String {
    let mut b = String::from(
        "<h1>API documentation</h1>\n<table>\n<tr><th>Module</th><th>Summary</th></tr>\n",
    );
    for m in ms {
        b.push_str(&format!(
            "<tr><td><a href=\"{}\"><code>{}</code></a></td><td>{}</td></tr>\n",
            esc(&page_name(m, "html")),
            esc(&m.name),
            inline_html(&module_summary(m))
        ));
    }
    b.push_str("</table>\n");
    html_page("Drics API", &b)
}

/// The index page, as Markdown.
pub fn index_md(ms: &[ModuleDoc]) -> String {
    let mut s = String::from("# API documentation\n\n| Module | Summary |\n|---|---|\n");
    for m in ms {
        s.push_str(&format!(
            "| [`{}`]({}) | {} |\n",
            m.name,
            page_name(m, "md"),
            module_summary(m).replace('|', "\\|")
        ));
    }
    s
}

/// Every page of the documentation: file names and contents, the index first.
pub fn pages(ms: &[ModuleDoc], md: bool) -> Vec<(String, String)> {
    let mut out = vec![];
    if md {
        out.push(("index.md".to_string(), index_md(ms)));
        for m in ms {
            out.push((page_name(m, "md"), module_md(m)));
        }
    } else {
        out.push(("index.html".to_string(), index_html(ms)));
        for m in ms {
            out.push((page_name(m, "html"), module_html(m)));
        }
    }
    out
}

/// `drics doc TARGET... [--format html|md] [-o DIR]`.
pub fn command(targets: &[&str], format: Option<&str>, out: Option<&str>) -> ExitCode {
    let md = match format {
        None | Some("html") => false,
        Some("md") => true,
        Some(f) => {
            eprintln!("error: --format is `html` or `md`, not `{f}`");
            return ExitCode::from(2);
        }
    };
    let mut ms: Vec<ModuleDoc> = vec![];
    for t in targets {
        match load_target(t, false) {
            Ok(m) => ms.extend(m),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(if e.contains("does not check") { 1 } else { 2 });
            }
        }
    }
    let dir = PathBuf::from(out.unwrap_or("doc"));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("error: cannot create {}: {e}", dir.display());
        return ExitCode::from(2);
    }
    let ps = pages(&ms, md);
    for (name, text) in &ps {
        let p = dir.join(name);
        if let Err(e) = std::fs::write(&p, text) {
            eprintln!("error: cannot write {}: {e}", p.display());
            return ExitCode::from(2);
        }
    }
    let items: usize = ms.iter().map(|m| m.items.len()).sum();
    eprintln!(
        "drics doc: {} module(s), {items} item(s): wrote {} file(s) to {}",
        ms.len(),
        ps.len(),
        dir.display()
    );
    ExitCode::SUCCESS
}

// ---------- doc tests ----------

/// A line of a doc test: its line in the file, the width of its comment prefix, its text.
pub type CodeLine = (usize, usize, String);

/// A fenced `drics` block: its fence's line, whether it is `no-run`, and its lines.
type Block = (usize, bool, Vec<CodeLine>);

/// One fenced `drics` block of a doc comment.
#[derive(Debug, Clone)]
pub struct DocTest {
    /// `doc std.hex.encode`, `doc std.hex.encode #2`, or `doc std.hex` for the module's own.
    pub name: String,
    /// The documented module's import path.
    pub module: String,
    pub file: String,
    /// The line of the opening fence.
    pub line: usize,
    /// The block's lines, each with its line in the file and its column offset.
    pub code: Vec<CodeLine>,
    pub no_run: bool,
    pub root: Option<PathBuf>,
}

/// Every doc test of a module, in source order.
pub fn doc_tests(m: &ModuleDoc) -> Vec<DocTest> {
    let mut out = vec![];
    let mut add = |base: String, doc: &Doc| {
        let bs = blocks_paired(doc);
        let many = bs.len() > 1;
        for (n, (line, no_run, code)) in bs.into_iter().enumerate() {
            let name = if many && n > 0 {
                format!("{base} #{}", n + 1)
            } else {
                base.clone()
            };
            out.push(DocTest {
                name,
                module: m.name.clone(),
                file: m.file.clone(),
                line,
                code,
                no_run,
                root: m.root.clone(),
            });
        }
    };
    add(format!("doc {}", m.name), &m.doc);
    for i in &m.items {
        add(format!("doc {}.{}", m.name, i.name), &i.doc);
    }
    out
}

/// The `drics` blocks of a doc comment, pairing every fence with its closing one so that
/// the body of a block in another language is never read as a fence.
fn blocks_paired(doc: &Doc) -> Vec<Block> {
    let mut out = vec![];
    // The block being read, and whether it is a `drics` one, which is kept.
    let mut open: Option<(Block, bool)> = None;
    for (k, (line, text)) in doc.lines.iter().enumerate() {
        let t = text.trim();
        match &mut open {
            Some(((_, _, body), keep)) => {
                if t.starts_with("```") {
                    if let Some((block, true)) = open.take() {
                        out.push(block);
                    }
                } else if *keep {
                    body.push((*line, doc.prefix[k], text.clone()));
                }
            }
            None => {
                if let Some(info) = t.strip_prefix("```") {
                    let words: Vec<&str> = info.split_whitespace().collect();
                    let drics = words.first() == Some(&"drics");
                    open = Some(((*line, words.contains(&"no-run"), vec![]), drics));
                }
            }
        }
    }
    out
}

/// Whether a line of a block starts a top-level item, which makes the block a whole file.
fn starts_item(code: &str) -> bool {
    ["fn ", "pub ", "test ", "type ", "enum "]
        .iter()
        .any(|k| code.starts_with(k))
}

fn imports_module(code: &str, module: &str) -> bool {
    code.strip_prefix("import ")
        .map(str::trim)
        .is_some_and(|r| r == module || r.starts_with(&format!("{module} as ")))
}

/// The program of a doc test, laid out so that its code is on the lines it has in the
/// documented file (when the header fits above it), and whether it is. A block that is the
/// body of a test gets `uses` with `effects`.
fn program_text(t: &DocTest, effects: &[String]) -> (String, bool) {
    let code: Vec<&str> = t.code.iter().map(|(_, _, c)| c.as_str()).collect();
    let whole = code.iter().any(|c| starts_item(c));
    let mut header: Vec<String> = vec![];
    if !code.iter().any(|c| imports_module(c, &t.module)) {
        header.push(format!("import {}", t.module));
    }
    let mut body: Vec<(usize, String)> = vec![];
    for (line, col, c) in &t.code {
        if !whole && c.starts_with("import ") {
            header.push(c.to_string());
            body.push((*line, String::new()));
        } else {
            body.push((*line, format!("{}{c}", " ".repeat(*col))));
        }
    }
    let quoted = t.name.replace('\\', "\\\\").replace('"', "\\\"");
    if !whole {
        let uses = if effects.is_empty() {
            String::new()
        } else {
            format!(" uses {}", effects.join(", "))
        };
        header.push(format!("test \"{quoted}\"{uses} {{"));
    }
    let close = if whole { None } else { Some("}".to_string()) };
    // The header goes on lines 1..=H; the code starts on line `t.line + 1`.
    if header.len() <= t.line {
        let mut lines: Vec<String> = header.clone();
        while lines.len() < t.line {
            lines.push(String::new());
        }
        for (_, c) in body {
            lines.push(c);
        }
        if let Some(c) = close {
            lines.push(c);
        }
        (format!("{}\n", lines.join("\n")), true)
    } else {
        let mut lines = header;
        lines.extend(body.into_iter().map(|(_, c)| c));
        if let Some(c) = close {
            lines.push(c);
        }
        (format!("{}\n", lines.join("\n")), false)
    }
}

/// Checks a doc test and runs its tests. The outcome's report has the diagnostics.
pub fn run_doc_test(t: &DocTest, json: bool) -> testrun::Outcome {
    // A block that is a test's body declares no effects; when it needs some (E003 names
    // them), it is checked again with them, so an example need not say `uses`.
    let first = load_doc_test(t, &[]);
    let needed: Vec<String> = match &first {
        Ok((l, _, _)) => {
            let mut es: Vec<String> = l
                .diags
                .iter()
                .filter(|d| d.code == "E003" && d.msg.starts_with("test \"doc "))
                .filter_map(|d| d.msg.split("uses effect `").nth(1))
                .filter_map(|r| r.split('`').next())
                .map(str::to_string)
                .collect();
            es.sort();
            es.dedup();
            es
        }
        Err(_) => vec![],
    };
    let loaded = if needed.is_empty() {
        first
    } else {
        load_doc_test(t, &needed)
    };
    let fail = |report: String| testrun::Outcome {
        passed: false,
        report,
        stderr: vec![],
        hits: None,
    };
    let (loaded, file) = match loaded {
        Ok((l, f, _)) => (l, f),
        Err(e) => return fail(format!("error: {e}")),
    };
    finish_doc_test(t, loaded, file, json)
}

type Prepared = (crate::modules::Loaded, SourceFile, bool);

fn load_doc_test(t: &DocTest, effects: &[String]) -> Result<Prepared, String> {
    let (text, aligned) = program_text(t, effects);
    let dir = t.root.clone().unwrap_or_else(|| PathBuf::from("<doc>"));
    let entry = dir.join("__doctest__.drc");
    let entry_s = entry.to_string_lossy().into_owned();
    let reader = |p: &Path| {
        if p == entry {
            Ok(text.clone())
        } else {
            std::fs::read_to_string(p)
        }
    };
    let loaded = crate::modules::load_with(&entry_s, &reader)?;
    // Shown under the documented file's name, whose lines the code keeps.
    let shown = if aligned {
        t.file.clone()
    } else {
        format!("{} (doc test at line {})", t.file, t.line)
    };
    let parts: Vec<(String, String)> = (0..loaded.file.len())
        .map(|i| {
            let (n, _, s) = loaded.file.file(i);
            let n = if i == 0 { shown.clone() } else { n.to_string() };
            (n, s.to_string())
        })
        .collect();
    let file = SourceFile::multi(parts);
    Ok((loaded, file, aligned))
}

fn finish_doc_test(
    t: &DocTest,
    loaded: crate::modules::Loaded,
    file: SourceFile,
    json: bool,
) -> testrun::Outcome {
    let fail = |report: String| testrun::Outcome {
        passed: false,
        report,
        stderr: vec![],
        hits: None,
    };
    let errors: Vec<_> = loaded
        .diags
        .iter()
        .filter(|d| d.is_error())
        .cloned()
        .collect();
    if !errors.is_empty() {
        return fail(testrun::render(&errors, &file, json));
    }
    let Some(prog) = loaded.prog else {
        return fail(format!("error: the doc test of {} did not load", t.name));
    };
    let mut out = testrun::Outcome {
        passed: true,
        report: String::new(),
        stderr: vec![],
        hits: None,
    };
    if t.no_run {
        return out;
    }
    let s = Settings {
        json,
        ..Settings::default()
    };
    for test in prog.tests.iter().filter(|x| !x.qualified) {
        let o = testrun::run_one(&prog, &file, test, &s);
        out.stderr.extend(o.stderr);
        if !o.passed {
            out.passed = false;
            if !out.report.is_empty() {
                out.report.push('\n');
            }
            out.report.push_str(&o.report);
        }
    }
    out
}

/// The options of `drics test --doc`.
pub struct TestOpts<'a> {
    pub filter: Option<&'a str>,
    pub list: bool,
    pub jobs: Option<usize>,
    pub json: bool,
    pub verbose: bool,
}

/// `drics test TARGET --doc`: runs every doc test of the target's modules.
pub fn test_command(target: &str, o: &TestOpts) -> ExitCode {
    let ms = match load_target(target, o.json) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(if e.contains("does not check") { 1 } else { 2 });
        }
    };
    let all: Vec<DocTest> = ms.iter().flat_map(doc_tests).collect();
    let total = all.len();
    let tests: Vec<DocTest> = all
        .into_iter()
        .filter(|t| testrun::selected(&t.name, o.filter))
        .collect();
    let filtered = total - tests.len();
    if o.list {
        if o.json {
            let items: Vec<String> = tests
                .iter()
                .map(|t| {
                    format!(
                        "{{\"kind\":\"doc\",\"name\":{},\"file\":{},\"line\":{}}}",
                        json_str(&t.name),
                        json_str(&t.file),
                        t.line
                    )
                })
                .collect();
            println!("{{\"tests\":[{}]}}", items.join(","));
        } else {
            for t in &tests {
                println!("{}", t.name);
            }
        }
        return ExitCode::SUCCESS;
    }
    if total == 0 {
        eprintln!("{target}: no doc tests");
        return ExitCode::SUCCESS;
    }
    let each = o.json || o.verbose;
    let jobs = o.jobs.unwrap_or_else(|| testrun::default_jobs(tests.len()));
    let (mut passed, mut failed) = (0, 0);
    testrun::in_order(
        tests.len(),
        jobs,
        |i| run_doc_test(&tests[i], o.json),
        |i, r| {
            for l in &r.stderr {
                eprintln!("{l}");
            }
            if r.passed {
                passed += 1;
                if each {
                    println!("{} ... ok", tests[i].name);
                }
            } else {
                failed += 1;
                println!("{} ... FAILED", tests[i].name);
                eprintln!("{}", r.report);
            }
        },
    );
    let gap = if each || failed > 0 { "\n" } else { "" };
    let filtered_text = if o.filter.is_some() {
        format!(", {filtered} filtered out")
    } else {
        String::new()
    };
    println!("{gap}{passed} passed, {failed} failed{filtered_text}");
    if failed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
