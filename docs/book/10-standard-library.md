# 10. A tour of the standard library

The standard library is a set of modules whose names start with `std.`. They come inside the
`drics` binary, so they need no files and no downloads. You import them like your own modules,
and use their names qualified: `import std.json`, then `json.decode(...)`. Nothing from them enters
the global namespace, so a new release can never clash with your names.

Most of them are pure. The ones with effects say so in their signatures, as everything does:
`std.fs` uses `File`, `std.random` uses `Random`, `std.http` uses `Net`, `std.proc` uses `Proc`,
and `time.now` uses `Clock`.

| Module | For |
|---|---|
| `std.json` | reading and writing JSON, straight into your own types |
| `std.csv` | reading and writing CSV |
| `std.cli` | command-line arguments straight into a record |
| `std.base64`, `std.hex` | encoding `Bytes` as text |
| `std.path` | joining and splitting paths (pure text) |
| `std.fs` | listing, walking, copying and removing files (`uses File`) |
| `std.regex` | regular expressions, in linear time |
| `std.time` | instants, durations, dates and time zones |
| `std.random` | random numbers (`uses Random`) |
| `std.hash` | SHA-256 and SHA-512 |
| `std.crypto` | HMAC, constant-time comparison, password hashing |
| `std.url` | parsing and building URLs, query strings and percent-encoding |
| `std.http` | an HTTPS client (`uses Net`) |
| `std.proc` | running programs, with no shell (`uses Proc`) |

## `std.json`

`json.decode` reads JSON into whatever type you ask for, checking it on the way. The type comes
from what the result must be, here the annotation on `let`:

```drics
import std.json

type Item {
    name: Str
    qty: Int
    note: Option<Str>
}

fn main() -> Result<Unit, Str> uses Io {
    let items: List<Item> = json.decode("[{\"name\": \"pen\", \"qty\": 2}]")?
    print(items[0].name)      // output: pen
    print(json.encode(items)) // output: [{"name":"pen","qty":2,"note":null}]
    let bad: Result<Item, Str> = json.decode("{\"name\": \"pen\", \"qty\": \"two\"}")
    print(bad) // output: Err("at /qty: expected Int, found Str \"two\" (line 1, column 24)")
    Ok(())
}
```

An `Option` field may be missing, unknown keys are ignored, and errors say where they are (as a
JSON Pointer, `/qty`). `json.pretty` indents the output. For JSON of unknown shape, decode into
`json.Value` and `match` on its variants (`Null`, `Bool`, `Int`, `Str`, `Arr`, `Obj`, ...).
A field named `type_` reads and writes the key `"type"`, since `type` is a keyword.

## `std.csv`

`csv.decode` reads rows into records; the first row names the fields. `csv.parse` gives plain
lists of strings, and `csv.encode` and `csv.format` write CSV:

```drics
import std.csv

type Sale {
    region: Str
    amount: Int
}

fn main() -> Result<Unit, Str> uses Io {
    let sales: List<Sale> = csv.decode("region,amount\nwest,10\neast,5\nwest,7\n")?
    let west = sales.filter(fn(s) { s.region == "west" }).sum_by(fn(s) { s.amount })
    print(west)                       // output: 17
    print(csv.parse("a,\"b, c\"\n")?) // output: [["a", "b, c"]]
    Ok(())
}
```

A bad cell gives an error such as `line 3, column amount: expected Int, found "x"`.

## `std.cli`

`cli.decode` reads command-line arguments into a record, as `json.decode` reads JSON. In a
program, give it `args()`, which needs `Env`; here it gets a list, as the program would from
`drics run grep.drc -- --ignore-case --max-count 5 ERR a.log b.log`:

```drics
import std.cli

type Opts {
    pattern: Str
    max_count: Option<Int>
    ignore_case: Bool
    files: List<Str>
}

fn main() -> Result<Unit, Str> uses Io {
    let words = ["--ignore-case", "--max-count", "5", "ERR", "a.log", "b.log"]
    let o: Opts = cli.decode(words)?
    print(o.pattern)   // output: ERR
    print(o.max_count) // output: Some(5)
    print(o.files)     // output: ["a.log", "b.log"]
    let typo: Result<Opts, Str> = cli.decode(["--ignore-cas", "x"])
    print(typo) // output: Err("cli: unknown flag `--ignore-cas`; did you mean `--ignore-case`? The flags are --pattern, --max-count, --ignore-case.")
    Ok(())
}
```

`--name=v` and `--name v` both set the field `name`, and a `-` in a flag is read as `_`. A `Bool`
field is a switch, false when left out. An `Option` field may be left out. The last field, if it
is a `List<Str>`, takes the positional arguments, and every other `Str` field that no flag sets is
positional too, in order (here `pattern`). After `--`, every argument is positional. `--help`
gives `Err` with the text of `cli.usage`, which lists the flags. `cli.usage` takes any value of
the record type, because Drics has no way yet to name a type at a call (`cli.usage(o)`).

## `std.base64` and `std.hex`

```drics
import std.base64
import std.hex

fn main() -> Result<Unit, Str> uses Io {
    let b = "hi!".bytes()
    print(base64.encode(b))               // output: aGkh
    print(hex.encode(b))                  // output: 686921
    print(base64.decode("aGkh")?.utf8()?) // output: hi!
    Ok(())
}
```

`base64.encode_url` and `decode_url` use the URL-safe alphabet without padding.

## `std.path`

Pure functions on `/`-separated text. They never touch the disk:

```drics
import std.path

fn main() uses Io {
    let p = path.join("docs/book", "intro.md")
    print(p)                                  // output: docs/book/intro.md
    print(path.ext(p))                        // output: .md
    print(path.stem(p))                       // output: intro
    print(path.parent(p))                     // output: docs/book
    print(path.normalize("a/./b/../c/"))      // output: a/c
    print(path.glob_match("docs/**/*.md", p)) // output: true
}
```

## `std.fs`

Every function uses `File`, so `--allow File:...` (chapter 7) controls it, and the trace records
it. Text files are still read with `read_file` and written with `write_file`.

<!-- book: as=notes/a.md -->
```text
# A
```

<!-- book: as=notes/sub/b.md -->
```text
# B
```

```drics
import std.fs
import std.path

fn markdown_files(dir: Str) -> Result<List<Str>, Str> uses File {
    let mut out = []
    for entry in fs.walk(dir)? {
        let p = entry?
        if path.ext(p) == ".md" {
            out.push(p)
        }
    }
    Ok(out)
}

fn main() -> Result<Unit, Str> uses Io, File {
    print(markdown_files("notes")?)      // output: ["notes/a.md", "notes/sub/b.md"]
    print(fs.exists("notes/missing.md")) // output: false
    Ok(())
}
```

`fs.walk` lists every path under a folder, sorted, and never follows links. Its errors are short and
regular: `notes/x.md: not found`, `permission denied`, `already exists`, and so on. The module also
has `list`, `stat`, `make_dir`, `remove`, `remove_tree`, `rename`, `copy`, `read_bytes`,
`write_bytes`, `append` and `temp_dir`.

## `std.regex`

Regular expressions in RE2 syntax. Matching always takes linear time, so a pattern can never hang
your program; the price is no backreferences and no look-around. These are module functions:
`regex.find(re, text)`, not `re.find(text)`.

```drics
import std.regex

fn main() -> Result<Unit, Str> uses Io {
    let re = regex.new("(?P<key>\\w+)=(?P<value>\\d+)")?
    let found = regex.find_all(re, "a=1, b=22, c=x")
    print(found.map(fn(m) { m.named["key"] }))         // output: ["a", "b"]
    print(regex.replace_all(re, "x=5", "$value=$key")) // output: 5=x
    print(regex.is_match(re, "nothing here"))          // output: false
    Ok(())
}
```

In a string literal each backslash is doubled (`"\\d+"`). A literal pattern that is not valid is
caught by `drics check` (E700), before the program runs.

## `std.time`

Instants, durations, calendar dates and named time zones. The time zone database is built in, so
conversions are pure and give the same answer on every machine. Only reading the clock is an
effect:

```drics
import std.time

fn main() -> Result<Unit, Str> uses Io {
    let t = time.parse_rfc3339("2026-03-29T07:00:00Z")?
    let berlin = time.in_zone(t, "Europe/Berlin")?
    print(time.format(berlin, "%a %H:%M in Berlin")?) // output: Sun 09:00 in Berlin
    let later = time.add(t, time.hours(36))
    print(time.format_rfc3339(later)) // output: 2026-03-30T19:00:00Z
    let d = time.date(2026, 12, 23)?
    print(time.weekday(d))                              // output: 3
    print(time.days_between(d, time.date(2027, 1, 1)?)) // output: 9
    Ok(())
}
```

`time.now()` (`uses Clock`) gives the current `Instant`. `drics run --clock ...` fakes it
(chapter 8).

## `std.random`

Every draw is `uses Random`, so a pure function never sees one, and `--seed` makes runs
repeatable:

<!-- book: run="--seed 7" -->
```drics
import std.random

fn main() uses Io, Random {
    let die = random.int(1, 7)
    print(die >= 1 and die <= 6)           // output: true
    print(random.shuffle([1, 2, 3]).len()) // output: 3
    print(random.uuid().len())             // output: 36
}
```

`random.token(16)` makes a secret token. Tokens are never seeded outside `drics test`, even with
`--seed`, and traces store only their hash. For pure, seeded sequences (simulations, games), use
`random.seeded(n)` and `random.next_int(g, lo, hi)`, which return the next generator along with the
number.

## `std.hash`

```drics
import std.hash
import std.hex

fn main() uses Io {
    print(hex.encode(hash.sha256("abc".bytes()))) // output: ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
}
```

`hash.sha512` is there too, and `hash.legacy_sha1` for old protocols such as git (not for
security). There is no MD5.

## `std.crypto`

```drics
import std.crypto
import std.hex

fn sign(key: Str, message: Str) -> Str {
    hex.encode(crypto.hmac_sha256(key.bytes(), message.bytes()))
}

fn main() uses Io, Random {
    let mac = crypto.hmac_sha256("key".bytes(), "hello".bytes())
    let again = crypto.hmac_sha256("key".bytes(), "hello".bytes())
    print(crypto.equal(mac, again))   // output: true
    print(sign("key", "hello").len()) // output: 64
    let stored = crypto.password_hash("correct horse")
    print(crypto.password_verify("correct horse", stored)) // output: true
    print(crypto.password_verify("wrong", stored))         // output: false
}
```

- Compare MACs, tokens and hashes with `crypto.equal`, which takes constant time, not `==`.
- `crypto.password_hash` uses Argon2id with a random salt (so it `uses Random`), and returns a
  standard `$argon2id$...` string to store. Check a password with `crypto.password_verify`.
- There are no raw ciphers on purpose.

## `std.url`

`url.parse` reads a URL the way browsers do (the WHATWG URL Standard), and `url.format` writes it
back:

```drics
import std.url

fn main() -> Result<Unit, Str> uses Io {
    let u = url.parse("HTTPS://Example.COM:443/a/./b/../c?q=caf%C3%A9&n=1#top")?
    print(u.host)                                             // output: example.com
    print(u.port)                                             // output: None
    print(u.path)                                             // output: /a/c
    print(u.query)                                            // output: [("q", "café"), ("n", "1")]
    print(url.format(u))                                      // output: https://example.com/a/c?q=caf%C3%A9&n=1#top
    print(url.parse("http://0x7f.1/")?.host)                  // output: 127.0.0.1
    print(url.encode_query([("q", "a b&c"), ("lang", "en")])) // output: q=a+b%26c&lang=en
    print(url.escape("a b/c"))                                // output: a%20b%2Fc
    print(url.parse("https://user:pw@example.com/").is_err()) // output: true
    Ok(())
}
```

The host comes out lowercased, the default port is dropped, and `.` and `..` are folded, so two
spellings of one URL compare equal after `parse`. A URL with a user name or password is an `Err`:
credentials in a URL end up in logs, so send them in a header instead. Only `http`, `https`, `ws`,
`wss` and `ftp` URLs parse.

## `std.http`

`std.http` is an HTTPS client. `http.request` makes a `Request` record that you can change, and
`http.send` sends it:

<!-- book: as=weather.drc -->
```drics
import std.http

pub type Weather {
    temp: Int
    sky: Str
}

pub fn weather(city: Str, key: Str) -> Result<Weather, Str> uses Net {
    let mut req = http.request("GET", "https://api.example.com/weather/" + city)
    req.headers.push(("authorization", "Bearer " + key))
    req.timeout_ms = 5000
    let resp = http.send(req)?
    if resp.status != 200 {
        return Err("the weather service answered ${resp.status}")
    }
    http.json(resp.body)
}
```

Any status, 404 and 500 included, is an `Ok`: the server answered. An `Err` means it did not: no
connection, a bad certificate, or the timeout (30 seconds unless you set `timeout_ms`).
`http.with_json(req, value)` sets a JSON body, and `http.send_all` sends a list of requests in
parallel. For a body that is text, `http.text(resp)` gives it as a `Str`, or an `Err` if it is not
valid UTF-8 (`resp.body.to_str()` would show the bytes, not the text):

<!-- book: as=page.drc -->
```drics
import std.http

fn main() -> Result<Unit, Str> uses Io {
    let ok = http.Response { status: 200, headers: [], body: "<h1>hi</h1>".bytes() }
    print(http.text(ok)?) // output: <h1>hi</h1>
    let bad = http.Response { status: 200, headers: [], body: Bytes.from_list([104, 255]) }
    print(http.text(bad)) // output: Err("http: the body is not text: invalid UTF-8 at byte 1")
    Ok(())
}
```

The client is built for code you did not write:

- It speaks **HTTPS**, and checks certificates against Mozilla's roots, built in. Plain `http://`
  works only to a host that a `Net:HOST` grant names.
- It **refuses private addresses** (R703): loopback, the local network, and the cloud metadata
  service at 169.254.169.254, however the address is written, and also when a public name
  resolves to one, or a redirect points at one. To reach a server on your own machine, grant its
  exact address and port: `--allow Net:127.0.0.1:8080`.
- It follows at most 5 redirects, checking each, and never from `https` to `http`.
- Bodies over 64 MiB and headers over 64 KiB stop the program (R704, R705).
- A trace keeps `authorization` and `cookie` headers only as a hash.

`drics test` never reaches the network on its own: a test that needs `Net` is E440 unless you
grant the host or answer its calls from a trace. A trace is the easiest fixture. `--fakes` matches a call by
its method, URL and body, so the key the test sends does not matter (a body is a list of bytes):

<!-- book: as=weather.json -->
```json
{"drics_trace":1,"events":[
  {"call":"http.send","effect":"Net","args":["GET","https://api.example.com/weather/oslo",[],{"Bytes":[]},5000],
   "result":{"Ok":{"Tuple":[200,[],{"Bytes":[123,34,116,101,109,112,34,58,50,49,44,34,115,107,121,34,58,34,99,108,101,97,114,34,125]}]}}}
]}
```

<!-- book: as=weather_test.drc test="--fakes weather.json" -->
```drics
import weather

test "reads the weather" uses Net {
    let w = weather.weather("oslo", "test-key")
    expect w == Ok(weather.Weather { temp: 21, sky: "clear" })
}
```

```console
$ drics test weather_test.drc --fakes weather.json
1 passed, 0 failed
$ drics test weather_test.drc
error[E440]: this test needs `Net`, which `drics test` does not grant unless asked
...
```

Record such a trace from a real run with `drics run --record` (chapter 8).

## Serving HTTP

`http.serve` turns a function from `http.Request` to `http.Response` into a server, and
`http.serve_state` threads a value through the calls, here a counter. The handler is a plain
function, so a test calls it with a request it builds, with no socket and no grant:

<!-- book: as=hits.drc -->
```drics
import std.http
import std.url

pub fn handle(n: Int, req: http.Request) -> (Int, http.Response) {
    match (req.method, url.path(req.url)) {
        ("POST", "/hits") => (n + 1, http.respond(201, "hit ${n + 1}")),
        ("GET", "/hits") => (n, http.respond_json(200, n)),
        (_, "/hits") => (n, http.respond(405, "use GET or POST")),
        _ => (n, http.respond(404, "no such page")),
    }
}

fn main() -> Result<Unit, Str> uses Net {
    let mut l = http.limits()
    l.max_requests = 3
    http.serve_state_with("127.0.0.1:0", l, 0, handle)
}

test "a post counts" {
    let (n, resp) = handle(0, http.request("POST", "/hits"))
    expect n == 1 and resp.status == 201
}

test "other pages are 404" {
    let (n, resp) = handle(5, http.request("GET", "/nope"))
    expect n == 5 and resp.status == 404
}
```

```console
$ drics test hits.drc
2 passed, 0 failed
```

`req.url` is the request's target, such as `/hits?x=1`: `url.path` and `url.query` take it apart.
Port 0 lets the system choose a free port, and the run says which on stderr (`http.serve:
listening on http://127.0.0.1:41234`). Requests are handled one at a time, in order, while the
server reads and writes many connections at once. It is built to face clients you do not trust:

- It listens on **loopback** unless a grant names another address (chapter 7).
- Every request has **limits**: 8 KiB for the request line, 64 KiB and 256 lines for the headers,
  64 MiB for the body, 30 seconds to arrive whole once it has started (so a client that sends one
  byte a second is cut off), 128 connections at a time. `http.limits()` gives them as a record,
  and `serve_with` or `serve_state_with` takes a changed one; `max_requests`, as above, ends the
  server cleanly after that many requests, which this example uses to stop after three.
- The parser is **strict**: a request that two servers could read differently, such as one with
  both `content-length` and `transfer-encoding`, is refused with 400 before your handler sees it.
- A response is **checked** before it is sent: a header value with a line break cannot add
  headers, and the server writes `content-length` itself.

The journal records what came in and what went out, so a trace of a session is a test of the whole
server: `drics replay` feeds the recorded requests to the handler, with no socket, and checks every
response. This trace is three requests to the program above:

<!-- book: as=hits.json -->
```json
{"drics_trace":1,"events":[
  {"call":"http.listen","effect":"Net","args":["127.0.0.1:0",8192,65536,256,67108864,30000,30000,5000,128,100,3],"result":{"Ok":{"$handle":["http.Server",1]}}},
  {"call":"http.next","effect":"Net","args":[{"$handle":["http.Server",1]}],"result":{"Ok":{"Some":{"Tuple":[1,"POST","/hits",[{"Tuple":["host","localhost"]}],{"Bytes":[]}]}}}},
  {"call":"http.reply","effect":"Net","args":[{"$handle":["http.Server",1]},1,201,[{"Tuple":["content-type","text/plain; charset=utf-8"]}],{"Bytes":[104,105,116,32,49]}],"result":{"Ok":null}},
  {"call":"http.next","effect":"Net","args":[{"$handle":["http.Server",1]}],"result":{"Ok":{"Some":{"Tuple":[2,"GET","/hits",[{"Tuple":["host","localhost"]}],{"Bytes":[]}]}}}},
  {"call":"http.reply","effect":"Net","args":[{"$handle":["http.Server",1]},2,200,[{"Tuple":["content-type","application/json"]}],{"Bytes":[49]}],"result":{"Ok":null}},
  {"call":"http.next","effect":"Net","args":[{"$handle":["http.Server",1]}],"result":{"Ok":{"Some":{"Tuple":[3,"GET","/x",[{"Tuple":["host","localhost"]}],{"Bytes":[]}]}}}},
  {"call":"http.reply","effect":"Net","args":[{"$handle":["http.Server",1]},3,404,[{"Tuple":["content-type","text/plain; charset=utf-8"]}],{"Bytes":[110,111,32,115,117,99,104,32,112,97,103,101]}],"result":{"Ok":null}},
  {"call":"http.next","effect":"Net","args":[{"$handle":["http.Server",1]}],"result":{"Ok":{"None":null}}}
]}
```

```console
$ drics replay hits.drc hits.json --check
replay: matches the trace (8 of 8 effect call(s))
```

Change what the handler answers and the replay stops at the first response that differs (R016).
A request that carried an `authorization` or `cookie` header is kept in the trace only as a hash,
so a replay of it stops with R700: test such a handler by calling it. The server speaks plain HTTP;
put it behind a proxy that does TLS. `programs/todo` is a complete REST API built this way.

## `std.tcp`

`std.tcp` is for protocols that are not HTTP: `tcp.connect(host, port)` gives a `tcp.Conn`,
`tcp.write(c, bytes)` sends, and `tcp.read(c, max)` gives what arrived, empty once the other side
has closed. Connecting follows the HTTP client's rules: no loopback or private address unless a
grant names it exactly, and `tcp.connect_tls` checks the certificate. `tcp.listen` and
`tcp.accept` follow the server's. Every call has a timeout (30 seconds, or the `_timeout` form).

<!-- book: as=finger.drc -->
```drics
import std.tcp

pub fn ask(host: Str, line: Str) -> Result<Str, Str> uses Net {
    let c = tcp.connect(host, 79)?
    tcp.write(c, (line + "\r\n").bytes())?
    let mut out = ""
    let mut part = tcp.read(c, 4096)?
    while not part.is_empty() {
        out = out + part.utf8()?
        part = tcp.read(c, 4096)?
    }
    tcp.close(c)
    Ok(out)
}
```

## `std.proc`

`std.proc` runs a program and waits for it. `proc.command` makes a `Command` record that you can
change, and `proc.run` runs it:

<!-- book: as=lines.drc -->
```drics
import std.proc

pub fn lines(path: Str) -> Result<Int, Str> uses Proc {
    let out = proc.run(proc.command("wc", ["-l", "--", path]))?
    if out.code != 0 {
        return Err(out.stderr.trim())
    }
    out.stdout.trim().split(" ")[0].parse_int()
}
```

Any exit is an `Ok`, with the code in `out.code` (or 128 + the signal, which is also in
`out.signal`); an `Err` means the program did not start. It is built so that what you pass cannot
become a command:

- There is **no shell**. The program and its arguments are a list, given to the operating system
  as they are: a file named `a; rm -rf ~` is one argument, and `;`, `|`, `$()` and backticks are
  plain characters. There is no function that takes a command line. Put `--` before arguments that
  come from users, as above, so that a file named `-x` is not read as an option.
- The **environment starts empty**. The program sees only the variables in `c.env`, plus `PATH`
  if you set `c.inherit_path = true`; your own secrets in the environment never reach it.
- A bare name such as `wc` is looked up on the absolute entries of `PATH`, never in the current
  directory. A relative path such as `./tool` stops the run (R710).
- It has a **timeout** (`timeout_ms`, 30 seconds by default) that kills the program and everything
  it started, and a limit on each of stdout and stderr (`max_output`, 16 MiB; R709 over it).
- `c.secret.push(token)` keeps a value out of traces, in the arguments, the environment and the
  output; so do variables named like `API_KEY` or `GITHUB_TOKEN`.

Under `--allow`, grant each program: `--allow Proc:wc` looks `wc` up once, when the run starts,
and runs that file; the working directory must be inside a `File` grant (chapter 7). As with
`Net`, `drics test` does not run programs on its own, and a trace makes the easiest fixture.
`--fakes` matches a call by its program and arguments:

<!-- book: as=lines.json -->
```json
{"drics_trace":1,"events":[
  {"call":"proc.run","effect":"Proc","args":["wc",["-l","--","notes.txt"],[],false,{"None":null},{"Bytes":[]},30000,16777216,[]],
   "result":{"Ok":{"Tuple":[0,{"None":null},"3 notes.txt\n","",false,false]}}}
]}
```

<!-- book: as=lines_test.drc test="--fakes lines.json" -->
```drics
import lines

test "counts the lines" uses Proc {
    expect lines.lines("notes.txt") == Ok(3)
}
```

```console
$ drics test lines_test.drc --fakes lines.json
1 passed, 0 failed
$ drics test lines_test.drc
error[E440]: this test needs `Proc`, which `drics test` does not grant unless asked
...
```
