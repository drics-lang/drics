//! `drics lsp`: a Language Server (LSP 3.17) over standard input and output
//! (RFC 0012, Part B.1, the stage "LSP core").
//!
//! It gives the diagnostics of the real checker on the editor's unsaved buffers,
//! across the modules of a program (RFC 0009), each fix with edits as a quick fix and
//! `source.fixAll.drics` as `drics fix` does it, formatting with `drics fmt`'s
//! formatter, completion with locals first (0.9.25, `complete.rs`), hover with types, effects, contracts and module budgets, go to
//! definition across modules, and find references and rename across the files of a
//! program (0.9.23, `rename.rs`).
//!
//! It never runs program code, never writes a file and never uses the network, so a
//! hostile folder is safe to open: it reads the files of the program under the
//! program's root, parses and checks them, and answers. Everything is std-only: the
//! framing and the JSON writer are in `rpc.rs`, the reader is `crate::json`.

mod analysis;
mod complete;
pub(crate) mod nav;
mod pos;
mod rename;
pub(crate) mod rpc;

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::process::ExitCode;

use crate::json::Json;

use analysis::{Docs, LDiag, LFix, Range, analyze, is_drics};
use pos::{Enc, to_offset, to_pos};
use rpc::{Frame, arr_at, at, int_at, num, obj, s, str_at};

/// `drics lsp [--stdio]`.
pub fn cli(args: &[String]) -> ExitCode {
    if let Some(a) = args.iter().find(|a| *a != "--stdio") {
        eprintln!("error: `drics lsp` does not take `{a}`; it speaks LSP on stdin and stdout");
        return ExitCode::from(2);
    }
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut output = std::io::stdout().lock();
    ExitCode::from(serve(&mut input, &mut output))
}

/// Serves one client until `exit` or the end of the input. Returns the exit code:
/// 0 after `shutdown` then `exit`, 1 otherwise, as LSP asks.
pub fn serve(input: &mut impl BufRead, output: &mut impl Write) -> u8 {
    let mut srv = Server::default();
    loop {
        let replies = match rpc::read_frame(input) {
            Frame::Eof => return if srv.shut_down { 0 } else { 1 },
            Frame::Bad(why) => vec![rpc::error(&Json::Null, rpc::PARSE_ERROR, &why)],
            Frame::Body(body) => srv.message(&body),
        };
        for r in &replies {
            if rpc::write_frame(output, r).is_err() {
                return 1;
            }
        }
        if let Some(code) = srv.exit {
            return code;
        }
    }
}

/// One entry's last check: the URIs of every file its program read, and its diagnostics.
type Checked = (Vec<String>, Vec<LDiag>);

/// The stack of each thread that checks a program: what `main.rs` gives the command line
/// (`CLI_STACK_BYTES`). Only the pages used are touched.
const CHECK_STACK_BYTES: usize = 256 << 20;

#[derive(Default)]
struct Server {
    initialized: bool,
    shut_down: bool,
    exit: Option<u8>,
    enc: Enc,
    /// The client applies a code action's edit after `codeAction/resolve`.
    resolve_edits: bool,
    docs: Docs,
    /// The diagnostics last computed, by URI.
    diags: BTreeMap<String, Vec<LDiag>>,
    /// What was last published for each URI, as JSON, so only changes are sent.
    published: BTreeMap<String, String>,
    /// For each open buffer checked as an entry: the URIs of every file its program read,
    /// and its diagnostics. An edit re-checks only the entries whose program read the
    /// edited buffer (TASKS.md D01: with 4 files of a 10,000-line project open, an edit
    /// re-checked all 4 programs, 170 ms instead of 51).
    checked: BTreeMap<String, Checked>,
}

impl Server {
    /// Handles one message body and returns the messages to send.
    fn message(&mut self, body: &[u8]) -> Vec<Json> {
        let Ok(text) = std::str::from_utf8(body) else {
            return vec![rpc::error(
                &Json::Null,
                rpc::PARSE_ERROR,
                "the message is not UTF-8",
            )];
        };
        let msg = match crate::json::parse(text) {
            Ok(m) => m,
            Err(e) => return vec![rpc::error(&Json::Null, rpc::PARSE_ERROR, &e)],
        };
        let id = msg.get("id").cloned();
        let id_ok = matches!(id, Some(Json::Num(_) | Json::Str(_)));
        let Some(method) = str_at(&msg, &["method"]).map(str::to_string) else {
            // A response to a request of ours (the server sends none), or junk.
            if id.is_some() && (msg.get("result").is_some() || msg.get("error").is_some()) {
                return vec![];
            }
            let id = if id_ok { id.unwrap() } else { Json::Null };
            return vec![rpc::error(
                &id,
                rpc::INVALID_REQUEST,
                "not a JSON-RPC request",
            )];
        };
        let params = msg.get("params").cloned().unwrap_or(Json::Null);
        if id.is_some() && !id_ok {
            return vec![rpc::error(
                &Json::Null,
                rpc::INVALID_REQUEST,
                "a bad request id",
            )];
        }
        // A panic is a bug in the server; it answers with an error and goes on.
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &id {
            Some(id) => vec![self.request(id, &method, &params)],
            None => self.notification(&method, &params),
        }));
        match run {
            Ok(out) => out,
            Err(_) => match id {
                Some(id) => vec![rpc::error(
                    &id,
                    rpc::INTERNAL_ERROR,
                    &format!("drics lsp failed on `{method}` (a bug in drics)"),
                )],
                None => vec![],
            },
        }
    }

    fn request(&mut self, id: &Json, method: &str, params: &Json) -> Json {
        if method == "initialize" {
            if self.initialized {
                return rpc::error(id, rpc::INVALID_REQUEST, "`initialize` was already called");
            }
            return rpc::response(id, self.initialize(params));
        }
        if !self.initialized {
            return rpc::error(
                id,
                rpc::SERVER_NOT_INITIALIZED,
                "the server is not initialized yet",
            );
        }
        if self.shut_down {
            return rpc::error(id, rpc::INVALID_REQUEST, "the server is shut down");
        }
        let result = match method {
            "shutdown" => {
                self.shut_down = true;
                Ok(Json::Null)
            }
            "textDocument/hover" => self.hover(params),
            "textDocument/completion" => self.completion(params),
            "textDocument/definition" => self.definition(params),
            "textDocument/formatting" => self.formatting(params),
            "textDocument/codeAction" => self.code_actions(params),
            "codeAction/resolve" => self.resolve(params),
            "textDocument/references" => self.references(params),
            "textDocument/prepareRename" | "textDocument/rename" => {
                return match self.rename(method, params) {
                    Ok(r) => rpc::response(id, r),
                    Err((code, why)) => rpc::error(id, code, &why),
                };
            }
            _ => {
                return rpc::error(
                    id,
                    rpc::METHOD_NOT_FOUND,
                    &format!("`{method}` is not supported"),
                );
            }
        };
        match result {
            Ok(r) => rpc::response(id, r),
            Err(why) => rpc::error(id, rpc::INVALID_PARAMS, &why),
        }
    }

    fn notification(&mut self, method: &str, params: &Json) -> Vec<Json> {
        if method == "exit" {
            self.exit = Some(if self.shut_down { 0 } else { 1 });
            return vec![];
        }
        if !self.initialized || self.shut_down {
            return vec![];
        }
        match method {
            "textDocument/didOpen" => {
                let (Some(uri), Some(text)) = (
                    str_at(params, &["textDocument", "uri"]),
                    str_at(params, &["textDocument", "text"]),
                ) else {
                    return vec![];
                };
                let version = int_at(params, &["textDocument", "version"]).unwrap_or(0);
                self.docs.insert(
                    uri.to_string(),
                    analysis::Doc {
                        text: text.to_string(),
                        version,
                    },
                );
                self.refresh(None)
            }
            "textDocument/didChange" => {
                let Some(uri) = str_at(params, &["textDocument", "uri"]) else {
                    return vec![];
                };
                let enc = self.enc;
                let Some(doc) = self.docs.get_mut(uri) else {
                    return vec![];
                };
                for ch in arr_at(params, &["contentChanges"]) {
                    let Some(text) = str_at(ch, &["text"]) else {
                        continue;
                    };
                    match ch.get("range").and_then(range_of) {
                        // Incremental: replace the range.
                        Some(r) => {
                            let a = to_offset(&doc.text, r.start.0, r.start.1, enc);
                            let b = to_offset(&doc.text, r.end.0, r.end.1, enc).max(a);
                            doc.text.replace_range(a..b, text);
                        }
                        None => doc.text = text.to_string(),
                    }
                }
                if let Some(v) = int_at(params, &["textDocument", "version"]) {
                    doc.version = v;
                }
                let uri = uri.to_string();
                self.refresh(Some(&uri))
            }
            "textDocument/didClose" => {
                if let Some(uri) = str_at(params, &["textDocument", "uri"]) {
                    self.docs.remove(uri);
                }
                self.refresh(None)
            }
            // `initialized`, `didSave`, `$/cancelRequest`, `$/setTrace`, and any
            // other notification: nothing to do.
            _ => vec![],
        }
    }

    fn initialize(&mut self, params: &Json) -> Json {
        self.initialized = true;
        let offered = arr_at(params, &["capabilities", "general", "positionEncodings"]);
        if offered.iter().any(|e| e.as_str() == Some("utf-8")) {
            self.enc = Enc::Utf8;
        }
        self.resolve_edits = arr_at(
            params,
            &[
                "capabilities",
                "textDocument",
                "codeAction",
                "resolveSupport",
                "properties",
            ],
        )
        .iter()
        .any(|p| p.as_str() == Some("edit"));
        obj(vec![
            (
                "capabilities",
                obj(vec![
                    ("positionEncoding", s(self.enc.name())),
                    (
                        "textDocumentSync",
                        obj(vec![
                            ("openClose", Json::Bool(true)),
                            // Full text on each change.
                            ("change", num(1)),
                        ]),
                    ),
                    ("hoverProvider", Json::Bool(true)),
                    (
                        "completionProvider",
                        obj(vec![
                            ("triggerCharacters", Json::Arr(vec![s(".")])),
                            ("resolveProvider", Json::Bool(false)),
                        ]),
                    ),
                    ("definitionProvider", Json::Bool(true)),
                    ("referencesProvider", Json::Bool(true)),
                    (
                        "renameProvider",
                        obj(vec![("prepareProvider", Json::Bool(true))]),
                    ),
                    ("documentFormattingProvider", Json::Bool(true)),
                    (
                        "codeActionProvider",
                        obj(vec![
                            (
                                "codeActionKinds",
                                Json::Arr(vec![s("quickfix"), s(FIX_ALL)]),
                            ),
                            ("resolveProvider", Json::Bool(true)),
                        ]),
                    ),
                ]),
            ),
            (
                "serverInfo",
                obj(vec![
                    ("name", s("drics")),
                    ("version", s(env!("CARGO_PKG_VERSION"))),
                ]),
            ),
        ])
    }

    // ---------- diagnostics ----------

    /// Checks every open Drics buffer, each as the entry of its program, and
    /// publishes the diagnostics of every file that changed, open or not. With
    /// `edited`, an entry whose program did not read that buffer keeps the
    /// diagnostics of its last check; without it (a buffer opened or closed), every
    /// entry is checked again.
    fn refresh(&mut self, edited: Option<&str>) -> Vec<Json> {
        let mut all: BTreeMap<String, Vec<LDiag>> = BTreeMap::new();
        let mut checked = BTreeMap::new();
        // Keep what the edit cannot change; check the rest, each program on its own
        // thread (they only read the buffers), in the order of the buffers.
        let mut kept = BTreeMap::new();
        let mut redo = vec![];
        for uri in self.docs.keys().filter(|u| is_drics(u)) {
            match (edited, self.checked.remove(uri)) {
                (Some(e), Some((read, diags))) if !read.iter().any(|r| r == e) => {
                    kept.insert(uri.clone(), (read, diags));
                }
                _ => redo.push(uri.clone()),
            }
        }
        let (docs, enc) = (&self.docs, self.enc);
        let check = move |uri: &str| {
            analyze(docs, uri, None).map(|an| (an.uris.clone(), an.diagnostics(enc)))
        };
        let fresh: Vec<(String, Option<Checked>)> = if redo.len() < 2 {
            redo.into_iter()
                .map(|u| {
                    let r = check(&u);
                    (u, r)
                })
                .collect()
        } else {
            std::thread::scope(|sc| {
                let jobs: Vec<_> = redo
                    .into_iter()
                    .map(|uri| {
                        // The stack a deep program needs, as on the command line.
                        let job = std::thread::Builder::new()
                            .stack_size(CHECK_STACK_BYTES)
                            .spawn_scoped(sc, {
                                let uri = uri.clone();
                                move || check(&uri)
                            });
                        (uri, job)
                    })
                    .collect();
                jobs.into_iter()
                    .map(|(uri, job)| {
                        let res = match job {
                            Ok(j) => j.join().expect("a check thread panicked"),
                            Err(_) => check(&uri),
                        };
                        (uri, res)
                    })
                    .collect()
            })
        };
        let mut results: BTreeMap<String, Option<Checked>> =
            kept.into_iter().map(|(u, c)| (u, Some(c))).collect();
        results.extend(fresh);
        for (uri, res) in results {
            all.entry(uri.clone()).or_default();
            let Some((read, diags)) = res else {
                continue;
            };
            for d in &diags {
                let list = all.entry(d.uri.clone()).or_default();
                // The same mistake seen from two entries is shown once.
                if !list
                    .iter()
                    .any(|x| x.range == d.range && x.code == d.code && x.message == d.message)
                {
                    list.push(d.clone());
                }
            }
            checked.insert(uri.clone(), (read, diags));
        }
        self.checked = checked;
        let mut out = vec![];
        let uris: Vec<String> = all.keys().chain(self.published.keys()).cloned().collect();
        for uri in uris {
            let list = all.get(&uri).map(Vec::as_slice).unwrap_or(&[]);
            let diags: Vec<Json> = list.iter().map(|d| self.diag_json(d)).collect();
            let key = rpc::to_string(&Json::Arr(diags.clone()));
            if self.published.get(&uri) == Some(&key) {
                continue;
            }
            let mut params = vec![("uri", s(&uri))];
            if let Some(doc) = self.docs.get(&uri) {
                params.push(("version", num(doc.version)));
            }
            params.push(("diagnostics", Json::Arr(diags)));
            out.push(rpc::notification(
                "textDocument/publishDiagnostics",
                obj(params),
            ));
            if list.is_empty() && !self.docs.contains_key(&uri) {
                self.published.remove(&uri);
            } else {
                self.published.insert(uri, key);
            }
        }
        self.diags = all;
        out
    }

    fn diag_json(&self, d: &LDiag) -> Json {
        let mut message = d.message.clone();
        if let Some(a) = &d.advice {
            message.push_str(&format!("\nfix: {a}"));
        }
        let mut fields = vec![
            ("range", range_json(d.range)),
            ("severity", num(if d.error { 1 } else { 2 })),
            ("code", s(d.code)),
            ("source", s("drics")),
            ("message", s(&message)),
        ];
        if !d.notes.is_empty() {
            let related = d
                .notes
                .iter()
                .map(|n| {
                    obj(vec![
                        (
                            "location",
                            obj(vec![("uri", s(&d.uri)), ("range", range_json(d.range))]),
                        ),
                        ("message", s(n)),
                    ])
                })
                .collect();
            fields.push(("relatedInformation", Json::Arr(related)));
        }
        obj(fields)
    }

    // ---------- requests on a document ----------

    /// The open document and the byte offset of the position of `params`.
    fn position(&self, params: &Json) -> Result<Option<(String, usize)>, String> {
        let uri = str_at(params, &["textDocument", "uri"]).ok_or("no `textDocument.uri`")?;
        let line = int_at(params, &["position", "line"]).ok_or("no `position.line`")?;
        let col = int_at(params, &["position", "character"]).ok_or("no `position.character`")?;
        let Some(doc) = self.docs.get(uri) else {
            return Ok(None);
        };
        let clamp = |n: i64| n.clamp(0, u32::MAX as i64) as u32;
        Ok(Some((
            uri.to_string(),
            to_offset(&doc.text, clamp(line), clamp(col), self.enc),
        )))
    }

    fn hover(&self, params: &Json) -> Result<Json, String> {
        let Some((uri, off)) = self.position(params)? else {
            return Ok(Json::Null);
        };
        let Some(an) = analyze(&self.docs, &uri, None).filter(|_| is_drics(&uri)) else {
            return Ok(Json::Null);
        };
        let Some((text, (a, b))) = nav::hover(&an, &self.docs, off) else {
            return Ok(Json::Null);
        };
        let (_, range) = an.range(a, b, self.enc);
        Ok(obj(vec![
            (
                "contents",
                obj(vec![("kind", s("markdown")), ("value", s(&text))]),
            ),
            ("range", range_json(range)),
        ]))
    }

    /// The names that fit at the cursor, best first (`complete.rs`).
    fn completion(&self, params: &Json) -> Result<Json, String> {
        let Some((uri, off)) = self.position(params)? else {
            return Ok(Json::Null);
        };
        if !is_drics(&uri) {
            return Ok(Json::Null);
        }
        let items = complete::complete(&self.docs, &uri, off);
        let text = self.docs.get(&uri).map_or("", |d| d.text.as_str());
        let enc = self.enc;
        let range = |a: usize, b: usize| {
            range_json(Range {
                start: to_pos(text, a, enc),
                end: to_pos(text, b, enc),
            })
        };
        Ok(obj(vec![
            ("isIncomplete", Json::Bool(false)),
            (
                "items",
                Json::Arr(
                    items
                        .iter()
                        .enumerate()
                        .map(|(k, i)| i.to_json(k, &range))
                        .collect(),
                ),
            ),
        ]))
    }

    fn definition(&self, params: &Json) -> Result<Json, String> {
        let Some((uri, off)) = self.position(params)? else {
            return Ok(Json::Null);
        };
        let Some(an) = analyze(&self.docs, &uri, None).filter(|_| is_drics(&uri)) else {
            return Ok(Json::Null);
        };
        let Some((file, a, b)) = nav::definition(&an, &self.docs, off) else {
            return Ok(Json::Null);
        };
        let (_, range) = an.range(a, b, self.enc);
        Ok(obj(vec![
            ("uri", s(&an.uris[file])),
            ("range", range_json(range)),
        ]))
    }

    /// Every place the name at the cursor is written, across the files of the program.
    fn references(&self, params: &Json) -> Result<Json, String> {
        let Some((uri, off)) = self.position(params)? else {
            return Ok(Json::Null);
        };
        let with_decl = at(params, &["context", "includeDeclaration"]) == Some(&Json::Bool(true));
        let refs = rename::references(&self.docs, &uri, off, self.enc, with_decl)?;
        Ok(Json::Arr(
            refs.into_iter()
                .map(|(u, r)| obj(vec![("uri", s(&u)), ("range", range_json(r))]))
                .collect(),
        ))
    }

    /// `prepareRename` (the range and the name, or null) and `rename` (one
    /// `WorkspaceEdit`). A rename that cannot be done is refused with RequestFailed and
    /// the reason, which editors show.
    fn rename(&self, method: &str, params: &Json) -> Result<Json, (i64, String)> {
        let bad = |why: String| (rpc::INVALID_PARAMS, why);
        let Some((uri, off)) = self.position(params).map_err(bad)? else {
            return Ok(Json::Null);
        };
        let failed = |why: String| (rpc::REQUEST_FAILED, why);
        if method == "textDocument/prepareRename" {
            return match rename::prepare(&self.docs, &uri, off, self.enc).map_err(failed)? {
                Some((r, name)) => Ok(obj(vec![
                    ("range", range_json(r)),
                    ("placeholder", s(&name)),
                ])),
                None => Ok(Json::Null),
            };
        }
        let new = str_at(params, &["newName"])
            .ok_or_else(|| bad("no `newName`".into()))?
            .to_string();
        let edits = rename::rename(&self.docs, &uri, off, &new, self.enc).map_err(failed)?;
        Ok(workspace_edit(&edits))
    }

    /// The whole buffer formatted by `drics fmt`'s formatter, as one edit. The
    /// client's options (tab size, spaces) are ignored: the formatter has none. A
    /// buffer that does not parse is left as it is.
    fn formatting(&self, params: &Json) -> Result<Json, String> {
        let uri = str_at(params, &["textDocument", "uri"]).ok_or("no `textDocument.uri`")?;
        let Some(doc) = self.docs.get(uri).filter(|_| is_drics(uri)) else {
            return Ok(Json::Null);
        };
        match crate::fmt::format_source(&doc.text) {
            Ok(out) if out != doc.text => Ok(Json::Arr(vec![text_edit(
                Range {
                    start: (0, 0),
                    end: pos::end_pos(&doc.text, self.enc),
                },
                &out,
            )])),
            _ => Ok(Json::Arr(vec![])),
        }
    }

    fn code_actions(&self, params: &Json) -> Result<Json, String> {
        let uri = str_at(params, &["textDocument", "uri"]).ok_or("no `textDocument.uri`")?;
        let want = at(params, &["range"])
            .and_then(range_of)
            .ok_or("no `range`")?;
        let only: Vec<&str> = arr_at(params, &["context", "only"])
            .iter()
            .filter_map(|k| k.as_str())
            .collect();
        let wanted = |kind: &str| {
            only.is_empty()
                || only
                    .iter()
                    .any(|o| kind == *o || kind.starts_with(&format!("{o}.")))
        };
        let mut actions = vec![];
        let diags = self.diags.get(uri).map(Vec::as_slice).unwrap_or(&[]);
        if wanted("quickfix") {
            for d in diags {
                let Some(fix) = &d.fix else { continue };
                if d.range.end < want.start || want.end < d.range.start {
                    continue;
                }
                let preferred = !fix.likely && fix.id != "fill-hole";
                let mut title = match &d.advice {
                    Some(a) => format!("{} ({})", capitalized(a), d.code),
                    None => format!("Apply `{}` ({})", fix.id, d.code),
                };
                if fix.likely {
                    title.push_str(", changes a `pub` signature");
                }
                actions.push(obj(vec![
                    ("title", s(&title)),
                    ("kind", s("quickfix")),
                    ("diagnostics", Json::Arr(vec![self.diag_json(d)])),
                    ("isPreferred", Json::Bool(preferred)),
                    ("edit", workspace_edit(&fix_edits(fix))),
                ]));
            }
        }
        let safe = diags.iter().any(|d| {
            d.fix
                .as_ref()
                .is_some_and(|f| !f.likely && !crate::fix::OPT_IN.contains(&d.code))
        });
        if safe && wanted(FIX_ALL) {
            let mut fields = vec![
                ("title", s("Fix all safe problems (drics fix)")),
                ("kind", s(FIX_ALL)),
                ("data", obj(vec![("uri", s(uri))])),
            ];
            if !self.resolve_edits {
                fields.push(("edit", self.fix_all(uri)));
            }
            actions.push(obj(fields));
        }
        Ok(Json::Arr(actions))
    }

    /// Fills in the edit of the fix-all action.
    fn resolve(&self, params: &Json) -> Result<Json, String> {
        let mut action = params.clone();
        if str_at(params, &["kind"]) == Some(FIX_ALL)
            && let Some(uri) = str_at(params, &["data", "uri"])
        {
            let edit = self.fix_all(uri);
            if let Json::Obj(fields) = &mut action {
                fields.retain(|(k, _)| k != "edit");
                fields.push(("edit".into(), edit));
            }
        }
        Ok(action)
    }

    fn fix_all(&self, uri: &str) -> Json {
        let edits = match analyze(&self.docs, uri, None) {
            Some(an) => an.fix_all(&self.docs, self.enc),
            None => vec![],
        };
        workspace_edit(&edits)
    }
}

/// The kind of the code action that applies every safe fix.
const FIX_ALL: &str = "source.fixAll.drics";

fn capitalized(a: &str) -> String {
    let mut cs = a.chars();
    match cs.next() {
        Some(c) => c.to_uppercase().chain(cs).collect(),
        None => String::new(),
    }
}

fn fix_edits(f: &LFix) -> Vec<(String, Range, String)> {
    f.edits.clone()
}

fn range_json(r: Range) -> Json {
    let p = |(l, c): (u32, u32)| obj(vec![("line", num(l as i64)), ("character", num(c as i64))]);
    obj(vec![("start", p(r.start)), ("end", p(r.end))])
}

fn range_of(j: &Json) -> Option<Range> {
    let p = |k: &str| -> Option<(u32, u32)> {
        let l = int_at(j, &[k, "line"])?;
        let c = int_at(j, &[k, "character"])?;
        Some((
            l.clamp(0, u32::MAX as i64) as u32,
            c.clamp(0, u32::MAX as i64) as u32,
        ))
    };
    Some(Range {
        start: p("start")?,
        end: p("end")?,
    })
}

fn text_edit(r: Range, text: &str) -> Json {
    obj(vec![("range", range_json(r)), ("newText", s(text))])
}

/// A `WorkspaceEdit` with `changes`, the edits grouped by URI.
fn workspace_edit(edits: &[(String, Range, String)]) -> Json {
    let mut by: BTreeMap<&str, Vec<Json>> = BTreeMap::new();
    for (uri, r, t) in edits {
        by.entry(uri).or_default().push(text_edit(*r, t));
    }
    let changes = by
        .into_iter()
        .map(|(u, es)| (u.to_string(), Json::Arr(es)))
        .collect();
    obj(vec![("changes", Json::Obj(changes))])
}
