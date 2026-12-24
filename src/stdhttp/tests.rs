//! The client against servers in this process: a TLS server whose certificate is made here,
//! at test time, with the vendored `ring` (an ECDSA P-256 key and a self-signed X.509
//! certificate written in DER by hand), plain HTTP servers on loopback, and a fake resolver
//! and connector for DNS rebinding. Nothing here reaches the network.

use super::*;
use std::net::TcpListener;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

// ---------- a self-signed certificate, in DER ----------

fn der(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut v = vec![tag];
    let n = content.len();
    if n < 128 {
        v.push(n as u8);
    } else if n < 256 {
        v.extend([0x81, n as u8]);
    } else {
        v.extend([0x82, (n >> 8) as u8, n as u8]);
    }
    v.extend_from_slice(content);
    v
}

fn seq(parts: &[Vec<u8>]) -> Vec<u8> {
    der(0x30, &parts.concat())
}

const ECDSA_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const EC_PUBLIC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const P256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
const COMMON_NAME: &[u8] = &[0x55, 0x04, 0x03];
const SUBJECT_ALT_NAME: &[u8] = &[0x55, 0x1d, 0x11];
const EXT_KEY_USAGE: &[u8] = &[0x55, 0x1d, 0x25];
const SERVER_AUTH: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];

/// A key and a self-signed certificate for `localhost` and 127.0.0.1: (cert DER, PKCS#8).
fn self_signed() -> (Vec<u8>, Vec<u8>) {
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
    let key =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).unwrap();
    let name = seq(&[der(
        0x31,
        &seq(&[der(0x06, COMMON_NAME), der(0x0c, b"drics test")]),
    )]);
    let alg = seq(&[der(0x06, ECDSA_SHA256)]);
    let mut point = vec![0u8];
    point.extend_from_slice(key.public_key().as_ref());
    let spki = seq(&[
        seq(&[der(0x06, EC_PUBLIC_KEY), der(0x06, P256)]),
        der(0x03, &point),
    ]);
    let san = seq(&[der(0x82, b"localhost"), der(0x87, &[127, 0, 0, 1])]);
    let exts = der(
        0xa3,
        &seq(&[
            seq(&[der(0x06, SUBJECT_ALT_NAME), der(0x04, &san)]),
            seq(&[
                der(0x06, EXT_KEY_USAGE),
                der(0x04, &seq(&[der(0x06, SERVER_AUTH)])),
            ]),
        ]),
    );
    let tbs = seq(&[
        der(0xa0, &der(0x02, &[2])),
        der(0x02, &[0x01, 0x23, 0x45]),
        alg.clone(),
        name.clone(),
        seq(&[der(0x17, b"250101000000Z"), der(0x17, b"491231235959Z")]),
        name,
        spki,
        exts,
    ]);
    let sig = key.sign(&rng, &tbs).unwrap();
    let mut bits = vec![0u8];
    bits.extend_from_slice(sig.as_ref());
    let cert = seq(&[tbs, alg, der(0x03, &bits)]);
    (cert, pkcs8.as_ref().to_vec())
}

// ---------- servers ----------

/// Reads a request head (and a body of `content-length` bytes) from `s`.
fn read_request(s: &mut impl Read) -> String {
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
                return String::from_utf8_lossy(&buf).into_owned();
            }
        }
        match s.read(&mut b) {
            Ok(0) | Err(_) => return String::from_utf8_lossy(&buf).into_owned(),
            Ok(n) => buf.extend_from_slice(&b[..n]),
        }
    }
}

type Handler = Arc<dyn Fn(usize, &str) -> Vec<u8> + Send + Sync>;

/// A plain HTTP server on 127.0.0.1 that answers `n` connections with `handler(k, request)`.
/// The requests it received, in order, are in the returned list.
fn http_server(n: usize, handler: Handler) -> (u16, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        for k in 0..n {
            let Ok((mut s, _)) = l.accept() else {
                return;
            };
            let req = read_request(&mut s);
            log.lock().unwrap().push(req.clone());
            let _ = s.write_all(&handler(k, &req));
        }
    });
    (port, seen)
}

/// A TLS server on 127.0.0.1 with a fresh self-signed certificate: its port, and a client
/// configuration that trusts only that certificate.
fn tls_server(n: usize, handler: Handler) -> (u16, Arc<rustls::ClientConfig>) {
    let (cert, key) = self_signed();
    let provider = crate::stdtls::provider();
    let cfg = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![rustls::pki_types::CertificateDer::from(cert.clone())],
            rustls::pki_types::PrivateKeyDer::Pkcs8(key.into()),
        )
        .unwrap();
    let cfg = Arc::new(cfg);
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for k in 0..n {
            let Ok((s, _)) = l.accept() else {
                return;
            };
            let conn = rustls::ServerConnection::new(cfg.clone()).unwrap();
            let mut tls = rustls::StreamOwned::new(conn, s);
            let req = read_request(&mut tls);
            if req.is_empty() {
                continue;
            }
            let _ = tls.write_all(&handler(k, &req));
            tls.conn.send_close_notify();
            let _ = tls.flush();
        }
    });
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(rustls::pki_types::CertificateDer::from(cert))
        .unwrap();
    (port, tls_with_roots(roots))
}

fn ok_text(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn redirect(to: &str) -> Vec<u8> {
    format!("HTTP/1.1 302 Found\r\nlocation: {to}\r\ncontent-length: 0\r\n\r\n").into_bytes()
}

fn get(url: &str) -> Request {
    Request {
        method: "GET".into(),
        url: url.into(),
        headers: vec![],
        body: vec![],
        timeout_ms: 5000,
    }
}

fn grants(spec: &str) -> Grants {
    Grants::parse([spec]).unwrap()
}

fn client<'a>(g: Option<&'a Grants>) -> Client<'a> {
    Client::system(g)
}

fn code(r: Result<Response, Failure>) -> String {
    match r {
        Ok(r) => format!("{}", r.status),
        Err(Failure::Err(e)) => format!("Err {e}"),
        Err(Failure::Stop { code, msg, .. }) => format!("{code} {msg}"),
    }
}

// ---------- SSRF ----------

#[test]
fn every_kind_of_internal_address_is_refused() {
    let refused = [
        "0.0.0.0",
        "0.1.2.3",
        "127.0.0.1",
        "127.255.255.254",
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.1",
        "100.64.0.1",
        "169.254.0.1",
        "169.254.169.254",
        "224.0.0.1",
        "239.255.255.250",
        "240.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
        "::ffff:10.1.2.3",
        "::127.0.0.1",
        "::8.8.8.8",
        "64:ff9b::a9fe:a9fe",
        "64:ff9b:1::1",
        "2002:7f00:1::1",
        "2002:a9fe:a9fe::",
        "2001:0:4136:e378::1",
        "fc00::1",
        "fd12:3456::1",
        "fe80::1",
        "febf::1",
        "fec0::1",
        "ff02::1",
        "100::1",
    ];
    for a in refused {
        let ip: IpAddr = a.parse().unwrap();
        assert!(forbidden(ip).is_some(), "{a} should be refused");
    }
    assert_eq!(
        forbidden("169.254.169.254".parse().unwrap()),
        Some("a link-local address: the cloud metadata service")
    );
    for a in [
        "8.8.8.8",
        "1.1.1.1",
        "93.184.216.34",
        "172.32.0.1",
        "192.169.0.1",
        "100.128.0.1",
        "2606:4700::1111",
        "::ffff:8.8.8.8",
        "64:ff9b::808:808",
        "2002:808:808::1",
    ] {
        assert_eq!(forbidden(a.parse().unwrap()), None, "{a} is public");
    }
}

#[test]
fn literal_internal_hosts_are_refused_before_any_connection() {
    let all = grants("Net");
    for url in [
        "https://127.0.0.1/",
        "https://localhost:9/",
        "https://0x7f.1/",
        "https://2130706433/",
        "https://10.0.0.1/",
        "https://169.254.169.254/latest/meta-data/",
        "https://[::1]/",
        "https://[::ffff:127.0.0.1]/",
        "https://[::ffff:a9fe:a9fe]/",
        "https://[fd00::1]/",
        "https://[fe80::1]/",
        "https://224.0.0.1/",
        "https://0.0.0.0/",
    ] {
        for g in [None, Some(&all)] {
            let c = Client {
                resolver: &Counting::new(vec!["127.0.0.1"]),
                connector: &Refuse,
                ..client(g)
            };
            let r = code(c.send(&get(url)));
            assert!(r.starts_with("R703 "), "{url}: {r}");
        }
    }
}

// 0.9.24 security review: every spelling of an internal IPv4 address that a URL host can
// take (decimal, octal, hex, short forms, a trailing dot), the IPv6 forms that carry one, and
// an IPv6 zone. G4: `::ffff:0:a.b.c.d` (IPv4-translated, SIIT) was not judged by its IPv4 part.
#[test]
fn every_spelling_of_an_internal_address_is_refused() {
    for a in [
        "::ffff:0:127.0.0.1",
        "::ffff:0:a9fe:a9fe",
        "::ffff:0:10.0.0.1",
    ] {
        assert!(
            forbidden(a.parse().unwrap()).is_some(),
            "{a} should be refused"
        );
    }
    assert_eq!(forbidden("::ffff:0:8.8.8.8".parse().unwrap()), None);
    let all = grants("Net");
    for url in [
        "https://017700000001/",
        "https://0177.0.0.1/",
        "https://127.1/",
        "https://127.0.1/",
        "https://0x7f000001/",
        "https://0X7F.0.0.1/",
        "https://127.0.0.1./",
        "https://%31%32%37.0.0.1/",
        "https://2852039166/",
        "https://0xa9.0xfe.0xa9.0xfe/",
        "https://0/",
        "https://[::ffff:0:127.0.0.1]/",
        "https://[0:0:0:0:0:ffff:7f00:1]/",
        "https://[::127.0.0.1]/",
        "https://[2002:a9fe:a9fe::1]/",
        "https://[64:ff9b::169.254.169.254]/",
        "https://[fe80::1]:443/",
    ] {
        let c = Client {
            resolver: &Counting::new(vec!["93.184.216.34"]),
            connector: &Refuse,
            ..client(Some(&all))
        };
        let r = code(c.send(&get(url)));
        assert!(r.starts_with("R703 "), "{url}: {r}");
    }
    // A zone is not part of a URL's host: refused as a URL, never connected to.
    for url in ["https://[fe80::1%25eth0]/", "https://[fe80::1%eth0]/"] {
        let r = code(client(Some(&all)).send(&get(url)));
        assert!(r.starts_with("Err "), "{url}: {r}");
    }
    // A name that ends in a dot is a different name: a grant of `localhost` does not exempt
    // `localhost.` from the loopback rule.
    let g = grants("Net:localhost:8080");
    let c = Client {
        resolver: &Counting::new(vec!["127.0.0.1"]),
        connector: &Refuse,
        ..client(Some(&g))
    };
    let r = code(c.send(&get("http://localhost.:8080/")));
    assert!(r.starts_with("R015 ") || r.starts_with("R703 "), "{r}");
}

/// A resolver that answers from a list of answers, one per call, and counts its calls.
struct Counting {
    answers: Vec<Vec<IpAddr>>,
    calls: AtomicUsize,
}

impl Counting {
    fn new(first: Vec<&str>) -> Self {
        Self::seq(vec![first])
    }
    fn seq(answers: Vec<Vec<&str>>) -> Self {
        Counting {
            answers: answers
                .into_iter()
                .map(|a| a.into_iter().map(|s| s.parse().unwrap()).collect())
                .collect(),
            calls: AtomicUsize::new(0),
        }
    }
}

impl Resolve for Counting {
    fn resolve(&self, _: &str, _: u16, _: Duration) -> Result<Vec<IpAddr>, String> {
        let k = self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.answers[k.min(self.answers.len() - 1)].clone())
    }
}

/// A connector that must never be reached.
struct Refuse;

impl Connect for Refuse {
    fn connect(&self, addr: SocketAddr, _: Duration) -> Result<Box<dyn Socket>, String> {
        panic!("connected to {addr}, which the checks should have refused");
    }
}

/// An in-memory connection that answers with fixed bytes.
struct Canned {
    input: std::io::Cursor<Vec<u8>>,
}

impl Read for Canned {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.input.read(buf)
    }
}

impl Write for Canned {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Socket for Canned {
    fn set_timeout(&self, _: Duration) -> std::io::Result<()> {
        Ok(())
    }
}

/// A connector that records where it connects and answers each connection with `reply`.
struct Recording {
    reply: Vec<u8>,
    to: Mutex<Vec<SocketAddr>>,
}

impl Connect for Recording {
    fn connect(&self, addr: SocketAddr, _: Duration) -> Result<Box<dyn Socket>, String> {
        self.to.lock().unwrap().push(addr);
        Ok(Box::new(Canned {
            input: std::io::Cursor::new(self.reply.clone()),
        }))
    }
}

fn recording(reply: Vec<u8>) -> Recording {
    Recording {
        reply,
        to: Mutex::new(vec![]),
    }
}

#[test]
fn dns_rebinding_cannot_swap_the_checked_address() {
    // The name resolves to a public address once, then to loopback: the client resolves once
    // per hop and connects to exactly the address it checked.
    let g = grants("Net:api.example.com:80");
    let dns = Counting::seq(vec![vec!["93.184.216.34"], vec!["127.0.0.1"]]);
    let net = recording(ok_text("hello"));
    let c = Client {
        resolver: &dns,
        connector: &net,
        ..client(Some(&g))
    };
    let r = c.send(&get("http://api.example.com/")).unwrap();
    assert_eq!(r.body, b"hello");
    assert_eq!(dns.calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        *net.to.lock().unwrap(),
        vec!["93.184.216.34:80".parse::<SocketAddr>().unwrap()]
    );
    // An answer with a public and a private address is refused as a whole.
    let dns = Counting::new(vec!["93.184.216.34", "10.0.0.7"]);
    let c = Client {
        resolver: &dns,
        connector: &Refuse,
        ..client(Some(&g))
    };
    let r = code(c.send(&get("http://api.example.com/")));
    assert!(
        r.starts_with("R703 `http.send` refused to connect to `api.example.com:80`: `api.example.com` resolves to `10.0.0.7`, a private address"),
        "{r}"
    );
    // A name that resolves to the metadata service, through a granted host.
    let dns = Counting::new(vec!["169.254.169.254"]);
    let c = Client {
        resolver: &dns,
        connector: &Refuse,
        ..client(None)
    };
    let r = code(c.send(&get("https://metadata.example.com/")));
    assert!(r.contains("the cloud metadata service"), "{r}");
}

#[test]
fn a_denied_call_never_resolves_a_name() {
    let g = grants("Net:api.example.com:443");
    let dns = Counting::new(vec!["93.184.216.34"]);
    let c = Client {
        resolver: &dns,
        connector: &Refuse,
        ..client(Some(&g))
    };
    for url in [
        "https://evil.example.org/",
        "https://api.example.com:8443/",
        "https://example.com/",
    ] {
        let r = code(c.send(&get(url)));
        assert!(
            r.starts_with("R015 `http.send` was denied: `"),
            "{url}: {r}"
        );
    }
    assert_eq!(dns.calls.load(Ordering::SeqCst), 0);
    // Subdomains of a granted name are granted.
    let net = recording(ok_text("x"));
    let c = Client {
        resolver: &dns,
        connector: &net,
        ..client(Some(&g))
    };
    // (The canned reply is not TLS, so the handshake fails: but the grant let it through.)
    let r = code(c.send(&get("https://v2.api.example.com/")));
    assert!(r.starts_with("Err "), "{r}");
    assert_eq!(dns.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn plain_http_needs_a_grant_that_names_the_host() {
    let net = recording(ok_text("x"));
    let dns = Counting::new(vec!["93.184.216.34"]);
    for g in [None, Some(grants("Net")), Some(grants("Net:example.com"))] {
        let c = Client {
            resolver: &dns,
            connector: &net,
            ..client(g.as_ref())
        };
        let r = code(c.send(&get("http://api.example.com/")));
        assert!(r.starts_with("R708 "), "{r}");
    }
    let g = grants("Net:api.example.com");
    let c = Client {
        resolver: &dns,
        connector: &net,
        ..client(Some(&g))
    };
    assert_eq!(code(c.send(&get("http://api.example.com/"))), "200");
}

// ---------- TLS ----------

#[test]
fn https_to_a_local_tls_server_with_a_test_certificate() {
    let (port, trust) = tls_server(
        1,
        Arc::new(|_, req: &str| {
            assert!(req.starts_with("GET /hello?x=1 HTTP/1.1\r\n"), "{req}");
            assert!(req.contains("user-agent: drics/"));
            assert!(req.contains("accept-encoding: identity"));
            ok_text("secure")
        }),
    );
    let g = grants(&format!("Net:127.0.0.1:{port}"));
    let c = Client {
        tls: trust,
        ..client(Some(&g))
    };
    let r = c
        .send(&get(&format!("https://127.0.0.1:{port}/hello?x=1#frag")))
        .unwrap();
    assert_eq!((r.status, r.body.as_slice()), (200, &b"secure"[..]));
    assert_eq!(
        header(&r.headers, "Content-Type").as_deref(),
        Some("text/plain")
    );
}

#[test]
fn the_webpki_trust_store_refuses_a_self_signed_certificate() {
    let (port, _) = tls_server(1, Arc::new(|_, _: &str| ok_text("never")));
    let g = grants(&format!("Net:127.0.0.1:{port}"));
    let r = code(client(Some(&g)).send(&get(&format!("https://127.0.0.1:{port}/"))));
    assert!(r.starts_with("Err ") && r.contains("certificate"), "{r}");
}

#[test]
fn a_redirect_from_https_to_http_is_refused() {
    let (port, trust) = tls_server(
        1,
        Arc::new(|_, _: &str| redirect("http://127.0.0.1:1/plain")),
    );
    let g = grants(&format!("Net:127.0.0.1:{port},Net:127.0.0.1:1"));
    let c = Client {
        tls: trust,
        ..client(Some(&g))
    };
    let r = code(c.send(&get(&format!("https://127.0.0.1:{port}/"))));
    assert!(
        r.starts_with("R706 ") && r.contains("leaves `https` for plain `http`"),
        "{r}"
    );
}

// ---------- redirects ----------

#[test]
fn redirects_are_followed_checked_and_capped() {
    // Two hops on loopback, then the answer.
    let (b, seen_b) = http_server(1, Arc::new(|_, _: &str| ok_text("landed")));
    let (a, _) = http_server(
        2,
        Arc::new(move |k, _: &str| {
            if k == 0 {
                redirect("/next")
            } else {
                redirect(&format!("http://127.0.0.1:{b}/final"))
            }
        }),
    );
    let g = grants(&format!("Net:127.0.0.1:{a},Net:127.0.0.1:{b}"));
    let mut req = get(&format!("http://127.0.0.1:{a}/start"));
    req.headers = vec![
        ("Authorization".into(), "Bearer s3cret".into()),
        ("Cookie".into(), "id=1".into()),
        ("x-trace".into(), "keep".into()),
    ];
    let r = client(Some(&g)).send(&req).unwrap();
    assert_eq!(r.body, b"landed");
    // The credentials stayed behind when the redirect left for another port.
    let got = seen_b.lock().unwrap()[0].to_lowercase();
    assert!(got.starts_with("get /final http/1.1"), "{got}");
    assert!(
        !got.contains("authorization") && !got.contains("cookie"),
        "{got}"
    );
    assert!(got.contains("x-trace: keep"), "{got}");

    // A redirect to a host the run does not grant: R015, re-checked at the hop.
    let (c, _) = http_server(
        1,
        Arc::new(|_, _: &str| redirect("https://169.254.169.254/")),
    );
    let g = grants(&format!("Net:127.0.0.1:{c}"));
    let r = code(client(Some(&g)).send(&get(&format!("http://127.0.0.1:{c}/"))));
    assert!(
        r.starts_with("R015 ") && r.contains("169.254.169.254:443"),
        "{r}"
    );

    // With the whole of `Net`, the redirect to the metadata service is still refused (R703).
    let (d, _) = http_server(
        1,
        Arc::new(|_, _: &str| redirect("https://169.254.169.254/latest")),
    );
    let g = grants(&format!("Net,Net:127.0.0.1:{d}"));
    let r = code(client(Some(&g)).send(&get(&format!("http://127.0.0.1:{d}/"))));
    assert!(r.starts_with("R703 ") && r.contains("metadata"), "{r}");

    // A redirect to a name that resolves inside: refused too.
    let (e, _) = http_server(
        1,
        Arc::new(|_, _: &str| redirect("https://internal.example.com/")),
    );
    let g = grants(&format!("Net,Net:127.0.0.1:{e}"));
    let c = Client {
        resolver: &Counting::new(vec!["10.1.2.3"]),
        ..client(Some(&g))
    };
    let r = code(c.send(&get(&format!("http://127.0.0.1:{e}/"))));
    assert!(
        r.starts_with("R703 ") && r.contains("resolves to `10.1.2.3`"),
        "{r}"
    );

    // A loop is cut after 5 redirects.
    let (f, seen) = http_server(10, Arc::new(|k, _: &str| redirect(&format!("/r{k}"))));
    let g = grants(&format!("Net:127.0.0.1:{f}"));
    let r = code(client(Some(&g)).send(&get(&format!("http://127.0.0.1:{f}/"))));
    assert!(
        r.starts_with("R706 `http.send` followed 5 redirects"),
        "{r}"
    );
    assert_eq!(seen.lock().unwrap().len(), 6);
}

#[test]
fn a_303_turns_a_post_into_a_get() {
    let (p, seen) = http_server(
        2,
        Arc::new(|k, _: &str| {
            if k == 0 {
                b"HTTP/1.1 303 See Other\r\nlocation: /done\r\ncontent-length: 0\r\n\r\n".to_vec()
            } else {
                ok_text("ok")
            }
        }),
    );
    let g = grants(&format!("Net:127.0.0.1:{p}"));
    let mut req = get(&format!("http://127.0.0.1:{p}/form"));
    req.method = "POST".into();
    req.body = b"a=1".to_vec();
    req.headers = vec![(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    )];
    assert_eq!(client(Some(&g)).send(&req).unwrap().body, b"ok");
    let seen = seen.lock().unwrap();
    assert!(
        seen[0].starts_with("POST /form HTTP/1.1") && seen[0].ends_with("a=1"),
        "{}",
        seen[0]
    );
    assert!(
        seen[1].starts_with("GET /done HTTP/1.1") && !seen[1].contains("content-type"),
        "{}",
        seen[1]
    );
}

// ---------- limits, framing and timeouts ----------

fn canned(reply: &[u8], max_body: usize, max_head: usize) -> String {
    let g = grants("Net:api.example.com");
    let dns = Counting::new(vec!["93.184.216.34"]);
    let net = recording(reply.to_vec());
    let c = Client {
        resolver: &dns,
        connector: &net,
        max_body,
        max_head,
        ..client(Some(&g))
    };
    match c.send(&get("http://api.example.com/")) {
        Ok(r) => format!("{} {}", r.status, String::from_utf8_lossy(&r.body)),
        Err(Failure::Err(e)) => format!("Err {e}"),
        Err(Failure::Stop { code, msg, .. }) => format!("{code} {msg}"),
    }
}

#[test]
fn bodies_and_headers_have_limits() {
    let big = "HTTP/1.1 200 OK\r\ncontent-length: 11\r\n\r\nhello world".to_string();
    assert_eq!(canned(big.as_bytes(), 11, MAX_HEAD), "200 hello world");
    let r = canned(big.as_bytes(), 10, MAX_HEAD);
    assert!(
        r.starts_with(
            "R704 `http.send`: the response body from `api.example.com` is larger than 10 bytes"
        ),
        "{r}"
    );
    // Without a length, read to the end, and still bounded.
    let r = canned(b"HTTP/1.1 200 OK\r\n\r\n0123456789abcdef", 10, MAX_HEAD);
    assert!(r.starts_with("R704 "), "{r}");
    // Chunked, bounded by the sum of the chunks.
    let chunked = b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\nx-t: 1\r\n\r\n";
    assert_eq!(canned(chunked, 100, MAX_HEAD), "200 hello world");
    assert!(canned(chunked, 8, MAX_HEAD).starts_with("R704 "));
    // Headers: by size, and by number of lines.
    let long = format!(
        "HTTP/1.1 200 OK\r\nx-big: {}\r\ncontent-length: 0\r\n\r\n",
        "a".repeat(2000)
    );
    assert_eq!(canned(long.as_bytes(), 100, MAX_HEAD), "200 ");
    let r = canned(long.as_bytes(), 100, 1024);
    assert!(
        r.starts_with(
            "R705 `http.send`: the response headers from `api.example.com` are larger than 1 KiB"
        ),
        "{r}"
    );
    let many: String = (0..300).map(|i| format!("x-{i}: v\r\n")).collect();
    let r = canned(
        format!("HTTP/1.1 200 OK\r\n{many}\r\n").as_bytes(),
        100,
        MAX_HEAD,
    );
    assert!(r.starts_with("R705 "), "{r}");
    // The real limits are RFC 0011's.
    assert_eq!((MAX_BODY, MAX_HEAD, MAX_REDIRECTS), (64 << 20, 64 << 10, 5));
}

#[test]
fn malformed_and_smuggling_responses_are_errors() {
    let both = b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\ntransfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
    assert!(canned(both, 100, MAX_HEAD).contains("both `content-length` and `transfer-encoding`"));
    assert!(
        canned(
            b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\ncontent-length: 6\r\n\r\nhello!",
            100,
            MAX_HEAD
        )
        .contains("bad `content-length`")
    );
    assert!(
        canned(
            b"HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\nshort",
            100,
            MAX_HEAD
        )
        .contains("closed the connection after 5 of the 9 bytes")
    );
    assert!(canned(b"SSH-2.0-OpenSSH\r\n\r\n", 100, MAX_HEAD).contains("is not HTTP/1.1"));
    assert!(
        canned(b"HTTP/1.1 200 OK\r\ncontent-le", 100, MAX_HEAD)
            .contains("before the response headers ended")
    );
    assert_eq!(
        canned(
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 204 No Content\r\n\r\n",
            100,
            MAX_HEAD
        ),
        "204 "
    );
}

#[test]
fn a_silent_server_times_out() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let hold = std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        drop(s);
    });
    let g = grants(&format!("Net:127.0.0.1:{port}"));
    let mut req = get(&format!("http://127.0.0.1:{port}/"));
    req.timeout_ms = 200;
    let t = Instant::now();
    let r = code(client(Some(&g)).send(&req));
    assert_eq!(r, "Err timed out after 200 ms");
    assert!(
        t.elapsed() < Duration::from_millis(1200),
        "{:?}",
        t.elapsed()
    );
    req.timeout_ms = 0;
    assert!(code(client(Some(&g)).send(&req)).contains("at least 1 ms"));
    hold.join().unwrap();
}

#[test]
fn requests_that_could_inject_headers_are_refused() {
    let g = grants("Net");
    let c = Client {
        resolver: &Counting::new(vec!["93.184.216.34"]),
        connector: &Refuse,
        ..client(Some(&g))
    };
    let with = |n: &str, v: &str| {
        let mut r = get("https://api.example.com/");
        r.headers = vec![(n.into(), v.into())];
        code(c.send(&r))
    };
    assert!(
        with("x-a", "1\r\nx-evil: 1")
            .starts_with("R707 `http.send`: the value of the header `x-a` has a line break")
    );
    assert!(with("x-a", "1\n").starts_with("R707 "));
    assert!(with("x a", "1").starts_with("R707 `http.send`: `x a` is not a header name"));
    assert!(
        with("Host", "evil")
            .starts_with("R707 `http.send`: the header `Host` is one the client writes itself")
    );
    assert!(with("transfer-encoding", "chunked").starts_with("R707 "));
    let mut r = get("https://api.example.com/");
    r.method = "GET /x HTTP/1.1\r\n".into();
    assert!(code(c.send(&r)).starts_with("R707 `http.send`: the method"));
}

#[test]
fn send_all_keeps_the_order_of_its_requests() {
    let (p, _) = http_server(
        20,
        Arc::new(|_, req: &str| {
            let path = req.split(' ').nth(1).unwrap_or("").to_string();
            ok_text(&path)
        }),
    );
    let g = grants(&format!("Net:127.0.0.1:{p}"));
    let reqs: Vec<Request> = (0..20)
        .map(|i| get(&format!("http://127.0.0.1:{p}/{i}")))
        .collect();
    let out = client(Some(&g)).send_all(&reqs);
    let bodies: Vec<String> = out
        .into_iter()
        .map(|r| String::from_utf8(r.unwrap().body).unwrap())
        .collect();
    let want: Vec<String> = (0..20).map(|i| format!("/{i}")).collect();
    assert_eq!(bodies, want);
}

// ---------- the journal ----------

#[test]
fn traces_keep_credentials_only_as_hashes() {
    let s = |x: &str| Value::Str(Text::from(x.to_string()));
    let pair = |a: &str, b: &str| Value::Tuple(vec![s(a), s(b)]);
    let args = vec![
        s("GET"),
        s("https://alice:hunter2@api.example.com/"),
        Value::List(Arc::new(vec![
            pair("Authorization", "Bearer sk-live-123"),
            pair("cookie", "session=abc"),
            pair("Proxy-Authorization", "Basic eA=="),
            pair("accept", "text/plain"),
        ])),
        Value::Bytes(Arc::from(&b""[..])),
        Value::Int(30000),
    ];
    let kept = journal_args("__http_send", &args);
    let text: String = kept.iter().map(crate::json::value_to_json).collect();
    for secret in ["hunter2", "alice", "sk-live-123", "session=abc", "eA=="] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    assert!(
        text.contains("text/plain") && text.contains("$redacted"),
        "{text}"
    );
    let result = response_value(Ok(Response {
        status: 200,
        headers: vec![
            ("set-cookie".into(), "session=xyz".into()),
            ("content-type".into(), "text/plain".into()),
        ],
        body: b"hi".to_vec(),
    }));
    let kept = crate::json::value_to_json(&journal_result("http.send", &result));
    assert!(
        !kept.contains("session=xyz") && kept.contains("text/plain"),
        "{kept}"
    );
    // `--fakes` matches the method, URL and body, not the headers or the timeout.
    let mut other = args.clone();
    other[2] = Value::List(Arc::new(vec![]));
    other[4] = Value::Int(1);
    assert_eq!(
        fakes_key("http.send", &args),
        fakes_key("http.send", &other)
    );
}
