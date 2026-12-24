//! The HTTP server (`http.serve`, `http.serve_state`) and `std.tcp` through the `drics` binary
//! (RFC 0011, 7.3, 7.4, 3.3 to 3.5 and 11; release 0.9.21), on both engines. Everything listens
//! on 127.0.0.1 or ::1, on port 0 (a port the system chooses), and nothing reaches the network:
//! every refused address is refused before a connection.
//!
//! Covered: serving with state over keep-alive; the bind default (loopback) and the listen
//! grants (R015, R711, E443 before the run); `drics test` denying a test that serves (E440);
//! record and replay of a session with no socket, divergence (R016), credentials kept only as
//! their SHA-256 (W701, R700); `--fakes`; a refused response (500); `std.tcp` connecting with
//! the SSRF rules (R703, R015), listening, accepting, limits, and record and replay; and native
//! code refusing both modules (E651). The parser's limits and the smuggling corpus are tested
//! in-process in `src/stdserve/tests.rs`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("serve-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drics(engine: &str, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(repo())
        .args(args)
        .env("DRICS_ENGINE", engine)
        .env_remove("DRICS_VM_REPORT")
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn same(args: &[&str]) -> (i32, String, String) {
    let tree = drics("tree", args);
    let vm = drics("vm", args);
    assert_eq!(
        tree,
        vm,
        "`drics {}` differs between the engines",
        args.join(" ")
    );
    vm
}

fn program(dir: &Path, name: &str, src: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, src).unwrap();
    path.to_string_lossy().into_owned()
}

/// A running `drics` that serves: the child, and the address it said it listens on.
struct Running {
    child: Child,
    addr: String,
    err: BufReader<std::process::ChildStderr>,
}

fn start(engine: &str, args: &[&str]) -> Running {
    start_with(engine, args, &[])
}

fn start_with(engine: &str, args: &[&str], env: &[(&str, &str)]) -> Running {
    let mut child = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(repo())
        .args(args)
        .envs(env.iter().copied())
        .env("DRICS_ENGINE", engine)
        .env_remove("DRICS_VM_REPORT")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut err = BufReader::new(child.stderr.take().unwrap());
    // The program may say other things on stderr first.
    let mut seen = String::new();
    let addr = loop {
        let mut line = String::new();
        if err.read_line(&mut line).unwrap() == 0 {
            panic!("no address in {seen:?}");
        }
        if let Some(a) = line.trim().strip_prefix("http.serve: listening on http://") {
            break a.to_string();
        }
        seen.push_str(&line);
    };
    Running { child, addr, err }
}

impl Running {
    /// Waits for the process to end: its status, stdout and the rest of stderr.
    fn finish(mut self) -> (i32, String, String) {
        let mut out = String::new();
        self.child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut out)
            .unwrap();
        let mut err = String::new();
        self.err.read_to_string(&mut err).unwrap();
        let code = self.child.wait().unwrap().code().unwrap_or(-1);
        (code, out, err)
    }
}

/// One HTTP/1.1 exchange on a new connection that closes after it: the whole response.
fn http(addr: &str, method: &str, target: &str, headers: &str, body: &str) -> String {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(
        s,
        "{method} {target} HTTP/1.1\r\nHost: x\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn body_of(resp: &str) -> &str {
    resp.split_once("\r\n\r\n").map_or("", |(_, b)| b)
}

/// A counter served with `serve_state`, which ends after `n` exchanges.
fn counter(n: usize, addr: &str, extra: &str) -> String {
    format!(
        "import std.http\nimport std.url\n\ntype Hit {{\n    path: Str\n    n: Int\n}}\n\nfn handle(n: Int, req: http.Request) -> (Int, http.Response) {{\n    let p = url.path(req.url)\n    if req.method == \"POST\" {{\n        return (n + 1, http.respond_json(201, Hit {{ path: p, n: n + 1 }}))\n    }}\n    if p == \"/cookie\" {{\n        let mut r = http.respond(200, \"c\")\n        r.headers.push((\"set-cookie\", \"sid=abc123\"))\n        return (n, r)\n    }}\n    if p == \"/inject\" {{\n        let mut r = http.respond(200, \"i\")\n        r.headers.push((\"x-a\", \"1\\r\\nset-cookie: evil=1\"))\n        return (n, r)\n    }}\n    (n, http.respond(200, \"n={extra}${{n}} ${{req.body.len()}} ${{http.header(req.headers, \"x-k\").unwrap_or(\"-\")}}\"))\n}}\n\nfn main() -> Result<Unit, Str> uses Net {{\n    let mut l = http.limits()\n    l.max_requests = {n}\n    http.serve_state_with(\"{addr}\", l, 0, handle)\n}}\n\ntest \"posting counts\" {{\n    let (n, r) = handle(4, http.request(\"POST\", \"/a\"))\n    expect n == 5\n    expect r.status == 201\n}}\n\ntest \"serves from fakes\" uses Net {{\n    let mut l = http.limits()\n    l.max_requests = {n}\n    expect http.serve_state_with(\"{addr}\", l, 0, handle).is_ok()\n}}\n"
    )
}

#[test]
fn a_server_keeps_state_across_requests_on_both_engines() {
    let dir = workdir("state");
    let p = program(&dir, "count.drc", &counter(4, ":0", ""));
    let mut seen = vec![];
    for engine in ["tree", "vm"] {
        let r = start(engine, &["run", &p]);
        // The default bind is loopback.
        assert!(r.addr.starts_with("127.0.0.1:"), "{}", r.addr);
        let a = r.addr.clone();
        let one = http(&a, "POST", "/x", "", "");
        let two = http(&a, "POST", "/y", "", "");
        // Two requests on one kept-alive connection.
        let mut s = TcpStream::connect(&a).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(b"GET /a HTTP/1.1\r\nHost: x\r\nX-K: v\r\n\r\nGET /b HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\n\r\nabc")
            .unwrap();
        let mut both = String::new();
        let _ = s.read_to_string(&mut both);
        let (code, out, err) = r.finish();
        assert_eq!(code, 0, "{err}");
        assert_eq!(out, "");
        assert_eq!(err, "");
        assert!(one.starts_with("HTTP/1.1 201 Created\r\n"), "{one}");
        assert_eq!(body_of(&one), "{\"path\":\"/x\",\"n\":1}");
        assert_eq!(body_of(&two), "{\"path\":\"/y\",\"n\":2}");
        assert!(
            both.contains("n=2 0 v") && both.contains("n=2 3 -"),
            "{both}"
        );
        // The fourth exchange was the last: its response closes the connection.
        assert_eq!(both.matches("connection: close").count(), 1, "{both}");
        seen.push((one, two));
    }
    assert_eq!(seen[0], seen[1]);
    // The handler is tested by calling it; a test that serves is denied without a grant.
    let (code, _, err) = same(&["test", &p]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains(
            "error[E440]: this test needs `Net`, which `drics test` does not grant unless asked"
        ),
        "{err}"
    );
}

#[test]
fn listening_needs_its_grant_and_loopback_unless_an_address_is_named() {
    let dir = workdir("grants");
    // In a sandbox, `Net` is for connecting only: E443 before the run for a literal address
    // (R015 at run time for any other, `tests/language.rs`).
    let p = program(&dir, "count.drc", &counter(1, ":0", ""));
    let (code, _, err) = same(&["run", "--allow", "Net", &p]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E443]: the listen address `:0` at line 30 needs a `Net.listen:` grant, and this run grants none"),
        "{err}"
    );
    assert!(
        err.contains("grant it with `--allow Net.listen:0`"),
        "{err}"
    );
    // `Net.listen:0` grants a port the system chooses, on loopback.
    let r = start("vm", &["run", "--allow", "Net.listen:0", &p]);
    assert!(r.addr.starts_with("127.0.0.1:"), "{}", r.addr);
    let resp = http(&r.addr.clone(), "GET", "/", "", "");
    assert_eq!(body_of(&resp), "n=0 0 -");
    assert_eq!(r.finish().0, 0);
    // IPv6 loopback works with the same grant.
    let p6 = program(&dir, "six.drc", &counter(1, "[::1]:0", ""));
    if TcpListener::bind("[::1]:0").is_ok() {
        let r = start("tree", &["run", "--allow", "Net.listen:0", &p6]);
        assert!(r.addr.starts_with("[::1]:"), "{}", r.addr);
        let resp = http(&r.addr.clone(), "GET", "/", "", "");
        assert_eq!(body_of(&resp), "n=0 0 -");
        assert_eq!(r.finish().0, 0);
    }
    // Every interface is refused unless a grant names it, with or without `--allow` (R711).
    let all = program(&dir, "all.drc", &counter(1, "0.0.0.0:0", ""));
    let (code, _, err) = same(&["run", &all]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R711]: `http.serve` refused to listen on `0.0.0.0:0`"),
        "{err}"
    );
    assert!(
        err.contains("grant exactly this address with `--allow Net.listen:0.0.0.0:0`"),
        "{err}"
    );
    // In a sandbox a loopback grant does not cover it, before the run.
    let (code, _, err) = same(&["run", "--allow", "Net.listen:0", &all]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E443]"), "{err}");
    assert!(
        err.contains("grant it with `--allow Net.listen:0.0.0.0:0`"),
        "{err}"
    );
    // A literal address outside the grants is E443 before the run.
    let fixed = program(&dir, "fixed.drc", &counter(1, "0.0.0.0:8080", ""));
    let (code, _, err) = same(&["run", "--allow", "Net.listen:8080", &fixed]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E443]"), "{err}");
    assert!(err.contains("the listen address `0.0.0.0:8080`"), "{err}");
    // A grant that cannot be read is E444.
    let (code, _, err) = same(&["run", "--allow", "Net.listen:example.com:80", &p]);
    assert_eq!(code, 2);
    assert!(err.contains("error[E444]"), "{err}");
}

#[test]
fn a_recorded_session_replays_with_no_socket() {
    let dir = workdir("replay");
    let p = program(&dir, "count.drc", &counter(4, ":0", ""));
    let trace = dir.join("t.json");
    let t = trace.to_str().unwrap();
    let r = start("tree", &["run", &p, "--record", t]);
    let a = r.addr.clone();
    http(&a, "POST", "/a", "", "");
    http(&a, "GET", "/b", "X-K: 7\r\n", "hello");
    let cookie = http(&a, "GET", "/cookie", "", "");
    assert!(cookie.contains("set-cookie: sid=abc123\r\n"), "{cookie}");
    http(&a, "GET", "/c", "", "");
    let (code, _, err) = r.finish();
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("recorded 10 effect call(s)"), "{err}");
    let text = std::fs::read_to_string(&trace).unwrap();
    // The response's cookie is kept only as its SHA-256.
    assert!(!text.contains("abc123"), "{text}");
    assert!(text.contains("\"call\":\"http.next\""), "{text}");
    assert!(text.contains("\"call\":\"http.reply\""), "{text}");
    // The server is gone: the replay needs no socket, on either engine.
    let (code, out, err) = same(&["replay", &p, t]);
    assert_eq!(code, 0, "{out}{err}");
    // A handler that answers differently diverges at that exchange's response.
    let changed = program(&dir, "changed.drc", &counter(4, ":0", "v2 "));
    let (code, _, err) = same(&["replay", &changed, t]);
    assert_eq!(code, 1);
    assert!(err.contains("error[R016]"), "{err}");
    assert!(
        err.contains("the replay diverged at effect call 5: the program called `http.reply("),
        "{err}"
    );
    // `--fakes` serves the recorded requests to a test, then ends the server.
    let (code, out, err) = same(&["test", "--fakes", t, &p]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("2 passed, 0 failed"), "{out}");
}

#[test]
fn credentials_in_requests_are_kept_only_as_their_hash() {
    let dir = workdir("redact");
    let p = program(&dir, "count.drc", &counter(1, ":0", ""));
    let trace = dir.join("t.json");
    let t = trace.to_str().unwrap();
    let r = start("vm", &["run", &p, "--record", t]);
    let a = r.addr.clone();
    http(
        &a,
        "GET",
        "/",
        "Authorization: Bearer sekrit-token\r\nCookie: sid=zzz\r\n",
        "",
    );
    let (code, _, err) = r.finish();
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("warning[W701]"), "{err}");
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(!text.contains("sekrit") && !text.contains("zzz"), "{text}");
    assert!(
        text.contains("[\"authorization\",{\"$redacted\":\"sha256:"),
        "{text}"
    );
    let (code, _, err) = same(&["replay", &p, t]);
    assert_eq!(code, 1);
    assert!(err.contains("error[R700]"), "{err}");
}

#[test]
fn a_response_that_could_inject_a_header_is_not_sent() {
    let dir = workdir("inject");
    let p = program(&dir, "count.drc", &counter(1, ":0", ""));
    let r = start("tree", &["run", &p]);
    let resp = http(&r.addr.clone(), "GET", "/inject", "", "");
    let (code, _, err) = r.finish();
    assert_eq!(code, 0, "{err}");
    assert!(
        resp.starts_with("HTTP/1.1 500 Internal Server Error\r\n"),
        "{resp}"
    );
    assert!(!resp.contains("evil"), "{resp}");
    assert!(
        err.contains("the value of the response header `x-a` has a line break (CR or LF) or a NUL, which could inject a header"),
        "{err}"
    );
}

#[test]
fn a_slow_request_is_cut_off_and_the_server_goes_on() {
    let dir = workdir("slow");
    let src = "import std.http\n\nfn h(r: http.Request) -> http.Response {\n    http.respond(200, r.url)\n}\n\nfn main() -> Result<Unit, Str> uses Net {\n    let mut l = http.limits()\n    l.read_timeout_ms = 300\n    l.max_requests = 1\n    http.serve_with(\":0\", l, h)\n}\n";
    let p = program(&dir, "slow.drc", src);
    let r = start("vm", &["run", &p]);
    let a = r.addr.clone();
    let mut slow = TcpStream::connect(&a).unwrap();
    slow.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    slow.write_all(b"GET /slow HTTP/1.1\r\nHost: x\r\n")
        .unwrap();
    let mut got = String::new();
    let _ = slow.read_to_string(&mut got);
    assert!(got.starts_with("HTTP/1.1 408 Request Timeout\r\n"), "{got}");
    let resp = http(&a, "GET", "/fast", "", "");
    assert_eq!(body_of(&resp), "/fast");
    assert_eq!(r.finish().0, 0);
}

/// A TCP server in this process that answers each connection with what it read, uppercased.
fn upper_server() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else {
                continue;
            };
            std::thread::spawn(move || {
                let mut b = [0u8; 1024];
                if let Ok(n) = s.read(&mut b) {
                    let _ = s.write_all(&b[..n].to_ascii_uppercase());
                }
            });
        }
    });
    port
}

fn tcp_client(host: &str, port: u16) -> String {
    format!(
        "import std.tcp\n\nfn main() -> Result<Unit, Str> uses Io, Net {{\n    let c = tcp.connect(\"{host}\", {port})?\n    tcp.write(c, \"hello\".bytes())?\n    let got = tcp.read(c, 100)?\n    print(got.utf8())\n    print(tcp.read(c, 100)?.len())\n    tcp.close(c)\n    print(tcp.read(c, 100).is_err())\n    print(tcp.read(tcp.connect(\"{host}\", {port})?, 0))\n    Ok(())\n}}\n"
    )
}

#[test]
fn tcp_connects_by_the_ssrf_rules_and_reads_and_writes() {
    let dir = workdir("tcp");
    let port = upper_server();
    let p = program(&dir, "client.drc", &tcp_client("127.0.0.1", port));
    // Loopback needs a grant that names it, even with no `--allow` (SSRF).
    let (code, _, err) = same(&["run", &p]);
    assert_eq!(code, 1);
    assert!(err.contains("error[R703]"), "{err}");
    assert!(
        err.contains("`tcp.connect` refused to connect to `127.0.0.1"),
        "{err}"
    );
    let grant = format!("Io,Net:127.0.0.1:{port}");
    let (code, out, err) = same(&["run", "--allow", &grant, &p]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "Ok(\"HELLO\")\n0\ntrue\nErr(\"tcp.read: `max` is 0, and it must be from 1 to 16777216 (16 MiB)\")\n"
    );
    // A host outside the grants is R015, before any lookup.
    let (code, _, err) = same(&["run", "--allow", "Io,Net:example.com", &p]);
    assert_eq!(code, 1);
    assert!(err.contains("error[R015]"), "{err}");
    // The metadata service, private and mapped addresses, and names that resolve to
    // loopback are all refused before a connection.
    for host in [
        "169.254.169.254",
        "10.0.0.1",
        "::ffff:192.168.0.1",
        "[fd00::1]",
        "localhost",
        "0.0.0.0",
    ] {
        let p = program(&dir, "ssrf.drc", &tcp_client(host, 80));
        let (code, _, err) = same(&["run", "--allow", "Io,Net", &p]);
        assert_eq!(code, 1, "{host}");
        assert!(err.contains("error[R703]"), "{host}: {err}");
    }
    // A TLS connection checks the certificate: a plain server is not TLS.
    let tls = program(
        &dir,
        "tls.drc",
        &format!(
            "import std.tcp\n\nfn main() uses Io, Net {{\n    print(tcp.connect_timeout(\"127.0.0.1\", {port}, true, 2000).is_err())\n}}\n"
        ),
    );
    let (code, out, err) = same(&["run", "--allow", &grant, &tls]);
    assert_eq!((code, out.as_str()), (0, "true\n"), "{err}");
}

#[test]
fn tcp_listens_accepts_and_replays() {
    let dir = workdir("tcp-listen");
    let src = "import std.tcp\n\nfn main() -> Result<Unit, Str> uses Io, Net {\n    serve()\n}\n\nfn serve() -> Result<Unit, Str> uses Io, Net {\n    let l = tcp.listen(\":0\")?\n    print(tcp.local_addr(l))\n    let c = tcp.accept(l)?\n    let got = tcp.read(c, 100)?\n    tcp.write(c, \"got ${got.len()}\".bytes())?\n    tcp.close(c)\n    print(tcp.accept_timeout(l, 50).is_err())\n    Ok(())\n}\n\ntest \"answers from fakes\" uses Io, Net {\n    expect serve().is_ok()\n}\n";
    let p = program(&dir, "srv.drc", src);
    let trace = dir.join("t.json");
    let t = trace.to_str().unwrap();
    for engine in ["tree", "vm"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(repo())
            .args(["run", "--allow", "Io,Net.listen:0", &p, "--record", t])
            .env("DRICS_ENGINE", engine)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert!(line.starts_with("127.0.0.1:"), "{line}");
        let mut s = TcpStream::connect(line.trim()).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(b"abc").unwrap();
        let mut back = String::new();
        s.read_to_string(&mut back).unwrap();
        assert_eq!(back, "got 3");
        let mut rest = String::new();
        out.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "true\n");
        assert!(child.wait().unwrap().success());
    }
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(
        text.contains("{\"$handle\":[\"tcp.Listener\",1]}"),
        "{text}"
    );
    assert!(text.contains("{\"$handle\":[\"tcp.Conn\",2]}"), "{text}");
    let (code, out, err) = same(&["replay", &p, t]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with("127.0.0.1:") && out.ends_with("true\n"),
        "{out}"
    );
    let (code, out, err) = same(&["test", "--fakes", t, &p]);
    assert_eq!(code, 0, "{out}{err}");
    // Without a grant or fakes, `drics test` denies it.
    let (code, _, err) = same(&["test", &p]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E440]"), "{err}");
}

#[test]
fn native_code_refuses_the_server_and_tcp() {
    let dir = workdir("native");
    let p = program(&dir, "count.drc", &counter(1, ":0", ""));
    let (code, _, err) = drics(
        "vm",
        &["build", &p, "-o", dir.join("bin").to_str().unwrap()],
    );
    assert_eq!(code, 1);
    assert!(err.contains("error[E651]"), "{err}");
    assert!(err.contains("`http.serve_state_with`"), "{err}");
    let t = program(&dir, "tcp.drc", &tcp_client("127.0.0.1", 9));
    let (code, _, err) = drics(
        "vm",
        &["build", &t, "-o", dir.join("bin2").to_str().unwrap()],
    );
    assert_eq!(code, 1);
    assert!(err.contains("error[E651]"), "{err}");
    assert!(
        err.contains("`tcp.connect` (std.tcp needs the `Net` sandbox"),
        "{err}"
    );
}

/// `programs/todo` end to end: its REST API over loopback, and its file.
#[test]
fn the_todo_program_serves_its_api_over_loopback() {
    let dir = workdir("todo");
    let file = dir.join("todos.json");
    let f = file.to_str().unwrap();
    for engine in ["tree", "vm"] {
        let _ = std::fs::remove_file(&file);
        let r = start_with(
            engine,
            &["run", "programs/todo/todo.drc", "serve", "127.0.0.1:0"],
            &[("TODO_FILE", f)],
        );
        let a = r.addr.clone();
        let json = "Content-Type: application/json\r\n";
        let made = http(
            &a,
            "POST",
            "/todos",
            json,
            "{\"title\": \"buy milk\", \"priority\": \"high\", \"tags\": [\"shop\"]}",
        );
        assert!(made.starts_with("HTTP/1.1 201 Created\r\n"), "{made}");
        assert!(made.contains("location: /todos/1\r\n"), "{made}");
        http(
            &a,
            "POST",
            "/todos",
            json,
            "{\"title\": \"call mum\", \"due\": \"2026-12-31\"}",
        );
        let bad = http(
            &a,
            "POST",
            "/todos",
            json,
            "{\"title\": \"x\", \"due\": \"2026-02-30\"}",
        );
        assert!(bad.starts_with("HTTP/1.1 400 Bad Request\r\n"), "{bad}");
        assert_eq!(
            body_of(&bad),
            "{\"error\":\"bad date `2026-02-30`: there is no such day\"}"
        );
        let patched = http(&a, "PATCH", "/todos/2", json, "{\"done\": true}");
        assert!(body_of(&patched).contains("\"done\":true"), "{patched}");
        let list = http(&a, "GET", "/todos?done=false", "", "");
        assert_eq!(
            body_of(&list),
            "[{\"id\":1,\"title\":\"buy milk\",\"done\":false,\"priority\":\"high\",\"due\":null,\"tags\":[\"shop\"]}]"
        );
        let gone = http(&a, "DELETE", "/todos/1", "", "");
        assert!(gone.starts_with("HTTP/1.1 204 No Content\r\n"), "{gone}");
        let stats = http(&a, "GET", "/stats", "", "");
        assert_eq!(body_of(&stats), "{\"total\":1,\"open\":0,\"done\":1}");
        let mut r = r;
        let _ = r.child.kill();
        let _ = r.child.wait();
        // Every change was written to the file, which the next start reads.
        let saved = std::fs::read_to_string(&file).unwrap();
        assert!(
            saved.contains("\"call mum\"") && !saved.contains("buy milk"),
            "{saved}"
        );
        assert!(saved.contains("\"next_id\": 3"), "{saved}");
        let r = start_with(
            engine,
            &["run", "programs/todo/todo.drc", "serve", ":0"],
            &[("TODO_FILE", f)],
        );
        let again = http(&r.addr.clone(), "GET", "/todos/2", "", "");
        assert!(
            body_of(&again).contains("\"title\":\"call mum\""),
            "{again}"
        );
        let mut r = r;
        let _ = r.child.kill();
        let _ = r.child.wait();
    }
}
