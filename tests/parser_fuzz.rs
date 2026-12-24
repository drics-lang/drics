//! The parser fuzz campaign of the hardening release (0.9.24; RFC 0011, 14, listed there as
//! 0.9.19): every parser of the standard library and the toolchain, fed structure-aware
//! mutations of valid inputs and random bytes, on both engines, and in native code with
//! AddressSanitizer, UndefinedBehaviorSanitizer and LeakSanitizer where `drics build` takes the
//! module.
//!
//! Each target is checked for:
//! * **no panic** (a Rust panic, caught and reported with its input), and no run-time stop of
//!   the Drics code (an `R` error, such as an index out of bounds in a parser written in Drics);
//! * **no hang**: a watchdog stops the campaign when one input runs longer than the limit
//!   (`DRICS_PFUZZ_LIMIT_MS`, 10 s by default);
//! * **one answer**: the tree-walker and the VM print the same, byte for byte, and for
//!   `std.json` so does its Drics reference parser (`DRICS_JSON=reference`), which native code
//!   runs; native code, when on, prints what the VM prints;
//! * **the round-trip laws** where they hold: `decode(encode(v)) == v` for what `decode` gave,
//!   `parse(format(u)) == u`, a request or response written back reads the same, a response
//!   reads the same whatever the size of each read, and `--allow` values add up.
//!
//! The targets: `json` (std.json decode, untyped and into a record), `csv` (parse and typed
//! decode), `url` (std.url parse, query, unescape), `time` (RFC 3339 parse and the
//! `time.format` pattern), `base64` (both alphabets), `hex`, `regex` (compile, and the escape
//! law), `cli` (std.cli decode), `http_request` (the server's request parser, src/stdserve.rs,
//! over a real loopback connection), `http_response` (the client's response parser,
//! src/stdhttp.rs) and `allow` (the `--allow` grant parser, src/sandbox.rs).
//!
//! `cargo test` runs a short fixed campaign of each (`DEFAULT_INPUTS` inputs, seed 1). A long one:
//!
//! ```sh
//! DRICS_PFUZZ_SECS=600 DRICS_PFUZZ_TARGET=json,csv DRICS_PFUZZ_NATIVE=1 \
//!     cargo test --release --test parser_fuzz -- --nocapture --test-threads 2
//! ```
//!
//! `DRICS_PFUZZ_SEED` picks the generator's seed (1 by default), `DRICS_PFUZZ_NATIVE=1` adds
//! native code with the sanitizers for `json`, `csv` and `cli`. Each target writes its totals to
//! `target/pfuzz/stats-<target>.json` and each finding's input to `target/pfuzz/repro/`.
//! bench/timers/PARSER_FUZZ.md says how to run it as a clock.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use drics::interp::{Engine, Interp};

const DEFAULT_INPUTS: u64 = 120;
const MAX_LEN: usize = 4096;

// ---------------------------------------------------------------- randomness

/// splitmix64, as in tests/vm_fuzz.rs.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }

    fn chance(&mut self, pct: usize) -> bool {
        self.below(100) < pct
    }
}

/// A few bytes that parsers trip on, in any target.
const ANY: &[&str] = &[
    "\0",
    "\r",
    "\n",
    "\r\n",
    "\t",
    " ",
    "\u{7f}",
    "\u{80}",
    "\u{e9}",
    "\u{200b}",
    "\u{feff}",
    "\u{fffd}",
    "\u{10ffff}",
    "\u{1f600}",
    "\\",
    "\"",
    "'",
    "%",
    "0",
    "-1",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775809",
    "1e308",
    "1e309",
    "NaN",
    "inf",
    "",
];

/// One mutation of `base`: a few edits, each a byte change, an insertion of a dictionary
/// token, a deletion, a copy, a long repetition (for depth and length), or a splice with
/// another input of the corpus.
fn mutate(rng: &mut Rng, base: &[u8], corpus: &[Vec<u8>], dict: &[&str]) -> Vec<u8> {
    let mut x = base.to_vec();
    let edits = 1 + rng.below(6);
    for _ in 0..edits {
        let at = rng.below(x.len() + 1);
        match rng.below(11) {
            0 if !x.is_empty() => {
                let i = rng.below(x.len());
                x[i] ^= 1 << rng.below(8);
            }
            1 => x.insert(at, rng.next() as u8),
            2 | 3 => {
                let t = if rng.chance(75) {
                    dict[rng.below(dict.len())]
                } else {
                    ANY[rng.below(ANY.len())]
                };
                x.splice(at..at, t.bytes());
            }
            4 if !x.is_empty() => {
                let end = (at + 1 + rng.below(16)).min(x.len());
                let start = at.min(end);
                x.drain(start..end);
            }
            5 if !x.is_empty() => {
                let start = rng.below(x.len());
                let end = (start + 1 + rng.below(32)).min(x.len());
                let piece = x[start..end].to_vec();
                let to = rng.below(x.len() + 1);
                x.splice(to..to, piece);
            }
            6 if !x.is_empty() => {
                // A piece repeated many times: deep nesting, long runs.
                let start = rng.below(x.len());
                let end = (start + 1 + rng.below(4)).min(x.len());
                let piece = x[start..end].to_vec();
                let most = if rng.chance(20) { 2000 } else { 64 };
                let times = 1 + rng.below(most);
                let mut rep = Vec::with_capacity(piece.len() * times);
                for _ in 0..times {
                    rep.extend_from_slice(&piece);
                }
                x.splice(start..start, rep);
            }
            7 if !corpus.is_empty() => {
                let other = &corpus[rng.below(corpus.len())];
                let cut = rng.below(other.len() + 1);
                x.truncate(at);
                x.extend_from_slice(&other[cut..]);
            }
            8 => x.truncate(at),
            9 if !x.is_empty() => {
                let i = rng.below(x.len());
                let j = rng.below(x.len());
                x.swap(i, j);
            }
            _ => {
                let t = dict[rng.below(dict.len())];
                let n = 1 + rng.below(3);
                for _ in 0..n {
                    x.splice(at..at, t.bytes());
                }
            }
        }
    }
    x.truncate(MAX_LEN * 4);
    x
}

/// Random bytes, drawn mostly from the target's own characters.
fn random_input(rng: &mut Rng, dict: &[&str]) -> Vec<u8> {
    let mut x = vec![];
    let n = rng.below(48);
    for _ in 0..n {
        match rng.below(4) {
            0 => x.push(rng.next() as u8),
            1 => x.push(b' ' + rng.below(95) as u8),
            _ => x.extend_from_slice(dict[rng.below(dict.len())].as_bytes()),
        }
    }
    x
}

// ---------------------------------------------------------------- targets

/// How a target runs one input: a Drics program on the engines, or Rust code.
enum Kind {
    /// A program whose `main` reads `args()` and prints a line for each. It prints `law=false`
    /// when a round-trip law fails. `native`: `drics build` takes it.
    Drics { src: &'static str, native: bool },
    /// Rust: Err is a broken law or invariant.
    Rust(fn(&[u8]) -> Result<(), String>),
}

struct Target {
    name: &'static str,
    kind: Kind,
    seeds: &'static [&'static str],
    dict: &'static [&'static str],
    /// The input is text (a Drics `Str`): invalid UTF-8 becomes U+FFFD.
    text: bool,
}

const JSON: &str = r#"import std.json

type Rec {
    id: Int
    name: Option<Str>
    tags: List<Str>
    score: Option<Float>
    big: Option<BigInt>
    meta: Map<Str, Bool>
    kind: Option<Kind>
    pair: Option<(Int, Str)>
}

enum Kind {
    A,
    B(Int),
    C(Str, List<Int>),
}

fn main() uses Io, Env {
    for s in args() {
        let r: Result<json.Value, Str> = json.decode(s)
        match r {
            Ok(v) => {
                let t = json.encode(v)
                let back: Result<json.Value, Str> = json.decode(t)
                let p: Result<json.Value, Str> = json.decode(json.pretty(v))
                print("value ${t} law=${back == Ok(v) and p == Ok(v)}")
            },
            Err(e) => print("value err ${e}"),
        }
        let typed: Result<Rec, Str> = json.decode(s)
        match typed {
            Ok(x) => {
                let t = json.encode(x)
                let back: Result<Rec, Str> = json.decode(t)
                print("rec ${t} law=${back == Ok(x)}")
            },
            Err(e) => print("rec err ${e}"),
        }
    }
}
"#;

const CSV: &str = r#"import std.csv

type Row {
    a: Str
    n: Option<Int>
    f: Option<Float>
    b: Option<Bool>
    z: Option<BigInt>
}

fn main() uses Io, Env {
    for s in args() {
        match csv.parse(s) {
            Ok(rows) => {
                let law = csv.parse(csv.format(rows)) == Ok(rows)
                print("parse ${rows} law=${law}")
            },
            Err(e) => print("parse err ${e}"),
        }
        let d: Result<List<Row>, Str> = csv.decode(s)
        match d {
            Ok(rs) => {
                let t = csv.encode(rs)
                let again: Result<List<Row>, Str> = csv.decode(t)
                let law = match again {
                    Ok(r2) => csv.encode(r2) == t and r2.len() == rs.len(),
                    Err(_) => false,
                }
                print("decode ${t} law=${law}")
            },
            Err(e) => print("decode err ${e}"),
        }
    }
}
"#;

const URL: &str = r#"import std.url

fn main() uses Io, Env {
    for s in args() {
        match url.parse(s) {
            Ok(u) => {
                let t = url.format(u)
                print("ok ${u} ${t} law=${url.parse(t) == Ok(u)}")
            },
            Err(e) => print("err ${e}"),
        }
        print("query ${url.query(s)} path ${url.path(s)} unescape ${url.unescape(s)}")
        let q = url.query(s)
        print("pairs law=${url.query(url.encode_query(q)) == q}")
        print("escape law=${url.unescape(url.escape(s)) == Ok(s)}")
    }
}
"#;

const TIME: &str = r#"import std.time

fn main() uses Io, Env {
    for s in args() {
        match time.parse_rfc3339(s) {
            Ok(t) => {
                let f = time.format_rfc3339(t)
                print("ok ${f} law=${time.parse_rfc3339(f) == Ok(t)}")
                print("utc ${time.utc(t)}")
            },
            Err(e) => print("err ${e}"),
        }
        match time.parse_rfc3339("2026-12-24T10:20:30.123456789Z") {
            Ok(t) => print("format ${time.format(time.utc(t), s)}"),
            Err(e) => print("bad ${e}"),
        }
    }
}
"#;

const BASE64: &str = r#"import std.base64

fn main() uses Io, Env {
    for s in args() {
        match base64.decode(s) {
            Ok(b) => print("ok ${b.len()} law=${base64.decode(base64.encode(b)) == Ok(b)}"),
            Err(e) => print("err ${e}"),
        }
        match base64.decode_url(s) {
            Ok(b) => print("url ${b.len()} law=${base64.decode_url(base64.encode_url(b)) == Ok(b)}"),
            Err(e) => print("url err ${e}"),
        }
        print("bytes law=${base64.decode(base64.encode(s.bytes())) == Ok(s.bytes())}")
    }
}
"#;

const HEX: &str = r#"import std.hex

fn main() uses Io, Env {
    for s in args() {
        match hex.decode(s) {
            Ok(b) => print("ok ${b.len()} law=${hex.encode(b) == s.lower() and hex.decode(hex.encode(b)) == Ok(b)}"),
            Err(e) => print("err ${e}"),
        }
        print("bytes law=${hex.decode(hex.encode(s.bytes())) == Ok(s.bytes())}")
    }
}
"#;

const REGEX: &str = r#"import std.regex

fn main() uses Io, Env {
    for s in args() {
        match regex.new(s) {
            Ok(re) => {
                let ms = regex.find_all(re, "abc 123 xyz-ABC\n\té ab\r\n")
                let parts = regex.split(re, "a,b;c")
                print("ok ${ms.len()} ${parts} ${regex.replace_all(re, "xay", "<$0>")}")
            },
            Err(e) => print("err ${e}"),
        }
        let law = match regex.new("^" + regex.escape(s) + "$") {
            Ok(re) => regex.is_match(re, s),
            Err(e) => e.contains("too big") or e.contains("larger") or e.contains("long"),
        }
        print("escape law=${law}")
    }
}
"#;

const CLI: &str = r#"import std.cli

type Opts {
    name: Str
    count: Option<Int>
    ratio: Option<Float>
    big: Option<BigInt>
    verbose: Bool
    type_: Option<Str>
    level: Option<Int>
    rest: List<Str>
}

fn spell(o: Opts) -> List<Str> {
    let mut a = []
    match o.count {
        Some(n) => a.push("--count=${n}"),
        None => {},
    }
    match o.ratio {
        Some(r) => a.push("--ratio=${r}"),
        None => {},
    }
    match o.big {
        Some(b) => a.push("--big=${b}"),
        None => {},
    }
    if o.verbose {
        a.push("--verbose")
    }
    match o.type_ {
        Some(t) => {
            a.push("--type")
            a.push(t)
        },
        None => {},
    }
    match o.level {
        Some(n) => a.push("--level=${n}"),
        None => {},
    }
    a.push("--")
    a.push(o.name)
    for r in o.rest {
        a.push(r)
    }
    a
}

fn finite(o: Opts) -> Bool {
    match o.ratio {
        Some(r) => r == r and r - r == 0.0,
        None => true,
    }
}

fn main() uses Io, Env {
    for s in args() {
        let r: Result<Opts, Str> = cli.decode(s.split("\t"))
        match r {
            Ok(o) => print("ok ${o} law=${not finite(o) or cli.decode(spell(o)) == Ok(o)}"),
            Err(e) => print("err ${e}"),
        }
    }
}
"#;

const T: &[Target] = &[
    Target {
        name: "json",
        kind: Kind::Drics {
            src: JSON,
            native: true,
        },
        seeds: &[
            r#"{"id": 1, "name": "x", "tags": ["a", "b"], "score": 1.5, "big": 123456789012345678901234567890, "meta": {"a": true}, "kind": {"B": 3}, "pair": [1, "s"]}"#,
            r#"{"id": -9223372036854775808, "tags": [], "meta": {}, "kind": "A"}"#,
            r#"{"id": 0, "tags": ["\u00e9\ud83d\ude00\n"], "meta": {"k": false}, "kind": {"C": ["s", [1, 2]]}}"#,
            r#"[1, 2.5e10, -0, -0.0, null, true, false, "\"q\\u0041\"", {"a": [[]]}, 1E-400]"#,
            "  \"just a string\\t\"  ",
            "[[[[[[[[[[[[[[[[[[[[1]]]]]]]]]]]]]]]]]]]]",
            "123456789012345678901234567890.5e-3",
            "{\"a\":1,\"a\":2}",
        ],
        dict: &[
            "{",
            "}",
            "[",
            "]",
            "\"",
            ":",
            ",",
            "null",
            "true",
            "false",
            "-",
            "0",
            "1.5",
            "1e999",
            "1E-400",
            "-0",
            "\\u",
            "\\ud800",
            "\\udc00",
            "\\u0000",
            "\\\"",
            "\\n",
            "\\/",
            ".5",
            "\"id\":",
            "\"kind\":",
            "\"meta\":{",
            "\"tags\":[",
            "\"B\"",
            "\"C\"",
            "{\"A\":1}",
            "[[[[",
            "]]]]",
            "18446744073709551616",
            "  ",
            "\u{0}",
            "\u{1f}",
        ],
        text: true,
    },
    Target {
        name: "csv",
        kind: Kind::Drics {
            src: CSV,
            native: true,
        },
        seeds: &[
            "a,n,f,b,z\nx,1,1.5,true,99\n\"q,\"\"r\",,,,\r\n",
            "a,n,f,b,z,extra\n\"two\nlines\",-3, 2.0 ,false,-123456789012345678901234567890,e\n\n",
            "z,b,a\n,,\n1,true,\"\"\n",
            "plain\n\"a\"\"b\",c\r\nd",
            "a\n",
        ],
        dict: &[
            ",",
            "\"",
            "\"\"",
            "\n",
            "\r\n",
            "\r",
            "a",
            "n",
            "f",
            "b",
            "z",
            "true",
            "false",
            "1e5",
            "NaN",
            "-0",
            "1.",
            ".5",
            " ",
            "a,n,f,b,z\n",
            ",,,,",
            "\"\n\"",
        ],
        text: true,
    },
    Target {
        name: "url",
        kind: Kind::Drics {
            src: URL,
            native: false,
        },
        seeds: &[
            "https://api.example.com:8443/v1/items?city=S%C3%A3o+Paulo&x=1#top",
            "http://[::ffff:127.0.0.1]:80/a/../b/./c?",
            "http://0x7f.1/%2e%2E/x",
            "HTTP://EXAMPLE.com\\a\\b?q=a&&b=#",
            "ws://h:65535",
            "ftp://h/%zz?%zz=%",
            "https://xn--nxasmq6b.example/",
            "/p?a=1&b=x%20y+z",
        ],
        dict: &[
            "://",
            "http",
            "https",
            "ws",
            "ftp",
            "[",
            "]",
            "::",
            ":",
            "%",
            "%2e",
            "%2E",
            "..",
            ".",
            "/",
            "\\",
            "@",
            "?",
            "#",
            "&",
            "=",
            "+",
            "xn--",
            "0x",
            "0",
            "255.255.255.256",
            "4294967296",
            "%00",
            "%ff",
            "%C3%A3",
            "\t",
            "localhost",
            "[::1]",
            "[fe80::1%25eth0]",
            "user:pass@",
            "65536",
            ":0",
        ],
        text: true,
    },
    Target {
        name: "time",
        kind: Kind::Drics {
            src: TIME,
            native: false,
        },
        seeds: &[
            "2026-12-23T09:30:00Z",
            "1985-04-12T23:20:50.52+05:30",
            "1990-12-31T23:59:60Z",
            "0001-01-01T00:00:00Z",
            "9999-12-31T23:59:59.999999999-23:59",
            "2026-02-29t00:00:00z",
            "%Y-%m-%d %H:%M:%S %a %b %j %%",
        ],
        dict: &[
            "T",
            "t",
            "Z",
            "z",
            "+",
            "-",
            ":",
            ".",
            "60",
            "24",
            "00",
            "99",
            "02-29",
            "%Y",
            "%m",
            "%d",
            "%H",
            "%M",
            "%S",
            "%a",
            "%b",
            "%j",
            "%%",
            "%",
            "%q",
            "0000000000",
            " ",
            "+00:00",
            "-00:00",
            "+24:00",
            "1000000000",
        ],
        text: true,
    },
    Target {
        name: "base64",
        kind: Kind::Drics {
            src: BASE64,
            native: false,
        },
        seeds: &[
            "aGVsbG8=",
            "aGk",
            "YQ==",
            "-_-_",
            "+/+/",
            "",
            "TWFu\nTWFu",
            "=",
            "QUJD====",
        ],
        dict: &[
            "=", "==", "+", "/", "-", "_", "\n", "A", "Q", "\u{e9}", " ", "\r\n", "AAAA",
        ],
        text: true,
    },
    Target {
        name: "hex",
        kind: Kind::Drics {
            src: HEX,
            native: false,
        },
        seeds: &["00ff", "DEADbeef", "abc", "", "0g"],
        dict: &["0", "f", "F", "a", "g", "\u{e9}", "\u{ff10}", " ", "00"],
        text: true,
    },
    Target {
        name: "regex",
        kind: Kind::Drics {
            src: REGEX,
            native: false,
        },
        seeds: &[
            "(?i)a+b*",
            "\\d{2,4}-\\w+",
            "[a-z&&[^aeiou]]",
            "(?P<n>x)|y",
            "^\\p{L}+$",
            "a{1000}",
            "(a+)+$",
            "[[:alpha:]]\\b.",
        ],
        dict: &[
            "(", ")", "[", "]", "{", "}", "*", "+", "?", "|", "\\", "\\p{", "\\P{L}", "(?", "(?i)",
            "(?P<", ">", "{99999}", "{1000}", "\\1", "^", "$", ".", "-", "&&", "~~", "--", "\\x{",
            "\\u{", "10FFFF", "}", "[:", ":]", "\\b", "\\B", "\\z", "\\A", "a",
        ],
        text: true,
    },
    Target {
        name: "cli",
        kind: Kind::Drics {
            src: CLI,
            native: true,
        },
        seeds: &[
            "--verbose\t--count=5\tname\ta\tb",
            "--count\t-3\tn",
            "--type=x\t--ratio\t2.5\t--\t--x",
            "--big=123456789012345678901234567890\t--level=1\tx",
            "--help",
            "--verbos\tx",
        ],
        dict: &[
            "\t",
            "--",
            "-",
            "=",
            "--count",
            "--ratio",
            "--big",
            "--verbose",
            "--type",
            "--name",
            "--level",
            "--rest",
            "--help",
            "-h",
            "true",
            "false",
            "1e309",
            "-0.0",
            "nan",
            "9223372036854775808",
            "--count=",
            "--verbose=",
            "_",
            "--type_",
        ],
        text: true,
    },
    Target {
        name: "http_request",
        kind: Kind::Rust(http_request),
        seeds: &[
            "GET /a?b=1 HTTP/1.1\r\nHost: x\r\n\r\n",
            "POST /p HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\nContent-Type: text/plain\r\n\r\nhello",
            "POST /c HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n5;e=1\r\nhello\r\n0\r\nT: v\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a\r\n\r\nGET /2 HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n",
            "PUT /e HTTP/1.1\r\nHost: x\r\nExpect: 100-continue\r\nContent-Length: 2\r\n\r\nok",
            "GET /old HTTP/1.0\r\n\r\n",
            "\r\n\r\nHEAD / HTTP/1.1\r\nHost: x\r\n\r\n",
        ],
        dict: &[
            "\r\n",
            "\r\n\r\n",
            "\n",
            "\r",
            " ",
            ":",
            "Host: h\r\n",
            "Content-Length: ",
            "Transfer-Encoding: chunked\r\n",
            "Transfer-Encoding: gzip, chunked\r\n",
            "Content-Length: 0\r\n",
            "Content-Length: 18446744073709551616\r\n",
            "0\r\n\r\n",
            "ffffffffffffffff",
            ";ext",
            "Connection: close\r\n",
            "Expect: 100-continue\r\n",
            "HTTP/1.0",
            "HTTP/1.1",
            "HTTP/2",
            "GET",
            "POST",
            "\t",
            "\0",
            "/",
            "*",
            "%",
        ],
        text: false,
    },
    Target {
        name: "http_response",
        kind: Kind::Rust(http_response),
        seeds: &[
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\nX: y\r\n\r\n",
            "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.1 204 No Content\r\nContent-Length: 3\r\n\r\nabc",
            "HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\nuntil the end",
            "HTTP/1.1 301 Moved\r\nLocation: http://x/\r\nContent-Length: 0\r\n\r\n",
        ],
        dict: &[
            "\r\n",
            "\r\n\r\n",
            "HTTP/1.1 ",
            "200 OK",
            "101",
            "100 Continue\r\n\r\n",
            "Content-Length: ",
            "Content-Length: 1, 1\r\n",
            "Transfer-Encoding: chunked\r\n",
            "0\r\n\r\n",
            "fffffffffffffffff\r\n",
            "5;x=y\r\n",
            ":",
            " ",
            "\n",
            "\0",
            "999",
            "-1",
        ],
        text: false,
    },
    Target {
        name: "allow",
        kind: Kind::Rust(allow),
        seeds: &[
            "Io,File:./data,Env:PORT",
            "Net:api.example.com:443,Net:[::1]:8080,Net.listen:0.0.0.0:80",
            "Proc:git,File.read:/tmp,File.write:./out",
            "Clock,Random,Net.listen:8080,Net:0x7f.1",
            "Net:[::ffff:169.254.169.254]:80,Env",
        ],
        dict: &[
            ",",
            ":",
            "Net",
            "File",
            "Env",
            "Proc",
            "Io",
            "Clock",
            "Random",
            ".read",
            ".write",
            ".listen",
            "[",
            "]",
            "::",
            "..",
            "/",
            "~",
            "0x7f.1",
            "65536",
            "0",
            "*",
            "Net:",
            "File:",
            "Proc:",
            "Env:",
            "localhost",
            "[fe80::1%eth0]",
            " ",
            "\\",
            "%2e",
        ],
        text: true,
    },
];

// ---------------------------------------------------------------- the Rust targets

fn short(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    if s.len() > 200 {
        format!("{:?}...", &s[..s.floor_char_boundary(200)])
    } else {
        format!("{s:?}")
    }
}

fn serve_limits() -> drics::stdserve::Limits {
    drics::stdserve::Limits {
        max_line: 512,
        max_head: 2048,
        max_headers: 16,
        max_body: 4096,
        read_timeout: Duration::from_secs(2),
        write_timeout: Duration::from_secs(2),
        idle_timeout: Duration::from_secs(2),
        ..Default::default()
    }
}

/// A request written back as HTTP/1.1, with its body framed by `content-length`.
fn write_request(r: &drics::stdserve::Request) -> Vec<u8> {
    let mut out = format!("{} {} HTTP/1.1\r\n", r.method, r.target).into_bytes();
    for (k, v) in &r.headers {
        if k != "content-length" && k != "transfer-encoding" && k != "expect" {
            out.extend_from_slice(format!("{k}: {v}\r\n").as_bytes());
        }
    }
    out.extend_from_slice(format!("content-length: {}\r\n\r\n", r.body.len()).as_bytes());
    out.extend_from_slice(&r.body);
    out
}

fn framing(h: &[(String, String)]) -> Vec<(String, String)> {
    h.iter()
        .filter(|(k, _)| k != "content-length" && k != "transfer-encoding" && k != "expect")
        .cloned()
        .collect()
}

fn http_request(raw: &[u8]) -> Result<(), String> {
    let limits = serve_limits();
    let got = drics::stdserve::parse_requests(raw, &limits).map_err(|e| format!("io: {e}"))?;
    for r in got {
        let Ok((req, head, keep)) = r else { continue };
        if req.method.is_empty() || !req.target.starts_with('/') {
            return Err(format!(
                "accepted method {:?} target {:?}",
                req.method, req.target
            ));
        }
        if head != (req.method == "HEAD") {
            return Err("HEAD flag wrong".into());
        }
        for (k, v) in &req.headers {
            if k.contains(['\r', '\n', ':']) || v.contains(['\r', '\n']) || k.is_empty() {
                return Err(format!("accepted header {k:?}: {v:?}"));
            }
        }
        let te = req.headers.iter().any(|(k, _)| k == "transfer-encoding");
        let cl = req.headers.iter().any(|(k, _)| k == "content-length");
        if te && cl {
            return Err("accepted both content-length and transfer-encoding".into());
        }
        if req.body.len() > limits.max_body {
            return Err("a body over the limit".into());
        }
        let hosts = req.headers.iter().filter(|(k, _)| k == "host").count();
        if hosts != 1 {
            continue;
        }
        // The law: written back, the request reads the same.
        let again = write_request(&req);
        if again.len() > limits.max_head + limits.max_body {
            continue;
        }
        let back =
            drics::stdserve::parse_requests(&again, &limits).map_err(|e| format!("io: {e}"))?;
        match back.first() {
            Some(Ok((r2, h2, k2))) => {
                let keep_ok =
                    *k2 == keep || !req.headers.iter().any(|(k, _)| k == "connection") || *k2;
                if r2.method != req.method
                    || r2.target != req.target
                    || r2.body != req.body
                    || framing(&r2.headers) != framing(&req.headers)
                    || *h2 != head
                    || !keep_ok
                {
                    return Err(format!(
                        "round trip: {req:?} wrote {} and read {r2:?}",
                        short(&again)
                    ));
                }
            }
            Some(Err(drics::stdserve::Bad::Status(431, _))) => {}
            other => {
                return Err(format!(
                    "round trip: {req:?} wrote {} and read {other:?}",
                    short(&again)
                ));
            }
        }
    }
    Ok(())
}

fn http_response(raw: &[u8]) -> Result<(), String> {
    let (max_head, max_body) = (2048, 4096);
    let whole = drics::stdhttp::parse_response(raw, usize::MAX, "GET", max_head, max_body);
    // The law: the size of each read does not change the answer.
    for step in [1, 7, 64] {
        let r = drics::stdhttp::parse_response(raw, step, "GET", max_head, max_body);
        if r != whole {
            return Err(format!("reads of {step} bytes give {r:?}, whole {whole:?}"));
        }
    }
    let head = drics::stdhttp::parse_response(raw, usize::MAX, "HEAD", max_head, max_body);
    if let Ok(h) = &head
        && !h.body.is_empty()
    {
        return Err("a body for HEAD".into());
    }
    let Ok(r) = whole else { return Ok(()) };
    if (100..200).contains(&r.status) {
        return Err(format!("a final status {}", r.status));
    }
    for (k, v) in &r.headers {
        if k.contains(['\r', '\n']) || v.contains(['\r', '\n']) {
            return Err(format!("accepted header {k:?}: {v:?}"));
        }
    }
    if r.body.len() > max_body {
        return Err("a body over the limit".into());
    }
    if r.status == 204 || r.status == 304 {
        return Ok(());
    }
    let mut again = format!("HTTP/1.1 {:03} X\r\n", r.status).into_bytes();
    for (k, v) in framing(&r.headers) {
        again.extend_from_slice(format!("{k}: {v}\r\n").as_bytes());
    }
    again.extend_from_slice(format!("content-length: {}\r\n\r\n", r.body.len()).as_bytes());
    again.extend_from_slice(&r.body);
    let back = drics::stdhttp::parse_response(&again, usize::MAX, "GET", max_head * 4, max_body);
    match back {
        Ok(b)
            if b.status == r.status
                && b.body == r.body
                && framing(&b.headers) == framing(&r.headers) =>
        {
            Ok(())
        }
        other => Err(format!(
            "round trip: {r:?} wrote {} and read {other:?}",
            short(&again)
        )),
    }
}

fn allow(raw: &[u8]) -> Result<(), String> {
    let s = String::from_utf8_lossy(raw);
    let whole = drics::sandbox::Grants::parse([s.as_ref()]);
    // The law: values add up, so one value is the same as its items given one at a time.
    let items: Vec<&str> = s.split(',').collect();
    let each = drics::sandbox::Grants::parse(items.iter().copied());
    if whole != each {
        return Err(format!("{whole:?} != {each:?}"));
    }
    if drics::sandbox::Grants::parse([s.as_ref()]) != whole {
        return Err("two parses differ".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- the engines

fn load(src: &str) -> drics::ast::Program {
    let read = |_: &Path| Ok(src.to_string());
    let l = drics::modules::load_with("/drics-parser-fuzz/main.drc", &read).expect("load");
    let errors: Vec<_> = l.diags.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "{errors:?}");
    l.prog.expect("program")
}

/// What one run of `main` shows for one input.
fn run(prog: &drics::ast::Program, engine: Engine, input: &str) -> String {
    let mut it = Interp::new(prog, false);
    it.engine = engine;
    it.args = vec![input.to_string()];
    let r = it.run_main();
    let mut out = it.output.join("\n");
    if let Err(d) = r {
        let _ = write!(out, "\nSTOP {} {}", d.code, d.msg);
    }
    out
}

// ---------------------------------------------------------------- panics and hangs

thread_local! {
    static FUZZING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PANIC: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// A panic hook that, on a fuzzing thread, keeps the message and its place instead of
/// printing them; elsewhere it is the default one.
fn quiet_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if FUZZING.with(|f| f.get()) {
                let at = info
                    .location()
                    .map(|l| format!("{}:{}", l.file(), l.line()))
                    .unwrap_or_default();
                let msg = info
                    .payload()
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| info.payload().downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                PANIC.with(|p| *p.borrow_mut() = Some(format!("panic at {at}: {msg}")));
            } else {
                default(info);
            }
        }));
    });
}

/// The input being run, and since when, for the watchdog.
type Slot = Arc<Mutex<Option<(Vec<u8>, Instant)>>>;

fn watchdog(name: &'static str, slot: Slot, limit: Duration, done: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        while !done.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(200));
            let hung = slot
                .lock()
                .ok()
                .and_then(|s| s.as_ref().filter(|(_, t)| t.elapsed() > limit).cloned());
            if let Some((input, _)) = hung {
                let file = save(name, "hang", &input);
                eprintln!(
                    "HANG: {name} ran one input for over {} ms: {} (saved to {})",
                    limit.as_millis(),
                    short(&input),
                    file.display()
                );
                std::process::exit(3);
            }
        }
    });
}

fn out_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("pfuzz")
}

fn save(name: &str, kind: &str, input: &[u8]) -> PathBuf {
    let dir = out_dir().join("repro");
    let _ = std::fs::create_dir_all(&dir);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in input {
        h = (h ^ *b as u64).wrapping_mul(0x100_0000_01b3);
    }
    let f = dir.join(format!("{name}-{kind}-{h:016x}.bin"));
    let _ = std::fs::write(&f, input);
    f
}

// ---------------------------------------------------------------- native code

struct Native {
    exe: PathBuf,
}

/// The program built with `drics build --emit-c`, then compiled with the sanitizers.
fn build_native(name: &str, src: &str) -> Result<Native, String> {
    let dir = out_dir().join(format!("native-{name}"));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("main.drc");
    std::fs::write(&file, src).map_err(|e| e.to_string())?;
    let c = dir.join("main.c");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
        .args([
            "build",
            file.to_str().unwrap(),
            "--emit-c",
            "-o",
            c.to_str().unwrap(),
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).into_owned());
    }
    let cc = drics::native::find_compiler().map_err(|d| d.msg)?;
    let rt = drics::native::runtime_lib().map_err(|d| d.msg)?;
    let exe = dir.join("main");
    let o = std::process::Command::new(&cc.program)
        .args(&cc.args)
        .args(["-std=c11", "-O1", "-g", "-fsanitize=address,undefined"])
        .args([
            "-fno-sanitize-recover=all",
            "-fno-strict-aliasing",
            "-w",
            "-o",
        ])
        .arg(&exe)
        .arg(&c)
        .arg(rt)
        .args([
            "-lgcc_s",
            "-lutil",
            "-lrt",
            "-lpthread",
            "-lm",
            "-ldl",
            "-lc",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).into_owned());
    }
    Ok(Native { exe })
}

/// The native binary's output for `inputs` as its arguments, or why it failed.
fn run_native(n: &Native, inputs: &[String], limit: Duration) -> Result<String, String> {
    // Output goes to files, not pipes: a pipe that fills up while the child runs would stop it.
    let out_file = n.exe.with_extension("out");
    let err_file = n.exe.with_extension("err");
    let mut child = std::process::Command::new(&n.exe)
        .args(inputs)
        .env("ASAN_OPTIONS", "detect_leaks=1:exitcode=97")
        .env("UBSAN_OPTIONS", "halt_on_error=1:exitcode=98")
        .env("DRICS_LEAK_CHECK", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::fs::File::create(&out_file).map_err(|e| e.to_string())?)
        .stderr(std::fs::File::create(&err_file).map_err(|e| e.to_string())?)
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break st;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("native: no answer in {} ms", limit.as_millis()));
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let out = String::from_utf8_lossy(&std::fs::read(&out_file).unwrap_or_default()).into_owned();
    let err = String::from_utf8_lossy(&std::fs::read(&err_file).unwrap_or_default()).into_owned();
    if !status.success() {
        return Err(format!("native exit {:?}: {out}{err}", status.code()));
    }
    Ok(out)
}

// ---------------------------------------------------------------- the campaign

#[derive(Default)]
struct Stats {
    inputs: u64,
    execs: u64,
    accepted: u64,
    native_inputs: u64,
    /// Finding kind and first line -> (count, the shortest input).
    findings: BTreeMap<String, (u64, Vec<u8>)>,
}

impl Stats {
    fn find(&mut self, name: &str, what: String, input: &[u8]) {
        let key = what
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(300)
            .collect::<String>();
        let e = self.findings.entry(key).or_insert((0, input.to_vec()));
        e.0 += 1;
        if input.len() < e.1.len() {
            e.1 = input.to_vec();
        }
        if e.0 == 1 {
            let f = save(name, "finding", input);
            eprintln!(
                "FINDING {name}: {what}\n  input {} (saved to {})",
                short(input),
                f.display()
            );
        }
    }
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name).ok().and_then(|v| v.parse().ok())
}

/// True if this run fuzzes `name`: DRICS_PFUZZ_TARGET lists it, or is not set.
fn selected(name: &str) -> bool {
    match std::env::var("DRICS_PFUZZ_TARGET") {
        Ok(v) if !v.is_empty() => v.split(',').any(|t| t.trim() == name),
        _ => true,
    }
}

fn campaign(name: &str) {
    if !selected(name) {
        return;
    }
    quiet_panics();
    let target = T.iter().find(|t| t.name == name).expect("target");
    let secs = env_u64("DRICS_PFUZZ_SECS");
    let max_inputs = env_u64("DRICS_PFUZZ_INPUTS").unwrap_or(if secs.is_some() {
        u64::MAX
    } else {
        DEFAULT_INPUTS
    });
    let seed = env_u64("DRICS_PFUZZ_SEED").unwrap_or(1);
    let limit = Duration::from_millis(env_u64("DRICS_PFUZZ_LIMIT_MS").unwrap_or(10_000));
    let want_native = std::env::var("DRICS_PFUZZ_NATIVE").as_deref() == Ok("1");
    let deadline = secs.map(|s| Instant::now() + Duration::from_secs(s));

    let (progs, native) = match &target.kind {
        Kind::Drics { src, native } => {
            let fast = load(src);
            let mut progs = vec![fast];
            if name == "json" {
                let mut reference = load(src);
                drics::stdjson::use_reference(&mut reference);
                progs.push(reference);
            }
            let n = if *native && want_native {
                match build_native(name, src) {
                    Ok(n) => Some(n),
                    Err(e) => panic!("native build of {name}: {e}"),
                }
            } else {
                None
            };
            (progs, n)
        }
        Kind::Rust(_) => (vec![], None),
    };

    let slot: Slot = Arc::new(Mutex::new(None));
    let done = Arc::new(AtomicBool::new(false));
    watchdog(target.name, slot.clone(), limit, done.clone());

    let mut rng = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ name.len() as u64);
    let mut corpus: Vec<Vec<u8>> = target.seeds.iter().map(|s| s.as_bytes().to_vec()).collect();
    let mut st = Stats::default();
    let mut pending: Vec<(String, String, Vec<u8>)> = vec![];
    let started = Instant::now();
    let mut k: u64 = 0;
    while k < max_inputs && deadline.is_none_or(|d| Instant::now() < d) {
        // First the seeds as they are, then mutations, and one input in five random.
        let raw: Vec<u8> = if (k as usize) < target.seeds.len() {
            target.seeds[k as usize].as_bytes().to_vec()
        } else if rng.chance(20) {
            random_input(&mut rng, target.dict)
        } else {
            let base = corpus[rng.below(corpus.len())].clone();
            mutate(&mut rng, &base, &corpus, target.dict)
        };
        k += 1;
        if secs.is_some() && k.is_multiple_of(5000) {
            eprintln!(
                "{name}: {} inputs, {} execs, {} findings, {:.0} s",
                st.inputs,
                st.execs,
                st.findings.len(),
                started.elapsed().as_secs_f64()
            );
        }
        let input: Vec<u8> = if target.text {
            String::from_utf8_lossy(&raw).into_owned().into_bytes()
        } else {
            raw
        };
        st.inputs += 1;
        *slot.lock().unwrap() = Some((input.clone(), Instant::now()));
        FUZZING.with(|f| f.set(true));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &target.kind {
            Kind::Rust(f) => {
                let r = f(&input);
                (r, vec![])
            }
            Kind::Drics { .. } => {
                let text = String::from_utf8(input.clone()).unwrap_or_default();
                let mut outs = vec![];
                for (i, p) in progs.iter().enumerate() {
                    outs.push((format!("tree{i}"), run(p, Engine::Tree, &text)));
                    outs.push((format!("vm{i}"), run(p, Engine::Vm, &text)));
                }
                (Ok(()), outs)
            }
        }));
        FUZZING.with(|f| f.set(false));
        *slot.lock().unwrap() = None;
        let (verdict, outs) = match r {
            Ok(x) => x,
            Err(_) => {
                let p = PANIC
                    .with(|p| p.borrow_mut().take())
                    .unwrap_or_else(|| "panic".into());
                st.find(name, p, &input);
                continue;
            }
        };
        st.execs += match &target.kind {
            Kind::Rust(_) => 1,
            Kind::Drics { .. } => outs.len() as u64,
        };
        if let Err(e) = verdict {
            st.find(name, format!("law: {e}"), &input);
            continue;
        }
        if outs.is_empty() {
            continue;
        }
        let first = &outs[0].1;
        for (engine, o) in &outs[1..] {
            if o != first {
                st.find(
                    name,
                    format!("mismatch {} vs {engine}:\n{first}\n---\n{o}", outs[0].0),
                    &input,
                );
            }
        }
        if let Some(line) = first.lines().find(|l| l.starts_with("STOP ")) {
            st.find(name, format!("stop: {line}"), &input);
        }
        if let Some(line) = first.lines().find(|l| l.ends_with("law=false")) {
            st.find(
                name,
                format!("law: {}", line.chars().take(300).collect::<String>()),
                &input,
            );
        }
        let ok = first.lines().any(|l| {
            l.starts_with("ok ")
                || l.starts_with("value {")
                || l.starts_with("value [")
                || l.starts_with("parse [")
                || l.starts_with("rec {")
        });
        if ok {
            st.accepted += 1;
            if corpus.len() < 512 && input.len() < MAX_LEN {
                corpus.push(input.clone());
            }
        }
        if let Some(n) = &native {
            let text = String::from_utf8(input.clone()).unwrap_or_default();
            if !text.contains('\0') {
                pending.push((text, first.clone(), input.clone()));
            }
            if pending.len() >= 64 {
                native_batch(name, n, &mut pending, &mut st, limit);
            }
        }
    }
    if let Some(n) = &native {
        native_batch(name, n, &mut pending, &mut st, limit);
    }
    done.store(true, Ordering::SeqCst);
    let secs_run = started.elapsed().as_secs_f64();
    let report = format!(
        "{{\"target\": \"{name}\", \"seed\": {seed}, \"seconds\": {secs_run:.0}, \"inputs\": {}, \"execs\": {}, \"accepted\": {}, \"native_inputs\": {}, \"findings\": {}}}\n",
        st.inputs,
        st.execs,
        st.accepted,
        st.native_inputs,
        st.findings.len()
    );
    let _ = std::fs::create_dir_all(out_dir());
    if secs.is_some() {
        let _ = std::fs::write(out_dir().join(format!("stats-{name}.json")), &report);
    }
    eprint!("{report}");
    let mut msg = String::new();
    for (what, (n, input)) in &st.findings {
        let _ = writeln!(msg, "{n} x {what}\n    shortest input: {}", short(input));
    }
    assert!(
        st.findings.is_empty(),
        "{name}: {} finding(s)\n{msg}",
        st.findings.len()
    );
}

/// Runs the pending inputs in one native process and compares each with the VM; a batch
/// that differs or fails is run again one input at a time, to find the input.
fn native_batch(
    name: &str,
    n: &Native,
    pending: &mut Vec<(String, String, Vec<u8>)>,
    st: &mut Stats,
    limit: Duration,
) {
    if pending.is_empty() {
        return;
    }
    let batch = std::mem::take(pending);
    let args: Vec<String> = batch.iter().map(|(t, _, _)| t.clone()).collect();
    let want: String = batch.iter().map(|(_, o, _)| format!("{o}\n")).collect();
    st.native_inputs += batch.len() as u64;
    st.execs += batch.len() as u64;
    match run_native(n, &args, limit * batch.len() as u32) {
        Ok(out) if out == want => return,
        _ => {}
    }
    for (text, vm, input) in &batch {
        match run_native(n, std::slice::from_ref(text), limit) {
            Ok(out) if out == format!("{vm}\n") => {}
            Ok(out) => st.find(name, format!("native mismatch:\n{vm}\n---\n{out}"), input),
            Err(e) => st.find(name, e, input),
        }
    }
}

// ---------------------------------------------------------------- one test per target

#[test]
fn fuzz_std_json_decode() {
    campaign("json");
}

#[test]
fn fuzz_std_csv_parse_and_decode() {
    campaign("csv");
}

#[test]
fn fuzz_std_url_parse() {
    campaign("url");
}

#[test]
fn fuzz_std_time_rfc3339_and_format() {
    campaign("time");
}

#[test]
fn fuzz_std_base64_decode() {
    campaign("base64");
}

#[test]
fn fuzz_std_hex_decode() {
    campaign("hex");
}

#[test]
fn fuzz_std_regex_compile() {
    campaign("regex");
}

#[test]
fn fuzz_std_cli_decode() {
    campaign("cli");
}

#[test]
fn fuzz_the_http_request_parser() {
    campaign("http_request");
}

#[test]
fn fuzz_the_http_response_parser() {
    campaign("http_response");
}

#[test]
fn fuzz_the_allow_grant_parser() {
    campaign("allow");
}

// ---------------------------------------------------------------- regressions of the findings

/// Finding 1 (http_response): a bad byte past `max_head` was "not HTTP/1.1" when the head
/// arrived at once and "larger than" when it arrived in pieces; now both are the limit.
#[test]
fn regress_a_response_head_past_the_limit_is_refused_alike_however_it_arrives() {
    let mut raw = b"HTTP/1.1 200 OK\r\nX: ".to_vec();
    raw.extend(std::iter::repeat_n(b'a', 3000));
    raw.extend_from_slice(b"\x01\r\n\r\n");
    let whole = drics::stdhttp::parse_response(&raw, usize::MAX, "GET", 2048, 4096);
    for step in [1, 3, 100] {
        assert_eq!(
            drics::stdhttp::parse_response(&raw, step, "GET", 2048, 4096),
            whole
        );
    }
    assert!(whole.unwrap_err().contains("larger than 2 KiB"));
}

/// Finding 2 (http_response): `HTTP/1.1 000` and `HTTP/1.1 004` were taken, as statuses 0 and 4.
#[test]
fn regress_a_response_status_under_100_is_refused() {
    for raw in [
        "HTTP/1.1 000 X\r\ncontent-length: 0\r\n\r\n",
        "HTTP/1.1 004 X\r\n\r\n",
    ] {
        let r = drics::stdhttp::parse_response(raw.as_bytes(), usize::MAX, "GET", 2048, 4096);
        assert!(
            r.as_ref()
                .is_err_and(|e| e.contains("is not from 100 to 999")),
            "{r:?}"
        );
    }
    let ok = drics::stdhttp::parse_response(
        b"HTTP/1.1 599 X\r\ncontent-length: 1\r\n\r\nz",
        1,
        "GET",
        2048,
        4096,
    );
    assert_eq!(ok.map(|r| (r.status, r.body)), Ok((599, b"z".to_vec())));
}

/// Finding 3 (http_response): the trailers of a chunked response had no limit in all, only
/// their unfinished line did: endless short trailer lines were read until the timeout, and
/// 2.4 KB of trailers was taken read at once but refused read a byte at a time.
#[test]
fn regress_the_trailers_of_a_chunked_response_are_limited_in_all() {
    let mut raw =
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n".to_vec();
    for i in 0..300 {
        raw.extend_from_slice(format!("t{i}: v\r\n").as_bytes());
    }
    raw.extend_from_slice(b"\r\n");
    let whole = drics::stdhttp::parse_response(&raw, usize::MAX, "GET", 2048, 4096);
    assert!(
        whole
            .as_ref()
            .is_err_and(|e| e.contains("larger than 2 KiB")),
        "{whole:?}"
    );
    for step in [1, 5, 4096] {
        assert_eq!(
            drics::stdhttp::parse_response(&raw, step, "GET", 2048, 4096),
            whole
        );
    }
    let fine =
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\nx: y\r\n\r\n";
    for step in [1, usize::MAX] {
        let r = drics::stdhttp::parse_response(fine, step, "GET", 2048, 4096);
        assert_eq!(r.map(|r| r.body), Ok(b"abc".to_vec()));
    }
}
