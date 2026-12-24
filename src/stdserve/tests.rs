//! The server's parser, limits and connection rules (0.9.21), in-process: a `Server` on
//! 127.0.0.1 port 0 with a handler that echoes what it got, and raw bytes from a client
//! socket. Loopback only.

use super::*;
use std::io::{Read, Write};
use std::net::TcpStream;

/// A server whose handler answers `200` with `method target body-length body`, until the test
/// process ends. Its address.
fn echo(limits: Limits) -> SocketAddr {
    let mut srv = Server::start("127.0.0.1:0".parse().unwrap(), limits).unwrap();
    let addr = srv.local;
    std::thread::spawn(move || {
        while let Some((id, q)) = srv.next_request() {
            let mut body = format!("{} {} {} ", q.method, q.target, q.body.len()).into_bytes();
            body.extend_from_slice(&q.body);
            let headers = match q.target.as_str() {
                "/inject" => vec![("x-a".to_string(), "1\r\nset-cookie: evil=1".to_string())],
                "/own" => vec![("content-length".to_string(), "1".to_string())],
                "/headers" => q
                    .headers
                    .iter()
                    .map(|(n, v)| (format!("x-got-{n}"), v.clone()))
                    .collect(),
                _ => vec![],
            };
            let _ = srv.reply(id, 200, &headers, &body);
        }
    });
    addr
}

fn fast() -> Limits {
    Limits {
        read_timeout: Duration::from_millis(800),
        idle_timeout: Duration::from_millis(400),
        write_timeout: Duration::from_secs(5),
        ..Limits::default()
    }
}

/// Sends `raw` and reads until the server closes (or 3 s pass).
fn exchange(addr: SocketAddr, raw: &[u8]) -> String {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    s.write_all(raw).unwrap();
    let mut out = vec![];
    let _ = s.read_to_end(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

fn status(resp: &str) -> &str {
    resp.get(9..12).unwrap_or("")
}

#[test]
fn a_request_reaches_the_handler_and_its_response_comes_back() {
    let a = echo(fast());
    let r = exchange(
        a,
        b"POST /items?x=1 HTTP/1.1\r\nHost: a\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc",
    );
    assert!(r.starts_with("HTTP/1.1 200 OK\r\n"), "{r}");
    assert!(r.contains("content-length: 21\r\n"), "{r}");
    assert!(r.contains("connection: close\r\n"), "{r}");
    assert!(r.ends_with("POST /items?x=1 3 abc"), "{r}");
    // Header names reach the handler lowercased.
    let r = exchange(
        a,
        b"GET /headers HTTP/1.1\r\nHost: a\r\nX-Thing: Yes\r\nConnection: close\r\n\r\n",
    );
    assert!(r.contains("x-got-x-thing: Yes\r\n"), "{r}");
    // HEAD gets the length and no body.
    let r = exchange(
        a,
        b"HEAD /h HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n",
    );
    assert!(
        r.contains("content-length: 10\r\n") && r.ends_with("\r\n\r\n"),
        "{r}"
    );
}

#[test]
fn a_chunked_body_is_read_and_its_trailers_dropped() {
    let a = echo(fast());
    let r = exchange(
        a,
        b"POST /c HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3;ext=1\r\nabc\r\n2\r\nde\r\n0\r\nx-t: 1\r\n\r\n",
    );
    assert!(r.ends_with("POST /c 5 abcde"), "{r}");
}

#[test]
fn keep_alive_serves_several_requests_on_one_connection_and_pipelines() {
    let a = echo(fast());
    let mut s = TcpStream::connect(a).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    s.write_all(b"GET /1 HTTP/1.1\r\nHost: a\r\n\r\nGET /2 HTTP/1.1\r\nHost: a\r\n\r\n")
        .unwrap();
    let mut got = String::new();
    let mut b = [0u8; 4096];
    while got.matches("HTTP/1.1 200").count() < 2 {
        let n = s.read(&mut b).unwrap();
        assert!(n > 0, "{got}");
        got.push_str(&String::from_utf8_lossy(&b[..n]));
    }
    assert!(
        got.contains("GET /1 0 ") && got.contains("GET /2 0 "),
        "{got}"
    );
    assert!(!got.contains("connection: close"), "{got}");
    // The same connection serves a third, after the first two.
    s.write_all(b"GET /3 HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut rest = vec![];
    let _ = s.read_to_end(&mut rest);
    let rest = String::from_utf8_lossy(&rest);
    assert!(
        rest.contains("GET /3 0 ") && rest.contains("connection: close"),
        "{rest}"
    );
}

#[test]
fn keep_alive_ends_after_the_idle_timeout_and_the_request_limit() {
    let a = echo(Limits {
        max_keep_alive: 2,
        ..fast()
    });
    let mut s = TcpStream::connect(a).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    s.write_all(b"GET /1 HTTP/1.1\r\nHost: a\r\n\r\nGET /2 HTTP/1.1\r\nHost: a\r\n\r\n")
        .unwrap();
    let mut out = vec![];
    let _ = s.read_to_end(&mut out);
    let out = String::from_utf8_lossy(&out);
    // The second response is the connection's last.
    assert_eq!(out.matches("HTTP/1.1 200").count(), 2, "{out}");
    assert_eq!(out.matches("connection: close").count(), 1, "{out}");
    // An idle kept-alive connection is closed after `idle_timeout`.
    let a = echo(fast());
    let mut s = TcpStream::connect(a).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    s.write_all(b"GET /1 HTTP/1.1\r\nHost: a\r\n\r\n").unwrap();
    let started = Instant::now();
    let mut out = vec![];
    let _ = s.read_to_end(&mut out);
    assert!(String::from_utf8_lossy(&out).contains("GET /1 0"));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    // HTTP/1.0 closes after one.
    let r = exchange(a, b"GET /x HTTP/1.0\r\n\r\n");
    assert!(r.contains("connection: close"), "{r}");
}

#[test]
fn each_limit_is_refused_with_its_status() {
    let a = echo(Limits {
        max_line: 100,
        max_head: 400,
        max_headers: 4,
        max_body: 10,
        ..fast()
    });
    let long = format!("GET /{} HTTP/1.1\r\nHost: a\r\n\r\n", "a".repeat(200));
    assert_eq!(status(&exchange(a, long.as_bytes())), "414");
    let big = format!(
        "GET / HTTP/1.1\r\nHost: a\r\nx: {}\r\n\r\n",
        "b".repeat(500)
    );
    assert_eq!(status(&exchange(a, big.as_bytes())), "431");
    let many = "GET / HTTP/1.1\r\nHost: a\r\na: 1\r\nb: 1\r\nc: 1\r\nd: 1\r\n\r\n";
    assert_eq!(status(&exchange(a, many.as_bytes())), "431");
    let body = "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 11\r\n\r\nhello world";
    assert_eq!(status(&exchange(a, body.as_bytes())), "413");
    let chunks = "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nhello \r\n5\r\nworld\r\n0\r\n\r\n";
    assert_eq!(status(&exchange(a, chunks.as_bytes())), "413");
    // At the limits, all is well.
    let ok =
        "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 10\r\nConnection: close\r\n\r\nhelloworld";
    assert_eq!(status(&exchange(a, ok.as_bytes())), "200");
}

#[test]
fn request_smuggling_is_refused() {
    let a = echo(fast());
    let cases: &[(&str, &str)] = &[
        // Both framings.
        (
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 4\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
            "400",
        ),
        // Two lengths, even equal ones, and a list in one header.
        (
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\nx",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1, 1\r\n\r\nx",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: +1\r\n\r\nx",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 0x1\r\n\r\nx",
            "400",
        ),
        // Codings other than one `chunked`.
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n",
            "501",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
            "400",
        ),
        (
            "POST / HTTP/1.0\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
            "400",
        ),
        // Invalid chunked encoding.
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n\r\n",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n 3\r\nabc\r\n0\r\n\r\n",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n3\nabc\r\n0\r\n\r\n",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n3;x\ny\r\nabc\r\n0\r\n\r\n",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabcX\r\n0\r\n\r\n",
            "400",
        ),
        (
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n1000000000000000\r\n",
            "400",
        ),
        // Bare LF and bare CR in the head.
        ("GET / HTTP/1.1\nHost: a\n\n", "400"),
        ("GET / HTTP/1.1\r\nHost: a\nX: 1\r\n\r\n", "400"),
        ("GET / HTTP/1.1\r\nHost: a\r\nX: 1\r2\r\n\r\n", "400"),
        // Obsolete line folding, and a space before the colon.
        ("GET / HTTP/1.1\r\nHost: a\r\nX: 1\r\n 2\r\n\r\n", "400"),
        ("GET / HTTP/1.1\r\nHost : a\r\n\r\n", "400"),
        // `host`: missing, twice.
        ("GET / HTTP/1.1\r\n\r\n", "400"),
        ("GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n", "400"),
        // A target that is not a path.
        ("GET http://evil/ HTTP/1.1\r\nHost: a\r\n\r\n", "400"),
        // Not HTTP/1.x.
        ("PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", "400"),
        ("GET / HTTP/1.1\r\nHost: a\r\nExpect: magic\r\n\r\n", "417"),
    ];
    for (raw, want) in cases {
        let r = exchange(a, raw.as_bytes());
        assert_eq!(status(&r), *want, "{raw:?} gave {r:?}");
        assert!(r.contains("connection: close"), "{raw:?} gave {r:?}");
        assert!(!r.contains(" 200 OK"), "{raw:?} reached the handler: {r:?}");
    }
}

#[test]
fn a_smuggled_second_request_never_reaches_the_handler() {
    let a = echo(fast());
    // A front end that trusts `content-length` would see one request; one that trusts
    // `transfer-encoding` two. This server refuses the whole connection.
    let r = exchange(
        a,
        b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 44\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\nGET /admin HTTP/1.1\r\nHost: a\r\n\r\n",
    );
    assert_eq!(status(&r), "400", "{r}");
    assert!(!r.contains("/admin"), "{r}");
}

#[test]
fn a_slow_client_is_cut_off_after_the_read_timeout() {
    let a = echo(fast());
    let mut s = TcpStream::connect(a).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let started = Instant::now();
    // A slowloris client: a byte at a time, never finishing the head.
    let mut w = s.try_clone().unwrap();
    let writer = std::thread::spawn(move || {
        for b in b"GET / HTTP/1.1\r\nHost: a\r\nX-Slow: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" {
            if w.write_all(&[*b]).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    let mut out = vec![];
    let _ = s.read_to_end(&mut out);
    let took = started.elapsed();
    drop(s);
    let _ = writer.join();
    let out = String::from_utf8_lossy(&out);
    assert_eq!(status(&out), "408", "{out}");
    assert!(took < Duration::from_secs(3), "{took:?}");
    // While it dawdled, other clients were served.
    let a = echo(fast());
    let mut slow = TcpStream::connect(a).unwrap();
    slow.write_all(b"GET / HTTP/1.1\r\n").unwrap();
    let r = exchange(
        a,
        b"GET /fast HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(status(&r), "200", "{r}");
    drop(slow);
}

#[test]
fn connections_over_the_cap_get_503_at_once() {
    let a = echo(Limits {
        max_conns: 2,
        read_timeout: Duration::from_secs(5),
        ..fast()
    });
    let one = TcpStream::connect(a).unwrap();
    let two = TcpStream::connect(a).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    let r = exchange(a, b"");
    assert_eq!(status(&r), "503", "{r}");
    assert!(started.elapsed() < Duration::from_secs(2));
    drop(one);
    drop(two);
    // Once they close, there is room again.
    std::thread::sleep(Duration::from_millis(200));
    let r = exchange(a, b"GET / HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n");
    assert_eq!(status(&r), "200", "{r}");
}

#[test]
fn a_response_that_could_inject_a_header_is_refused_with_500() {
    let a = echo(fast());
    let r = exchange(a, b"GET /inject HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(status(&r), "500", "{r}");
    assert!(!r.contains("evil"), "{r}");
    let r = exchange(a, b"GET /own HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(status(&r), "500", "{r}");
    assert!(check_response(200, &[("x y".into(), "1".into())]).is_err());
    assert!(check_response(200, &[("x".into(), "a\nb".into())]).is_err());
    assert!(check_response(200, &[("x".into(), "a\0b".into())]).is_err());
    assert!(check_response(200, &[("Transfer-Encoding".into(), "chunked".into())]).is_err());
    assert!(check_response(101, &[]).is_err());
    assert!(check_response(600, &[]).is_err());
    assert!(check_response(204, &[("x-ok".into(), "fine; really".into())]).is_ok());
}

#[test]
fn expect_100_continue_is_answered_before_the_body() {
    let a = echo(fast());
    let mut s = TcpStream::connect(a).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    s.write_all(b"POST /e HTTP/1.1\r\nHost: a\r\nContent-Length: 2\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut b = [0u8; 64];
    let n = s.read(&mut b).unwrap();
    assert!(String::from_utf8_lossy(&b[..n]).starts_with("HTTP/1.1 100 Continue"));
    s.write_all(b"hi").unwrap();
    let mut out = vec![];
    let _ = s.read_to_end(&mut out);
    assert!(String::from_utf8_lossy(&out).ends_with("POST /e 2 hi"));
}

#[test]
fn max_requests_ends_the_server_after_writing_the_last_response() {
    let mut srv = Server::start(
        "127.0.0.1:0".parse().unwrap(),
        Limits {
            max_requests: 2,
            ..fast()
        },
    )
    .unwrap();
    let a = srv.local;
    let client = std::thread::spawn(move || {
        let one = exchange(
            a,
            b"GET /1 HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n",
        );
        let two = exchange(
            a,
            b"GET /2 HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n",
        );
        (one, two)
    });
    let mut seen = vec![];
    while let Some((id, q)) = srv.next_request() {
        seen.push((id, q.target.clone()));
        srv.reply(id, 200, &[], q.target.as_bytes()).unwrap();
    }
    assert_eq!(seen, vec![(1, "/1".to_string()), (2, "/2".to_string())]);
    let (one, two) = client.join().unwrap();
    assert!(one.ends_with("/1") && two.ends_with("/2"), "{one} {two}");
    assert!(srv.reply(9, 200, &[], b"").is_err());
}

#[test]
fn the_limits_are_checked() {
    let d = Limits::default();
    assert_eq!(d.max_head, 64 << 10);
    assert_eq!(d.max_headers, 256);
    assert_eq!(d.read_timeout, Duration::from_secs(30));
    let mut v = vec![8192, 65536, 256, 1 << 20, 30000, 30000, 5000, 128, 100, 0];
    assert!(Limits::from_ints(&v).is_ok());
    v[3] = (64 << 20) + 1;
    assert!(Limits::from_ints(&v).unwrap_err().contains("max_body"));
    v[3] = 0;
    v[7] = 0;
    assert!(Limits::from_ints(&v).unwrap_err().contains("max_conns"));
}
