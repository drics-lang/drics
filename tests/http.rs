//! `std.http` through the `drics` binary (RFC 0011, 7.1, 3.3 to 3.5 and 11; release 0.9.19),
//! on both engines, against plain-HTTP servers on 127.0.0.1 in this process, which a
//! `Net:127.0.0.1:PORT` grant names (plain http needs that; the TLS path is tested in-process
//! in `src/stdhttp/tests.rs`, with a certificate made at test time). Nothing here reaches the
//! network: every refused address is refused before a connection, and names are IP literals
//! or `localhost`.
//!
//! Covered: a request and its response; grants and denial (R015, E440, E443, E444); every kind
//! of internal address (R703), also after a redirect; plain http (R708); the redirect cap
//! (R706); the body and header limits (R704, R705); header injection (R707); timeouts; record
//! and replay with the credentials absent from the trace (W701 and R700 for `set-cookie`);
//! `--fakes`; `drics test` denying `Net`; and native code refusing std.http and std.url (E651).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("http-{name}"));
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

fn program(dir: &Path, src: &str) -> String {
    let path = dir.join("main.drc");
    std::fs::write(&path, src).unwrap();
    path.to_string_lossy().into_owned()
}

type Handler = Arc<dyn Fn(&str) -> Vec<u8> + Send + Sync>;

/// A server on 127.0.0.1 that answers every connection with `handler(request)`, for as long
/// as the test process runs.
fn server(handler: Handler) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else {
                continue;
            };
            let h = handler.clone();
            std::thread::spawn(move || {
                let mut buf = vec![];
                let mut b = [0u8; 4096];
                loop {
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
                        let len = head
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length: "))
                            .and_then(|n| n.trim().parse::<usize>().ok())
                            .unwrap_or(0);
                        if buf.len() >= i + 4 + len {
                            break;
                        }
                    }
                    match s.read(&mut b) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => buf.extend_from_slice(&b[..n]),
                    }
                }
                let _ = s.write_all(&h(&String::from_utf8_lossy(&buf)));
            });
        }
    });
    port
}

fn reply(status: &str, headers: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// A JSON API: `/item` gives an item, `/echo` echoes the request head, `/cookie` sets a
/// cookie, `/to-metadata` redirects to the cloud metadata service, `/loop` redirects forever.
fn api() -> u16 {
    server(Arc::new(|req: &str| {
        let path = req.split(' ').nth(1).unwrap_or("").to_string();
        match path.as_str() {
            "/item" => reply(
                "200 OK",
                "content-type: application/json\r\n",
                "{\"name\":\"tea\",\"qty\":3}",
            ),
            "/echo" => reply("200 OK", "", &req.to_lowercase()),
            "/cookie" => reply("200 OK", "set-cookie: session=s3cr3t-cookie\r\n", "ok"),
            "/to-metadata" => reply(
                "302 Found",
                "location: https://169.254.169.254/latest/meta-data/\r\n",
                "",
            ),
            p if p.starts_with("/loop") => reply("302 Found", &format!("location: {p}x\r\n"), ""),
            "/huge" => format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n",
                (64usize << 20) + 1
            )
            .into_bytes(),
            "/fat-headers" => format!(
                "HTTP/1.1 200 OK\r\nx-big: {}\r\ncontent-length: 0\r\n\r\n",
                "a".repeat(70 * 1024)
            )
            .into_bytes(),
            "/slow" => {
                std::thread::sleep(std::time::Duration::from_millis(2000));
                reply("200 OK", "", "late")
            }
            _ => reply("404 Not Found", "", "no"),
        }
    }))
}

const CLIENT: &str = r#"import std.http

type Item {
    name: Str
    qty: Int
}

fn main() -> Result<Unit, Str> uses Io, Env, Net {
    let base = args()[0]
    let path = args()[1]
    let mut req = http.request("GET", base + path)
    req.headers.push(("authorization", "Bearer sk-live-TOPSECRET"))
    req.headers.push(("cookie", "id=hunter2"))
    req.timeout_ms = 500
    let resp = http.send(req)?
    print(resp.status)
    if path == "/item" {
        let it: Item = http.json(resp.body)?
        print(it)
        print(http.header(resp.headers, "Content-Type"))
    } else {
        print(resp.body.utf8()?)
    }
    Ok(())
}
"#;

#[test]
fn a_granted_local_server_answers_on_both_engines() {
    let port = api();
    let dir = workdir("answer");
    let p = program(&dir, CLIENT);
    let base = format!("http://127.0.0.1:{port}");
    let grant = format!("Io,Env,Net:127.0.0.1:{port}");
    let (code, out, err) = same(&["run", &p, "--allow", &grant, "--", &base, "/item"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "200\nItem { name: \"tea\", qty: 3 }\nSome(\"application/json\")\n"
    );
    // A 404 is a response, so it is an `Ok`; and the request carried what the client adds.
    let (code, out, _) = same(&["run", &p, "--allow", &grant, "--", &base, "/echo"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("200\nget /echo http/1.1\r\nhost: 127.0.0.1:"),
        "{out}"
    );
    assert!(out.contains("user-agent: drics/") && out.contains("accept-encoding: identity"));
    let (code, out, _) = same(&["run", &p, "--allow", &grant, "--", &base, "/nope"]);
    assert_eq!((code, out.as_str()), (0, "404\nno\n"));
}

#[test]
fn grants_and_denial() {
    let port = api();
    let dir = workdir("grants");
    let p = program(&dir, CLIENT);
    let base = format!("http://127.0.0.1:{port}");
    // Another port of the same host: R015 before anything is sent.
    let (code, _, err) = same(&[
        "run",
        &p,
        "--allow",
        "Io,Env,Net:127.0.0.1:1",
        "--",
        &base,
        "/item",
    ]);
    assert_eq!(code, 1);
    assert!(
        err.contains(&format!(
            "error[R015]: `http.send` was denied: `127.0.0.1:{port}` is not one of the granted hosts `127.0.0.1:1`"
        )),
        "{err}"
    );
    assert!(
        err.contains(&format!("grant it with `--allow Net:127.0.0.1:{port}`")),
        "{err}"
    );
    // No `Net` at all: E440 before the run.
    let (code, _, err) = same(&["run", &p, "--allow", "Io,Env", "--", &base, "/item"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E440]: this program needs `Net`"),
        "{err}"
    );
    // The whole of `Net` does not name the host, so plain http is refused (R708).
    let (code, _, err) = same(&["run", &p, "--allow", "Io,Env,Net", "--", &base, "/item"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R708]: `http.send` refused plain `http` to `127.0.0.1:"),
        "{err}"
    );
    let (code, _, err) = same(&["run", &p, "--", &base, "/item"]);
    assert_eq!(code, 1);
    assert!(err.contains("error[R708]"), "{err}");
    // Grants that cannot be read: E444.
    for bad in [
        "Net:example.com:99999",
        "Net:[::1",
        "Net:exa mple.com",
        "Net:host:0",
        "Net:",
    ] {
        let (code, _, err) = same(&["run", &p, "--allow", bad]);
        assert_eq!(code, 2, "{bad}");
        assert!(err.contains("error[E444]"), "{bad}: {err}");
    }
    // A literal URL outside the grants: E443 before the run.
    let lit = program(
        &workdir("grants-literal"),
        "import std.http\n\nfn main() -> Result<Unit, Str> uses Io, Net {\n    print(http.get(\"https://api.example.com/v1\")?.status)\n    Ok(())\n}\n",
    );
    let (code, _, err) = same(&["run", &lit, "--allow", "Io,Net:example.org:443"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E443]: the URL at line 4 goes to `api.example.com:443`, which is outside the granted `Net` hosts `example.org:443`"),
        "{err}"
    );
}

const PROBE: &str = r#"import std.http

fn main() -> Result<Unit, Str> uses Io, Env, Net {
    let r = http.get(args()[0])
    print(r.is_ok())
    Ok(())
}
"#;

#[test]
fn every_kind_of_internal_address_is_refused_before_connecting() {
    let dir = workdir("ssrf");
    let p = program(&dir, PROBE);
    for url in [
        "https://127.0.0.1/",
        "https://127.8.9.10:8443/",
        "https://localhost/",
        "https://0x7f.1/",
        "https://2130706433/",
        "https://10.0.0.1/",
        "https://172.20.1.1/",
        "https://192.168.0.10/",
        "https://100.64.1.1/",
        "https://169.254.169.254/latest/meta-data/",
        "https://169.254.1.1/",
        "https://224.0.0.251/",
        "https://0.0.0.0/",
        "https://[::]/",
        "https://[::1]/",
        "https://[::ffff:127.0.0.1]/",
        "https://[::ffff:169.254.169.254]/",
        "https://[fd00::1]/",
        "https://[fe80::1]/",
        "https://[ff02::1]/",
    ] {
        for allow in [None, Some("Io,Env,Net")] {
            let mut args = vec!["run", p.as_str()];
            if let Some(a) = allow {
                args.extend(["--allow", a]);
            }
            args.extend(["--", url]);
            let (code, out, err) = same(&args);
            assert_eq!(code, 1, "{url}: {out}{err}");
            assert!(
                err.contains("error[R703]: `http.send` refused to connect to `"),
                "{url}: {err}"
            );
        }
    }
    // Only a grant of that exact address and port lets a connection through.
    let port = api();
    let echo = program(&workdir("ssrf-exact"), CLIENT);
    let (code, out, _) = same(&[
        "run",
        &echo,
        "--allow",
        &format!("Io,Env,Net:127.0.0.1:{port}"),
        "--",
        &format!("http://127.0.0.1:{port}"),
        "/nope",
    ]);
    assert_eq!((code, out.as_str()), (0, "404\nno\n"));
}

#[test]
fn redirects_are_checked_at_every_hop_and_capped() {
    let port = api();
    let dir = workdir("redirects");
    let p = program(&dir, CLIENT);
    let base = format!("http://127.0.0.1:{port}");
    // To the metadata service, with the whole of `Net` granted: R703 at the hop.
    let grant = format!("Io,Env,Net,Net:127.0.0.1:{port}");
    let (code, _, err) = same(&["run", &p, "--allow", &grant, "--", &base, "/to-metadata"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R703]: `http.send` refused to connect to `169.254.169.254:443`: `169.254.169.254` is a link-local address: the cloud metadata service"),
        "{err}"
    );
    // With only the local server granted: R015 at the hop.
    let grant = format!("Io,Env,Net:127.0.0.1:{port}");
    let (code, _, err) = same(&["run", &p, "--allow", &grant, "--", &base, "/to-metadata"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R015]: `http.send` was denied: `169.254.169.254:443`"),
        "{err}"
    );
    // A redirect loop: R706 after 5.
    let (code, _, err) = same(&["run", &p, "--allow", &grant, "--", &base, "/loop"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R706]: `http.send` followed 5 redirects"),
        "{err}"
    );
}

#[test]
fn limits_and_timeouts() {
    let port = api();
    let dir = workdir("limits");
    let p = program(&dir, CLIENT);
    let base = format!("http://127.0.0.1:{port}");
    let grant = format!("Io,Env,Net:127.0.0.1:{port}");
    let (code, _, err) = same(&["run", &p, "--allow", &grant, "--", &base, "/huge"]);
    assert_eq!(code, 1);
    assert!(err.contains(&format!("error[R704]: `http.send`: the response body from `127.0.0.1:{port}` is larger than 64 MiB")), "{err}");
    let (code, _, err) = same(&["run", &p, "--allow", &grant, "--", &base, "/fat-headers"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R705]: `http.send`: the response headers from"),
        "{err}"
    );
    // `timeout_ms` is 500: no response arrived, so `send` is an `Err`.
    let t = std::time::Instant::now();
    let (code, _, err) = drics("vm", &["run", &p, "--allow", &grant, "--", &base, "/slow"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("main returned Err(\"timed out after 500 ms\")"),
        "{err}"
    );
    assert!(
        t.elapsed() < std::time::Duration::from_millis(1900),
        "{:?}",
        t.elapsed()
    );
}

#[test]
fn header_injection_is_refused() {
    let dir = workdir("inject");
    let p = program(
        &dir,
        "import std.http\n\nfn main() -> Result<Unit, Str> uses Io, Net {\n    let mut req = http.request(\"GET\", \"https://api.example.com/\")\n    req.headers.push((\"x-a\", \"1\\r\\nx-admin: yes\"))\n    print(http.send(req)?.status)\n    Ok(())\n}\n",
    );
    let (code, _, err) = same(&["run", &p]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R707]: `http.send`: the value of the header `x-a` has a line break"),
        "{err}"
    );
}

#[test]
fn a_trace_records_and_replays_without_the_credentials() {
    let port = api();
    let dir = workdir("trace");
    let p = program(&dir, CLIENT);
    let base = format!("http://127.0.0.1:{port}");
    let grant = format!("Io,Env,Net:127.0.0.1:{port}");
    let trace = dir.join("t.json");
    let t = trace.to_str().unwrap();
    let (code, out, err) = drics(
        "vm",
        &[
            "run", &p, "--allow", &grant, "--record", t, "--", &base, "/item",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(
        text.contains("\"call\":\"http.send\",\"effect\":\"Net\""),
        "{text}"
    );
    for secret in ["TOPSECRET", "hunter2"] {
        assert!(!text.contains(secret), "{secret} is in the trace: {text}");
    }
    assert!(text.contains("$redacted"), "{text}");
    // The replay answers from the trace, on both engines, with no server needed.
    for engine in ["tree", "vm"] {
        let (code, again, err) = drics(engine, &["replay", &p, t]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(again, out);
    }
    // A `set-cookie` in the response is kept as a hash too: W701, and the replay stops (R700).
    let (code, _, err) = drics(
        "vm",
        &[
            "run", &p, "--allow", &grant, "--record", t, "--", &base, "/cookie",
        ],
    );
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("warning[W701]: the trace redacted the result of `http.send`"),
        "{err}"
    );
    assert!(
        !std::fs::read_to_string(&trace)
            .unwrap()
            .contains("s3cr3t-cookie")
    );
    let (code, _, err) = drics("vm", &["replay", &p, t]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R700]: the replay needs a value the trace redacted"),
        "{err}"
    );
}

#[test]
fn tests_deny_net_unless_granted_or_faked() {
    let port = api();
    let dir = workdir("fakes");
    let src = format!(
        "import std.http\n\ntype Item {{\n    name: Str\n    qty: Int\n}}\n\nfn item(url: Str) -> Result<Item, Str> uses Net {{\n    let mut req = http.request(\"GET\", url)\n    req.headers.push((\"authorization\", \"Bearer test-key\"))\n    http.json(http.send(req)?.body)\n}}\n\nfn main() -> Result<Unit, Str> uses Io, Net {{\n    print(item(\"http://127.0.0.1:{port}/item\")?)\n    Ok(())\n}}\n\ntest \"the item\" uses Net {{\n    expect item(\"http://127.0.0.1:{port}/item\") == Ok(Item {{ name: \"tea\", qty: 3 }})\n}}\n"
    );
    let p = program(&dir, &src);
    // Without `--allow` or `--fakes`: E440 before any test runs.
    let (code, _, err) = same(&["test", &p]);
    assert_eq!(code, 1);
    assert!(
        err.contains(
            "error[E440]: this test needs `Net`, which `drics test` does not grant unless asked"
        ),
        "{err}"
    );
    // With the server granted, the test passes.
    let grant = format!("Net:127.0.0.1:{port}");
    let (code, out, err) = same(&["test", &p, "--allow", &grant]);
    assert_eq!(code, 0, "{out}{err}");
    // A trace recorded once answers the test with nothing running: the fakes match the method,
    // URL and body, not the headers.
    let trace = dir.join("t.json");
    let t = trace.to_str().unwrap();
    let (code, _, err) = drics(
        "vm",
        &["run", &p, "--allow", &format!("Io,{grant}"), "--record", t],
    );
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = same(&["test", &p, "--fakes", t]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("1 passed, 0 failed"), "{out}");
    // A URL the trace does not have: R017.
    let other = src.replace("/item\") ==", "/other\") ==");
    let p2 = program(&workdir("fakes-miss"), &other);
    let (code, out, _) = same(&["test", &p2, "--fakes", t]);
    assert_eq!(code, 1);
    assert!(out.contains("FAILED"), "{out}");
}

#[test]
fn native_code_refuses_std_http_and_std_url_with_e651() {
    let dir = workdir("native");
    let p = program(&dir, PROBE);
    let out = dir.join("probe");
    let (code, _, err) = drics("vm", &["build", &p, "-o", out.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E651]") && err.contains("`http.get` (std.http needs the `Net` sandbox"),
        "{err}"
    );
    let u = program(
        &workdir("native-url"),
        "import std.url\n\nfn main() uses Io {\n    print(url.parse(\"https://example.com/\").is_ok())\n}\n",
    );
    let (code, _, err) = drics("vm", &["build", &u, "-o", out.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E651]") && err.contains("`url.parse` (std.url's parser"),
        "{err}"
    );
}

#[test]
fn the_url_suite_and_its_round_trip_laws_pass() {
    let (code, out, err) = same(&["test", "tests/std/url_suite.drc"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("4 passed, 0 failed"), "{out}");
    for seed in ["1", "2", "3"] {
        let (code, out, err) =
            same(&["test", "--props", "--seed", seed, "tests/std/url_suite.drc"]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(
            (out.clone() + &err).contains("4 passed, 0 failed, 0 skipped"),
            "{out}{err}"
        );
    }
    let (code, out, _) = same(&["run", "tests/std/url_suite.drc"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "https://example.com/a/c?x=1#f\nhttps://127.0.0.1/\nhttps://[::1]:8080/\ntrue\n"
    );
}

#[test]
fn the_http_example_passes_from_its_recorded_trace() {
    let (code, out, err) = same(&[
        "test",
        "examples/http_client.drc",
        "--fakes",
        "examples/http_client.trace.json",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("2 passed, 0 failed"), "{out}");
    // A URL that does not parse is reported without a request, so this run needs no network.
    let (code, out, _) = same(&["run", "examples/http_client.drc", "--", "not a url"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("DOWN not a url: url: `not a url` is not an absolute URL"),
        "{out}"
    );
}
