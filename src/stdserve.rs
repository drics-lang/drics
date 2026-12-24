//! `std.http`, the server (RFC 0011, 7.3, 3.3, 3.4 and 11; release 0.9.21): the Rust half of
//! `http.serve` and `http.serve_state` in `src/std/http.drc`.
//!
//! **The model is the RFC's.** The handler is a plain Drics function, `Fn(Request) -> Response`,
//! and the program calls it **one request at a time**, in the order the requests arrived, with
//! keep-alive. A pure handler is tested by calling it; nothing here is needed for that. What
//! runs in parallel is only the reading and writing of bytes: each connection has a thread of
//! its own (at most `max_conns`, 128 by default), which reads and checks one request at a time,
//! hands it to the program through a bounded queue, and writes the response it gets back. So a
//! slow client holds its own thread, not the server.
//!
//! **Three intrinsics**, each one journal event: `http.listen` binds and starts the threads,
//! `http.next` gives the next request (`None` when the server is done), and `http.reply` sends
//! the handler's response. A recorded run is the requests in and the responses out, so a replay
//! feeds the recorded requests to the handler with no socket and compares each response with
//! the recorded one (R016 at the first difference).
//!
//! **The parser** is httparse, plus these rules, each refused before the program sees the
//! request, with the status shown, and the connection closed:
//!
//! - a request line over `max_line` (8 KiB): 414; a head over `max_head` (64 KiB) or with more
//!   than `max_headers` (256) header lines: 431; a body over `max_body`: 413;
//! - a line ending that is not CR LF (a bare CR or LF anywhere in the head): 400;
//! - **request smuggling**: `content-length` and `transfer-encoding` together, more than one
//!   `content-length` (even with the same value), a `content-length` that is not digits, a
//!   `transfer-encoding` on HTTP/1.0, `chunked` twice: 400; a coding other than `chunked`: 501;
//!   a chunked body whose size lines are not strict hex digits and CR LF, whose chunk data does
//!   not end in CR LF, or whose trailers are malformed: 400;
//! - no `host` header on HTTP/1.1, or more than one: 400; a request target that is not a path
//!   (`/...`): 400; an `expect` other than `100-continue`: 417;
//! - a request that does not arrive whole within `read_timeout_ms` (30 s) of its first byte,
//!   which is what a slowloris client does: 408;
//! - a connection over `max_conns`: 503, at once.
//!
//! A kept-alive connection waits `idle_timeout_ms` (5 s) for its next request, and serves at
//! most `max_keep_alive` (100); HTTP/1.0 and `connection: close` close after one. Writing a
//! response must finish within `write_timeout_ms` (30 s).
//!
//! **Responses** are checked before a byte is sent: a status from 200 to 599, header names that
//! are tokens, values with no CR, LF or NUL (no header injection), and none of the headers the
//! server writes itself (`content-length`, `transfer-encoding`, `connection`). A response that
//! fails is not sent: the client gets a 500, and `http.reply` gives `Err` with the reason, which
//! the trace keeps and the run reports on stderr.
//!
//! **Stopping.** The standard library cannot catch SIGINT or SIGTERM without `unsafe` code or a
//! crate that this build does not link, so a signal ends the process at once, as for any
//! program: requests in flight are dropped, and a `--record` trace is not written. To end a
//! server cleanly, set `max_requests`: after that many exchanges `serve` waits for the last
//! response to be written and returns `Ok(())`.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The limits of a server, `http.Limits` on the Drics side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    pub max_line: usize,
    pub max_head: usize,
    pub max_headers: usize,
    pub max_body: usize,
    pub read_timeout: Duration,
    pub write_timeout: Duration,
    pub idle_timeout: Duration,
    pub max_conns: usize,
    pub max_keep_alive: usize,
    /// 0 for no limit.
    pub max_requests: u64,
}

/// The ranges each limit may take, in the order of `http.Limits`'s fields: (name, least, most).
pub const RANGES: &[(&str, i64, i64)] = &[
    ("max_line", 64, 1 << 20),
    ("max_head", 256, 1 << 20),
    ("max_headers", 1, 1024),
    ("max_body", 0, 64 << 20),
    ("read_timeout_ms", 1, 3_600_000),
    ("write_timeout_ms", 1, 3_600_000),
    ("idle_timeout_ms", 1, 3_600_000),
    ("max_conns", 1, 1024),
    ("max_keep_alive", 1, 1_000_000),
    ("max_requests", 0, i64::MAX),
];

impl Default for Limits {
    /// `http.limits()`: the RFC's 30 s per request and the client's header and body limits
    /// (RFC 0011, 7.3).
    fn default() -> Self {
        Limits {
            max_line: 8 << 10,
            max_head: 64 << 10,
            max_headers: 256,
            max_body: 64 << 20,
            read_timeout: Duration::from_secs(30),
            write_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(5),
            max_conns: 128,
            max_keep_alive: 100,
            max_requests: 0,
        }
    }
}

impl Limits {
    /// The limits from the ten Ints of `http.Limits`, each checked against `RANGES`.
    pub fn from_ints(v: &[i64]) -> Result<Limits, String> {
        if v.len() != RANGES.len() {
            return Err("http.serve: the limits have the wrong number of fields".into());
        }
        for (x, (name, lo, hi)) in v.iter().zip(RANGES) {
            if x < lo || x > hi {
                return Err(format!(
                    "http.serve: the limit `{name}` is {x}, and it must be from {lo} to {hi}"
                ));
            }
        }
        let ms = |x: i64| Duration::from_millis(x as u64);
        Ok(Limits {
            max_line: v[0] as usize,
            max_head: v[1] as usize,
            max_headers: v[2] as usize,
            max_body: v[3] as usize,
            read_timeout: ms(v[4]),
            write_timeout: ms(v[5]),
            idle_timeout: ms(v[6]),
            max_conns: v[7] as usize,
            max_keep_alive: v[8] as usize,
            max_requests: v[9] as u64,
        })
    }
}

/// A request that passed every check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// The request target, as `/items/7?x=1`.
    pub target: String,
    /// Names lowercased, in the order received.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A request on its way to the program, and where its response goes.
struct Incoming {
    req: Request,
    /// `HEAD`: the response is sent without its body.
    head_only: bool,
    /// The connection stays open after the response.
    keep_alive: bool,
    back: Sender<(Vec<u8>, bool)>,
}

/// What a connection waits for after handing a request on.
struct Waiting {
    head_only: bool,
    keep_alive: bool,
    back: Sender<(Vec<u8>, bool)>,
}

/// What the threads of one server share.
#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    /// Connections open now.
    active: AtomicUsize,
    /// Responses handed to a connection and not yet written.
    inflight: AtomicUsize,
    /// A clone of every open connection, to shut them all down when the server stops.
    socks: Mutex<HashMap<u64, TcpStream>>,
    next_sock: AtomicU64,
}

/// A running server: the value behind an `http.Server` handle.
pub struct Server {
    pub local: SocketAddr,
    rx: Receiver<Incoming>,
    waiting: HashMap<i64, Waiting>,
    handed: u64,
    shared: Arc<Shared>,
    limits: Limits,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Server {
    /// Binds `addr` (already checked by `stdtcp::check_listen`) and starts accepting.
    pub fn start(addr: SocketAddr, limits: Limits) -> Result<Server, String> {
        let listener = crate::stdtcp::bind(addr)?;
        Server::on(listener, limits)
    }

    /// Serves on a bound listener.
    pub fn on(listener: TcpListener, limits: Limits) -> Result<Server, String> {
        let local = listener.local_addr().map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::sync_channel::<Incoming>(limits.max_conns);
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        let l = limits.clone();
        std::thread::spawn(move || accept_loop(listener, s, l, tx));
        Ok(Server {
            local,
            rx,
            waiting: HashMap::new(),
            handed: 0,
            shared,
            limits,
        })
    }

    /// The next request and its exchange number (from 1), or None when the server is done:
    /// `max_requests` exchanges were made, and their responses written.
    pub fn next_request(&mut self) -> Option<(i64, Request)> {
        if self.limits.max_requests > 0 && self.handed >= self.limits.max_requests {
            self.finish();
            return None;
        }
        let inc = self.rx.recv().ok()?;
        self.handed += 1;
        let id = self.handed as i64;
        // The last exchange of a server with `max_requests` closes its connection.
        let last = self.limits.max_requests > 0 && self.handed >= self.limits.max_requests;
        self.waiting.insert(
            id,
            Waiting {
                head_only: inc.head_only,
                keep_alive: inc.keep_alive && !last,
                back: inc.back,
            },
        );
        Some((id, inc.req))
    }

    /// Sends the handler's response to exchange `id`. A response that cannot be sent safely
    /// is replaced by a 500, and the reason is the `Err`.
    pub fn reply(
        &mut self,
        id: i64,
        status: i64,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<(), String> {
        let Some(w) = self.waiting.remove(&id) else {
            return Err(format!(
                "http.serve: no request {id} is waiting for a response"
            ));
        };
        let (bytes, close, result) = match check_response(status, headers) {
            Ok(()) => (
                response_bytes(status as u16, headers, body, w.head_only, !w.keep_alive),
                !w.keep_alive,
                Ok(()),
            ),
            Err(why) => (
                response_bytes(
                    500,
                    &[("content-type".into(), "text/plain; charset=utf-8".into())],
                    b"internal server error\n",
                    w.head_only,
                    true,
                ),
                true,
                Err(why),
            ),
        };
        self.shared.inflight.fetch_add(1, Ordering::SeqCst);
        if w.back.send((bytes, close)).is_err() {
            self.shared.inflight.fetch_sub(1, Ordering::SeqCst);
        }
        result
    }

    /// Waits (at most `write_timeout`) for the responses in flight, then stops.
    fn finish(&mut self) {
        let until = Instant::now() + self.limits.write_timeout;
        while self.shared.inflight.load(Ordering::SeqCst) > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.stop();
    }

    fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.waiting.clear();
        if let Ok(socks) = self.shared.socks.lock() {
            for s in socks.values() {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }
}

// ---------- responses ----------

fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

/// The headers the server writes itself.
const OWN_HEADERS: &[&str] = &["content-length", "transfer-encoding", "connection"];

/// Why the handler's response cannot be sent as it is, if it cannot.
pub fn check_response(status: i64, headers: &[(String, String)]) -> Result<(), String> {
    if !(200..=599).contains(&status) {
        return Err(format!(
            "http.serve: the status {status} is not one a handler may send (200 to 599)"
        ));
    }
    for (n, v) in headers {
        if n.is_empty() || !n.bytes().all(is_tchar) {
            return Err(format!(
                "http.serve: `{}` is not a header name",
                n.escape_debug()
            ));
        }
        if v.bytes().any(|b| matches!(b, b'\r' | b'\n' | 0)) {
            return Err(format!(
                "http.serve: the value of the response header `{n}` has a line break (CR or LF) or a NUL, which could inject a header"
            ));
        }
        if OWN_HEADERS.contains(&n.to_ascii_lowercase().as_str()) {
            return Err(format!(
                "http.serve: the response header `{n}` is one the server writes itself"
            ));
        }
    }
    Ok(())
}

/// The reason phrase of a status.
fn reason(status: u16) -> &'static str {
    match status {
        100 => "Continue",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        410 => "Gone",
        411 => "Length Required",
        413 => "Content Too Large",
        414 => "URI Too Long",
        415 => "Unsupported Media Type",
        417 => "Expectation Failed",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "",
    }
}

/// A checked response as bytes: the status line, the headers, `content-length` (none for 204
/// and 304), `connection: close` when the connection closes, and the body (none for `HEAD`).
fn response_bytes(
    status: u16,
    headers: &[(String, String)],
    body: &[u8],
    head_only: bool,
    close: bool,
) -> Vec<u8> {
    let mut h = format!("HTTP/1.1 {status} {}\r\n", reason(status));
    for (n, v) in headers {
        h.push_str(&format!("{n}: {v}\r\n"));
    }
    let bodiless = status == 204 || status == 304;
    if !bodiless {
        h.push_str(&format!("content-length: {}\r\n", body.len()));
    }
    if close {
        h.push_str("connection: close\r\n");
    }
    h.push_str("\r\n");
    let mut out = h.into_bytes();
    if !head_only && !bodiless {
        out.extend_from_slice(body);
    }
    out
}

/// A refusal of the server itself: a short text response, and the connection closed.
fn refusal(status: u16, why: &str) -> Vec<u8> {
    let body = format!("{}: {why}\n", reason(status));
    response_bytes(
        status,
        &[("content-type".into(), "text/plain; charset=utf-8".into())],
        body.as_bytes(),
        false,
        true,
    )
}

// ---------- the threads ----------

fn accept_loop(
    listener: TcpListener,
    shared: Arc<Shared>,
    limits: Limits,
    tx: SyncSender<Incoming>,
) {
    while !shared.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((s, _)) => {
                let _ = s.set_nonblocking(false);
                let _ = s.set_nodelay(true);
                if shared.active.load(Ordering::SeqCst) >= limits.max_conns {
                    // Over the cap: 503 at once. The response is small enough for the
                    // socket's buffer, so this does not wait on the client.
                    let mut s = s;
                    let _ = s.set_write_timeout(Some(Duration::from_secs(1)));
                    let _ = s.write_all(&refusal(
                        503,
                        &format!(
                            "the server has {} connections open, the most it takes",
                            limits.max_conns
                        ),
                    ));
                    let _ = s.shutdown(Shutdown::Write);
                    continue;
                }
                let key = shared.next_sock.fetch_add(1, Ordering::SeqCst);
                if let (Ok(c), Ok(mut socks)) = (s.try_clone(), shared.socks.lock()) {
                    socks.insert(key, c);
                }
                shared.active.fetch_add(1, Ordering::SeqCst);
                let sh = shared.clone();
                let l = limits.clone();
                let t = tx.clone();
                std::thread::spawn(move || {
                    connection(s, &sh, &l, &t);
                    if let Ok(mut socks) = sh.socks.lock() {
                        socks.remove(&key);
                    }
                    sh.active.fetch_sub(1, Ordering::SeqCst);
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// Why reading a request stopped.
#[derive(Debug, PartialEq, Eq)]
pub enum Bad {
    /// Answer with this status and reason, then close.
    Status(u16, String),
    /// The peer closed, or went quiet before sending anything: close without a word.
    Closed,
}

fn bad<T>(status: u16, why: impl Into<String>) -> Result<T, Bad> {
    Err(Bad::Status(status, why.into()))
}

/// Reads more bytes into `buf` before `deadline`: 408 when it passes.
fn more(s: &mut TcpStream, buf: &mut Vec<u8>, deadline: Instant) -> Result<(), Bad> {
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return bad(408, "the request did not arrive in time");
        }
        let _ = s.set_read_timeout(Some(left));
        match s.read(&mut chunk) {
            Ok(0) => return Err(Bad::Closed),
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                return bad(408, "the request did not arrive in time");
            }
            Err(_) => return Err(Bad::Closed),
        }
    }
}

/// Writes all of `data` before `deadline`.
fn write_all(s: &mut TcpStream, mut data: &[u8], deadline: Instant) -> bool {
    while !data.is_empty() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        let _ = s.set_write_timeout(Some(left));
        match s.write(data) {
            Ok(0) => return false,
            Ok(n) => data = &data[n..],
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return false,
        }
    }
    true
}

/// Closes after a refusal, reading a little of what the client still sends so that the
/// refusal reaches it before the connection is reset.
fn linger(s: &mut TcpStream) {
    let _ = s.shutdown(Shutdown::Write);
    let until = Instant::now() + Duration::from_millis(200);
    let mut sink = [0u8; 4096];
    let mut total = 0;
    while total < 64 * 1024 {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let _ = s.set_read_timeout(Some(left));
        match s.read(&mut sink) {
            Ok(0) | Err(_) => break,
            Ok(n) => total += n,
        }
    }
}

/// One connection: requests in, responses out, until it closes.
fn connection(mut s: TcpStream, shared: &Shared, limits: &Limits, tx: &SyncSender<Incoming>) {
    let mut buf: Vec<u8> = vec![];
    let mut served = 0usize;
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return;
        }
        // The first byte: the whole read timeout for the first request, the idle timeout
        // for the next on a kept-alive connection. Silence is closed without a word.
        if buf.is_empty() {
            let wait = if served == 0 {
                limits.read_timeout
            } else {
                limits.idle_timeout
            };
            if more(&mut s, &mut buf, Instant::now() + wait).is_err() {
                return;
            }
        }
        let deadline = Instant::now() + limits.read_timeout;
        let parsed = read_request(&mut s, &mut buf, deadline, limits);
        let (req, head_only, keep_alive) = match parsed {
            Ok(p) => p,
            Err(Bad::Closed) => return,
            Err(Bad::Status(code, why)) => {
                let _ = write_all(
                    &mut s,
                    &refusal(code, &why),
                    Instant::now() + limits.write_timeout,
                );
                linger(&mut s);
                return;
            }
        };
        served += 1;
        let keep_alive = keep_alive && served < limits.max_keep_alive;
        let (back, from) = mpsc::channel();
        if tx
            .send(Incoming {
                req,
                head_only,
                keep_alive,
                back,
            })
            .is_err()
        {
            return;
        }
        let Ok((bytes, close)) = from.recv() else {
            return;
        };
        let wrote = write_all(&mut s, &bytes, Instant::now() + limits.write_timeout);
        shared.inflight.fetch_sub(1, Ordering::SeqCst);
        if !wrote {
            return;
        }
        if close {
            let _ = s.shutdown(Shutdown::Write);
            return;
        }
    }
}

/// Every `\n` in the head follows a `\r`, and every `\r` comes before a `\n`.
fn strict_lines(head: &[u8]) -> bool {
    head.iter().enumerate().all(|(i, b)| match b {
        b'\n' => i > 0 && head[i - 1] == b'\r',
        b'\r' => head.get(i + 1) == Some(&b'\n'),
        _ => true,
    })
}

/// Reads one request from `buf` (and the connection), leaving what follows it in `buf`.
/// (the request, whether it is `HEAD`, whether the connection may stay open).
pub fn read_request(
    s: &mut TcpStream,
    buf: &mut Vec<u8>,
    deadline: Instant,
    limits: &Limits,
) -> Result<(Request, bool, bool), Bad> {
    // The head.
    let (n, method, target, version, headers) = loop {
        // Empty lines before a request are allowed (RFC 9112, 2.2), a few of them.
        while buf.starts_with(b"\r\n") {
            buf.drain(..2);
        }
        let line_end = buf.iter().position(|b| *b == b'\n');
        if line_end.unwrap_or(buf.len()) > limits.max_line {
            return bad(
                414,
                format!("the request line is longer than {} bytes", limits.max_line),
            );
        }
        let mut lines = vec![httparse::EMPTY_HEADER; limits.max_headers];
        let mut r = httparse::Request::new(&mut lines);
        match r.parse(buf) {
            Ok(httparse::Status::Complete(n)) => {
                if n > limits.max_head {
                    return bad(
                        431,
                        format!("the request head is larger than {} bytes", limits.max_head),
                    );
                }
                let headers: Vec<(String, String)> = r
                    .headers
                    .iter()
                    .map(|h| {
                        (
                            h.name.to_ascii_lowercase(),
                            String::from_utf8_lossy(h.value).into_owned(),
                        )
                    })
                    .collect();
                break (
                    n,
                    r.method.unwrap_or("").to_string(),
                    r.path.unwrap_or("").to_string(),
                    r.version.unwrap_or(1),
                    headers,
                );
            }
            Ok(httparse::Status::Partial) => {
                if buf.len() > limits.max_head {
                    return bad(
                        431,
                        format!("the request head is larger than {} bytes", limits.max_head),
                    );
                }
                more(s, buf, deadline)?;
            }
            Err(httparse::Error::TooManyHeaders) => {
                return bad(
                    431,
                    format!(
                        "the request has more than {} header lines",
                        limits.max_headers
                    ),
                );
            }
            Err(e) => return bad(400, format!("the request is not HTTP/1.1: {e}")),
        }
    };
    if !strict_lines(&buf[..n]) {
        return bad(400, "a line of the request head does not end in CR LF");
    }
    buf.drain(..n);
    let all = |name: &str| -> Vec<&str> {
        headers
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
            .collect()
    };
    let hosts = all("host");
    if (version == 1 && hosts.len() != 1) || hosts.len() > 1 {
        return bad(400, "an HTTP/1.1 request has exactly one `host` header");
    }
    if !target.starts_with('/') {
        return bad(400, "the request target is not a path");
    }
    let tokens = |vs: Vec<&str>| -> Vec<String> {
        vs.iter()
            .flat_map(|v| v.split(','))
            .map(|t| t.trim().to_ascii_lowercase())
            .collect()
    };
    let codings = tokens(all("transfer-encoding"));
    let lengths = all("content-length");
    let chunked = if all("transfer-encoding").is_empty() {
        false
    } else {
        if !lengths.is_empty() {
            return bad(
                400,
                "the request has both `content-length` and `transfer-encoding` (request smuggling)",
            );
        }
        if version == 0 {
            return bad(400, "an HTTP/1.0 request cannot have `transfer-encoding`");
        }
        if codings.iter().any(|c| c != "chunked") {
            return bad(
                501,
                "the only transfer coding this server takes is `chunked`",
            );
        }
        if codings.len() != 1 {
            return bad(400, "the request is chunked more than once");
        }
        true
    };
    let length = match lengths.as_slice() {
        [] => 0,
        [one] => {
            if one.is_empty() || one.len() > 19 || !one.bytes().all(|b| b.is_ascii_digit()) {
                return bad(400, "the request's `content-length` is not a number");
            }
            match one.parse::<usize>() {
                Ok(n) => n,
                Err(_) => return bad(400, "the request's `content-length` is not a number"),
            }
        }
        _ => {
            return bad(
                400,
                "the request has more than one `content-length` (request smuggling)",
            );
        }
    };
    if length > limits.max_body {
        return bad(
            413,
            format!("the request body is larger than {} bytes", limits.max_body),
        );
    }
    let conn = tokens(all("connection"));
    let keep_alive = version == 1 && !conn.iter().any(|c| c == "close");
    match all("expect").as_slice() {
        [] => {}
        [e] if e.eq_ignore_ascii_case("100-continue") => {
            if version == 1 && (chunked || length > 0) && buf.is_empty() {
                let _ = write_all(s, b"HTTP/1.1 100 Continue\r\n\r\n", deadline);
            }
        }
        _ => {
            return bad(
                417,
                "the only expectation this server meets is `100-continue`",
            );
        }
    }
    let body = if chunked {
        read_chunked(s, buf, deadline, limits)?
    } else {
        while buf.len() < length {
            more(s, buf, deadline)?;
        }
        buf.drain(..length).collect()
    };
    let head_only = method == "HEAD";
    Ok((
        Request {
            method,
            target,
            headers,
            body,
        },
        head_only,
        keep_alive,
    ))
}

/// The next line of `buf` without its CR LF, read in once it is whole; at most `max` bytes.
fn line(
    s: &mut TcpStream,
    buf: &mut Vec<u8>,
    deadline: Instant,
    max: usize,
) -> Result<Vec<u8>, Bad> {
    loop {
        if let Some(i) = buf.iter().position(|b| *b == b'\n') {
            if i == 0 || buf[i - 1] != b'\r' || buf[..i - 1].contains(&b'\r') {
                return bad(400, "a line of the chunked body does not end in CR LF");
            }
            if i - 1 > max {
                return bad(400, "a line of the chunked body is too long");
            }
            let l = buf[..i - 1].to_vec();
            buf.drain(..=i);
            return Ok(l);
        }
        if buf.len() > max + 2 {
            return bad(400, "a line of the chunked body is too long");
        }
        more(s, buf, deadline)?;
    }
}

/// A chunked body (RFC 9112, 7.1), strictly: each size is 1 to 15 hex digits, then an optional
/// extension with no CR or LF, then CR LF; each chunk's data ends in CR LF; trailers are read
/// and dropped.
fn read_chunked(
    s: &mut TcpStream,
    buf: &mut Vec<u8>,
    deadline: Instant,
    limits: &Limits,
) -> Result<Vec<u8>, Bad> {
    let mut body: Vec<u8> = vec![];
    loop {
        let l = line(s, buf, deadline, limits.max_line)?;
        let digits = l.split(|b| *b == b';').next().unwrap_or(&[]);
        if digits.is_empty() || digits.len() > 15 || !digits.iter().all(u8::is_ascii_hexdigit) {
            return bad(400, "a chunk size is not hex digits");
        }
        let size = usize::from_str_radix(std::str::from_utf8(digits).unwrap_or("x"), 16)
            .map_err(|_| Bad::Status(400, "a chunk size is not hex digits".into()))?;
        if size == 0 {
            // Trailers, up to the empty line, at most `max_head` bytes.
            let mut total = 0;
            loop {
                let t = line(s, buf, deadline, limits.max_head)?;
                if t.is_empty() {
                    return Ok(body);
                }
                total += t.len() + 2;
                if total > limits.max_head || !t.contains(&b':') {
                    return bad(400, "the chunked body's trailers are malformed");
                }
            }
        }
        if body.len().saturating_add(size) > limits.max_body {
            return bad(
                413,
                format!("the request body is larger than {} bytes", limits.max_body),
            );
        }
        while buf.len() < size + 2 {
            more(s, buf, deadline)?;
        }
        if &buf[size..size + 2] != b"\r\n" {
            return bad(400, "a chunk's data does not end in CR LF");
        }
        body.extend_from_slice(&buf[..size]);
        buf.drain(..size + 2);
    }
}

/// What `read_request` gives for one request: the request, whether it is `HEAD`, and whether
/// the connection may stay open; or why it was refused.
pub type Read1 = Result<(Request, bool, bool), Bad>;

/// The requests that `read_request` reads, one after another, from a connection on which a
/// client sent `raw` and closed: each request, until the first refusal (`Bad`). Over a real
/// loopback connection, as the server reads them. For the parser fuzz campaign (0.9.24,
/// tests/parser_fuzz.rs); `raw` should be under the socket's buffer (64 KiB is).
pub fn parse_requests(raw: &[u8], limits: &Limits) -> std::io::Result<Vec<Read1>> {
    thread_local! {
        static LISTENER: std::cell::OnceCell<TcpListener> = const { std::cell::OnceCell::new() };
    }
    let (mut s, mut c) = LISTENER.with(|l| -> std::io::Result<(TcpStream, TcpStream)> {
        let l = match l.get() {
            Some(l) => l,
            None => {
                let _ = l.set(TcpListener::bind("127.0.0.1:0")?);
                l.get()
                    .ok_or_else(|| std::io::Error::other("no listener"))?
            }
        };
        let c = TcpStream::connect(l.local_addr()?)?;
        let (s, _) = l.accept()?;
        Ok((s, c))
    })?;
    c.write_all(raw)?;
    c.shutdown(Shutdown::Write)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut buf = vec![];
    let mut out = vec![];
    loop {
        let r = read_request(&mut s, &mut buf, deadline, limits);
        let stop = r.is_err();
        out.push(r);
        if stop || out.len() >= 64 {
            return Ok(out);
        }
    }
}

// ---------- values ----------

use crate::interp::{Text, Value};

fn str_val(s: &str) -> Value {
    Value::Str(Text::from(s.to_string()))
}

/// `Some((id, method, target, headers, body))`, or `None`.
pub fn next_value(r: Option<(i64, Request)>) -> Value {
    match r {
        None => Value::Ok(Box::new(Value::None)),
        Some((id, q)) => Value::Ok(Box::new(Value::Some(Box::new(Value::Tuple(vec![
            Value::Int(id),
            str_val(&q.method),
            str_val(&q.target),
            Value::List(Arc::new(
                q.headers
                    .iter()
                    .map(|(n, v)| Value::Tuple(vec![str_val(n), str_val(v)]))
                    .collect(),
            )),
            Value::Bytes(q.body.into()),
        ]))))),
    }
}

/// The headers of a `List<(Str, Str)>`.
pub fn pairs_of(v: &Value) -> Option<Vec<(String, String)>> {
    match v {
        Value::List(hs) => hs
            .iter()
            .map(|h| match h {
                Value::Tuple(p) => match p.as_slice() {
                    [Value::Str(n), Value::Str(v)] => {
                        Some((n.as_str().to_string(), v.as_str().to_string()))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// A `http.next` result as a trace keeps it: the values of credential headers as their
/// SHA-256 (RFC 0011, 3.4), so a replay of such a request stops with R700.
pub fn journal_next(result: &Value) -> Value {
    match result {
        Value::Ok(o) => match &**o {
            Value::Some(t) => match &**t {
                Value::Tuple(p) if p.len() == 5 => {
                    let mut p = p.clone();
                    if let Value::List(hs) = &p[3] {
                        p[3] = crate::stdhttp::redact_header_list(hs);
                    }
                    Value::Ok(Box::new(Value::Some(Box::new(Value::Tuple(p)))))
                }
                _ => result.clone(),
            },
            _ => result.clone(),
        },
        _ => result.clone(),
    }
}

/// The arguments of `http.reply` as a trace keeps them: `set-cookie` and the other credential
/// headers as their SHA-256, which a replay compares.
pub fn journal_reply(args: &[Value]) -> Vec<Value> {
    args.iter()
        .enumerate()
        .map(|(i, v)| match (i, v) {
            (3, Value::List(hs)) => crate::stdhttp::redact_header_list(hs),
            _ => v.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
