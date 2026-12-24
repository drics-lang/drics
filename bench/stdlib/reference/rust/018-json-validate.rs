// ---- kit: JSON, SHA-256/HMAC, hex, URL encoding, CSV, HTTP server (serve/handle) and client ----
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufRead, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
enum J {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    fn get(&self, k: &str) -> Option<&J> {
        if let J::Obj(v) = self {
            v.iter().find(|(a, _)| a == k).map(|(_, b)| b)
        } else {
            None
        }
    }
    fn as_str(&self) -> Option<&str> {
        if let J::Str(s) = self { Some(s) } else { None }
    }
    fn as_i64(&self) -> Option<i64> {
        if let J::Int(n) = self { Some(*n) } else { None }
    }
    fn as_f64(&self) -> Option<f64> {
        match self {
            J::Int(n) => Some(*n as f64),
            J::Float(f) => Some(*f),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&Vec<J>> {
        if let J::Arr(v) = self { Some(v) } else { None }
    }
    fn is_obj(&self) -> bool {
        matches!(self, J::Obj(_))
    }
}

fn js(s: &str) -> J {
    J::Str(s.to_string())
}

fn jo(v: Vec<(&str, J)>) -> J {
    J::Obj(v.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

struct JP<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> JP<'a> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn lit(&mut self, w: &str, v: J) -> Result<J, String> {
        if self.s[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Ok(v)
        } else {
            Err(format!("bad JSON at byte {}", self.i))
        }
    }
    fn value(&mut self) -> Result<J, String> {
        self.ws();
        if self.i >= self.s.len() {
            return Err("unexpected end of JSON".into());
        }
        match self.s[self.i] {
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.i < self.s.len() && self.s[self.i] == b'}' {
                    self.i += 1;
                    return Ok(J::Obj(v));
                }
                loop {
                    self.ws();
                    if self.i >= self.s.len() || self.s[self.i] != b'"' {
                        return Err("expected a key".into());
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.i >= self.s.len() || self.s[self.i] != b':' {
                        return Err("expected :".into());
                    }
                    self.i += 1;
                    let x = self.value()?;
                    v.push((k, x));
                    self.ws();
                    if self.i < self.s.len() && self.s[self.i] == b',' {
                        self.i += 1;
                    } else if self.i < self.s.len() && self.s[self.i] == b'}' {
                        self.i += 1;
                        return Ok(J::Obj(v));
                    } else {
                        return Err("expected , or }".into());
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.i < self.s.len() && self.s[self.i] == b']' {
                    self.i += 1;
                    return Ok(J::Arr(v));
                }
                loop {
                    v.push(self.value()?);
                    self.ws();
                    if self.i < self.s.len() && self.s[self.i] == b',' {
                        self.i += 1;
                    } else if self.i < self.s.len() && self.s[self.i] == b']' {
                        self.i += 1;
                        return Ok(J::Arr(v));
                    } else {
                        return Err("expected , or ]".into());
                    }
                }
            }
            b'"' => Ok(J::Str(self.string()?)),
            b't' => self.lit("true", J::Bool(true)),
            b'f' => self.lit("false", J::Bool(false)),
            b'n' => self.lit("null", J::Null),
            _ => self.number(),
        }
    }
    fn hex4(&mut self) -> Result<u32, String> {
        if self.i + 4 > self.s.len() {
            return Err("bad escape".into());
        }
        let t = std::str::from_utf8(&self.s[self.i..self.i + 4]).map_err(|_| "bad escape")?;
        let n = u32::from_str_radix(t, 16).map_err(|_| "bad escape")?;
        self.i += 4;
        Ok(n)
    }
    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            if self.i >= self.s.len() {
                return Err("unterminated string".into());
            }
            let c = self.s[self.i];
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    if self.i >= self.s.len() {
                        return Err("bad escape".into());
                    }
                    let e = self.s[self.i];
                    self.i += 1;
                    let ch: char = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut n = self.hex4()?;
                            if (0xD800..0xDC00).contains(&n) && self.s[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let m = self.hex4()?;
                                n = 0x10000 + ((n - 0xD800) << 10) + (m.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            char::from_u32(n).unwrap_or('\u{FFFD}')
                        }
                        _ => return Err("bad escape".into()),
                    };
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                c if c < 0x20 => return Err("control character in string".into()),
                c => out.push(c),
            }
        }
        String::from_utf8(out).map_err(|_| "invalid UTF-8".to_string())
    }
    fn number(&mut self) -> Result<J, String> {
        let st = self.i;
        let s = self.s;
        let mut i = self.i;
        if i < s.len() && s[i] == b'-' {
            i += 1;
        }
        if i >= s.len() || !s[i].is_ascii_digit() {
            return Err(format!("bad JSON at byte {}", st));
        }
        if s[i] == b'0' {
            i += 1;
        } else {
            while i < s.len() && s[i].is_ascii_digit() {
                i += 1;
            }
        }
        let mut float = false;
        if i < s.len() && s[i] == b'.' {
            float = true;
            i += 1;
            if i >= s.len() || !s[i].is_ascii_digit() {
                return Err("bad number".into());
            }
            while i < s.len() && s[i].is_ascii_digit() {
                i += 1;
            }
        }
        if i < s.len() && (s[i] == b'e' || s[i] == b'E') {
            float = true;
            i += 1;
            if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
                i += 1;
            }
            if i >= s.len() || !s[i].is_ascii_digit() {
                return Err("bad number".into());
            }
            while i < s.len() && s[i].is_ascii_digit() {
                i += 1;
            }
        }
        self.i = i;
        let t = std::str::from_utf8(&s[st..i]).unwrap();
        if !float {
            if let Ok(n) = t.parse::<i64>() {
                return Ok(J::Int(n));
            }
        }
        t.parse::<f64>().map(J::Float).map_err(|_| "bad number".into())
    }
}

fn parse_json(s: &str) -> Result<J, String> {
    let mut p = JP { s: s.as_bytes(), i: 0 };
    let v = p.value()?;
    p.ws();
    if p.i != p.s.len() {
        return Err(format!("extra text after JSON at byte {}", p.i));
    }
    Ok(v)
}

fn json_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn to_json_into(v: &J, out: &mut String) {
    match v {
        J::Null => out.push_str("null"),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Int(n) => out.push_str(&n.to_string()),
        J::Float(f) => {
            if f.is_finite() {
                out.push_str(&format!("{}", f))
            } else {
                out.push_str("null")
            }
        }
        J::Str(s) => json_str(s, out),
        J::Arr(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                to_json_into(x, out);
            }
            out.push(']');
        }
        J::Obj(o) => {
            out.push('{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_str(k, out);
                out.push(':');
                to_json_into(x, out);
            }
            out.push('}');
        }
    }
}

fn to_json(v: &J) -> String {
    let mut s = String::new();
    to_json_into(v, &mut s);
    s
}

// SHA-256 (FIPS 180-4) and HMAC (RFC 2104)
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
        0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
        0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
        0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
        0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
        0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in msg.chunks(64) {
        for t in 0..16 {
            w[t] = u32::from_be_bytes([chunk[4 * t], chunk[4 * t + 1], chunk[4 * t + 2], chunk[4 * t + 3]]);
        }
        for t in 16..64 {
            let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
            let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
            w[t] = w[t - 16].wrapping_add(s0).wrapping_add(w[t - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) = (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for t in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[t]).wrapping_add(w[t]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = if key.len() > 64 { sha256(key).to_vec() } else { key.to_vec() };
    k.resize(64, 0);
    let mut inner: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(msg);
    let ih = sha256(&inner);
    let mut outer: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&ih);
    sha256(&outer)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    for (x, y) in a.iter().zip(b) {
        d |= x ^ y;
    }
    d == 0
}

// URL encoding
fn hexval(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

fn form_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if b[i] == b'%' {
            match (b.get(i + 1).and_then(|c| hexval(*c)), b.get(i + 2).and_then(|c| hexval(*c))) {
                (Some(h), Some(l)) => {
                    out.push(h * 16 + l);
                    i += 3;
                }
                _ => {
                    out.push(b'%');
                    i += 1;
                }
            }
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (form_decode(k), form_decode(v)),
            None => (form_decode(p), String::new()),
        })
        .collect()
}

fn qget<'a>(q: &'a [(String, String)], k: &str) -> Option<&'a str> {
    q.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
}

fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn split_target(t: &str) -> (&str, &str) {
    match t.split_once('?') {
        Some((p, q)) => (p, q),
        None => (t, ""),
    }
}

// CSV (RFC 4180, no line breaks inside fields)
fn csv_parse(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let mut fields = Vec::new();
        let mut cur = String::new();
        let mut inq = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if inq {
                if c == '"' {
                    if chars.peek() == Some(&'"') {
                        cur.push('"');
                        chars.next();
                    } else {
                        inq = false;
                    }
                } else {
                    cur.push(c);
                }
            } else if c == '"' {
                inq = true;
            } else if c == ',' {
                fields.push(std::mem::take(&mut cur));
            } else {
                cur.push(c);
            }
        }
        fields.push(cur);
        rows.push(fields);
    }
    rows
}

// HTTP
type Resp = (u16, Vec<(String, String)>, Vec<u8>);

fn jresp(status: u16, v: &J) -> Resp {
    (status, vec![("content-type".into(), "application/json".into())], to_json(v).into_bytes())
}

fn jerr(status: u16, msg: &str) -> Resp {
    jresp(status, &jo(vec![("error", js(msg))]))
}

fn hget<'a>(h: &'a [(String, String)], k: &str) -> Option<&'a str> {
    h.iter().find(|(a, _)| a.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str())
}

fn reason(s: u16) -> &'static str {
    match s {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        412 => "Precondition Failed",
        429 => "Too Many Requests",
        _ => "Status",
    }
}

fn find_sub(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

fn serve_conn<F: FnMut(&str, &str, &[(String, String)], &[u8]) -> Resp>(s: &mut TcpStream, app: &mut F) -> Option<()> {
    s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    let end = loop {
        if let Some(p) = find_sub(&buf, b"\r\n\r\n") {
            break p;
        }
        let n = s.read(&mut tmp).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let mut lines = head.split("\r\n");
    let rl: Vec<&str> = lines.next()?.split(' ').collect();
    if rl.len() < 2 {
        return None;
    }
    let mut headers = Vec::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let n: usize = hget(&headers, "content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut body = buf[end + 4..].to_vec();
    while body.len() < n {
        let k = s.read(&mut tmp).ok()?;
        if k == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..k]);
    }
    body.truncate(n);
    let (st, h, b) = app(rl[0], rl[1], &headers, &body);
    let mut out = format!("HTTP/1.1 {} {}\r\n", st, reason(st));
    for (k, v) in &h {
        out.push_str(&format!("{}: {}\r\n", k, v));
    }
    out.push_str(&format!("content-length: {}\r\nconnection: close\r\n\r\n", b.len()));
    let mut all = out.into_bytes();
    all.extend_from_slice(&b);
    s.write_all(&all).ok()?;
    s.flush().ok()
}

fn serve_main<F: FnMut(&str, &str, &[(String, String)], &[u8]) -> Resp>(mut app: F) {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "handle" {
        let stdin = std::io::stdin();
        let mut out = std::io::stdout();
        for line in stdin.lock().lines() {
            let line = match line {
                Ok(l) => l,
                Err(_) => break,
            };
            if line.trim().is_empty() {
                continue;
            }
            let r = parse_json(&line).expect("bad request line");
            let method = r.get("method").and_then(|v| v.as_str()).unwrap_or("GET").to_string();
            let path = r.get("path").and_then(|v| v.as_str()).unwrap_or("/").to_string();
            let mut headers = Vec::new();
            if let Some(J::Obj(h)) = r.get("headers") {
                for (k, v) in h {
                    headers.push((k.to_ascii_lowercase(), v.as_str().unwrap_or("").to_string()));
                }
            }
            let body = r.get("body").and_then(|v| v.as_str()).unwrap_or("").as_bytes().to_vec();
            let (st, h, b) = app(&method, &path, &headers, &body);
            let hobj = J::Obj(h.iter().map(|(k, v)| (k.to_ascii_lowercase(), js(v))).collect());
            let o = jo(vec![("status", J::Int(st as i64)), ("headers", hobj), ("body", J::Str(String::from_utf8_lossy(&b).into_owned()))]);
            writeln!(out, "{}", to_json(&o)).unwrap();
            out.flush().unwrap();
        }
        return;
    }
    if args.len() == 3 && args[1] == "serve" {
        let port: u16 = args[2].parse().expect("bad port");
        let l = TcpListener::bind(("127.0.0.1", port)).expect("cannot listen");
        for s in l.incoming() {
            if let Ok(mut s) = s {
                serve_conn(&mut s, &mut app);
            }
        }
        return;
    }
    eprintln!("usage: PROG serve PORT | PROG handle");
    std::process::exit(2);
}

struct HResp {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn http_req(method: &str, url: &str, headers: &[(&str, String)], body: &[u8], timeout: Duration) -> Result<HResp, String> {
    let deadline = Instant::now() + timeout;
    let rest = url.strip_prefix("http://").ok_or("only http:// URLs")?;
    let cut = rest.find(|c| c == '/' || c == '?').unwrap_or(rest.len());
    let hostport = &rest[..cut];
    let mut path = rest[cut..].to_string();
    if path.is_empty() || path.starts_with('?') {
        path = format!("/{}", path);
    }
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| "bad port")?),
        None => (hostport, 80),
    };
    let addr = (host, port).to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let left = |d: Instant| -> Result<Duration, String> {
        let now = Instant::now();
        if now >= d { Err("timed out".to_string()) } else { Ok(d - now) }
    };
    let mut s = TcpStream::connect_timeout(&addr, left(deadline)?).map_err(|e| e.to_string())?;
    let mut req = format!("{} {} HTTP/1.1\r\nhost: {}\r\nconnection: close\r\n", method, path, hostport);
    for (k, v) in headers {
        req.push_str(&format!("{}: {}\r\n", k, v));
    }
    if !body.is_empty() || method == "POST" || method == "PUT" || method == "PATCH" {
        req.push_str(&format!("content-length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    let mut all = req.into_bytes();
    all.extend_from_slice(body);
    s.set_write_timeout(Some(left(deadline)?)).map_err(|e| e.to_string())?;
    s.write_all(&all).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 65536];
    let mut head_end: Option<usize> = None;
    let mut clen: Option<usize> = None;
    loop {
        if let (Some(e), Some(n)) = (head_end, clen) {
            if buf.len() >= e + 4 + n {
                break;
            }
        }
        s.set_read_timeout(Some(left(deadline)?)).map_err(|e| e.to_string())?;
        let n = match s.read(&mut tmp) {
            Ok(n) => n,
            Err(e) => return Err(e.to_string()),
        };
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if head_end.is_none() {
            if let Some(p) = find_sub(&buf, b"\r\n\r\n") {
                head_end = Some(p);
                let head = String::from_utf8_lossy(&buf[..p]).to_ascii_lowercase();
                for l in head.split("\r\n") {
                    if let Some(v) = l.strip_prefix("content-length:") {
                        clen = v.trim().parse().ok();
                    }
                }
            }
        }
    }
    let e = head_end.ok_or("no response")?;
    let head = String::from_utf8_lossy(&buf[..e]).into_owned();
    let mut lines = head.split("\r\n");
    let sl = lines.next().ok_or("no status line")?;
    let status: u16 = sl.split(' ').nth(1).and_then(|x| x.parse().ok()).ok_or("bad status line")?;
    let mut hs = Vec::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            hs.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let mut body = buf[e + 4..].to_vec();
    if let Some(n) = clen {
        body.truncate(n);
    }
    Ok(HResp { status, headers: hs, body })
}

fn fail(code: i32, msg: &str) -> ! {
    eprintln!("{}", msg);
    std::process::exit(code)
}
// ---- end of kit ----
fn ptr(parts: &[String]) -> String {
    parts.iter().map(|p| format!("/{}", p.replace('~', "~0").replace('/', "~1"))).collect()
}

fn check(doc: &J) -> Vec<(String, String)> {
    let mut errs: Vec<(String, String)> = Vec::new();
    let mut e = |p: &[&str], msg: &str| errs.push((ptr(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>()), msg.to_string()));
    let o = match doc { J::Obj(o) => o, _ => { e(&[], "must be an object"); return errs; } };
    for (k, _) in o {
        if !["id", "email", "items", "coupon"].contains(&k.as_str()) {
            e(&[k.as_str()], "unknown key");
        }
    }
    match doc.get("id") {
        None => e(&["id"], "required"),
        Some(J::Str(s)) if { let b = s.as_bytes(); b.len() == 8 && b[..3].iter().all(|c| c.is_ascii_uppercase()) && b[3] == b'-' && b[4..].iter().all(|c| c.is_ascii_digit()) } => {}
        Some(_) => e(&["id"], "must look like ABC-1234"),
    }
    match doc.get("email") {
        None => e(&["email"], "required"),
        Some(J::Str(s)) if s.matches('@').count() == 1 && !s.starts_with('@') && !s.ends_with('@') => {}
        Some(_) => e(&["email"], "bad email"),
    }
    match doc.get("items") {
        None => e(&["items"], "required"),
        Some(J::Arr(a)) if !a.is_empty() => {
            for (i, it) in a.iter().enumerate() {
                let n = i.to_string();
                let io = match it { J::Obj(io) => io, _ => { e(&["items", &n], "must be an object"); continue; } };
                for (k, _) in io {
                    if !["sku", "qty", "price"].contains(&k.as_str()) {
                        e(&["items", &n, k.as_str()], "unknown key");
                    }
                }
                if !matches!(it.get("sku"), Some(J::Str(s)) if !s.is_empty()) {
                    e(&["items", &n, "sku"], "required non-empty string");
                }
                if !matches!(it.get("qty"), Some(J::Int(q)) if (1..=100).contains(q)) {
                    e(&["items", &n, "qty"], "integer 1..100");
                }
                if !matches!(it.get("price").and_then(|p| p.as_f64()), Some(p) if p >= 0.0) {
                    e(&["items", &n, "price"], "number >= 0");
                }
            }
        }
        Some(_) => e(&["items"], "must be a non-empty array"),
    }
    match doc.get("coupon") {
        None | Some(J::Null) | Some(J::Str(_)) => {}
        Some(_) => e(&["coupon"], "string or null"),
    }
    errs.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    errs
}

fn main() {
    let (mut checked, mut valid) = (0i64, 0i64);
    serve_main(move |m, t, _h, b| {
        let (path, _) = split_target(t);
        if path == "/validate" {
            if m != "POST" {
                return jerr(405, "method not allowed");
            }
            let doc = match std::str::from_utf8(b).ok().and_then(|s| parse_json(s).ok()) { Some(d) => d, None => return jerr(400, "bad json") };
            let errs = check(&doc);
            checked += 1;
            if errs.is_empty() {
                valid += 1;
            }
            let list = errs.iter().map(|(p, msg)| jo(vec![("path", js(p)), ("message", js(msg))])).collect();
            return jresp(200, &jo(vec![("valid", J::Bool(errs.is_empty())), ("errors", J::Arr(list))]));
        }
        if path == "/stats" {
            if m != "GET" {
                return jerr(405, "method not allowed");
            }
            return jresp(200, &jo(vec![("checked", J::Int(checked)), ("valid", J::Int(valid))]));
        }
        jerr(404, "not found")
    });
}
