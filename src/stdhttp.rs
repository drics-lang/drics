//! `std.http`, the client (RFC 0011, 7.1, 3.3 and 11; release 0.9.19): the Rust half of
//! `src/std/http.drc`. HTTP/1.1 over TCP, or over TLS 1.2 and 1.3 with the vendored `rustls`
//! (ring) and the `webpki-roots` trust store. Nothing here reads the system's certificate
//! store, the environment or a proxy setting, and nothing can turn certificate checks off.
//!
//! **Every hop** (the request and each redirect) goes through `check_hop` before a byte is
//! sent, in this order:
//!
//! 1. The URL is parsed by `stdurl::parse`, the parser of `url.parse` and of the grants.
//! 2. In a sandboxed run, the host and port must be granted (`Net`, `Net:HOST`,
//!    `Net:HOST:PORT`), else R015. A denied call never resolves a name.
//! 3. Plain `http` is allowed only to a host that a `Net:` grant names exactly, else R708.
//! 4. The name is resolved once, and **every** address it gives is checked (`forbidden`):
//!    loopback, private, shared, link-local (the cloud metadata service at 169.254.169.254
//!    included), unique-local, site-local, multicast, reserved and unspecified addresses are
//!    refused for IPv4 and IPv6, IPv4 inside IPv6 (mapped, compatible, NAT64, 6to4) by the
//!    address inside, else R703. Only a `Net:HOST:PORT` grant that names that IP address (or
//!    `localhost`, for loopback) and that port lets a connection through, even with the whole
//!    of `Net` or no `--allow` at all.
//! 5. The connection goes to the addresses that were checked, never to a second lookup, so a
//!    DNS answer that changes between the check and the connection (rebinding) cannot win.
//!
//! Redirects (301, 302, 303, 307, 308) are followed at most 5 times (then R706), never from
//! `https` to `http` (R706), and `authorization`, `proxy-authorization` and `cookie` are
//! dropped when the host or port changes. Limits: a body of at most 64 MiB (R704), headers of
//! at most 64 KiB and 256 lines (R705), and `timeout_ms` for the whole call, redirects
//! included (`Err`). A header name that is not a token, or a value with CR, LF or NUL, is
//! refused before anything is sent (R707), as is a request that sets `host`,
//! `content-length`, `transfer-encoding` or `connection`, which the client writes itself.
//! A response with both `content-length` and `transfer-encoding` is refused (`Err`).

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crate::sandbox::Grants;
use crate::stdurl::{self, Url};

/// The largest response body the client reads (RFC 0011, 7.1).
pub const MAX_BODY: usize = 64 << 20;
/// The largest response head (status line and headers) the client reads.
pub const MAX_HEAD: usize = 64 << 10;
/// The most header lines a response head may have.
pub const MAX_HEADER_LINES: usize = 256;
/// The most redirects one call follows.
pub const MAX_REDIRECTS: usize = 5;
/// The most requests `send_all` runs at once.
pub const MAX_PARALLEL: usize = 16;

/// The headers a trace keeps only as their SHA-256 (RFC 0011, 3.4).
pub const SECRET_HEADERS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
];

/// The headers the client writes itself, which a request may not set.
const OWN_HEADERS: &[&str] = &["host", "content-length", "transfer-encoding", "connection"];

/// The headers dropped when a redirect leaves the host.
const CREDENTIAL_HEADERS: &[&str] = &["authorization", "proxy-authorization", "cookie"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub timeout_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// Names lowercased, in the order received.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Why a call has no response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// No response arrived (a timeout, a refused connection, a bad certificate, a malformed
    /// response): `send` gives `Err(text)`.
    Err(String),
    /// The sandbox or a safety rule refused the call: the run stops with `code`.
    Stop {
        code: &'static str,
        msg: String,
        note: Option<String>,
        fix: String,
    },
}

fn err<T>(msg: impl Into<String>) -> Result<T, Failure> {
    Err(Failure::Err(msg.into()))
}

fn stop<T>(
    code: &'static str,
    msg: String,
    note: Option<String>,
    fix: String,
) -> Result<T, Failure> {
    Err(Failure::Stop {
        code,
        msg,
        note,
        fix,
    })
}

// ---------- addresses ----------

/// What kind of address `ip` is, if a connection to it is refused (SSRF): loopback, private,
/// shared, link-local, unique-local, site-local, multicast, reserved or unspecified. An IPv4
/// address inside an IPv6 one is judged by the IPv4 address.
pub fn forbidden(ip: IpAddr) -> Option<&'static str> {
    match ip {
        IpAddr::V4(a) => forbidden_v4(a),
        IpAddr::V6(a) => forbidden_v6(a),
    }
}

/// What `forbidden` says of a loopback address.
pub const LOOPBACK: &str = "a loopback address";

fn forbidden_v4(a: Ipv4Addr) -> Option<&'static str> {
    let [x, y, _, _] = a.octets();
    Some(match (x, y) {
        (0, _) => "an unspecified address",
        (127, _) => LOOPBACK,
        (10, _) | (172, 16..=31) | (192, 168) => "a private address",
        (100, 64..=127) => "a shared address (carrier-grade NAT)",
        (169, 254) if a == Ipv4Addr::new(169, 254, 169, 254) => {
            "a link-local address: the cloud metadata service"
        }
        (169, 254) => "a link-local address",
        (224..=239, _) => "a multicast address",
        (240..=255, _) => "a reserved address",
        _ => return None,
    })
}

fn forbidden_v6(a: Ipv6Addr) -> Option<&'static str> {
    let s = a.segments();
    let v4 = |hi: u16, lo: u16| Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8);
    if a.is_unspecified() {
        return Some("an unspecified address");
    }
    if a.is_loopback() {
        return Some(LOOPBACK);
    }
    // ::ffff:a.b.c.d, IPv4-mapped: judged by the IPv4 address.
    if s[..6] == [0, 0, 0, 0, 0, 0xffff] {
        return forbidden_v4(v4(s[6], s[7]));
    }
    // ::ffff:0:a.b.c.d, IPv4-translated (SIIT, RFC 2765 and 6145): a translator on the way
    // turns it into the IPv4 address, so it is judged by that (0.9.24, security review G4).
    if s[..6] == [0, 0, 0, 0, 0xffff, 0] {
        return forbidden_v4(v4(s[6], s[7]));
    }
    // ::a.b.c.d, IPv4-compatible: deprecated (RFC 4291, 2.5.5.1), so always refused.
    if s[..6] == [0; 6] {
        return Some(
            forbidden_v4(v4(s[6], s[7])).unwrap_or("an IPv4-compatible address (deprecated)"),
        );
    }
    // 64:ff9b::/96, NAT64: the IPv4 address inside.
    if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return forbidden_v4(v4(s[6], s[7]));
    }
    // 64:ff9b:1::/48, NAT64 for local use.
    if s[0] == 0x64 && s[1] == 0xff9b && s[2] == 1 {
        return Some("a private address (local NAT64)");
    }
    // 2002::/16, 6to4: the IPv4 address in the next 32 bits.
    if s[0] == 0x2002 {
        return forbidden_v4(v4(s[1], s[2]));
    }
    // 2001::/32, Teredo, which tunnels to an IPv4 address.
    if s[0] == 0x2001 && s[1] == 0 {
        return Some("a reserved address (Teredo)");
    }
    match s[0] {
        0xfc00..=0xfdff => Some("a unique-local address"),
        0xfe80..=0xfebf => Some("a link-local address"),
        0xfec0..=0xfeff => Some("a site-local address"),
        0xff00..=0xffff => Some("a multicast address"),
        // 100::/64, discard only.
        0x100 if s[1..4] == [0, 0, 0] => Some("a reserved address"),
        _ => None,
    }
}

/// The address an IP-literal host names (`127.0.0.1`, `[::1]`), if it is one.
fn literal_ip(url: &Url) -> Option<IpAddr> {
    url.bare_host().parse::<IpAddr>().ok()
}

// ---------- the outside world, behind traits so tests can replace it ----------

/// Turns a host name into addresses.
pub trait Resolve: Sync {
    fn resolve(&self, host: &str, port: u16, timeout: Duration) -> Result<Vec<IpAddr>, String>;
}

/// A connection, with a timeout for each read and write.
pub trait Socket: Read + Write + Send {
    fn set_timeout(&self, t: Duration) -> std::io::Result<()>;
}

impl Socket for TcpStream {
    fn set_timeout(&self, t: Duration) -> std::io::Result<()> {
        self.set_read_timeout(Some(t))?;
        self.set_write_timeout(Some(t))
    }
}

/// Opens connections.
pub trait Connect: Sync {
    fn connect(&self, addr: SocketAddr, timeout: Duration) -> Result<Box<dyn Socket>, String>;
}

/// The system's resolver (`getaddrinfo`), on a thread so the call's timeout holds.
pub struct SystemResolver;

impl Resolve for SystemResolver {
    fn resolve(&self, host: &str, port: u16, timeout: Duration) -> Result<Vec<IpAddr>, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let name = host.to_string();
        std::thread::spawn(move || {
            let r = (name.as_str(), port)
                .to_socket_addrs()
                .map(|it| it.map(|a| a.ip()).collect::<Vec<_>>())
                .map_err(|e| e.to_string());
            let _ = tx.send(r);
        });
        match rx.recv_timeout(timeout) {
            Ok(r) => r,
            Err(_) => Err(format!("timed out resolving `{host}`")),
        }
    }
}

/// TCP connections.
pub struct TcpConnect;

impl Connect for TcpConnect {
    fn connect(&self, addr: SocketAddr, timeout: Duration) -> Result<Box<dyn Socket>, String> {
        let s = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
        let _ = s.set_nodelay(true);
        Ok(Box::new(s))
    }
}

/// The TLS configuration: TLS 1.3 and 1.2, ring, the webpki-roots trust store only, and
/// `http/1.1` by ALPN. Made once.
pub fn default_tls() -> Arc<rustls::ClientConfig> {
    static CFG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    CFG.get_or_init(|| {
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        tls_with_roots(roots)
    })
    .clone()
}

/// A TLS configuration that trusts only `roots`.
pub fn tls_with_roots(roots: rustls::RootCertStore) -> Arc<rustls::ClientConfig> {
    let provider = crate::stdtls::provider();
    let builder = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .unwrap_or_else(|e| panic!("rustls refused its own default versions: {e}"));
    let mut cfg = builder.with_root_certificates(roots).with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Arc::new(cfg)
}

/// A socket whose every read and write waits at most until the call's deadline.
struct Timed {
    sock: Box<dyn Socket>,
    deadline: Instant,
}

impl Timed {
    fn arm(&self) -> std::io::Result<()> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "timed out",
            ));
        }
        self.sock.set_timeout(left)
    }
}

impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.arm()?;
        self.sock.read(buf)
    }
}

impl Write for Timed {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.arm()?;
        self.sock.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.sock.flush()
    }
}

trait Conn: Read + Write {}
impl<T: Read + Write> Conn for T {}

// ---------- the client ----------

/// One run's client: its grants, and the resolver, connector and TLS settings it uses.
pub struct Client<'a> {
    pub grants: Option<&'a Grants>,
    pub resolver: &'a dyn Resolve,
    pub connector: &'a dyn Connect,
    pub tls: Arc<rustls::ClientConfig>,
    pub max_body: usize,
    pub max_head: usize,
}

static SYSTEM_RESOLVER: SystemResolver = SystemResolver;
static TCP: TcpConnect = TcpConnect;

impl<'a> Client<'a> {
    /// The client of a run: the system's resolver, TCP, webpki-roots.
    pub fn system(grants: Option<&'a Grants>) -> Self {
        Client {
            grants,
            resolver: &SYSTEM_RESOLVER,
            connector: &TCP,
            tls: default_tls(),
            max_body: MAX_BODY,
            max_head: MAX_HEAD,
        }
    }

    /// `http.send`: one request, its redirects followed.
    pub fn send(&self, req: &Request) -> Result<Response, Failure> {
        check_request(req)?;
        if req.timeout_ms < 1 {
            return err(format!(
                "`timeout_ms` is {}, and a request needs at least 1 ms",
                req.timeout_ms
            ));
        }
        let started = Instant::now();
        let deadline = started + Duration::from_millis(req.timeout_ms as u64);
        let mut url = stdurl::parse(&req.url).map_err(Failure::Err)?;
        let mut method = req.method.clone();
        let mut headers = req.headers.clone();
        let mut body = req.body.clone();
        let mut hop = 0;
        loop {
            if url.scheme != "http" && url.scheme != "https" {
                return err(format!(
                    "http.send speaks http and https, not `{}:`",
                    url.scheme
                ));
            }
            let addrs = self.check_hop(&url, deadline, req.timeout_ms)?;
            let msg = Message {
                method: &method,
                headers: &headers,
                body: &body,
            };
            let resp = self.exchange(&url, &addrs, &msg, deadline, req.timeout_ms)?;
            let location = match resp.status {
                301 | 302 | 303 | 307 | 308 => header(&resp.headers, "location"),
                _ => None,
            };
            let Some(location) = location else {
                return Ok(resp);
            };
            let next = stdurl::join(&url, &location).map_err(|e| {
                Failure::Err(format!("the redirect to `{location}` is not a URL: {e}"))
            })?;
            if hop == MAX_REDIRECTS {
                return stop(
                    "R706",
                    format!(
                        "`http.send` followed {MAX_REDIRECTS} redirects, the most it follows, and was sent on to `{}`",
                        shown_url(&next)
                    ),
                    None,
                    "request the final URL directly, or check the server for a redirect loop"
                        .into(),
                );
            }
            if url.scheme == "https" && next.scheme == "http" {
                return stop(
                    "R706",
                    format!(
                        "`http.send` refused the redirect from `{}` to `{}`: it leaves `https` for plain `http`",
                        shown_url(&url),
                        shown_url(&next)
                    ),
                    Some("a redirect from https to http would send the request, and its answer, in clear".into()),
                    "ask the server to redirect to an `https://` URL, or request the http URL yourself".into(),
                );
            }
            if next.host != url.host || next.effective_port() != url.effective_port() {
                headers.retain(|(n, _)| {
                    !CREDENTIAL_HEADERS.contains(&n.to_ascii_lowercase().as_str())
                });
            }
            if resp.status == 303 || (matches!(resp.status, 301 | 302) && method == "POST") {
                method = "GET".into();
                body.clear();
                headers.retain(|(n, _)| !n.eq_ignore_ascii_case("content-type"));
            }
            url = next;
            hop += 1;
        }
    }

    /// `http.send_all`: each request as `send` makes it, at most 16 at a time, the results in
    /// the order of the requests.
    pub fn send_all(&self, reqs: &[Request]) -> Vec<Result<Response, Failure>> {
        let mut out = Vec::with_capacity(reqs.len());
        for chunk in reqs.chunks(MAX_PARALLEL) {
            let results: Vec<Result<Response, Failure>> = std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|r| scope.spawn(move || self.send(r)))
                    .collect();
                handles
                    .into_iter()
                    .map(|h| {
                        h.join()
                            .unwrap_or_else(|_| err("the request's thread failed"))
                    })
                    .collect()
            });
            out.extend(results);
        }
        out
    }

    /// The checks of one hop, before anything is sent (see the module's comment); the
    /// addresses to connect to, all checked.
    fn check_hop(&self, url: &Url, deadline: Instant, ms: i64) -> Result<Vec<SocketAddr>, Failure> {
        let port = url.effective_port();
        let host = url.host.as_str();
        self.check_grant("http.send", host, port)?;
        if url.scheme == "http" && !self.grants.is_some_and(|g| g.names_host(host, port)) {
            return stop(
                "R708",
                format!(
                    "`http.send` refused plain `http` to `{host}:{port}`: plain http is allowed only to a host that a `Net:` grant names"
                ),
                Some(
                    "plain http can be read and changed by anyone on the way; https is the default"
                        .into(),
                ),
                format!(
                    "use `https://`, or grant the host by name with `--allow Net:{host}:{port}`"
                ),
            );
        }
        self.check_addresses("http.send", host, literal_ip(url), port, deadline, ms)
    }

    /// In a sandboxed run, R015 unless `host:port` is granted; a denied call never resolves
    /// a name. `call` names the function in the message (`http.send`, `tcp.connect`).
    pub fn check_grant(&self, call: &str, host: &str, port: u16) -> Result<(), Failure> {
        if let Some(g) = self.grants
            && !g.allows_net(host, port)
        {
            return stop(
                "R015",
                if g.has("Net") {
                    format!(
                        "`{call}` was denied: `{host}:{port}` is not one of the granted hosts `{}`",
                        g.net_grants_shown()
                    )
                } else {
                    format!("`{call}` was denied: this run does not grant `Net`")
                },
                None,
                format!("grant it with `--allow Net:{host}:{port}`"),
            );
        }
        Ok(())
    }

    /// Resolves `host` once (unless it is the IP literal `literal`) and checks every address
    /// it gives against the SSRF rule (`forbidden`, R703); the addresses to connect to, all
    /// checked. Shared by `http.send` and `tcp.connect` (0.9.21).
    pub fn check_addresses(
        &self,
        call: &str,
        host: &str,
        literal: Option<IpAddr>,
        port: u16,
        deadline: Instant,
        ms: i64,
    ) -> Result<Vec<SocketAddr>, Failure> {
        let ips = match literal {
            Some(ip) => vec![ip],
            None => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return err(format!("timed out after {ms} ms"));
                }
                match self.resolver.resolve(host, port, left) {
                    Ok(ips) if !ips.is_empty() => ips,
                    Ok(_) => return err(format!("`{host}` has no address")),
                    Err(e) => return err(format!("cannot resolve `{host}`: {e}")),
                }
            }
        };
        for ip in &ips {
            let Some(kind) = forbidden(*ip) else {
                continue;
            };
            let named = self.grants.is_some_and(|g| g.names_host_port(host, port));
            let exempt = named
                && match literal {
                    Some(lit) => lit == *ip,
                    None => host == "localhost" && kind == LOOPBACK,
                };
            if exempt {
                continue;
            }
            let shown_ip = match ip {
                IpAddr::V6(a) => format!("[{}]", stdurl::ipv6_text(a)),
                IpAddr::V4(a) => a.to_string(),
            };
            let what = if literal.is_some() {
                format!("`{host}` is {kind}")
            } else {
                format!("`{host}` resolves to `{shown_ip}`, {kind}")
            };
            return stop(
                "R703",
                format!("`{call}` refused to connect to `{host}:{port}`: {what}"),
                Some("connections to loopback, private, link-local, multicast and unspecified addresses are refused, so that a program cannot reach this machine's own services, the local network or the cloud metadata service (SSRF)".into()),
                if kind.contains("metadata") {
                    "a program has no business with the cloud metadata service: remove the call (its credentials are what SSRF attacks steal)".to_string()
                } else if literal.is_some() || host == "localhost" {
                    format!("to reach a local server on purpose, grant exactly its address and port: `--allow Net:{host}:{port}`")
                } else {
                    format!("connect by IP address and grant exactly that address and port, as in `--allow Net:{shown_ip}:{port}`")
                },
            );
        }
        Ok(ips
            .into_iter()
            .map(|ip| SocketAddr::new(ip, port))
            .collect())
    }

    /// One request and its response, on a new connection to one of `addrs`.
    fn exchange(
        &self,
        url: &Url,
        addrs: &[SocketAddr],
        msg: &Message,
        deadline: Instant,
        ms: i64,
    ) -> Result<Response, Failure> {
        let Message {
            method,
            headers,
            body,
        } = *msg;
        let timed_out = || Failure::Err(format!("timed out after {ms} ms"));
        let mut last = String::from("no address");
        let mut sock = None;
        for a in addrs {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(timed_out());
            }
            match self.connector.connect(*a, left) {
                Ok(s) => {
                    sock = Some(s);
                    break;
                }
                Err(e) => last = e,
            }
        }
        let Some(sock) = sock else {
            if Instant::now() >= deadline || last.contains("timed out") {
                return Err(timed_out());
            }
            return err(format!("cannot connect to `{}`: {last}", url.authority()));
        };
        let timed = Timed { sock, deadline };
        let mut conn: Box<dyn Conn> = if url.scheme == "https" {
            let name = rustls::pki_types::ServerName::try_from(url.bare_host().to_string())
                .map_err(|e| {
                    Failure::Err(format!("`{}` is not a TLS server name: {e}", url.host))
                })?;
            let c = rustls::ClientConnection::new(self.tls.clone(), name)
                .map_err(|e| Failure::Err(format!("TLS: {e}")))?;
            Box::new(rustls::StreamOwned::new(c, timed))
        } else {
            Box::new(timed)
        };
        let io = |e: std::io::Error| {
            if matches!(
                e.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) {
                timed_out()
            } else {
                Failure::Err(format!("{}: {e}", url.authority()))
            }
        };
        let head = request_head(url, method, headers, body);
        conn.write_all(&head).map_err(io)?;
        conn.write_all(body).map_err(io)?;
        conn.flush().map_err(io)?;
        read_response(&mut *conn, method, url, self.max_head, self.max_body, &io)
    }
}

/// What one hop sends.
struct Message<'m> {
    method: &'m str,
    headers: &'m [(String, String)],
    body: &'m [u8],
}

/// R707 for a request that cannot be written safely.
fn check_request(req: &Request) -> Result<(), Failure> {
    let bad = |msg: String, fix: &str| stop("R707", msg, None, fix.to_string());
    if req.method.is_empty() || !req.method.bytes().all(is_tchar) {
        return bad(
            format!(
                "`http.send`: the method `{}` is not an HTTP method name",
                req.method.escape_debug()
            ),
            "use a method such as \"GET\" or \"POST\"",
        );
    }
    for (n, v) in &req.headers {
        if n.is_empty() || !n.bytes().all(is_tchar) {
            return bad(
                format!("`http.send`: `{}` is not a header name", n.escape_debug()),
                "a header name is letters, digits and `-`, as in `x-api-key`",
            );
        }
        if v.bytes().any(|b| matches!(b, b'\r' | b'\n' | 0)) {
            return bad(
                format!(
                    "`http.send`: the value of the header `{n}` has a line break (CR or LF) or a NUL, which could inject a header"
                ),
                "remove the line break; a header value can never hold one",
            );
        }
        if OWN_HEADERS.contains(&n.to_ascii_lowercase().as_str()) {
            return bad(
                format!("`http.send`: the header `{n}` is one the client writes itself"),
                "remove it: the client sets `host`, `content-length`, `transfer-encoding` and `connection`",
            );
        }
    }
    Ok(())
}

fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

/// The request line and headers.
fn request_head(url: &Url, method: &str, headers: &[(String, String)], body: &[u8]) -> Vec<u8> {
    let mut h = format!(
        "{method} {} HTTP/1.1\r\nhost: {}\r\n",
        url.target(),
        url.authority()
    );
    let has = |name: &str| headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
    if !has("user-agent") {
        h.push_str(&format!(
            "user-agent: drics/{}\r\n",
            env!("CARGO_PKG_VERSION")
        ));
    }
    if !has("accept-encoding") {
        h.push_str("accept-encoding: identity\r\n");
    }
    h.push_str("connection: close\r\n");
    if !body.is_empty() || matches!(method, "POST" | "PUT" | "PATCH") {
        h.push_str(&format!("content-length: {}\r\n", body.len()));
    }
    for (n, v) in headers {
        h.push_str(&format!("{n}: {v}\r\n"));
    }
    h.push_str("\r\n");
    h.into_bytes()
}

fn header_limit(url: &Url, max: usize) -> Failure {
    Failure::Stop {
        code: "R705",
        msg: format!(
            "`http.send`: the response headers from `{}` are larger than {} KiB or have more than {MAX_HEADER_LINES} lines, the most the client reads",
            url.authority(),
            max / 1024
        ),
        note: None,
        fix: "check the server: no ordinary response has headers this large".into(),
    }
}

fn body_limit(url: &Url, max: usize) -> Failure {
    Failure::Stop {
        code: "R704",
        msg: format!(
            "`http.send`: the response body from `{}` is larger than {}, the most the client reads",
            url.authority(),
            if max >= 1 << 20 {
                format!("{} MiB", max >> 20)
            } else {
                format!("{max} bytes")
            }
        ),
        note: None,
        fix: "ask the server for less, for example one page of results at a time".into(),
    }
}

/// Reads more bytes into `buf`; 0 at the end.
fn fill(
    conn: &mut dyn Conn,
    buf: &mut Vec<u8>,
    io: &dyn Fn(std::io::Error) -> Failure,
) -> Result<usize, Failure> {
    let mut chunk = [0u8; 16 * 1024];
    loop {
        match conn.read(&mut chunk) {
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                return Ok(n);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(io(e)),
        }
    }
}

/// Reads the response: its head (skipping `1xx` answers), then the body as its framing says.
fn read_response(
    conn: &mut dyn Conn,
    method: &str,
    url: &Url,
    max_head: usize,
    max_body: usize,
    io: &dyn Fn(std::io::Error) -> Failure,
) -> Result<Response, Failure> {
    let mut buf: Vec<u8> = vec![];
    let (status, headers, rest) = loop {
        let mut lines = [httparse::EMPTY_HEADER; MAX_HEADER_LINES];
        let mut r = httparse::Response::new(&mut lines);
        // Only the first `max_head` bytes (and one more) are parsed, so that a head too long
        // is refused the same way however the bytes arrive (0.9.24, a fuzz finding: a bad byte
        // past the limit was "not HTTP/1.1" read at once and "larger than" read in pieces).
        let view = &buf[..buf.len().min(max_head.saturating_add(1))];
        match r.parse(view) {
            Ok(httparse::Status::Complete(n)) => {
                if n > max_head {
                    return Err(header_limit(url, max_head));
                }
                let status = r.code.unwrap_or(0);
                // A status is three digits from 100 (RFC 9110, 15): httparse also takes
                // `000` to `099` (0.9.24, a fuzz finding).
                if status < 100 {
                    return err(format!(
                        "the response from `{}` is not HTTP/1.1: its status {status:03} is not from 100 to 999",
                        url.authority()
                    ));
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
                if (100..200).contains(&status) {
                    if status == 101 {
                        return err(
                            "the server switched protocols (101), which http.send does not speak",
                        );
                    }
                    buf.drain(..n);
                    continue;
                }
                break (status, headers, buf.split_off(n));
            }
            Ok(httparse::Status::Partial) => {
                if buf.len() > max_head {
                    return Err(header_limit(url, max_head));
                }
                if fill(conn, &mut buf, io)? == 0 {
                    return err(format!(
                        "`{}` closed the connection before the response headers ended",
                        url.authority()
                    ));
                }
            }
            Err(httparse::Error::TooManyHeaders) => return Err(header_limit(url, max_head)),
            Err(e) => {
                return err(format!(
                    "the response from `{}` is not HTTP/1.1: {e}",
                    url.authority()
                ));
            }
        }
    };
    let mut body = rest;
    let no_body = method == "HEAD" || status == 204 || status == 304;
    let te = header(&headers, "transfer-encoding");
    let lengths: Vec<&str> = headers
        .iter()
        .filter(|(n, _)| n == "content-length")
        .map(|(_, v)| v.trim())
        .collect();
    if no_body {
        body.clear();
    } else if let Some(te) = te {
        if !lengths.is_empty() {
            return err(format!(
                "the response from `{}` has both `content-length` and `transfer-encoding`, which is refused (request smuggling)",
                url.authority()
            ));
        }
        if te
            .rsplit(',')
            .next()
            .is_some_and(|c| c.trim().eq_ignore_ascii_case("chunked"))
        {
            body = read_chunked(conn, body, url, max_head, max_body, io)?;
        } else {
            read_to_end(conn, &mut body, url, max_body, io)?;
        }
    } else if let Some(first) = lengths.first() {
        if lengths.iter().any(|l| l != first)
            || first.is_empty()
            || !first.bytes().all(|b| b.is_ascii_digit())
        {
            return err(format!(
                "the response from `{}` has a bad `content-length`",
                url.authority()
            ));
        }
        let n: usize = first.parse().unwrap_or(usize::MAX);
        if n > max_body {
            return Err(body_limit(url, max_body));
        }
        while body.len() < n {
            if fill(conn, &mut body, io)? == 0 {
                return err(format!(
                    "`{}` closed the connection after {} of the {n} bytes of the body",
                    url.authority(),
                    body.len()
                ));
            }
        }
        body.truncate(n);
    } else {
        read_to_end(conn, &mut body, url, max_body, io)?;
    }
    Ok(Response {
        status,
        headers,
        body,
    })
}

/// `read_response` over `raw`, as if a server sent those bytes, `step` at a time, and then
/// closed: the response, or the text of why it was refused. For the parser fuzz campaign
/// (0.9.24, tests/parser_fuzz.rs); the client calls `read_response` itself.
pub fn parse_response(
    raw: &[u8],
    step: usize,
    method: &str,
    max_head: usize,
    max_body: usize,
) -> Result<Response, String> {
    struct Wire<'a>(&'a [u8], usize);
    impl Read for Wire<'_> {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let n = b.len().min(self.1.max(1)).min(self.0.len());
            b[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }
    impl Write for Wire<'_> {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let url = stdurl::parse("http://fuzz.test/")?;
    let io = |e: std::io::Error| Failure::Err(e.to_string());
    match read_response(&mut Wire(raw, step), method, &url, max_head, max_body, &io) {
        Ok(r) => Ok(r),
        Err(Failure::Err(m)) => Err(m),
        Err(Failure::Stop { code, msg, .. }) => Err(format!("{code}: {msg}")),
    }
}

fn read_to_end(
    conn: &mut dyn Conn,
    body: &mut Vec<u8>,
    url: &Url,
    max_body: usize,
    io: &dyn Fn(std::io::Error) -> Failure,
) -> Result<(), Failure> {
    loop {
        if body.len() > max_body {
            return Err(body_limit(url, max_body));
        }
        if fill(conn, body, io)? == 0 {
            if body.len() > max_body {
                return Err(body_limit(url, max_body));
            }
            return Ok(());
        }
    }
}

/// A chunked body (RFC 9112, 7.1), its trailers read and dropped.
fn read_chunked(
    conn: &mut dyn Conn,
    mut data: Vec<u8>,
    url: &Url,
    max_head: usize,
    max_body: usize,
    io: &dyn Fn(std::io::Error) -> Failure,
) -> Result<Vec<u8>, Failure> {
    let mut body = vec![];
    let mut pos = 0;
    let closed = || {
        Failure::Err(format!(
            "`{}` closed the connection inside a chunked body",
            url.authority()
        ))
    };
    loop {
        let (used, size) = match httparse::parse_chunk_size(&data[pos..]) {
            Ok(httparse::Status::Complete(x)) => x,
            Ok(httparse::Status::Partial) => {
                if data.len() - pos > max_head {
                    return err("a chunk size line is too long");
                }
                if fill(conn, &mut data, io)? == 0 {
                    return Err(closed());
                }
                continue;
            }
            Err(_) => {
                return err(format!(
                    "the chunked body from `{}` is malformed",
                    url.authority()
                ));
            }
        };
        pos += used;
        if size == 0 {
            // Trailers, up to the empty line: at most `max_head` bytes in all, the empty line
            // included (0.9.24, a fuzz finding: only an unfinished line was limited, so endless
            // short trailer lines were read until the timeout, and the answer depended on how
            // the bytes arrived).
            let start = pos;
            loop {
                if let Some(i) = data[pos..].windows(2).position(|w| w == b"\r\n") {
                    if pos + i + 2 - start > max_head {
                        return Err(header_limit(url, max_head));
                    }
                    if i == 0 {
                        return Ok(body);
                    }
                    pos += i + 2;
                    continue;
                }
                if data.len() - start > max_head {
                    return Err(header_limit(url, max_head));
                }
                if fill(conn, &mut data, io)? == 0 {
                    return Ok(body);
                }
            }
        }
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        if size > max_body || body.len() + size > max_body {
            return Err(body_limit(url, max_body));
        }
        while data.len() - pos < size + 2 {
            if fill(conn, &mut data, io)? == 0 {
                return Err(closed());
            }
        }
        body.extend_from_slice(&data[pos..pos + size]);
        if &data[pos + size..pos + size + 2] != b"\r\n" {
            return err(format!(
                "the chunked body from `{}` is malformed",
                url.authority()
            ));
        }
        pos += size + 2;
        // Keep memory bounded: drop what has been read.
        data.drain(..pos);
        pos = 0;
    }
}

/// The first header named `name`, ignoring case.
pub fn header(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.clone())
}

/// A URL for messages, without its query (which may hold a token).
fn shown_url(u: &Url) -> String {
    format!("{}://{}{}", u.scheme, u.authority(), u.path)
}

// ---------- values ----------

use crate::interp::{Text, Value};

/// A request from the intrinsic's arguments `(method, url, headers, body, timeout_ms)`.
pub fn request_of(args: &[Value]) -> Option<Request> {
    match args {
        [
            Value::Str(m),
            Value::Str(u),
            Value::List(hs),
            Value::Bytes(b),
            Value::Int(t),
        ] => {
            let mut headers = vec![];
            for h in hs.iter() {
                match h {
                    Value::Tuple(p) => match p.as_slice() {
                        [Value::Str(n), Value::Str(v)] => {
                            headers.push((n.as_str().to_string(), v.as_str().to_string()))
                        }
                        _ => return None,
                    },
                    _ => return None,
                }
            }
            Some(Request {
                method: m.as_str().to_string(),
                url: u.as_str().to_string(),
                headers,
                body: b.to_vec(),
                timeout_ms: *t,
            })
        }
        _ => None,
    }
}

/// The requests of `send_all`'s one argument, a list of request tuples.
pub fn requests_of(args: &[Value]) -> Option<Vec<Request>> {
    match args {
        [Value::List(rs)] => rs
            .iter()
            .map(|r| match r {
                Value::Tuple(parts) => request_of(parts),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

fn str_val(s: &str) -> Value {
    Value::Str(Text::from(s.to_string()))
}

fn pairs(hs: &[(String, String)]) -> Value {
    Value::List(Arc::new(
        hs.iter()
            .map(|(n, v)| Value::Tuple(vec![str_val(n), str_val(v)]))
            .collect(),
    ))
}

/// `Ok((status, headers, body))`, or `Err(text)` when no response arrived.
pub fn response_value(r: Result<Response, String>) -> Value {
    match r {
        Ok(r) => Value::Ok(Box::new(Value::Tuple(vec![
            Value::Int(i64::from(r.status)),
            pairs(&r.headers),
            Value::Bytes(r.body.into()),
        ]))),
        Err(e) => Value::Err(Box::new(str_val(&e))),
    }
}

/// The URLs of an `http.send` or `http.send_all` call's arguments, for the grant check.
pub fn urls_of(name: &str, args: &[Value]) -> Vec<String> {
    let url = |parts: &[Value]| match parts.get(1) {
        Some(Value::Str(u)) => Some(u.as_str().to_string()),
        _ => None,
    };
    match (name, args) {
        ("__http_send", _) => url(args).into_iter().collect(),
        ("__http_send_all", [Value::List(rs)]) => rs
            .iter()
            .filter_map(|r| match r {
                Value::Tuple(p) => url(p),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

// ---------- the journal (RFC 0011, 3.4) ----------

/// A request tuple as a trace keeps it: the values of credential headers as their SHA-256,
/// and a URL with credentials (`user:pass@`) as the SHA-256 of the whole URL.
fn redact_request(parts: &[Value]) -> Vec<Value> {
    parts
        .iter()
        .enumerate()
        .map(|(i, v)| match (i, v) {
            (1, Value::Str(u)) if stdurl::has_userinfo(u.as_str()) => crate::journal::redact(v),
            (2, Value::List(hs)) => redact_headers(hs),
            _ => v.clone(),
        })
        .collect()
}

/// A list of header pairs with the values of credential headers as their SHA-256; the
/// server's requests and responses are kept so too (0.9.21).
pub fn redact_header_list(hs: &[Value]) -> Value {
    redact_headers(hs)
}

fn redact_headers(hs: &[Value]) -> Value {
    Value::List(Arc::new(
        hs.iter()
            .map(|h| match h {
                Value::Tuple(p) => match p.as_slice() {
                    [Value::Str(n), v]
                        if SECRET_HEADERS.contains(&n.as_str().to_ascii_lowercase().as_str()) =>
                    {
                        Value::Tuple(vec![p[0].clone(), crate::journal::redact(v)])
                    }
                    _ => h.clone(),
                },
                other => other.clone(),
            })
            .collect(),
    ))
}

/// The arguments of `http.send` or `http.send_all` as a trace keeps them.
pub fn journal_args(name: &str, args: &[Value]) -> Vec<Value> {
    match (name, args) {
        ("__http_send", _) => redact_request(args),
        ("__http_send_all", [Value::List(rs)]) => vec![Value::List(Arc::new(
            rs.iter()
                .map(|r| match r {
                    Value::Tuple(p) => Value::Tuple(redact_request(p)),
                    other => other.clone(),
                })
                .collect(),
        ))],
        _ => args.to_vec(),
    }
}

/// A result of `http.send` (or each of `http.send_all`) as a trace keeps it: `set-cookie`
/// values as their SHA-256.
pub fn journal_result(call: &str, result: &Value) -> Value {
    let one = |r: &Value| match r {
        Value::Ok(t) => match &**t {
            Value::Tuple(p) if p.len() == 3 => match &p[1] {
                Value::List(hs) => Value::Ok(Box::new(Value::Tuple(vec![
                    p[0].clone(),
                    redact_headers(hs),
                    p[2].clone(),
                ]))),
                _ => r.clone(),
            },
            _ => r.clone(),
        },
        _ => r.clone(),
    };
    match (call, result) {
        ("http.send", _) => one(result),
        ("http.send_all", Value::List(rs)) => Value::List(Arc::new(rs.iter().map(one).collect())),
        _ => result.clone(),
    }
}

/// The part of a call's arguments that `--fakes` matches on (RFC 0011, 3.5): the method, the
/// URL and the body, not the headers or the timeout, so a fresh token still finds its answer.
pub fn fakes_key(call: &str, args: &[Value]) -> Option<Vec<Value>> {
    let key = |p: &[Value]| -> Vec<Value> {
        [0usize, 1, 3]
            .iter()
            .filter_map(|i| p.get(*i).cloned())
            .collect()
    };
    match (call, args) {
        ("http.send", _) => Some(key(args)),
        ("http.send_all", [Value::List(rs)]) => Some(vec![Value::List(Arc::new(
            rs.iter()
                .map(|r| match r {
                    Value::Tuple(p) => Value::Tuple(key(p)),
                    other => other.clone(),
                })
                .collect(),
        ))]),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
