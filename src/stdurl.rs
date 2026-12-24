//! `std.url` (RFC 0011, 7.2; release 0.9.19): the URL parser that both `url.parse` and the
//! `Net` sandbox use, so the two can never disagree about which host a URL names.
//!
//! RFC 0011, 7.2 says the module is written in Drics. Its parser is here instead, in Rust,
//! because the HTTP client (`stdhttp.rs`) must parse every redirect's `Location` and check its
//! host against the grants: one parser for both is what makes RFC 7.2's promise hold by
//! construction. The rest of `std.url` (`query`, `path`, `encode_query`, `escape`, `unescape`,
//! `format`) is Drics, in `src/std/url.drc`.
//!
//! The rules are the WHATWG URL Standard's basic URL parser, with no base URL, for the special
//! schemes `http`, `https`, `ws`, `wss` and `ftp`:
//!
//! - leading and trailing C0 controls and spaces are trimmed, and every tab and newline removed;
//! - the scheme is lowercased; `\` is read as `/`; any run of slashes after `scheme:` is skipped;
//! - the host is percent-decoded, lowercased, and refused if it holds a forbidden domain code
//!   point; a host that ends in a number is an IPv4 address, in any of the WHATWG forms
//!   (`0x7f.1`, `2130706433`, `0177.0.0.1`), serialized as four decimals; `[...]` is an IPv6
//!   address, serialized in its shortest form;
//! - a port equal to the scheme's default is dropped;
//! - the path's `.` and `..` segments (also `%2e`) are resolved, and the path, query and
//!   fragment are percent-encoded with the standard's sets.
//!
//! **Where this parser is stricter than the standard** (each is a pending decision for Hardik):
//! a host with a non-ASCII character is refused, since IDNA's mapping tables are not vendored
//! (write the `xn--` form); a URL with credentials (`user:pass@`) is refused, since `Url` has
//! no place for them and a credential in a URL ends up in logs; and only the five schemes
//! above are parsed.

/// The schemes this parser reads, with their default ports.
const SCHEMES: &[(&str, u16)] = &[
    ("http", 80),
    ("https", 443),
    ("ws", 80),
    ("wss", 443),
    ("ftp", 21),
];

/// A parsed URL. `port` is None for the scheme's default; `query` and `fragment` are the
/// percent-encoded text after `?` and `#`, if the URL has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

impl Url {
    /// The port a connection uses: the written one, or the scheme's default.
    pub fn effective_port(&self) -> u16 {
        self.port
            .unwrap_or_else(|| default_port(&self.scheme).unwrap_or(0))
    }

    /// `host` or `host:port`, as the `Host` header and messages show it.
    pub fn authority(&self) -> String {
        match self.port {
            Some(p) => format!("{}:{p}", self.host),
            None => self.host.clone(),
        }
    }

    /// The request target: the path and the query, never the fragment.
    pub fn target(&self) -> String {
        match &self.query {
            Some(q) => format!("{}?{q}", self.path),
            None => self.path.clone(),
        }
    }

    /// The URL as text (the standard's serializer).
    pub fn href(&self) -> String {
        let mut s = format!("{}://{}{}", self.scheme, self.authority(), self.target());
        if let Some(f) = &self.fragment {
            s.push('#');
            s.push_str(f);
        }
        s
    }

    /// The host without the brackets of an IPv6 address.
    pub fn bare_host(&self) -> &str {
        self.host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(&self.host)
    }
}

/// The default port of a scheme this parser reads.
pub fn default_port(scheme: &str) -> Option<u16> {
    SCHEMES.iter().find(|(s, _)| *s == scheme).map(|(_, p)| *p)
}

fn is_c0_or_space(c: char) -> bool {
    c <= ' '
}

/// The input as the standard sees it: trimmed of C0 controls and spaces, with every tab and
/// newline removed.
fn clean(s: &str) -> String {
    s.trim_matches(is_c0_or_space)
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect()
}

/// The scheme at the start of `s` (lowercased) and the rest after its `:`, if `s` has one.
fn split_scheme(s: &str) -> Option<(String, &str)> {
    let colon = s.find(':')?;
    let scheme = &s[..colon];
    let mut cs = scheme.chars();
    let first = cs.next()?;
    if !first.is_ascii_alphabetic()
        || !cs.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    Some((scheme.to_ascii_lowercase(), &s[colon + 1..]))
}

/// Parses an absolute URL.
pub fn parse(input: &str) -> Result<Url, String> {
    let s = clean(input);
    let Some((scheme, rest)) = split_scheme(&s) else {
        return Err(format!(
            "url: `{}` is not an absolute URL: it needs a scheme, as in `https://example.com/`",
            short(input)
        ));
    };
    if default_port(&scheme).is_none() {
        return Err(format!(
            "url: the scheme `{scheme}:` is not one std.url reads; it reads http, https, ws, wss and ftp URLs"
        ));
    }
    let rest = rest.trim_start_matches(['/', '\\']);
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if authority.contains('@') {
        return Err(
            "url: the URL has credentials (`user:pass@`), which std.url does not keep; send them in a header instead"
                .into(),
        );
    }
    let (host_text, port_text) = split_port(authority);
    let host = parse_host(host_text)?;
    let port = match port_text {
        None | Some("") => None,
        Some(p) => {
            if !p.chars().all(|c| c.is_ascii_digit()) {
                return Err(format!("url: the port `{}` is not a number", short(p)));
            }
            let digits = p.trim_start_matches('0');
            let n: u32 = if digits.len() > 5 {
                u32::MAX
            } else {
                digits.parse().unwrap_or(0)
            };
            if n > 65535 {
                return Err(format!("url: the port `{}` is larger than 65535", short(p)));
            }
            let n = n as u16;
            if Some(n) == default_port(&scheme) {
                None
            } else {
                Some(n)
            }
        }
    };
    let (before_frag, fragment) = match tail.split_once('#') {
        Some((a, f)) => (a, Some(encode(f, in_fragment_set))),
        None => (tail, None),
    };
    let (path_text, query) = match before_frag.split_once('?') {
        Some((p, q)) => (p, Some(encode(q, in_special_query_set))),
        None => (before_frag, None),
    };
    Ok(Url {
        scheme,
        host,
        port,
        path: parse_path(path_text),
        query,
        fragment,
    })
}

/// `host` and the text after its port's `:`, if there is one (not inside `[...]`).
fn split_port(authority: &str) -> (&str, Option<&str>) {
    let mut depth = 0i32;
    let mut at = None;
    for (i, c) in authority.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            ':' if depth == 0 => {
                at = Some(i);
                break;
            }
            _ => {}
        }
    }
    match at {
        Some(i) => (&authority[..i], Some(&authority[i + 1..])),
        None => (authority, None),
    }
}

/// A URL in messages: at most 80 characters.
fn short(s: &str) -> String {
    if s.chars().count() > 80 {
        format!("{}...", s.chars().take(77).collect::<String>())
    } else {
        s.to_string()
    }
}

/// The standard's forbidden domain code points, besides C0 controls and DEL.
fn forbidden_in_domain(c: char) -> bool {
    c <= '\u{1f}'
        || c == '\u{7f}'
        || matches!(
            c,
            ' ' | '#' | '/' | ':' | '<' | '>' | '?' | '@' | '[' | '\\' | ']' | '^' | '|' | '%'
        )
}

/// Parses a host as the standard does for a special scheme: an IPv6 address in brackets, an
/// IPv4 address in any of its forms, or an ASCII domain, lowercased. Also what a `Net` grant's
/// host goes through, so a grant and a URL name a host the same way.
pub fn parse_host(text: &str) -> Result<String, String> {
    if text.is_empty() {
        return Err("url: the URL has no host".into());
    }
    if let Some(inner) = text.strip_prefix('[') {
        let Some(inner) = inner.strip_suffix(']') else {
            return Err(format!(
                "url: the IPv6 address `{}` has no closing `]`",
                short(text)
            ));
        };
        return match inner.parse::<std::net::Ipv6Addr>() {
            Ok(a) => Ok(format!("[{}]", ipv6_text(&a))),
            Err(_) => Err(format!("url: `{}` is not an IPv6 address", short(inner))),
        };
    }
    let decoded = String::from_utf8_lossy(&percent_decode(text.as_bytes())).into_owned();
    if !decoded.is_ascii() {
        return Err(format!(
            "url: the host `{}` is not ASCII; std.url does not convert international names yet, so write its `xn--` form",
            short(&decoded)
        ));
    }
    let domain = decoded.to_ascii_lowercase();
    if let Some(c) = domain.chars().find(|c| forbidden_in_domain(*c)) {
        return Err(format!(
            "url: the host `{}` has the character {:?}, which a host cannot have",
            short(&domain),
            c
        ));
    }
    if domain.is_empty() {
        return Err("url: the URL has no host".into());
    }
    if ends_in_number(&domain) {
        return match ipv4(&domain) {
            Some(n) => Ok(std::net::Ipv4Addr::from(n).to_string()),
            None => Err(format!(
                "url: the host `{}` ends in a number but is not an IPv4 address",
                short(&domain)
            )),
        };
    }
    Ok(domain)
}

/// The standard's "ends in a number": the last label (after dropping one empty label at the
/// end) is all digits, or `0x` and hex digits.
fn ends_in_number(domain: &str) -> bool {
    let mut parts: Vec<&str> = domain.split('.').collect();
    if parts.last() == Some(&"") {
        if parts.len() == 1 {
            return false;
        }
        parts.pop();
    }
    let last = parts.last().copied().unwrap_or("");
    if !last.is_empty() && last.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    match last.strip_prefix("0x") {
        Some(h) => h.chars().all(|c| c.is_ascii_hexdigit()),
        None => false,
    }
}

/// One part of an IPv4 address: decimal, `0x` hex or `0` octal.
fn ipv4_number(s: &str) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    let (digits, radix) = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        (h, 16)
    } else if s.len() > 1 && s.starts_with('0') {
        (&s[1..], 8)
    } else {
        (s, 10)
    };
    if digits.is_empty() {
        return Some(0);
    }
    if !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    // Long inputs overflow: anything above 2^32 is refused below anyway.
    let trimmed = digits.trim_start_matches('0');
    if trimmed.len() > 12 {
        return Some(u64::MAX);
    }
    u64::from_str_radix(if trimmed.is_empty() { "0" } else { trimmed }, radix).ok()
}

/// The standard's IPv4 parser.
fn ipv4(domain: &str) -> Option<u32> {
    let mut parts: Vec<&str> = domain.split('.').collect();
    if parts.last() == Some(&"") && parts.len() > 1 {
        parts.pop();
    }
    if parts.len() > 4 {
        return None;
    }
    let nums: Vec<u64> = parts
        .iter()
        .map(|p| ipv4_number(p))
        .collect::<Option<_>>()?;
    let (last, init) = nums.split_last()?;
    if init.iter().any(|n| *n > 255) {
        return None;
    }
    if *last >= 256u64.pow(5 - nums.len() as u32) {
        return None;
    }
    let mut v = *last;
    for (i, n) in init.iter().enumerate() {
        v += n * 256u64.pow(3 - i as u32);
    }
    u32::try_from(v).ok()
}

/// An IPv6 address as the standard serializes it: lowercase hex, the first longest run of two
/// or more zero pieces as `::`, and no dotted IPv4 form.
pub fn ipv6_text(a: &std::net::Ipv6Addr) -> String {
    let p = a.segments();
    let (mut best, mut best_len) = (None, 1);
    let mut i = 0;
    while i < 8 {
        if p[i] == 0 {
            let start = i;
            while i < 8 && p[i] == 0 {
                i += 1;
            }
            if i - start > best_len {
                best = Some(start);
                best_len = i - start;
            }
        } else {
            i += 1;
        }
    }
    let mut out = String::new();
    let mut i = 0;
    while i < 8 {
        if Some(i) == best {
            out.push_str(if i == 0 { "::" } else { ":" });
            i += best_len;
            continue;
        }
        out.push_str(&format!("{:x}", p[i]));
        if i < 7 {
            out.push(':');
        }
        i += 1;
    }
    out
}

/// `%XX` sequences as their bytes; a `%` not followed by two hex digits stays as it is.
pub fn percent_decode(b: &[u8]) -> Vec<u8> {
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

fn in_c0_control_set(b: u8) -> bool {
    !(0x20..=0x7e).contains(&b)
}

fn in_fragment_set(b: u8) -> bool {
    in_c0_control_set(b) || matches!(b, b' ' | b'"' | b'<' | b'>' | b'`')
}

fn in_special_query_set(b: u8) -> bool {
    in_c0_control_set(b) || matches!(b, b' ' | b'"' | b'#' | b'<' | b'>' | b'\'')
}

fn in_query_set(b: u8) -> bool {
    in_c0_control_set(b) || matches!(b, b' ' | b'"' | b'#' | b'<' | b'>')
}

fn in_path_set(b: u8) -> bool {
    in_query_set(b) || matches!(b, b'?' | b'^' | b'`' | b'{' | b'}')
}

/// `s` with each byte of the set percent-encoded (UTF-8 for other characters).
fn encode(s: &str, set: fn(u8) -> bool) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if set(b) {
            out.push_str(&format!("%{b:02X}"));
        } else {
            out.push(b as char);
        }
    }
    out
}

fn is_single_dot(seg: &str) -> bool {
    seg == "." || seg.eq_ignore_ascii_case("%2e")
}

fn is_double_dot(seg: &str) -> bool {
    matches!(
        seg.to_ascii_lowercase().as_str(),
        ".." | ".%2e" | "%2e." | "%2e%2e"
    )
}

/// The path of a special URL: `\` as `/`, dot segments resolved, each segment encoded with
/// the path set; never empty.
fn parse_path(text: &str) -> String {
    let text = text.strip_prefix(['/', '\\']).unwrap_or(text);
    let segs: Vec<&str> = text.split(['/', '\\']).collect();
    let mut out: Vec<String> = vec![];
    let n = segs.len();
    for (i, seg) in segs.iter().enumerate() {
        let last = i + 1 == n;
        if is_double_dot(seg) {
            out.pop();
            if last {
                out.push(String::new());
            }
        } else if is_single_dot(seg) {
            if last {
                out.push(String::new());
            }
        } else {
            out.push(encode(seg, in_path_set));
        }
    }
    format!("/{}", out.join("/"))
}

/// `reference` resolved against `base`, as a browser follows a redirect's `Location`: an
/// absolute URL, `//host/...`, `/path`, `?query`, `#fragment` or a relative path.
pub fn join(base: &Url, reference: &str) -> Result<Url, String> {
    let r = clean(reference);
    if split_scheme(&r).is_some() {
        return parse(&r);
    }
    let origin = format!("{}://{}", base.scheme, base.authority());
    let text = if r.starts_with("//")
        || r.starts_with("\\\\")
        || r.starts_with("/\\")
        || r.starts_with("\\/")
    {
        format!("{}:{r}", base.scheme)
    } else if r.starts_with('/') || r.starts_with('\\') {
        format!("{origin}{r}")
    } else if r.starts_with('?') {
        format!("{origin}{}{r}", base.path)
    } else if r.starts_with('#') || r.is_empty() {
        format!("{origin}{}{r}", base.target())
    } else {
        let dir = match base.path.rfind('/') {
            Some(i) => &base.path[..=i],
            None => "/",
        };
        format!("{origin}{dir}{r}")
    };
    parse(&text)
}

/// True if the URL text has credentials (`user:pass@` before its host), whether or not it
/// parses: a trace never keeps such a URL in clear.
pub fn has_userinfo(input: &str) -> bool {
    let s = clean(input);
    let Some((_, rest)) = split_scheme(&s) else {
        return false;
    };
    let rest = rest.trim_start_matches(['/', '\\']);
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    rest[..end].contains('@')
}

/// The intrinsic `__url_parse(s)`: `Ok((scheme, host, port, path, query, fragment))`.
pub fn call(name: &str, args: &[crate::interp::Value]) -> Option<crate::interp::Value> {
    use crate::interp::{Text, Value};
    let s = |x: String| Value::Str(Text::from(x));
    let opt = |x: Option<Value>| match x {
        Some(v) => Value::Some(Box::new(v)),
        None => Value::None,
    };
    match (name, args) {
        ("__url_parse", [Value::Str(t)]) => Some(match parse(t.as_str()) {
            Ok(u) => Value::Ok(Box::new(Value::Tuple(vec![
                s(u.scheme),
                s(u.host),
                opt(u.port.map(|p| Value::Int(i64::from(p)))),
                s(u.path),
                opt(u.query.map(s)),
                opt(u.fragment.map(s)),
            ]))),
            Err(e) => Value::Err(Box::new(s(e))),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn href(s: &str) -> String {
        parse(s)
            .map(|u| u.href())
            .unwrap_or_else(|e| format!("ERR {e}"))
    }

    #[test]
    fn whatwg_examples_parse_as_the_standard_says() {
        let cases = [
            ("https://EXAMPLE.com", "https://example.com/"),
            (
                "  https://example.com/a b\t\n ",
                "https://example.com/a%20b",
            ),
            ("HTTPS://example.com:443/x", "https://example.com/x"),
            ("http://example.com:80/", "http://example.com/"),
            ("http://example.com:8080", "http://example.com:8080/"),
            ("https:example.com", "https://example.com/"),
            ("https:\\\\example.com\\a\\b", "https://example.com/a/b"),
            ("https://example.com/a/./b/../c", "https://example.com/a/c"),
            ("https://example.com/a/%2e%2E/c", "https://example.com/c"),
            ("https://example.com/a/..", "https://example.com/"),
            ("https://example.com/../../x", "https://example.com/x"),
            (
                "https://example.com/?a=1&b=x y#frag ment",
                "https://example.com/?a=1&b=x%20y#frag%20ment",
            ),
            (
                "https://example.com/p?q='x'",
                "https://example.com/p?q=%27x%27",
            ),
            ("https://example.com/é", "https://example.com/%C3%A9"),
            ("https://0x7f.1/", "https://127.0.0.1/"),
            ("https://2130706433/", "https://127.0.0.1/"),
            ("https://0177.0.0.1/", "https://127.0.0.1/"),
            ("https://127.1/", "https://127.0.0.1/"),
            ("https://192.168.0.1./", "https://192.168.0.1/"),
            ("https://[::1]/", "https://[::1]/"),
            (
                "https://[0:0:0:0:0:ffff:7f00:1]:8443/",
                "https://[::ffff:7f00:1]:8443/",
            ),
            (
                "https://[::ffff:169.254.169.254]/",
                "https://[::ffff:a9fe:a9fe]/",
            ),
            (
                "https://[2001:db8:0:0:1:0:0:1]/",
                "https://[2001:db8::1:0:0:1]/",
            ),
            ("https://ex%41mple.com/", "https://example.com/"),
            ("ws://example.com/chat", "ws://example.com/chat"),
            ("https://example.com:/", "https://example.com/"),
        ];
        for (input, want) in cases {
            assert_eq!(href(input), want, "{input}");
        }
    }

    #[test]
    fn bad_urls_are_refused_with_a_reason() {
        for (input, why) in [
            ("example.com/x", "not an absolute URL"),
            ("mailto:a@example.com", "not one std.url reads"),
            ("https://user:pw@example.com/", "credentials"),
            ("https://", "no host"),
            ("https://?q=1", "no host"),
            ("https://exa mple.com/", "cannot have"),
            ("https://example.com:99999/", "larger than 65535"),
            ("https://example.com:8a/", "not a number"),
            ("https://[::1/", "closing"),
            ("https://[::g]/", "not an IPv6"),
            ("https://1.2.3.256/", "not an IPv4"),
            ("https://1.2.3.4.5/", "not an IPv4"),
            ("https://bücher.de/", "not ASCII"),
        ] {
            let e = parse(input).unwrap_err();
            assert!(e.contains(why), "{input}: {e}");
        }
        assert!(has_userinfo("https://user:pw@example.com/"));
        assert!(has_userinfo("https://@x/"));
        assert!(!has_userinfo("https://example.com/a@b"));
    }

    #[test]
    fn redirect_locations_resolve_against_the_base() {
        let base = parse("https://example.com:8443/a/b?x=1#f").unwrap();
        for (r, want) in [
            ("https://other.org/", "https://other.org/"),
            ("//other.org/p", "https://other.org/p"),
            ("/root", "https://example.com:8443/root"),
            ("?y=2", "https://example.com:8443/a/b?y=2"),
            ("#g", "https://example.com:8443/a/b?x=1#g"),
            ("c", "https://example.com:8443/a/c"),
            ("../c", "https://example.com:8443/c"),
            ("", "https://example.com:8443/a/b?x=1"),
        ] {
            assert_eq!(join(&base, r).unwrap().href(), want, "{r}");
        }
    }

    /// The round trip: whatever parses, serializes to a URL that parses to the same parts.
    #[test]
    fn parse_is_idempotent_on_random_input() {
        let alphabet: Vec<char> = "aZ09-._~:/?#[]@!$&'()*+,;=% \\\t\"<>^`{}|éx.%2e%41"
            .chars()
            .collect();
        let mut state: u64 = 0x9e3779b97f4a7c15;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let prefixes = [
            "https://",
            "http://h",
            "HTTP:\\\\",
            "https://[::1]",
            "wss://a.b:",
            "https://0x",
        ];
        let mut parsed = 0;
        for _ in 0..20000 {
            let mut s = prefixes[(next() % prefixes.len() as u64) as usize].to_string();
            for _ in 0..(next() % 24) {
                s.push(alphabet[(next() % alphabet.len() as u64) as usize]);
            }
            if let Ok(u) = parse(&s) {
                parsed += 1;
                let again = parse(&u.href());
                assert_eq!(again.as_ref(), Ok(&u), "{s:?} gave {}", u.href());
            }
        }
        assert!(parsed > 2000, "only {parsed} inputs parsed");
    }

    #[test]
    fn grant_hosts_and_url_hosts_normalize_alike() {
        assert_eq!(parse_host("LOCALHOST").unwrap(), "localhost");
        assert_eq!(parse_host("0x7F000001").unwrap(), "127.0.0.1");
        assert_eq!(parse_host("[0::1]").unwrap(), "[::1]");
        assert!(parse_host("").is_err());
    }
}
