//! `std.tcp`, byte streams (RFC 0011, 7.4, 3.3 and 11; release 0.9.21), and what it shares
//! with the HTTP server (`stdserve.rs`): handles, and the rules for listening.
//!
//! **Handles.** A `tcp.Conn`, a `tcp.Listener` and the server of `http.serve` are opaque
//! values (`Value::Handle`): a name for a resource of the run, numbered in order of creation,
//! `{"$handle":["tcp.Conn",1]}` in a trace, so a replay hands out the same numbers. Copying one
//! copies the name; when the last copy is dropped the resource is closed. A handle read back
//! from a trace has no resource, since a replay and `--fakes` never touch the network.
//!
//! **Connecting** (`tcp.connect`, `tcp.connect_tls`) follows `http.send`'s rules exactly, with
//! the same code (`stdhttp::Client::check_grant` and `check_addresses`): in a sandboxed run the
//! host and port must be granted (R015), the name is resolved once, every address it gives must
//! be public unless a `Net:HOST:PORT` grant names that address (or `localhost`) and port (R703),
//! and the connection goes to the addresses that were checked. TLS is rustls with the
//! webpki-roots store, always verified.
//!
//! **Listening** (`tcp.listen`, `http.serve`) needs its own grant, `Net.listen:PORT` (loopback
//! only) or `Net.listen:ADDR:PORT` (RFC 0011, 3.3): the bare `Net` grant and `Net:HOST` grants
//! are for connecting only. An address with no host (`"8080"`, `":8080"`) means 127.0.0.1.
//! **Any address that is not loopback** (`0.0.0.0`, `[::]`, a LAN address) needs a
//! `Net.listen:ADDR:PORT` grant that names it, even in a run with no `--allow` at all; else
//! R711. A host name other than `localhost` is an `Err`: a listener binds an address, never a
//! name that DNS could change.
//!
//! **Limits.** Every read, write, accept and connect has a timeout (30 s by default); one read
//! gives at most `max` bytes, at most 16 MiB; one write sends at most 64 MiB; a run holds at
//! most 1,024 open handles.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::interp::{Text, Value};
use crate::sandbox::Grants;
use crate::stdhttp::{Client, Failure};

/// The timeout of a read, write, accept or connect that names none, in milliseconds.
pub const DEFAULT_TIMEOUT_MS: i64 = 30_000;
/// The longest timeout a call may ask for: one hour.
pub const MAX_TIMEOUT_MS: i64 = 3_600_000;
/// The most bytes one `tcp.read` gives.
pub const MAX_READ: i64 = 16 << 20;
/// The most bytes one `tcp.write` sends.
pub const MAX_WRITE: usize = 64 << 20;
/// The most handles a run holds open at once.
pub const MAX_OPEN: usize = 1024;

static OPEN: AtomicUsize = AtomicUsize::new(0);

// ---------- handles ----------

/// What a handle names.
pub enum Resource {
    Conn(Box<Conn>),
    Listener(TcpListener),
    Server(Box<crate::stdserve::Server>),
}

/// A byte stream: plain TCP, or TLS over TCP.
pub enum Conn {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

impl Conn {
    fn tcp(&self) -> &TcpStream {
        match self {
            Conn::Plain(s) => s,
            Conn::Tls(t) => &t.sock,
        }
    }

    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Conn::Plain(s) => s.read(buf),
            Conn::Tls(t) => t.read(buf),
        }
    }

    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Conn::Plain(s) => s.write(buf),
            Conn::Tls(t) => t.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Conn::Plain(s) => s.flush(),
            Conn::Tls(t) => t.flush(),
        }
    }

    fn close(&mut self) {
        if let Conn::Tls(t) = self {
            t.conn.send_close_notify();
            let _ = t.flush();
        }
        let _ = self.tcp().shutdown(std::net::Shutdown::Both);
    }
}

/// An opaque value of the standard library that names a resource of the run (RFC 0011, 7.4).
pub struct Handle {
    /// `tcp.Conn`, `tcp.Listener` or `http.Server`.
    pub kind: &'static str,
    /// The number of the handle in this run, from 1, in order of creation.
    pub id: i64,
    res: Mutex<Option<Resource>>,
    live: bool,
}

impl std::fmt::Debug for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<{} {}>", self.kind, self.id)
    }
}

/// Two handles are equal when they have the same kind and number, as in a trace.
impl PartialEq for Handle {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.id == other.id
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if let Ok(mut r) = self.res.lock()
            && let Some(Resource::Conn(c)) = r.as_mut()
        {
            c.close();
        }
        if self.live {
            OPEN.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// The kinds of handle, as traces name them.
pub const KINDS: &[&str] = &["tcp.Conn", "tcp.Listener", "http.Server"];

impl Handle {
    /// A handle read back from a trace: a name with no resource.
    pub fn recorded(kind: &str, id: i64) -> Option<Handle> {
        let kind = KINDS.iter().find(|k| **k == kind)?;
        Some(Handle {
            kind,
            id,
            res: Mutex::new(None),
            live: false,
        })
    }

    /// A handle of a live resource, or `Err` when the run holds too many.
    pub fn live(kind: &'static str, id: i64, res: Resource) -> Result<Handle, String> {
        if OPEN.fetch_add(1, Ordering::Relaxed) >= MAX_OPEN {
            OPEN.fetch_sub(1, Ordering::Relaxed);
            return Err(format!(
                "this run already holds {MAX_OPEN} open connections, listeners and servers, the most it may; close some first"
            ));
        }
        Ok(Handle {
            kind,
            id,
            res: Mutex::new(Some(res)),
            live: true,
        })
    }

    /// Runs `f` on the resource, or gives `Err` if it was closed (or was read from a trace).
    pub fn with<T>(&self, f: impl FnOnce(&mut Resource) -> Result<T, String>) -> Result<T, String> {
        let mut guard = self
            .res
            .lock()
            .map_err(|_| format!("the {} is unusable", self.kind))?;
        match guard.as_mut() {
            Some(r) => f(r),
            None => Err(format!("the {} {} is closed", self.kind, self.id)),
        }
    }

    /// Closes the resource; a second close does nothing.
    pub fn close(&self) {
        if let Ok(mut r) = self.res.lock() {
            if let Some(Resource::Conn(c)) = r.as_mut() {
                c.close();
            }
            *r = None;
        }
    }
}

// ---------- listening ----------

/// A listen address or the scope of a `Net.listen:` grant: `PORT`, `:PORT`, `localhost:PORT`,
/// `IPV4:PORT` or `[IPV6]:PORT`. The address is None for "loopback" (no host, or
/// `localhost`). The port may be 0, for one the system chooses.
pub fn listen_scope(s: &str) -> Result<(Option<IpAddr>, u16), String> {
    let s = s.trim();
    let (host, port) = if let Some(rest) = s.strip_prefix('[') {
        match rest.split_once("]:") {
            Some((h, p)) => (Some(h.to_string()), p),
            None => return Err(format!("`{s}` is not `[IPV6]:PORT`")),
        }
    } else {
        match s.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') => (Some(h.to_string()), p),
            Some(_) => {
                return Err(format!(
                    "`{s}` has an IPv6 address without brackets: write `[ADDRESS]:PORT`"
                ));
            }
            None => (None, s),
        }
    };
    let port = match port.parse::<u16>() {
        Ok(n) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => n,
        _ => return Err(format!("the port `{port}` is not a number from 0 to 65535")),
    };
    let ip = match host.as_deref() {
        None | Some("") => None,
        Some(h) if h.eq_ignore_ascii_case("localhost") => None,
        Some(h) => match h.parse::<IpAddr>() {
            Ok(ip) if s.starts_with('[') == ip.is_ipv6() => Some(ip),
            _ => {
                return Err(format!(
                    "`{h}` is not an IP address or `localhost`: a server listens on an address, never on a name"
                ));
            }
        },
    };
    Ok((ip, port))
}

/// The address to bind for a listen address: loopback (127.0.0.1) unless it names one.
pub fn listen_addr(s: &str) -> Result<SocketAddr, String> {
    let (ip, port) = listen_scope(s)?;
    Ok(SocketAddr::new(
        ip.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        port,
    ))
}

fn shown(a: SocketAddr) -> String {
    match a.ip() {
        IpAddr::V6(v) => format!("[{}]:{}", crate::stdurl::ipv6_text(&v), a.port()),
        IpAddr::V4(v) => format!("{v}:{}", a.port()),
    }
}

/// The checks before listening (RFC 0011, 3.3 and 7.3; 0.9.21): the address must be loopback
/// or named by a `Net.listen:ADDR:PORT` grant (R711, with or without `--allow`), and in a
/// sandboxed run a `Net.listen:` grant must cover it (R015). The address to bind, or
/// `Failure::Err` for one that cannot be read. `call` names the function in messages.
pub fn check_listen(
    call: &str,
    addr: &str,
    grants: Option<&Grants>,
) -> Result<SocketAddr, Failure> {
    let a = listen_addr(addr).map_err(|e| Failure::Err(format!("{call}: {e}")))?;
    let at = shown(a);
    if !a.ip().is_loopback() && !grants.is_some_and(|g| g.names_listen(a)) {
        return Err(Failure::Stop {
            code: "R711",
            msg: format!(
                "`{call}` refused to listen on `{at}`: it is not a loopback address, and no `Net.listen:` grant names it"
            ),
            note: Some(if a.ip().is_unspecified() {
                "this address listens on every interface of the machine, so anyone who can reach it can talk to this program".into()
            } else {
                "a server is reachable from outside this machine only when a grant says so".into()
            }),
            fix: format!(
                "listen on `127.0.0.1:{}` behind a proxy, or grant exactly this address with `--allow Net.listen:{at}`",
                a.port()
            ),
        });
    }
    if let Some(g) = grants
        && !g.allows_listen(a)
    {
        return Err(Failure::Stop {
            code: "R015",
            msg: if g.listen_grants_shown().is_empty() {
                format!(
                    "`{call}` was denied: this run does not grant listening (`Net.listen:`), and `Net` grants are for connecting only"
                )
            } else {
                format!(
                    "`{call}` was denied: `{at}` is not one of the granted listen addresses `{}`",
                    g.listen_grants_shown()
                )
            },
            note: None,
            fix: if a.ip().is_loopback() {
                format!("grant it with `--allow Net.listen:{}`", a.port())
            } else {
                format!("grant it with `--allow Net.listen:{at}`")
            },
        });
    }
    Ok(a)
}

/// Binds a listener on a checked address.
pub fn bind(a: SocketAddr) -> Result<TcpListener, String> {
    TcpListener::bind(a).map_err(|e| format!("cannot listen on `{}`: {e}", shown(a)))
}

/// A socket address as messages show it: `127.0.0.1:8080`, `[::1]:8080`.
pub fn local_text_of(a: SocketAddr) -> String {
    shown(a)
}

/// The address a listener is bound to, as `127.0.0.1:41234` (the port the system chose when
/// asked for 0).
pub fn local_text(l: &TcpListener) -> String {
    l.local_addr().map(shown).unwrap_or_default()
}

// ---------- values ----------

fn str_val(s: &str) -> Value {
    Value::Str(Text::from(s.to_string()))
}

fn ok(v: Value) -> Value {
    Value::Ok(Box::new(v))
}

fn err_val(e: impl Into<String>) -> Value {
    Value::Err(Box::new(str_val(&e.into())))
}

fn timeout(ms: i64) -> Result<Duration, String> {
    if !(1..=MAX_TIMEOUT_MS).contains(&ms) {
        return Err(format!(
            "the timeout is {ms} ms, and it must be from 1 ms to {MAX_TIMEOUT_MS} ms (an hour)"
        ));
    }
    Ok(Duration::from_millis(ms as u64))
}

fn io_text(e: &std::io::Error, ms: i64) -> String {
    if matches!(
        e.kind(),
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
    ) {
        format!("timed out after {ms} ms")
    } else {
        e.to_string()
    }
}

/// The TLS configuration of `tcp.connect_tls`: the client's, without its `http/1.1` ALPN.
fn tls_config() -> Arc<rustls::ClientConfig> {
    static CFG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    CFG.get_or_init(|| {
        let mut c = (*crate::stdhttp::default_tls()).clone();
        c.alpn_protocols.clear();
        Arc::new(c)
    })
    .clone()
}

/// The host as grants name it: an IPv6 address in brackets, a name lowercased as `std.url`
/// does; and the IP address, if the host is one.
fn grant_host(host: &str) -> Result<(String, Option<IpAddr>), String> {
    let bare = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    if let Ok(ip) = bare.parse::<IpAddr>() {
        return Ok((
            match ip {
                IpAddr::V6(v) => format!("[{}]", crate::stdurl::ipv6_text(&v)),
                IpAddr::V4(v) => v.to_string(),
            },
            Some(ip),
        ));
    }
    let h =
        crate::stdurl::parse_host(host).map_err(|e| e.trim_start_matches("url: ").to_string())?;
    Ok((h, None))
}

/// The host and port of a `tcp.connect` call, for the sandbox's check before the call.
pub fn connect_target(args: &[Value]) -> Option<(String, u16)> {
    match args {
        [Value::Str(h), Value::Int(p), ..] => {
            let port = u16::try_from(*p).ok()?;
            Some((grant_host(h.as_str()).ok()?.0, port))
        }
        _ => None,
    }
}

/// `tcp.connect(host, port, tls, timeout_ms)`: a checked connection (see the module's
/// comment). A refusal of the sandbox or of the SSRF rule is a `Failure::Stop`.
pub fn connect(
    host: &str,
    port: i64,
    tls: bool,
    ms: i64,
    grants: Option<&Grants>,
) -> Result<Conn, Failure> {
    let call = if tls {
        "tcp.connect_tls"
    } else {
        "tcp.connect"
    };
    let t = timeout(ms).map_err(|e| Failure::Err(format!("{call}: {e}")))?;
    let port = match u16::try_from(port) {
        Ok(p) if p > 0 => p,
        _ => {
            return Err(Failure::Err(format!(
                "{call}: the port {port} is not a number from 1 to 65535"
            )));
        }
    };
    let (gh, literal) = grant_host(host).map_err(|e| Failure::Err(format!("{call}: {e}")))?;
    let deadline = Instant::now() + t;
    let client = Client::system(grants);
    client.check_grant(call, &gh, port)?;
    let addrs = client.check_addresses(call, &gh, literal, port, deadline, ms)?;
    let mut last = String::from("no address");
    let mut sock = None;
    for a in addrs {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match TcpStream::connect_timeout(&a, left) {
            Ok(s) => {
                sock = Some(s);
                break;
            }
            Err(e) => last = io_text(&e, ms),
        }
    }
    let Some(sock) = sock else {
        if Instant::now() >= deadline {
            return Err(Failure::Err(format!("timed out after {ms} ms")));
        }
        return Err(Failure::Err(format!(
            "cannot connect to `{gh}:{port}`: {last}"
        )));
    };
    let _ = sock.set_nodelay(true);
    if !tls {
        return Ok(Conn::Plain(sock));
    }
    let bare = gh
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(&gh)
        .to_string();
    let name = rustls::pki_types::ServerName::try_from(bare)
        .map_err(|e| Failure::Err(format!("`{gh}` is not a TLS server name: {e}")))?;
    let mut c = rustls::ClientConnection::new(tls_config(), name)
        .map_err(|e| Failure::Err(format!("TLS: {e}")))?;
    let mut sock = sock;
    while c.is_handshaking() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Failure::Err(format!("timed out after {ms} ms")));
        }
        let _ = sock.set_read_timeout(Some(left));
        let _ = sock.set_write_timeout(Some(left));
        if let Err(e) = c.complete_io(&mut sock) {
            return Err(Failure::Err(format!("TLS: {}", io_text(&e, ms))));
        }
    }
    Ok(Conn::Tls(Box::new(rustls::StreamOwned::new(c, sock))))
}

/// `tcp.read(c, max, timeout_ms)`: at most `max` bytes, empty when the peer closed.
pub fn read(h: &Handle, max: i64, ms: i64) -> Value {
    if !(1..=MAX_READ).contains(&max) {
        return err_val(format!(
            "tcp.read: `max` is {max}, and it must be from 1 to {MAX_READ} (16 MiB)"
        ));
    }
    let t = match timeout(ms) {
        Ok(t) => t,
        Err(e) => return err_val(format!("tcp.read: {e}")),
    };
    let r = h.with(|r| match r {
        Resource::Conn(c) => {
            c.tcp()
                .set_read_timeout(Some(t))
                .map_err(|e| e.to_string())?;
            let mut buf = vec![0u8; max as usize];
            loop {
                match c.read(&mut buf) {
                    Ok(n) => {
                        buf.truncate(n);
                        return Ok(buf);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(io_text(&e, ms)),
                }
            }
        }
        _ => Err("tcp.read needs a connection".into()),
    });
    match r {
        Ok(b) => ok(Value::Bytes(b.into())),
        Err(e) => err_val(e),
    }
}

/// `tcp.write(c, data, timeout_ms)`: all of `data`, within the timeout.
pub fn write(h: &Handle, data: &[u8], ms: i64) -> Value {
    if data.len() > MAX_WRITE {
        return err_val(format!(
            "tcp.write: {} bytes is more than the {} MiB one write sends",
            data.len(),
            MAX_WRITE >> 20
        ));
    }
    let t = match timeout(ms) {
        Ok(t) => t,
        Err(e) => return err_val(format!("tcp.write: {e}")),
    };
    let deadline = Instant::now() + t;
    let r = h.with(|r| match r {
        Resource::Conn(c) => {
            let mut rest = data;
            while !rest.is_empty() {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(format!("timed out after {ms} ms"));
                }
                c.tcp()
                    .set_write_timeout(Some(left))
                    .map_err(|e| e.to_string())?;
                match c.write(rest) {
                    Ok(0) => return Err("the peer closed the connection".into()),
                    Ok(n) => rest = &rest[n..],
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(e) => return Err(io_text(&e, ms)),
                }
            }
            c.flush().map_err(|e| io_text(&e, ms))
        }
        _ => Err("tcp.write needs a connection".into()),
    });
    match r {
        Ok(()) => ok(Value::Unit),
        Err(e) => err_val(e),
    }
}

/// `tcp.accept(l, timeout_ms)`: the next connection, within the timeout.
pub fn accept(h: &Handle, ms: i64) -> Result<Conn, String> {
    let t = timeout(ms).map_err(|e| format!("tcp.accept: {e}"))?;
    let deadline = Instant::now() + t;
    h.with(|r| match r {
        Resource::Listener(l) => {
            l.set_nonblocking(true).map_err(|e| e.to_string())?;
            loop {
                match l.accept() {
                    Ok((s, _)) => {
                        s.set_nonblocking(false).map_err(|e| e.to_string())?;
                        let _ = s.set_nodelay(true);
                        return Ok(Conn::Plain(s));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        if Instant::now() >= deadline {
                            return Err(format!("timed out after {ms} ms"));
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(e) => return Err(e.to_string()),
                }
            }
        }
        _ => Err("tcp.accept needs a listener".into()),
    })
}

/// `tcp.local_addr(l)`: the address a listener is bound to.
pub fn local_addr(h: &Handle) -> Value {
    match h.with(|r| match r {
        Resource::Listener(l) => Ok(local_text(l)),
        Resource::Server(s) => Ok(shown(s.local)),
        Resource::Conn(c) => c.tcp().local_addr().map(shown).map_err(|e| e.to_string()),
    }) {
        Ok(s) => str_val(&s),
        Err(_) => str_val(""),
    }
}

/// `Ok(handle)` or `Err(text)`.
pub fn handle_result(r: Result<Handle, String>) -> Value {
    match r {
        Ok(h) => ok(Value::Handle(Arc::new(h))),
        Err(e) => err_val(e),
    }
}

/// The handle an intrinsic was given.
pub fn handle_arg(args: &[Value]) -> Option<&Arc<Handle>> {
    match args.first() {
        Some(Value::Handle(h)) => Some(h),
        _ => None,
    }
}

/// The part of a `tcp` or server call's arguments that `--fakes` matches on (RFC 0011, 3.5 and
/// Appendix A): a connection by its host, port and TLS; a listener by its address; every other
/// call by its handle, so the reads of a connection are answered in order.
pub fn fakes_key(call: &str, args: &[Value]) -> Option<Vec<Value>> {
    match call {
        "tcp.connect" => Some(args.iter().take(3).cloned().collect()),
        "tcp.listen" | "http.listen" => Some(args.iter().take(1).cloned().collect()),
        "tcp.read" | "tcp.write" | "tcp.close" | "tcp.accept" | "tcp.local_addr" | "http.next" => {
            Some(args.iter().take(1).cloned().collect())
        }
        // A response is answered by its server and exchange; replay compares it.
        "http.reply" => Some(args.iter().take(2).cloned().collect()),
        _ => None,
    }
}

/// What `--fakes` answers for a call whose recorded answers ran out, instead of repeating the
/// last one, for the calls that a loop makes until they end: no more requests, the peer
/// closed, no more connections.
pub fn fakes_end(call: &str) -> Option<Value> {
    match call {
        "http.next" => Some(ok(Value::None)),
        "tcp.read" => Some(ok(Value::Bytes(Vec::new().into()))),
        "tcp.accept" => Some(err_val("the fakes have no more connections")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listen_addresses_default_to_loopback_and_never_take_names() {
        assert_eq!(listen_scope("8080"), Ok((None, 8080)));
        assert_eq!(listen_scope(":0"), Ok((None, 0)));
        assert_eq!(listen_scope("localhost:80"), Ok((None, 80)));
        assert_eq!(
            listen_scope("0.0.0.0:80"),
            Ok((Some("0.0.0.0".parse().unwrap()), 80))
        );
        assert_eq!(
            listen_scope("[::1]:80"),
            Ok((Some("::1".parse().unwrap()), 80))
        );
        assert!(listen_scope("example.com:80").is_err());
        assert!(listen_scope("::1:80").is_err());
        assert!(listen_scope("[127.0.0.1]:80").is_err());
        assert!(listen_scope("127.0.0.1:99999").is_err());
        assert!(listen_scope("127.0.0.1:").is_err());
        assert_eq!(
            listen_addr("8080").unwrap(),
            "127.0.0.1:8080".parse::<SocketAddr>().unwrap()
        );
    }

    #[test]
    fn listening_off_loopback_needs_a_grant_that_names_the_address() {
        let r = check_listen("tcp.listen", "0.0.0.0:0", None);
        assert!(
            matches!(r, Err(Failure::Stop { code: "R711", .. })),
            "{r:?}"
        );
        let g = Grants::parse(["Net.listen:0"]).unwrap();
        let r = check_listen("tcp.listen", "0.0.0.0:0", Some(&g));
        assert!(
            matches!(r, Err(Failure::Stop { code: "R711", .. })),
            "{r:?}"
        );
        let g = Grants::parse(["Net.listen:0.0.0.0:0"]).unwrap();
        assert!(check_listen("tcp.listen", "0.0.0.0:0", Some(&g)).is_ok());
        // Loopback needs no grant outside a sandbox, and a listen grant inside one.
        assert!(check_listen("tcp.listen", "127.0.0.1:0", None).is_ok());
        let g = Grants::parse(["Net"]).unwrap();
        let r = check_listen("tcp.listen", "127.0.0.1:0", Some(&g));
        assert!(
            matches!(r, Err(Failure::Stop { code: "R015", .. })),
            "{r:?}"
        );
        let g = Grants::parse(["Net.listen:0"]).unwrap();
        assert!(check_listen("tcp.listen", ":0", Some(&g)).is_ok());
        assert!(check_listen("tcp.listen", "[::1]:0", Some(&g)).is_ok());
        let r = check_listen("tcp.listen", "127.0.0.1:8080", Some(&g));
        assert!(
            matches!(r, Err(Failure::Stop { code: "R015", .. })),
            "{r:?}"
        );
    }
}
