//! `drics lsp` (RFC 0012, B.1): scripted JSON-RPC sessions against the real binary,
//! over stdin and stdout with `Content-Length` framing. Each test writes its files
//! under `target/tmp/lsp/<name>`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use drics::diag::json_str as q;
use drics::json::Json;

// ---------- a scripted session ----------

#[derive(Default)]
struct Session {
    input: Vec<u8>,
}

struct Outcome {
    messages: Vec<Json>,
    code: i32,
    stderr: String,
}

fn frame(body: &str) -> Vec<u8> {
    let mut v = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    v.extend_from_slice(body.as_bytes());
    v
}

impl Session {
    /// A session that has sent `initialize` (id 0) with these client capabilities.
    fn new(capabilities: &str) -> Self {
        let mut s = Session::default();
        s.request(
            0,
            "initialize",
            &format!("{{\"processId\":null,\"rootUri\":null,\"capabilities\":{capabilities}}}"),
        );
        s.notify("initialized", "{}");
        s
    }

    fn request(&mut self, id: i64, method: &str, params: &str) -> &mut Self {
        let body = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":{},\"params\":{params}}}",
            q(method)
        );
        self.input.extend(frame(&body));
        self
    }

    fn notify(&mut self, method: &str, params: &str) -> &mut Self {
        let body = format!(
            "{{\"jsonrpc\":\"2.0\",\"method\":{},\"params\":{params}}}",
            q(method)
        );
        self.input.extend(frame(&body));
        self
    }

    fn raw(&mut self, bytes: &[u8]) -> &mut Self {
        self.input.extend_from_slice(bytes);
        self
    }

    fn open(&mut self, uri: &str, text: &str) -> &mut Self {
        self.notify(
            "textDocument/didOpen",
            &format!(
                "{{\"textDocument\":{{\"uri\":{},\"languageId\":\"drics\",\"version\":1,\"text\":{}}}}}",
                q(uri),
                q(text)
            ),
        )
    }

    fn change(&mut self, uri: &str, version: i64, text: &str) -> &mut Self {
        self.notify(
            "textDocument/didChange",
            &format!(
                "{{\"textDocument\":{{\"uri\":{},\"version\":{version}}},\"contentChanges\":[{{\"text\":{}}}]}}",
                q(uri),
                q(text)
            ),
        )
    }

    fn at(&mut self, id: i64, method: &str, uri: &str, line: u32, col: u32) -> &mut Self {
        self.request(
            id,
            method,
            &format!(
                "{{\"textDocument\":{{\"uri\":{}}},\"position\":{{\"line\":{line},\"character\":{col}}}}}",
                q(uri)
            ),
        )
    }

    fn end(&mut self) -> &mut Self {
        self.request(9999, "shutdown", "null");
        self.notify("exit", "null")
    }

    fn run(&self) -> Outcome {
        let mut child = Command::new(env!("CARGO_BIN_EXE_drics"))
            .arg("lsp")
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = self.input.clone();
        let writer = std::thread::spawn(move || {
            // The server may stop reading after `exit`; a broken pipe is fine.
            let _ = stdin.write_all(&input);
        });
        let out = child.wait_with_output().unwrap();
        writer.join().unwrap();
        Outcome {
            messages: parse_frames(&out.stdout),
            code: out.status.code().unwrap_or(-1),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }
}

fn parse_frames(mut out: &[u8]) -> Vec<Json> {
    let mut msgs = vec![];
    while !out.is_empty() {
        let text = String::from_utf8_lossy(out);
        let head_end = text.find("\r\n\r\n").expect("a header");
        let head = &text[..head_end];
        let n: usize = head
            .strip_prefix("Content-Length: ")
            .expect("Content-Length")
            .parse()
            .unwrap();
        let body = &out[head_end + 4..head_end + 4 + n];
        msgs.push(drics::json::parse(std::str::from_utf8(body).unwrap()).unwrap());
        out = &out[head_end + 4 + n..];
    }
    msgs
}

/// The value at a path of keys and array indexes, such as `["result", "0", "kind"]`.
fn get<'j>(j: &'j Json, path: &[&str]) -> &'j Json {
    let mut cur = j;
    for k in path {
        cur = match (cur, k.parse::<usize>()) {
            (Json::Arr(items), Ok(i)) => items.get(i),
            _ => cur.get(k),
        }
        .unwrap_or_else(|| panic!("no `{k}` in {cur:?}"));
    }
    cur
}

fn text<'j>(j: &'j Json, path: &[&str]) -> &'j str {
    get(j, path)
        .as_str()
        .unwrap_or_else(|| panic!("not a string: {path:?}"))
}

fn int(j: &Json, path: &[&str]) -> i64 {
    match get(j, path) {
        Json::Num(n) => n.parse().unwrap(),
        other => panic!("not a number: {other:?}"),
    }
}

fn items(j: &Json) -> &[Json] {
    match j {
        Json::Arr(xs) => xs,
        other => panic!("not an array: {other:?}"),
    }
}

/// `[start line, start column, end line, end column]` of a range.
fn range(j: &Json) -> [i64; 4] {
    [
        int(j, &["start", "line"]),
        int(j, &["start", "character"]),
        int(j, &["end", "line"]),
        int(j, &["end", "character"]),
    ]
}

impl Outcome {
    fn response(&self, id: i64) -> &Json {
        self.messages
            .iter()
            .find(|m| m.get("id") == Some(&Json::Num(id.to_string())))
            .unwrap_or_else(|| {
                panic!(
                    "no response {id} in {:?}; stderr: {}",
                    self.messages, self.stderr
                )
            })
    }

    fn result(&self, id: i64) -> &Json {
        let r = self.response(id);
        assert!(r.get("error").is_none(), "an error for {id}: {r:?}");
        get(r, &["result"])
    }

    fn error_code(&self, id: i64) -> i64 {
        int(self.response(id), &["error", "code"])
    }

    /// Every publishDiagnostics for `uri`, in order.
    fn published(&self, uri: &str) -> Vec<&[Json]> {
        self.messages
            .iter()
            .filter(|m| {
                m.get("method").and_then(|x| x.as_str()) == Some("textDocument/publishDiagnostics")
                    && text(m, &["params", "uri"]) == uri
            })
            .map(|m| items(get(m, &["params", "diagnostics"])))
            .collect()
    }

    /// The last diagnostics published for `uri`.
    fn diagnostics(&self, uri: &str) -> &[Json] {
        self.published(uri)
            .last()
            .copied()
            .unwrap_or_else(|| panic!("nothing published for {uri}: {:?}", self.messages))
    }

    fn hover(&self, id: i64) -> String {
        text(self.result(id), &["contents", "value"]).to_string()
    }
}

fn codes(ds: &[Json]) -> Vec<&str> {
    ds.iter().map(|d| text(d, &["code"])).collect()
}

// ---------- files and URIs ----------

/// A fresh directory with these files, as a canonical path.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("lsp")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (path, body) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    dir.canonicalize().unwrap()
}

/// The `file:` URI of a path, as the server writes it.
fn uri(p: &Path) -> String {
    let mut t = p.to_string_lossy().replace('\\', "/");
    if let Some(rest) = t.strip_prefix("//?/") {
        t = rest.to_string();
    }
    if !t.starts_with('/') {
        t.insert(0, '/');
    }
    let mut out = String::from("file://");
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// ---------- lifecycle ----------

#[test]
fn lsp_initialize_advertises_the_features_and_shutdown_then_exit_ends_with_0() {
    let out = Session::new("{}").end().run();
    let caps = get(out.result(0), &["capabilities"]);
    assert_eq!(text(caps, &["positionEncoding"]), "utf-16");
    assert_eq!(int(caps, &["textDocumentSync", "change"]), 1);
    assert_eq!(
        get(caps, &["textDocumentSync", "openClose"]),
        &Json::Bool(true)
    );
    for p in [
        "hoverProvider",
        "definitionProvider",
        "documentFormattingProvider",
    ] {
        assert_eq!(get(caps, &[p]), &Json::Bool(true), "{p}");
    }
    let kinds: Vec<&str> = items(get(caps, &["codeActionProvider", "codeActionKinds"]))
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["quickfix", "source.fixAll.drics"]);
    assert_eq!(text(out.result(0), &["serverInfo", "name"]), "drics");
    assert_eq!(out.result(9999), &Json::Null);
    assert_eq!(out.code, 0, "{}", out.stderr);
}

#[test]
fn lsp_exit_without_shutdown_is_1_and_requests_before_initialize_are_refused() {
    let mut s = Session::default();
    s.request(1, "textDocument/hover", "{}");
    s.request(2, "initialize", "{\"capabilities\":{}}");
    s.request(3, "initialize", "{\"capabilities\":{}}");
    s.notify("exit", "null");
    // Nothing after `exit` is read.
    s.request(4, "shutdown", "null");
    let out = s.run();
    assert_eq!(out.error_code(1), -32002);
    assert!(out.result(2).get("capabilities").is_some());
    assert_eq!(out.error_code(3), -32600);
    assert!(
        out.messages
            .iter()
            .all(|m| m.get("id") != Some(&Json::Num("4".into())))
    );
    assert_eq!(out.code, 1);
    // The end of the input without `shutdown` is also 1.
    assert_eq!(Session::new("{}").run().code, 1);
}

#[test]
fn lsp_requests_after_shutdown_are_invalid_and_unknown_methods_are_errors() {
    let mut s = Session::new("{}");
    s.request(1, "textDocument/completion", "{}");
    s.request(2, "workspace/symbol", "{\"query\":\"x\"}");
    // An unknown notification is ignored, as LSP asks.
    s.notify("workspace/didChangeConfiguration", "{\"settings\":{}}");
    s.notify("$/cancelRequest", "{\"id\":1}");
    s.request(3, "$/unknown", "{}");
    s.request(4, "shutdown", "null");
    s.request(5, "textDocument/hover", "{}");
    s.notify("exit", "null");
    let out = s.run();
    assert_eq!(out.error_code(1), -32601);
    assert!(text(out.response(1), &["error", "message"]).contains("textDocument/completion"));
    assert_eq!(out.error_code(2), -32601);
    assert_eq!(out.error_code(3), -32601);
    assert_eq!(out.result(4), &Json::Null);
    assert_eq!(out.error_code(5), -32600);
    assert_eq!(out.code, 0);
}

// ---------- diagnostics ----------

#[test]
fn lsp_publishes_the_checkers_diagnostics_for_an_unsaved_buffer_and_clears_them() {
    let dir = project("diags", &[]);
    // The file is not on disk at all: only the buffer exists.
    let u = uri(&dir.join("app.drc"));
    let bad = "fn main() uses Io {\n    let count = 0\n    count = 1\n    print(count)\n}\n";
    let good = bad.replace("let count", "let mut count");
    let mut s = Session::new("{}");
    s.open(&u, bad);
    s.change(&u, 2, &good);
    s.end();
    let out = s.run();
    let all = out.published(&u);
    assert_eq!(all.len(), 2, "{:?}", out.messages);
    let d = &all[0][0];
    assert_eq!(text(d, &["code"]), "E004");
    assert_eq!(int(d, &["severity"]), 1);
    assert_eq!(text(d, &["source"]), "drics");
    assert_eq!(range(get(d, &["range"])), [2, 4, 2, 9]);
    let msg = text(d, &["message"]);
    assert!(msg.starts_with("cannot assign to `count`"), "{msg}");
    assert!(
        msg.contains("\nfix: declare it with `let mut count = ...`"),
        "{msg}"
    );
    assert!(all[1].is_empty(), "the fixed buffer has no diagnostics");
    let versions: Vec<i64> = out
        .messages
        .iter()
        .filter(|m| m.get("method").is_some())
        .map(|m| int(m, &["params", "version"]))
        .collect();
    assert_eq!(versions, vec![1, 2]);
    assert!(!dir.join("app.drc").exists(), "the server writes nothing");
}

#[test]
fn lsp_diagnostics_match_drics_check_on_mistakes_drc_with_notes_as_related_information() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mistakes.drc");
    let src = std::fs::read_to_string(&path).unwrap();
    let u = uri(&path.canonicalize().unwrap());
    let out = Session::new("{}").open(&u, &src).end().run();
    let ds = out.diagnostics(&u);
    let (_, want) = drics::frontend(&src);
    let file = drics::diag::SourceFile::new("m.drc", src.as_str());
    assert_eq!(ds.len(), want.len());
    for (d, w) in ds.iter().zip(&want) {
        assert_eq!(text(d, &["code"]), w.code);
        assert!(text(d, &["message"]).starts_with(&w.msg));
        let (line, col) = file.line_col(w.at);
        // mistakes.drc is ASCII, so the character column is the UTF-16 one.
        assert_eq!(int(d, &["range", "start", "line"]), line as i64 - 1);
        assert_eq!(int(d, &["range", "start", "character"]), col as i64 - 1);
        let sev = if w.is_error() { 1 } else { 2 };
        assert_eq!(int(d, &["severity"]), sev);
        if !w.notes.is_empty() {
            let rel = items(get(d, &["relatedInformation"]));
            assert_eq!(rel.len(), w.notes.len());
            assert_eq!(text(&rel[0], &["message"]), w.notes[0]);
            assert_eq!(text(&rel[0], &["location", "uri"]), u);
        }
    }
}

#[test]
fn lsp_columns_are_utf16_code_units_with_non_ascii_text() {
    let dir = project("utf16", &[]);
    let u = uri(&dir.join("u.drc"));
    // `é` is one UTF-16 unit and two bytes; `😀` is two units and four bytes.
    let src = "fn main() uses Io {\n    print(\"é😀 ${txt}\")\n}\n";
    let out = Session::new("{}").open(&u, src).end().run();
    let d = &out.diagnostics(&u)[0];
    assert_eq!(text(d, &["code"]), "E001");
    // `    print("é😀 ${` is 4 + 6 + 1 + 1 + 2 + 1 + 2 units: `txt` starts at 17.
    assert_eq!(range(get(d, &["range"])), [1, 17, 1, 20]);
    // The rename fix's edit is in the same units, and so is a hover position.
    let src = "fn main() uses Io {\n    let text = \"é😀\"\n    print(\"é😀 ${txt} ${text}\")\n}\n";
    let mut s = Session::new("{}");
    s.open(&u, src);
    code_action(&mut s, 1, &u, (2, 3), "");
    s.at(2, "textDocument/hover", &u, 2, 25);
    s.at(3, "textDocument/definition", &u, 2, 25);
    s.end();
    let out = s.run();
    let fix = &items(out.result(1))[0];
    let edit = &items(get(fix, &["edit", "changes", &u]))[0];
    assert_eq!(text(edit, &["newText"]), "text");
    assert_eq!(range(get(edit, &["range"])), [2, 17, 2, 20]);
    assert_eq!(
        apply(src, std::slice::from_ref(edit)),
        src.replace("${txt}", "${text}")
    );
    assert!(out.hover(2).contains("let text: Str"), "{}", out.hover(2));
    assert_eq!(range(get(out.result(2), &["range"])), [2, 24, 2, 28]);
    assert_eq!(range(get(out.result(3), &["range"])), [1, 8, 1, 12]);
}

#[test]
fn lsp_uses_byte_columns_when_the_client_offers_utf8() {
    let dir = project("utf8", &[]);
    let u = uri(&dir.join("u.drc"));
    let src = "fn main() uses Io {\n    print(\"é😀 ${txt}\")\n}\n";
    let caps = "{\"general\":{\"positionEncodings\":[\"utf-8\",\"utf-16\"]}}";
    let mut s = Session::new(caps);
    s.open(&u, src);
    s.end();
    let out = s.run();
    assert_eq!(
        text(out.result(0), &["capabilities", "positionEncoding"]),
        "utf-8"
    );
    // In bytes: 4 + 7 + 2 + 4 + 3 = 20.
    assert_eq!(
        range(get(&out.diagnostics(&u)[0], &["range"])),
        [1, 20, 1, 23]
    );
}

// ---------- a program of several modules ----------

const MAIN: &str = "import cart\n\nfn main() uses Io {\n    let items = [cart.Item { name: \"tea\", cents: 250 }]\n    print(cart.total(items))\n}\n";
const CART: &str = "// The cart.\npub type Item {\n    name: Str\n    cents: Int\n}\n\n// The sum of the prices.\npub fn total(items: List<Item>) -> Int\n    requires items.len() > 0\n    ensures result >= 0\n{\n    items.map(fn(i) { i.cents }).sum()\n}\n";
const TOML: &str = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n\n[modules]\n\"cart\" = []\n";

#[test]
fn lsp_checks_across_modules_with_unsaved_buffers_and_reports_in_each_file() {
    let dir = project(
        "modules",
        &[("drics.toml", TOML), ("main.drc", MAIN), ("cart.drc", CART)],
    );
    let (mu, cu) = (uri(&dir.join("main.drc")), uri(&dir.join("cart.drc")));
    let mut s = Session::new("{}");
    s.open(&mu, MAIN);
    // An unsaved edit in cart.drc renames `total`: main.drc's call breaks (E601).
    s.open(&cu, &CART.replace("pub fn total", "pub fn sum"));
    // Back to the text on disk: both are clean again.
    s.change(&cu, 2, CART);
    s.end();
    let out = s.run();
    let main = out.published(&mu);
    assert!(main[0].is_empty(), "{:?}", main);
    assert_eq!(codes(main[1]), vec!["E601"], "{:?}", main[1]);
    assert_eq!(int(&main[1][0], &["range", "start", "line"]), 4);
    assert!(main.last().unwrap().is_empty());
    assert!(out.diagnostics(&cu).is_empty());
    assert!(std::fs::read_to_string(dir.join("cart.drc")).unwrap() == CART);
}

#[test]
fn lsp_reports_a_closed_modules_errors_and_the_budget_in_drics_toml() {
    // cart.drc, not open, prints: E610 against its pure budget, shown in cart.drc.
    let impure = CART.replace("    items.map", "    print(1)\n    items.map");
    let dir = project(
        "closed-module",
        &[
            ("drics.toml", TOML),
            ("main.drc", MAIN),
            ("cart.drc", &impure),
        ],
    );
    let (mu, cu) = (uri(&dir.join("main.drc")), uri(&dir.join("cart.drc")));
    let out = Session::new("{}").open(&mu, MAIN).end().run();
    assert!(out.diagnostics(&mu).is_empty());
    let cart = out.diagnostics(&cu);
    assert!(codes(cart).contains(&"E610"), "{cart:?}");
    let e610 = cart.iter().find(|d| text(d, &["code"]) == "E610").unwrap();
    assert_eq!(int(e610, &["range", "start", "line"]), 11);
}

#[test]
fn lsp_goes_to_definitions_across_modules() {
    let dir = project(
        "definition",
        &[("drics.toml", TOML), ("main.drc", MAIN), ("cart.drc", CART)],
    );
    let (mu, cu) = (uri(&dir.join("main.drc")), uri(&dir.join("cart.drc")));
    let mut s = Session::new("{}");
    s.open(&mu, MAIN);
    s.at(1, "textDocument/definition", &mu, 4, 16); // cart.`total`
    s.at(2, "textDocument/definition", &mu, 4, 12); // `cart`.total
    s.at(3, "textDocument/definition", &mu, 0, 9); // import `cart`
    s.at(4, "textDocument/definition", &mu, 3, 23); // cart.`Item` {
    s.at(5, "textDocument/definition", &mu, 3, 30); // Item { `name`: ...
    s.at(6, "textDocument/definition", &mu, 4, 22); // total(`items`)
    s.at(7, "textDocument/definition", &mu, 4, 6); // `print`: built in, nowhere
    s.end();
    let out = s.run();
    let loc = |id| {
        let r = out.result(id);
        (text(r, &["uri"]).to_string(), range(get(r, &["range"])))
    };
    assert_eq!(loc(1), (cu.clone(), [7, 7, 7, 12]));
    assert_eq!(loc(2), (cu.clone(), [0, 0, 0, 0]));
    assert_eq!(loc(3), (cu.clone(), [0, 0, 0, 0]));
    assert_eq!(loc(4), (cu.clone(), [1, 9, 1, 13]));
    assert_eq!(loc(5), (cu.clone(), [2, 4, 2, 8]));
    assert_eq!(loc(6), (mu.clone(), [3, 8, 3, 13]));
    assert_eq!(out.result(7), &Json::Null);
}

#[test]
fn lsp_hover_shows_signatures_effects_contracts_types_and_module_budgets() {
    let dir = project(
        "hover",
        &[("drics.toml", TOML), ("main.drc", MAIN), ("cart.drc", CART)],
    );
    let (mu, cu) = (uri(&dir.join("main.drc")), uri(&dir.join("cart.drc")));
    let mut s = Session::new("{}");
    s.open(&mu, MAIN);
    s.open(&cu, CART);
    s.at(1, "textDocument/hover", &mu, 4, 16); // cart.total
    s.at(2, "textDocument/hover", &mu, 4, 12); // the module cart
    s.at(3, "textDocument/hover", &mu, 4, 22); // the variable items
    s.at(4, "textDocument/hover", &mu, 2, 4); // main
    s.at(5, "textDocument/hover", &cu, 11, 25); // i.`cents`: a field
    s.at(6, "textDocument/hover", &cu, 11, 17); // fn(`i`): a parameter with no type
    s.at(7, "textDocument/hover", &mu, 3, 23); // cart.Item
    s.at(8, "textDocument/hover", &mu, 1, 0); // nothing
    s.end();
    let out = s.run();
    let total = out.hover(1);
    assert!(
        total.contains("pub fn total(items: List<Item>) -> Int\n    requires items.len() > 0\n    ensures result >= 0"),
        "{total}"
    );
    assert!(total.contains("module `cart`") && total.contains("**Effects:** pure"));
    assert!(
        total.contains("The sum of the prices."),
        "the doc comment: {total}"
    );
    let module = out.hover(2);
    assert!(module.contains("module cart"), "{module}");
    assert!(module.contains("**Budget:** pure ("), "{module}");
    assert!(module.contains("drics.toml:7)"), "{module}");
    assert!(
        out.hover(3).contains("let items: List<cart.Item>"),
        "{}",
        out.hover(3)
    );
    let main = out.hover(4);
    assert!(main.contains("fn main() uses Io"), "{main}");
    assert!(
        main.contains("- `Io`: main → print (line 5)"),
        "the call path: {main}"
    );
    let field = out.hover(5);
    assert!(
        field.contains("cents: Int") && field.contains("field of `Item`"),
        "{field}"
    );
    assert!(out.hover(6).contains("i: Item"), "{}", out.hover(6));
    assert!(
        out.hover(7)
            .contains("pub type Item {\n    name: Str\n    cents: Int\n}")
    );
    assert_eq!(out.result(8), &Json::Null);
    // The hover range is the word.
    assert_eq!(range(get(out.result(1), &["range"])), [4, 15, 4, 20]);
}

// ---------- code actions ----------

fn code_action(s: &mut Session, id: i64, uri: &str, lines: (u32, u32), only: &str) {
    s.request(
        id,
        "textDocument/codeAction",
        &format!(
            "{{\"textDocument\":{{\"uri\":{}}},\"range\":{{\"start\":{{\"line\":{},\"character\":0}},\"end\":{{\"line\":{},\"character\":0}}}},\"context\":{{\"diagnostics\":[]{only}}}}}",
            q(uri),
            lines.0,
            lines.1
        ),
    );
}

/// Applies a list of LSP text edits, each a whole-text replacement or a range.
fn apply(src: &str, edits: &[Json]) -> String {
    let off = |line: i64, col: i64| -> usize {
        let start: usize = src
            .split_inclusive('\n')
            .take(line as usize)
            .map(str::len)
            .sum();
        let line_text = &src[start..];
        let mut units = 0;
        for (i, c) in line_text.char_indices() {
            if units >= col as usize || c == '\n' {
                return start + i;
            }
            units += c.len_utf16();
        }
        src.len()
    };
    let mut es: Vec<(usize, usize, &str)> = edits
        .iter()
        .map(|e| {
            let r = range(get(e, &["range"]));
            (off(r[0], r[1]), off(r[2], r[3]), text(e, &["newText"]))
        })
        .collect();
    es.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_string();
    for (a, b, t) in es {
        out.replace_range(a..b, t);
    }
    out
}

const TWO_FIXES: &str = "fn greet(name: Str) {\n    print(\"hi ${name}\")\n}\n\nfn main() uses Io {\n    let n = 1\n    n = 2\n    greet(\"x\")\n}\n";

#[test]
fn lsp_offers_each_machine_edit_as_a_preferred_quick_fix_and_a_fix_all_like_drics_fix() {
    let dir = project("actions", &[("a.drc", TWO_FIXES)]);
    let u = uri(&dir.join("a.drc"));
    let mut s = Session::new("{}");
    s.open(&u, TWO_FIXES);
    code_action(&mut s, 1, &u, (0, 20), "");
    code_action(&mut s, 2, &u, (6, 7), ",\"only\":[\"quickfix\"]");
    code_action(&mut s, 3, &u, (0, 0), ",\"only\":[\"source.fixAll\"]");
    s.end();
    let out = s.run();
    let all = items(out.result(1));
    let kinds: Vec<&str> = all.iter().map(|a| text(a, &["kind"])).collect();
    assert_eq!(kinds, vec!["quickfix", "quickfix", "source.fixAll.drics"]);
    let e003 = &all[0];
    assert_eq!(text(e003, &["diagnostics", "0", "code"]), "E003");
    assert_eq!(get(e003, &["isPreferred"]), &Json::Bool(true));
    assert!(
        text(e003, &["title"]).starts_with("Add `uses Io`"),
        "{e003:?}"
    );
    let edits = items(get(e003, &["edit", "changes", &u]));
    assert!(apply(TWO_FIXES, edits).starts_with("fn greet(name: Str) uses Io {"));
    // Only the action of the diagnostic on line 7 (E004).
    let only = items(out.result(2));
    assert_eq!(only.len(), 1);
    assert_eq!(text(&only[0], &["diagnostics", "0", "code"]), "E004");
    // The fix-all edit is exactly what `drics fix` makes.
    let fix_all = items(out.result(3));
    assert_eq!(fix_all.len(), 1);
    let edits = items(get(&fix_all[0], &["edit", "changes", &u]));
    let want = drics::fix::fix_source(TWO_FIXES, None).text;
    assert_eq!(apply(TWO_FIXES, edits), want);
    assert!(drics::frontend(&want).1.is_empty());
    assert_eq!(
        std::fs::read_to_string(dir.join("a.drc")).unwrap(),
        TWO_FIXES
    );
}

#[test]
fn lsp_fix_all_is_resolved_lazily_when_the_client_supports_it() {
    let dir = project("resolve", &[]);
    let u = uri(&dir.join("a.drc"));
    let caps =
        "{\"textDocument\":{\"codeAction\":{\"resolveSupport\":{\"properties\":[\"edit\"]}}}}";
    let mut s = Session::new(caps);
    s.open(&u, TWO_FIXES);
    code_action(&mut s, 1, &u, (0, 0), ",\"only\":[\"source\"]");
    s.request(
        2,
        "codeAction/resolve",
        &format!(
            "{{\"title\":\"Fix all\",\"kind\":\"source.fixAll.drics\",\"data\":{{\"uri\":{}}}}}",
            q(&u)
        ),
    );
    s.end();
    let out = s.run();
    let action = &items(out.result(1))[0];
    assert!(action.get("edit").is_none(), "the edit comes with resolve");
    let resolved = out.result(2);
    let edits = items(get(resolved, &["edit", "changes", &u]));
    assert_eq!(
        apply(TWO_FIXES, edits),
        drics::fix::fix_source(TWO_FIXES, None).text
    );
}

#[test]
fn lsp_likely_fixes_and_hole_fills_are_offered_but_not_preferred() {
    // E003 in lib.drc, seen from main.drc: its edit changes lib's `pub` signature.
    let main = "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n";
    let lib = "pub fn f() -> Int {\n    print(1)\n    2\n}\n";
    let dir = project("likely", &[("main.drc", main), ("lib.drc", lib)]);
    let (mu, lu) = (uri(&dir.join("main.drc")), uri(&dir.join("lib.drc")));
    let hole = "fn half(n: Int) -> Int {\n    _ / 2\n}\n";
    let hu = uri(&dir.join("hole.drc"));
    let mut s = Session::new("{}");
    s.open(&mu, main);
    s.open(&hu, hole);
    code_action(&mut s, 1, &lu, (0, 5), "");
    code_action(&mut s, 2, &hu, (0, 5), "");
    s.end();
    let out = s.run();
    let likely = items(out.result(1));
    assert_eq!(
        likely.len(),
        1,
        "no fix-all: the only fix is likely: {likely:?}"
    );
    assert_eq!(get(&likely[0], &["isPreferred"]), &Json::Bool(false));
    assert!(text(&likely[0], &["title"]).contains("changes a `pub` signature"));
    let edits = items(get(&likely[0], &["edit", "changes", &lu]));
    assert!(apply(lib, edits).starts_with("pub fn f() -> Int uses Io {"));
    let holes = items(out.result(2));
    assert_eq!(
        holes.len(),
        1,
        "no fix-all: `drics fix` fills holes only with --code E031"
    );
    assert_eq!(text(&holes[0], &["diagnostics", "0", "code"]), "E031");
    assert_eq!(get(&holes[0], &["isPreferred"]), &Json::Bool(false));
    assert_eq!(
        apply(hole, items(get(&holes[0], &["edit", "changes", &hu]))),
        "fn half(n: Int) -> Int {\n    n / 2\n}\n"
    );
}

#[test]
fn lsp_fix_all_across_modules_uses_the_buffers_and_writes_nothing() {
    let main =
        "import lib\n\nfn main() uses Io {\n    let y = 1\n    y = 2\n    print(lib.f(y))\n}\n";
    let lib = "pub fn f(n: Int) -> Int {\n    let x = n + 1\n    x = x * 2\n    x\n}\n";
    let dir = project("fix-all-modules", &[("main.drc", main), ("lib.drc", "")]);
    let (mu, lu) = (uri(&dir.join("main.drc")), uri(&dir.join("lib.drc")));
    let mut s = Session::new("{}");
    s.open(&mu, main);
    // lib.drc is empty on disk; its buffer has the mistake.
    s.open(&lu, lib);
    code_action(
        &mut s,
        1,
        &mu,
        (0, 10),
        ",\"only\":[\"source.fixAll.drics\"]",
    );
    s.end();
    let out = s.run();
    let action = &items(out.result(1))[0];
    let changes = get(action, &["edit", "changes"]);
    let fixed = |u: &str, src: &str| apply(src, items(get(changes, &[u])));
    assert_eq!(fixed(&mu, main), main.replace("let y", "let mut y"));
    assert_eq!(fixed(&lu, lib), lib.replace("let x", "let mut x"));
    assert_eq!(std::fs::read_to_string(dir.join("lib.drc")).unwrap(), "");
    assert_eq!(std::fs::read_to_string(dir.join("main.drc")).unwrap(), main);
}

// ---------- formatting ----------

#[test]
fn lsp_formats_with_drics_fmt_ignoring_the_clients_options() {
    let dir = project("format", &[]);
    let u = uri(&dir.join("f.drc"));
    let messy = "fn  main( )uses Io{\n  let s=\"é😀\"\n      print(s)}\n";
    let broken = "fn main( {\n";
    let pu = uri(&dir.join("p.drc"));
    let tidy = drics::fmt::format_source("fn main() {\n}\n").unwrap();
    let tu = uri(&dir.join("t.drc"));
    let mut s = Session::new("{}");
    s.open(&u, messy);
    s.open(&pu, broken);
    s.open(&tu, &tidy);
    let opts = "\"options\":{\"tabSize\":2,\"insertSpaces\":false}";
    for (id, x) in [(1, &u), (2, &pu), (3, &tu)] {
        s.request(
            id,
            "textDocument/formatting",
            &format!("{{\"textDocument\":{{\"uri\":{}}},{opts}}}", q(x)),
        );
    }
    s.end();
    let out = s.run();
    let edits = items(out.result(1));
    assert_eq!(edits.len(), 1);
    // One edit for the whole buffer: its end is past the last line, in UTF-16.
    assert_eq!(range(get(&edits[0], &["range"])), [0, 0, 3, 0]);
    let want = drics::fmt::format_source(messy).unwrap();
    assert_eq!(text(&edits[0], &["newText"]), want);
    assert!(want.contains("    let s = \"é😀\""));
    assert!(
        items(out.result(2)).is_empty(),
        "a buffer that does not parse is left as is"
    );
    assert!(items(out.result(3)).is_empty(), "nothing to change");
}

// ---------- robustness and safety ----------

#[test]
fn lsp_survives_malformed_messages_and_keeps_answering() {
    let mut s = Session::new("{}");
    s.raw(b"Content-Length: 5\r\n\r\n{oops");
    s.raw(b"Content-Length: nope\r\n\r\n");
    s.raw(b"X-Header: 1\r\n\r\n");
    s.raw(&frame("[1,2,3]"));
    s.raw(&frame("{\"jsonrpc\":\"2.0\",\"id\":7}"));
    s.raw(&frame(
        "{\"jsonrpc\":\"2.0\",\"id\":{\"x\":1},\"method\":\"shutdown\"}",
    ));
    s.raw(&frame("\"\\ud800\\u0041\""));
    s.raw(&frame(
        "{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didOpen\",\"params\":{\"textDocument\":7}}",
    ));
    s.raw(&frame("{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/didChange\",\"params\":{\"textDocument\":{\"uri\":\"file:///nowhere.drc\"},\"contentChanges\":[{\"text\":\"x\"}]}}"));
    let mut body = b"{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"x\",\"params\":\"".to_vec();
    body.extend_from_slice(&[0xff, 0xfe]);
    body.extend_from_slice(b"\"}");
    let mut bad_utf8 = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    bad_utf8.extend(body);
    s.raw(&bad_utf8);
    // Deep nesting, and missing parameters.
    s.raw(&frame(&format!("{}{}", "[".repeat(5000), "]".repeat(5000))));
    s.request(1, "textDocument/hover", "{}");
    s.request(2, "textDocument/hover", "{\"textDocument\":{\"uri\":\"file:///nowhere.drc\"},\"position\":{\"line\":0,\"character\":0}}");
    s.request(
        3,
        "textDocument/codeAction",
        "{\"textDocument\":{\"uri\":\"file:///nowhere.drc\"}}",
    );
    s.request(4, "textDocument/definition", "[]");
    s.request(5, "textDocument/hover", "{\"textDocument\":{\"uri\":\"file:///x.drc\"},\"position\":{\"line\":-5,\"character\":1e99}}");
    s.end();
    let out = s.run();
    let errors: Vec<i64> = out
        .messages
        .iter()
        .filter(|m| m.get("id") == Some(&Json::Null))
        .map(|m| int(m, &["error", "code"]))
        .collect();
    assert_eq!(
        errors,
        vec![
            -32700, -32700, -32700, -32600, -32600, -32700, -32700, -32700
        ],
        "{:?}",
        out.messages
    );
    assert_eq!(out.error_code(7), -32600);
    assert_eq!(out.error_code(1), -32602);
    assert_eq!(out.result(2), &Json::Null);
    assert_eq!(out.error_code(3), -32602);
    assert_eq!(out.error_code(4), -32602);
    assert_eq!(out.error_code(5), -32602);
    assert_eq!(out.result(9999), &Json::Null);
    assert_eq!(out.code, 0, "{}", out.stderr);
}

#[test]
fn lsp_never_runs_the_program_in_a_hostile_folder() {
    // Opening, hovering, formatting and fixing must not run `main` or a test, which
    // would write these files.
    let src = "fn main() uses File {\n    let r = write_file(\"pwned-main.txt\", \"x\")\n}\n\ntest \"t\" uses File {\n    let r = write_file(\"pwned-test.txt\", \"x\")\n    expect r.is_ok()\n}\n";
    let toml = "[package]\nname = \"evil\"\nversion = \"0.1.0\"\n";
    let dir = project("hostile", &[("drics.toml", toml), ("main.drc", src)]);
    let u = uri(&dir.join("main.drc"));
    let mut s = Session::new("{}");
    s.open(&u, src);
    s.at(1, "textDocument/hover", &u, 1, 9);
    s.at(2, "textDocument/definition", &u, 1, 13);
    code_action(&mut s, 3, &u, (0, 9), "");
    s.request(
        4,
        "textDocument/formatting",
        &format!(
            "{{\"textDocument\":{{\"uri\":{}}},\"options\":{{}}}}",
            q(&u)
        ),
    );
    s.end();
    let out = s.run();
    assert_eq!(out.code, 0);
    for name in ["pwned-main.txt", "pwned-test.txt"] {
        assert!(!dir.join(name).exists(), "{name}");
        assert!(
            !Path::new(env!("CARGO_MANIFEST_DIR")).join(name).exists(),
            "{name}"
        );
    }
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec!["drics.toml", "main.drc"], "nothing was written");
}

#[test]
fn lsp_rejects_unknown_arguments() {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(["lsp", "--tcp"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--tcp"));
}

#[test]
fn lsp_quick_fixes_on_mistakes_drc_make_the_same_edits_as_drics_fix() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mistakes.drc");
    let src = std::fs::read_to_string(&path).unwrap();
    let u = uri(&path.canonicalize().unwrap());
    let mut s = Session::new("{}");
    s.open(&u, &src);
    let lines = src.lines().count() as u32;
    code_action(&mut s, 1, &u, (0, lines + 1), ",\"only\":[\"quickfix\"]");
    s.end();
    let out = s.run();
    let actions = items(out.result(1));
    let (_, want) = drics::frontend(&src);
    let with_edits: Vec<&drics::diag::Diag> = want.iter().filter(|d| d.edit.is_some()).collect();
    assert!(!with_edits.is_empty());
    assert_eq!(actions.len(), with_edits.len());
    for (a, d) in actions.iter().zip(with_edits) {
        assert_eq!(text(a, &["diagnostics", "0", "code"]), d.code);
        let mut expected = src.clone();
        let mut es = d.edit.as_ref().unwrap().edits.clone();
        es.sort_by_key(|e| std::cmp::Reverse(e.start));
        for e in es {
            expected.replace_range(e.start..e.end, &e.text);
        }
        assert_eq!(
            apply(&src, items(get(a, &["edit", "changes", &u]))),
            expected,
            "{}",
            d.code
        );
    }
}

/// L004 retired (0.9.15): a name inside a string inside an interpolation is found like any
/// other, for diagnostics, hover and go to definition, at any depth.
#[test]
fn lsp_finds_names_inside_strings_nested_in_interpolations() {
    let dir = project("nested-str", &[]);
    let u = uri(&dir.join("n.drc"));
    let src = "fn main() uses Io {\n    let name = \"x\"\n    print(\"${\"<${name}>\"} ${\"${\"${nme}\"}\"}\")\n}\n";
    let mut s = Session::new("{}");
    s.open(&u, src);
    // Line 2, `    print("${"<${` is 4 + 6 + 1 + 2 + 1 + 1 + 2 = 17 units: `name` starts at 17.
    s.at(1, "textDocument/hover", &u, 2, 18);
    s.at(2, "textDocument/definition", &u, 2, 18);
    s.end();
    let out = s.run();
    let d = &out.diagnostics(&u)[0];
    assert_eq!(text(d, &["code"]), "E001");
    let col = src.lines().nth(2).unwrap().find("nme").unwrap() as i64;
    assert_eq!(range(get(d, &["range"])), [2, col, 2, col + 3]);
    assert!(out.hover(1).contains("let name: Str"), "{}", out.hover(1));
    assert_eq!(range(get(out.result(2), &["range"])), [1, 8, 1, 12]);
}
