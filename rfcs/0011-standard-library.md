# RFC 0011: The standard library

- **Status:** draft (December 23, 2026). Design only: nothing in it is built, and no code was written
- **Approved:** by Hardik on December 23, 2026 ("approve and continue"), with every open question taking the recommended answer.
  for it. Every decision below waits for Hardik.
- **Area:** standard library, runtime, tooling (the sandbox grants and the trace format)
- **Edition:** no. Every addition is new: new modules under `std.`, new built-in functions and methods,
  two new effect labels, a new built-in type `Bytes` (and `Set`), and a new bound `Data`. No program in
  this repository changes meaning (checked with grep over `examples/`, `programs/`, `tests/` and
  `bench/`: no `.drc` file defines a type `Bytes`, `Set` or `Data`). A program elsewhere that defines
  `type Set` or `type Bytes` would get E011, because built-in types cannot be shadowed (see
  Compatibility).
- **Trusted base touched** (AGENTS.md). Hardik must read all of these:
  - **Two new effect labels, `Proc` and `Random`**, and the effect label of every new built-in
    (Section 3; the full list is in Appendix A).
  - **A new type bound, `Data`**, which affects typing (Section 4.1, `docs/CORE_CALCULUS.md`).
  - **New sandbox grants**: `File.read:`, `File.write:`, `Net:host:port`, `Net.listen:`, `Proc:`
    (Section 3.3).
  - **Trace format version 2** (Section 3.4).
  - **New error codes** in E700–E749, W700–W719 and R700–R719 (Section 12).
  - **Public syntax**: one new contextual keyword, `intrinsic`, allowed only inside `std` (Section 2.3).
  - **Security**: Net and Proc are the largest new ways out of the sandbox (Section 11).
  - **New Rust dependencies** for TLS, crypto and regex. Today the crate has none (Section 2.5).

## Summary

Drics can check effects, sandbox a run, and record and replay it. But a program can only print,
read and write whole files, read the clock and read environment variables. Real CLI tools, backend
services and agents also need JSON, regular expressions, dates, directories, processes, HTTP, random
numbers, hashes and encodings. This RFC proposes the standard library that covers them:

- **Sixteen modules under `std.`**, imported with RFC 0009's `import std.json`, which binds `json`.
  Any module that touches the outside world does so through a short list of effectful
  **intrinsics** (Appendix A). Each one has an effect label, a sandbox check and a journal event.
  Everything else is pure, and much of it is written in Drics itself.
- **Seven effect labels in all, two of them new.** `Proc` is for starting processes, because a child
  process escapes every other rule. `Random` is for entropy, because randomness is what would
  otherwise break replay, `--props` and the purity of contracts. The rest fit the five labels that
  exist: HTTP and TCP are `Net`, directories are `File`, `sleep` is `Clock`, and arguments are `Env`.
- **Every failure is a `Result<T, Str>`**, as `read_file` already is. A 404 response, or a non-zero
  exit code, is an `Ok` value with the status or code in it, and not an error.
- **Typed JSON and CSV through one new bound, `Data`.** `let o: Order = json.decode(text)?` decodes
  into a record. If it fails, the error carries the place as a JSON Pointer:
  `at /items/3/price: expected Int, found Str "12"`.
- **A regular-expression engine that runs in linear time**, with the RE2 syntax that models already
  know. Patterns with backreferences, look-around, or catastrophic backtracking cannot be written.
- **Crypto and TLS only from audited libraries**: ring (or aws-lc-rs) and rustls. Nothing is
  written by hand. Primitives that are easy to misuse are left out.
- **Deterministic by construction.** Every new effect is in the trace. `drics test` seeds `Random`
  and denies `Net` and `Proc` by default. An HTTP handler is a plain function, so it can be tested
  and `--props`-checked with no socket. A recorded server run replays as a regression test.

The rollout is ten patch releases, **0.9.10 to 0.9.19**. They start after RFC 0010's native
stages, and each stage ships on the VM and in native code together.

## Motivation

1. **The benchmarks run into the missing library.** DricsBench Runs 8 to 10 (bench/RESULTS.md) put
   Drics at the ceiling on the 55 tasks: 165/165 first try in Run 10, at 1.21 times Python's cost.
   But those tasks are self-contained on purpose. Task 053 forbids `RegExp` in TypeScript and `re` in
   Python (bench/multi/RESULTS.md), because Drics has no regex. No task reads JSON, calls an API, lists
   a directory or runs `git`, because Drics cannot. The agent study of Run 9 found that "Drics has no
   network effect" (bench/agent2/RESULTS.md). The first real programs (`programs/loglens`,
   `programs/todo`) each hand-write a parser for what a library would have parsed.
2. **The plan promises it.** PLAN §4.8 lists "HTTP and JSON in `std`" for AI agents at 1.0. It also
   lists "files, processes, sockets, HTTP" for command-line tools and backends, both at 1.0.
   PRODUCTION §9 lists the libraries the project maintains for 1.0. Those are HTTP server and client,
   JSON, command-line parsing, logging, time and dates, and "cryptography through the FFI to a vetted
   library rather than a new implementation". §14 requires "standard library API docs".
3. **Effects are only as useful as the operations they label.** The case for `--allow` and the
   journal is that a reviewer or agent can see what code does from its signature. That claim is
   tested only when code can do something dangerous. `Net` has been a reserved label with no
   built-in since v0.6 ([effects.net]).
4. **Each library choice is a security choice.** If the regex engine backtracks, every server that
   takes a pattern can be taken down. That happened to Cloudflare on July 2, 2019: one WAF rule
   backtracked and exhausted CPU worldwide for 27 minutes. If the HTTP client follows a redirect to
   `169.254.169.254`, a narrow `Net` grant means nothing. If the trace records the `Authorization`
   header, every shared trace leaks a key. These must be designed, not discovered.
5. **Models write the code.** Every name, signature and error message is part of the prompt. Run 5 and
   Run 10 showed that the guide's size and accuracy move both cost and pass rate. The library has to
   fit in the compact guide and offer one obvious way to do each thing.

## Design

### 1. Principles for the library

1. **One obvious way.** There is one function per job, named as Go or Python would name it:
   `json.decode`, `regex.find`, `http.get`, `fs.list`, `time.now`. There are no aliases. When an old
   prelude function already does the job, the module does not repeat it: `read_file` stays, and
   there is no `fs.read`.
2. **Values, not objects.** Drics has no user methods, so library types are records and enums, and
   operations are module functions: `regex.find(re, text)`, not `re.find(text)`. A record has public
   fields that a model can read in `drics context`. A few types are **opaque** (`regex.Regex`,
   `tcp.Conn`): their fields are hidden, because they hold a compiled program or an OS handle.
3. **`Result<T, Str>` for failure.** Errors are text that starts with where the error is, then what
   went wrong: `"data/x.json: not found"` or `"at /items/3: expected Int, found Str \"x\""`. That
   matches `read_file`, works with `?` in every `main -> Result<Unit, Str>` without a conversion,
   and costs the fewest tokens. When a caller routinely needs to branch on one case, that case goes
   in the type instead. `fs.stat` returns `Ok(None)` for a missing file. `http.send` returns
   `Ok(response)` for any status. `proc.run` returns `Ok(output)` for any exit code.
4. **Effects in every signature, from the small fixed set.** No module brings its own effect. A
   label is added only when no existing label can carry its risk (Section 3.1).
5. **Pure where possible, and written in Drics where possible.** JSON, CSV, base64, hex, paths, URLs
   and argument parsing are pure Drics code under `std/`. So they behave the same on the VM and in
   native code by construction, `--props` can test them, and the language gets used on itself.
   Code that needs an OS call, or code that must not be home-made (regex engine, crypto, TLS, time
   zone data), is a Rust intrinsic.
6. **Deterministic output.** Directory listings are sorted. Map keys are ordered, as all Drics maps
   are. `json.encode` sorts object keys. `send_all` returns results in the order of its input. A trace
   recorded twice from the same inputs is the same trace.
7. **Safe defaults with no off switch in v1.** TLS certificates are always verified. Processes never
   run through a shell. Response bodies, JSON depth and regex size have limits. Credential headers
   are redacted in traces unless recording is asked to keep them.

### 2. Module layout and mechanism

#### 2.1 The `std` prefix

RFC 0009 open question 12 asked whether standard modules should live under a prefix. This RFC
proposes **yes**: `import std.json` loads the toolchain's `std/json.drc` and binds `json`, by RFC
0009's last-segment rule. The prefix keeps the root namespace for the user. A program can have its
own `json.drc`, and the only reserved top-level name is `std`. A local module or directory named
`std` is E613, which already exists. `import std.jsno` is E600, with "did you mean `std.json`?" and
the list of standard modules.

| Module | Effect | What it covers |
|---|---|---|
| *(prelude, no import)* | as listed | `print`, `eprint`, `read_file`, `write_file`, `now_ms`, `env_var` (unchanged); new: `args`, `read_line`, `read_stdin`, `env_vars`, `cwd`, `exit` (Section 9) |
| `std.json` | pure | `Value`, `decode`, `encode`, `pretty`, `pointer` |
| `std.csv` | pure | `parse`, `decode`, `format`, `encode` |
| `std.base64`, `std.hex` | pure | `encode`, `decode` (and URL-safe base64) |
| `std.regex` | pure | `new`, `is_match`, `find`, `find_all`, `captures`, `replace_all`, `split`, `escape` |
| `std.time` | `Clock` (now, sleep), `Env` (local zone); the rest pure | `Instant`, `Duration`, `Date`, `DateTime`, RFC 3339, zones |
| `std.random` | `Random` | `int`, `float`, `bytes`, `shuffle`, `pick`, `uuid`, `token`; pure `Rng` |
| `std.path` | pure | `join`, `parent`, `name`, `stem`, `ext`, `normalize`, `glob_match` |
| `std.fs` | `File` | `list`, `walk`, `stat`, `exists`, `make_dir`, `remove`, `remove_tree`, `rename`, `copy`, `read_bytes`, `write_bytes`, `append`, `temp_dir` |
| `std.proc` | `Proc` | `command`, `run` |
| `std.url` | pure | `parse`, `query`, `encode_query`, `escape` |
| `std.http` | `Net` | client `request`, `with_json`, `send`, `send_all`, `get`, `json`, `header`; server `serve`, `serve_state`; helpers |
| `std.tcp` | `Net` | `connect`, `connect_tls`, `listen`, `accept`, `read`, `write`, `close` |
| `std.hash` | pure | `sha256`, `sha512`, `legacy_sha1`, `legacy_md5` |
| `std.crypto` | pure, and `Random` for salts | `hmac_sha256`, `equal`, `password_hash`, `password_verify` |
| `std.cli` | pure | `decode` arguments into a record, `usage` |

Nothing outside this table is in scope. Databases (`Db`, PLAN §4.2), logging and metrics, compression,
UDP, WebSockets, HTTP/2, streaming process pipes and concurrency (RFC 0002) each need their own RFC.

#### 2.2 Where the code lives

The standard library ships inside the `drics` binary as Drics source, embedded with `include_str!`:
`std/json.drc`, `std/http.drc`, and so on. The module loader resolves `std.*` paths to that source
before it looks under the program root. These files are ordinary modules with `pub` items, so
`drics context std.http` prints their signatures and contracts. RFC 0007 measured signatures at
about 19% of the source's tokens. That is how a model learns the library: from the source, on
demand, not from a long guide.

#### 2.3 Intrinsics: the only way out of the library

A standard module reaches Rust through `intrinsic fn` declarations, which have a signature and no
body:

```drics
// std/http.drc (excerpt)
intrinsic fn __http_send(method: Str, url: Str, headers: List<(Str, Str)>, body: Bytes,
                         timeout_ms: Int) -> Result<(Int, List<(Str, Str)>, Bytes), Str> uses Net

pub fn send(req: Request) -> Result<Response, Str> uses Net {
    let (status, headers, body) = __http_send(req.method, req.url, req.headers, req.body, req.timeout_ms)?
    Ok(Response { status: status, headers: headers, body: body })
}
```

- `intrinsic` is a keyword only in modules under `std`. Anywhere else it is **E701**, "`intrinsic`
  can only be used in the standard library". So no user or dependency code can declare a new way
  out.
- Each intrinsic's name, signature and effect is also listed in `src/builtins.rs` (`FUNCTIONS`,
  `EFFECTS`). The checker requires the two to agree. **The table in `builtins.rs` is the trusted
  base. The `.drc` declaration only mirrors it.**
- **The intrinsic ABI is narrow.** Intrinsics take and return only `Int`, `Float`, `Bool`, `Str`,
  `Bytes`, `Unit`, tuples, `List`, `Option` and `Result` of those, and opaque handles. Records and
  enums are built on the Drics side, as `send` does above. This matters for the native backend
  (Section 10): the C ABI between generated code and `drics_rt` never needs to know a library
  record's layout. It is also why traces stay small and stable (Section 3.4).
- The effects of `[effects.journal.complete]` stay complete: (1) the effectful built-ins are now the
  prelude's plus the effectful intrinsics of Appendix A; (2) every other built-in and intrinsic is
  pure. Every pure intrinsic must be deterministic. This is a review item for each one: the same
  arguments give the same result on every machine and engine.

#### 2.4 What stays a built-in method

Methods on built-in types stay built-in methods with no import, because that is where models look
for them (`s.trim()`, `xs.sort()`). The 0.9.10 additions are listed in Section 9.3. Each new method
name must pass one check: in a DricsBench probe, do models already guess it? This is how
`split_once` and `or_err` were chosen in 0.9.1 (Run 10 supplementary run).

#### 2.5 Dependencies

The prototype crate has no dependencies, which is a recorded strength (RFC 0009, RFC 0010). Most of
the library keeps it that way. The library falls into three groups:

| Group | Modules | Source |
|---|---|---|
| Written in Drics | json, csv, base64, hex, path, url, cli, the record halves of everything | `std/*.drc` |
| Written in Rust, std only | fs, proc, tcp without TLS, time arithmetic and RFC 3339, the OS random source (`getrandom` system call), HTTP/1.1 framing (option B below) | a new `drics_std` module of the crate |
| **Must come from audited or widely fuzzed code** | TLS, SHA-2, HMAC, constant-time compare, the password hash, the regex engine, the time-zone database | vendored, pinned crates (PRODUCTION §6.2) |

The proposed crates, all vendored with `cargo vendor`, pinned with hashes, listed in the SBOM, and
compiled into the toolchain and into `drics_rt` alike:

- **TLS:** `rustls` with `webpki-roots` (or the platform verifier). rustls was audited by Cure53 in
  2020 and is widely deployed.
- **Crypto:** `ring` (BoringSSL-derived assembly, used by rustls), **or** `aws-lc-rs`, whose AWS-LC
  core has FIPS 140-3 validation but needs CMake and a C compiler to build. Either one gives SHA-2,
  HMAC, constant-time comparison, PBKDF2 and an OS-backed CSPRNG. Open question 4.
- **Password hashing:** `argon2` (RustCrypto), **or** PBKDF2 from the crypto crate if Hardik wants
  only audited code. Open question 5.
- **Regex:** `regex` (with `regex-syntax` and `regex-automata`), or the smaller `regex-lite`, which
  has the same linear-time guarantee and drops the Unicode tables. Open question 3.
- **Time zones:** an embedded, pinned IANA tz database, for example `jiff-tzdb`, or TZif files that
  the build compiles in. Open question 6.
- **HTTP/1.1 framing:** `httparse` (the parser under hyper, fuzzed for years), **or** a hand-written
  parser in `drics_std`. Hyper itself, and any async runtime, are left out: they add dozens of crates
  for features v1 does not need. Open question 7.

A program that never imports `std.http` or `std.crypto` links none of this into a native binary.
`drics_rt` is a static library, and the linker drops what is not reached
(`--gc-sections` / `-dead_strip`).

### 3. Effects, grants and the journal

#### 3.1 The labels: seven in all, two new

| Label | Status | New operations | Why this label and not another |
|---|---|---|---|
| `Io` | exists | `read_line`, `read_stdin`, `exit` | The terminal, both directions. Reading standard input is the same channel that `print` writes. |
| `File` | exists | everything in `std.fs` | The file system. Listing and removing are the same resource as reading and writing, narrowed by path. |
| `Clock` | exists | `time.now`, `time.monotonic`, `time.sleep` | Time. `sleep` belongs with reading time: in replay and with a fake clock, it advances the clock and does not wait. |
| `Env` | exists | `args`, `env_vars`, `cwd`, `time.local_zone` | What the invoker set up for the process. Arguments are input the run did not compute, so they must be in the trace, and a pure function must not see them. |
| `Net` | reserved since v0.6, **now used** | `std.http`, `std.tcp` (DNS is inside them) | Anything that leaves the machine or listens. Connecting and listening are separated by grants, not labels (3.3). |
| **`Proc`** | **new** | `proc.run` | A child process runs outside every Drics rule. Deno's documentation tells users to treat `--allow-run` as equivalent to `--allow-all`. Folding it into `File` or `Io` would let a narrow grant mean nothing. |
| **`Random`** | **new** (named in PLAN §4.2 and RFCs 0002, 0003, 0005, 0006) | `std.random`, `crypto.password_hash` | Entropy. Without a label, a function that returns a different value on each call would look pure. That breaks `--props`, contracts (E006 requires them pure), the journal's claim (4) in [effects.journal.complete], and RFC 0002's simulation testing. |

**Labels this RFC considered and did not add:**

- `Crypto`: hashing is pure, and the randomness it needs is `Random`.
- `Dns`: a name lookup only matters when followed by a connection, which is `Net`. A separate label
  would make every client declare two labels for one act.
- `Serve` or `Listen`: listening is the more dangerous half of `Net`, but the difference is the
  grant's to make (`Net.listen:8080`). A signature that says `Net` already warns a reviewer. Two
  labels would double what agents have to get right, for a distinction the sandbox enforces anyway.
- `Stdin`: this is `Io`.
- `Exit`: ending the process is output, which is `Io`.
- `Db`, `Task`, `Unsafe`, `Accel`, `Python`: these belong to other RFCs (PLAN §4.2, RFC 0002, 0005,
  0006).

The name is **`Random`**, not `Rand`: PLAN §4.2 and four RFCs already use `Random`, and full words
match `Clock` and `File` (open question 2).

#### 3.2 What the static layer sees

Nothing changes in how effects are checked. `uses Net` propagates like `uses File`, effect variables
work as before, and module budgets apply (E610). For example, with `"pricing" = []` in `drics.toml`,
`pricing` cannot call `http.get`. Library modules have budgets of their own, and the checker verifies
them in CI: `std.json` and the other pure modules are budget `[]`, and `std.http` is `["Net"]`. A
standard module that reached past its budget would be a toolchain bug, and this check catches it.

#### 3.3 Sandbox grants

The `--allow` grammar grows by four narrowed forms. Every existing grant keeps its meaning.

| Grant | Allows | Static check before the run | Run-time check |
|---|---|---|---|
| `Io`, `Clock`, `Random` | everything under the label | E440 | R015 |
| `Env`, `Env:KEY` | as today; **with any `Env` grant, `args()` is allowed**, because the invoker typed the arguments | E440 | R015 |
| `File`, `File:PATH` | as today: read and write under `PATH` | E440, E442 | R015 |
| **`File.read:PATH`**, **`File.write:PATH`** | only reading (`read_file`, `read_bytes`, `list`, `walk`, `stat`, `exists`), or only changing (`write_file`, `write_bytes`, `append`, `make_dir`, `remove`, `remove_tree`, `rename` to, `copy` to) | E442 with "(reading)" or "(writing)" | R015 |
| `Net`, `Net:HOST` | as today: `HOST` and its subdomains, any port; **connecting only** | E440, **E443** for a literal URL or host | R015 |
| **`Net:HOST:PORT`** | that host and its subdomains on that port only | E443 | R015 |
| **`Net.listen:PORT`**, **`Net.listen:ADDR:PORT`** | listening on that port, by default on `127.0.0.1` only | E443 for a literal address | R015 |
| **`Proc:PROGRAM`** | running that program, found on `PATH` **when the run starts** and fixed as an absolute path; any arguments | **E702** for a literal program | R015 |
| `Proc` (bare) | running any program. **W700**: "the sandbox does not apply inside child processes; with `Proc`, this run is not sandboxed" | E440 | R015 |

Rules that make `Net` grants mean what they say (Section 11 has the reasons):

- **Hosts are checked before resolution, and the addresses after it.** A host that resolves to a
  loopback, private, link-local or metadata address (`127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`,
  `192.168.0.0/16`, `169.254.0.0/16`, `::1`, `fc00::/7`, `fe80::/10`) is refused unless the grant
  names that IP or `localhost`. This stops `Net:example.com` from reaching the cloud metadata service
  through a DNS record that points at it (DNS rebinding, SSRF).
- **Redirects are checked hop by hop.** The client follows at most 5. It never follows a redirect
  from `https` to `http`, and it drops `Authorization` and `Cookie` when the host changes.
- **Ungranted Net calls never resolve a name**, so a denied call leaks nothing through DNS.
- The bare `Net` label keeps all of the above except the address rule. A run with full network
  access may reach `localhost`.

These are the same narrowings that RFC 0007 sketched (`File.read=data/`, `net = ["api.example.com:443"]`).
This RFC spells them in the colon form the prototype shipped, and RFC 0003's `drics.toml` dependency
grants take the same strings.

#### 3.4 The journal: trace format version 2

Each effectful intrinsic is one journal event, at the same place as today: after R012 and R015,
before it acts ([effects.journal]). Because intrinsics take only the narrow ABI's values, the trace
needs few new value forms. **`drics_trace` becomes 2**, readers accept 1 and 2, and a version-1 trace
still replays on a program that uses only prelude built-ins.

```json
{"drics_trace":2,"drics":"0.9.16","program":"agent.drc","args":["--city=Paris"],"seed":null,"tzdb":"2026c","events":[
  {"call":"args","effect":"Env","args":[],"result":["--city=Paris"]},
  {"call":"http.send","effect":"Net","module":"weather","args":["GET","https://api.example.com/v1/now?city=Paris",[["authorization",{"$redacted":"sha256:9f2c41"}]],{"$bytes":""},30000],"result":{"Ok":[200,[["content-type","application/json"]],{"$blob":"sha256:1a2b77","size":182344}]}},
  {"call":"time.now","effect":"Clock","args":[],"result":1798000000000000000},
  {"call":"print","effect":"Io","args":["Paris: 4.5 C"],"result":null}
]}
```

- **New value forms:** tuples and lists as JSON arrays (as today); `{"$bytes": "<base64>"}`;
  `{"$handle": n}` for an opaque handle, numbered in order of creation, so replay hands out the same
  numbers; `{"$blob": "sha256:...", "size": n}` for any Str or Bytes over 64 KiB, stored next to the
  trace in `<trace>.blobs/<hash>`; and `{"$redacted": "sha256:..."}`.
- **Redaction.** By default, the values of the `Authorization`, `Proxy-Authorization`, `Cookie` and
  `Set-Cookie` headers, and the results of `crypto.password_hash` and `random.token`, are recorded as
  a SHA-256 of the value. **Replay compares hashes**, so a redacted trace still detects divergence, but
  it cannot answer a redacted result. A replay that needs one stops with **R700** ("the trace redacted
  this value; record with `--record-secrets` to replay it"). `--record-secrets` keeps everything, and
  the README's warning ([effects.journal.secrets]) still applies. `env_var` stays unredacted, as
  today. Whether to redact keys whose names look like secrets (`*_KEY`, `*_TOKEN`) is open question
  10.
- **The header gains** `args`, `seed` (the `--seed` in force, or null) and `tzdb` (the embedded zone
  database's version). These are the inputs that are not effect calls but still change a run.
- **`http.send_all` is one event**, with a list of requests and a list of results in input order.
  The requests run in parallel inside the runtime, but the program sees one call, so the trace is
  deterministic.
- **Servers record exchanges** (Section 7.3): each request the server received, the events its
  handler caused, and the response it sent.
- `sleep` is recorded with its argument and answered at once in replay. `time.monotonic` is
  recorded like `time.now`.

#### 3.5 Fakes, seeds and hermetic tests

- **`--fakes trace.json`** groups answers by a key for each intrinsic (Appendix A). `http.send` is
  keyed by method, URL and a hash of the body, not by headers, so a fresh `Date` header or token
  still hits. `fs.write_bytes` is keyed by path, like `write_file`. `proc.run` is keyed by program
  and arguments. `random.*` and `time.now` form one sequence each, and the last answer is repeated
  when they run out, as today.
- **`--seed N`** on `run`, `test` and `replay` makes `Random` a ChaCha20 stream seeded with `N`.
  The run is deterministic with no trace. The trace header records the seed, and stderr gets one line:
  "Random is seeded: not for secrets".
- **`--clock RFC3339`** (new) on `run` and `test` starts a fake clock at that instant. `sleep`
  advances it. Tests of timeouts and expiry become deterministic and instant.
- **`drics test` is hermetic by default** (open question 1):
  - `Random` is seeded with `--seed` (default 1), as `--props` already is.
  - `Net` and `Proc` are denied (E440) unless granted with `--allow`, or answered with `--fakes`.
  - `File`, `Clock` and `Env` stay as today.

  A test suite that passes on a laptop because it reached a live API, and fails in CI, is the most
  common kind of flaky test. This rule makes that failure visible at once, with a fix that names the
  grant.
- **`with` fakes** (PLAN §4.2, PRODUCTION §8, "with `with Db = …` fakes") are not in this RFC. The
  effectful intrinsics of each label in Appendix A are exactly the operations that a later
  `with Net = ...` fake must provide. Keeping that list short is what will make such fakes small.

#### 3.6 `--props`

- Every pure standard function can be called from a function that `--props` checks. Library types
  get generators the way user types do (records and enums from their parts). `json.Value` is an
  ordinary recursive enum, so `--props` builds random JSON for free.
- The standard modules carry their own contracts and laws. For example, `std.json` is tested in CI
  with `--props` on `fn roundtrip(v: Value) -> Bool ensures result { decode(encode(v)) == Ok(v) }`.
  The same applies to CSV, base64, hex, path normalization and RFC 3339.
- An HTTP handler with no effects, `fn handle(req: http.Request) -> http.Response`, is a pure
  function, so `--props` generates requests and finds the inputs that crash it (R003, R005, R013).
  That is robustness fuzzing of a server with no socket and no extra tooling.
- Functions with effects are still skipped (W502).

### 4. `std.json`

#### 4.1 The bound `Data`

Decoding into records needs the checker to know a type's shape. Drics has no traits, no derive and
no type arguments at call sites ([types.generic.call]). So this RFC proposes one new built-in bound,
alongside `Eq`, `Ord` and `Key`:

- **`Data`** holds for `Int`, `Float`, `Bool`, `Str`, `Unit`, `Bytes`, `BigInt`, and for `List`, `Map`
  with `Str` or `Int` keys, `Set`, `Option`, tuples, records and enums whose parts are all `Data`.
  It does not hold for functions, `Heap` or opaque handles. A type that lacks it is **E105** (the
  existing "type lacks a bound" error), with a note that names the offending field:
  "`Order.callback` has type `Fn() -> Unit`, which has no JSON form".
- A generic function such as `json.decode<T: Data>(text: Str) -> Result<T, Str>` takes `T` from the
  expected type, as `Map()` and `Heap()` do. If nothing fixes `T`, it is E102, with the fix "add a
  type: `let order: Order = json.decode(text)?`". **The checker must carry the expected type through
  `?`** (`let o: Order = json.decode(t)?` fixes `T = Order`). This is a small change to inference,
  in the trusted base.
- At run time, the VM passes the static type as a hidden type descriptor argument (the same idea as
  Swift's type metadata, in PLAN §5). The native backend, which monomorphizes, generates one
  decoder per type instead (Section 10).

#### 4.2 API

```drics
import std.json

pub enum Value { Null, Bool(Bool), Int(Int), Float(Float), Str(Str), Arr(List<Value>), Obj(Map<Str, Value>) }

pub fn decode<T: Data>(text: Str) -> Result<T, Str>        // into any Data type, including Value
pub fn encode<T: Data>(value: T) -> Str                     // compact, keys sorted
pub fn pretty<T: Data>(value: T) -> Str                     // two-space indent, keys sorted
pub fn to_value<T: Data>(value: T) -> Value
pub fn from_value<T: Data>(v: Value) -> Result<T, Str>
pub fn pointer(v: Value, path: Str) -> Option<Value>        // RFC 6901: "/items/0/name"
```

There is no separate `parse`: `let v: json.Value = json.decode(text)?` is the untyped way, and the
same function covers both.

```drics
import std.json

type Line { sku: Str, qty: Int, note: Option<Str> }
type Order { id: Int, lines: List<Line>, type_: Str }      // `type_` reads and writes the key "type"

fn load(path: Str) -> Result<Order, Str> uses File {
    let text = read_file(path)?
    let order: Order = json.decode(text)?
    Ok(order)
}

test "a bad quantity names its place" {
    let r: Result<Order, Str> = json.decode("{\"id\": 1, \"type\": \"web\", \"lines\": [{\"sku\": \"a\", \"qty\": \"2\"}]}")
    // Err("at /lines/0/qty: expected Int, found Str \"2\" (line 1, column C)")
    expect r.is_err()
}
```

#### 4.3 Mapping rules (decode and encode are inverse)

| Drics | JSON | Notes |
|---|---|---|
| `Int` | an integer token | a token with a fraction or exponent, or outside the Int range, is an error naming the range |
| `Float` | any number | encoding NaN or an infinity stops the program with **R701** ("`json.encode`: the Float at /x is NaN, which JSON cannot represent"): there is no silent `null`, just as overflow is never silent |
| `BigInt` | an integer token, exact | |
| `Str` | a string | invalid UTF-8 and lone surrogates (`"\ud800"`) are errors |
| `Bytes` | a base64 string | |
| `Bool`, `Unit` | `true`/`false`, `null` | |
| `List<T>`, tuple, `Set<T>` | an array | a tuple must have the exact length |
| `Map<Str, V>`, `Map<Int, V>` | an object | Int keys are written as decimal strings |
| record | an object | a field `f` is the key `f`; **a trailing `_` is dropped** so `type_` is `"type"` (keywords cannot be field names); an `Option` field may be missing or `null`; **unknown keys are ignored** when decoding |
| enum variant without payload | a string: `"Red"` | |
| enum variant with payload | `{"Circle": payload}`, the payload as a tuple or a single value | the same external tagging as the trace format |
| `json.Value` | itself | an integer token that fits is `Int`, otherwise `Float` |

- **Strict where it protects.** A duplicate key in one object is an error (I-JSON, RFC 7493).
  Nesting deeper than 128 is an error. Text after the value is an error. These are the defaults that
  Go's `encoding/json/v2` had to introduce as breaking changes (case-sensitive keys, rejecting
  duplicates, rejecting invalid UTF-8). Drics can start with them.
- **Lenient where APIs evolve:** unknown keys are ignored, so a client does not break when a server
  adds a field.
- **Key names that are not Drics identifiers** (`"content-type"`, `"@id"`) cannot be record fields.
  Decode such an object to `json.Value` or `Map<Str, ...>`. There are no rename attributes in v1
  (open question 9).
- **Errors** are `"at <JSON Pointer>: <what> (line L, column C)"`. The pointer is empty (`at :`) for
  the root. Line and column count characters, as Drics indexes do.

### 5. Text: `std.regex`, and why not a smaller pattern language

#### 5.1 The choice

The options:

- **(A) Backtracking regex** (PCRE, Python `re`, JavaScript): the most features, including
  backreferences and look-around, but exponential time on patterns such as `(a+)+$` or Cloudflare's
  `.*(?:.*=.*)`. A sandbox that bounds what a program may touch, but lets one regex take a CPU
  forever, is not much of a sandbox for servers.
- **(B) Regex with a linear-time engine** (RE2, Go's `regexp`, Rust's `regex`): the same syntax as
  (A) for everything most code writes, minus backreferences and look-around. RE2 omits those "as a
  matter of principle", because they have only backtracking implementations. Rust's `regex` states
  "worst case O(m * n) time" for every search, and Go's documentation says its matching is
  "guaranteed to run in time linear in the size of the input".
- **(C) A smaller pattern language** (Lua patterns, globs, a Drics-specific syntax): safe and small,
  but every model and every programmer would have to learn it. It would cost tokens in the guide and
  errors in Run 10-style tests. It also makes the common case worse, because people would write
  regexes anyway and get them wrong.

**Recommendation: (B).** The safety comes from the engine, not from a smaller language. Models
already write RE2 syntax fluently, because it is the common subset of every regex dialect. A
pattern that uses a backreference is rejected when compiled, and a literal pattern is rejected
before the run (**E700**, "`\1` (a backreference) is not supported: Drics regexes run in linear
time"). The fix names an alternative, such as capturing and comparing in code. Globs stay
available for paths (`path.glob_match`), and the prelude's string methods (`split`, `contains`,
`starts_with`, `split_once`) cover the cases that need no pattern at all.

#### 5.2 API

```drics
import std.regex

pub opaque type Regex
pub type Match { text: Str, start: Int, end: Int, groups: List<Option<Str>>, named: Map<Str, Str> }

pub fn new(pattern: Str) -> Result<Regex, Str>
pub fn is_match(re: Regex, text: Str) -> Bool
pub fn find(re: Regex, text: Str) -> Option<Match>
pub fn find_all(re: Regex, text: Str) -> List<Match>        // non-overlapping, left to right
pub fn captures(re: Regex, text: Str) -> Option<Match>      // same as find; groups filled
pub fn replace_all(re: Regex, text: Str, with: Str) -> Str  // `$1`, `${name}`, `$$`
pub fn split(re: Regex, text: Str) -> List<Str>
pub fn escape(text: Str) -> Str                             // a pattern that matches `text` literally
```

`find` and `captures` are one function too many by Principle 1. Open question 8 proposes merging
them, so that `find` always fills groups, at a small cost when there are none.

```drics
import std.regex

fn errors(log: Str) -> Result<List<(Str, Str)>, Str> {
    let re = regex.new("^(?P<time>\\S+) ERROR (?P<msg>.*)$")?
    Ok(log.lines().filter_map(fn(line: Str) -> Option<(Str, Str)> {
        regex.find(re, line).map(fn(m: regex.Match) -> (Str, Str) { (m.named["time"], m.named["msg"]) })
    }))
}
```

- **Positions count characters**, like every Drics index, not bytes. `start` and `end` are converted
  from the engine's byte offsets. That costs O(n), once per call.
- **Limits:** a pattern of at most 4 KiB, and a compiled size of at most 1 MiB. A larger pattern is an
  `Err` from `new`, so a server can safely compile a user's pattern. Each search is O(m × n). The engine's
  documentation warns that iterating over all matches can be O(m × n²) in the worst case. v1 accepts
  that bound for `find_all`, `replace_all` and `split`, and the Reference states it.
- **Escaping.** Drics strings accept only `\n \t \" \\ \$ \{ \}`, so `\d` must be written `"\\d"`.
  When a model writes `"\d"` today, it gets the lexical error, whose fix says to double the
  backslash. A raw string literal (`r"\d+"`) would remove the issue, but it is lexical syntax, so
  open question 11 proposes it as a separate small RFC.
- `Regex` is opaque, so it cannot be compared, printed or sent through JSON. It is not `Data`, and its
  printed form is `<regex "pattern">`.

### 6. Time: `std.time`

```drics
import std.time

pub type Instant { ns: Int }                         // nanoseconds since 1970-01-01T00:00:00Z
pub type Duration { ns: Int }
pub type Date { year: Int, month: Int, day: Int }    // proleptic Gregorian
pub type DateTime { date: Date, hour: Int, minute: Int, second: Int, ns: Int }   // a wall time, no zone

pub fn now() -> Instant uses Clock
pub fn monotonic() -> Duration uses Clock            // from an arbitrary start; never goes back
pub fn sleep(d: Duration) uses Clock

pub fn ms(n: Int) -> Duration                        // also seconds, minutes, hours, days
pub fn add(t: Instant, d: Duration) -> Instant
pub fn since(earlier: Instant, later: Instant) -> Duration

pub fn date(year: Int, month: Int, day: Int) -> Result<Date, Str>
pub fn add_days(d: Date, n: Int) -> Date
pub fn weekday(d: Date) -> Int                       // 1 = Monday ... 7 = Sunday (ISO 8601)
pub fn days_between(a: Date, b: Date) -> Int

pub fn utc(t: Instant) -> DateTime
pub fn in_zone(t: Instant, zone: Str) -> Result<DateTime, Str>           // "Europe/Berlin"
pub fn from_zone(dt: DateTime, zone: Str) -> Result<Instant, Str>        // a gap or a fold: the earlier
pub fn local_zone() -> Str uses Env                                      // TZ, then the system setting

pub fn format_rfc3339(t: Instant) -> Str                                 // "2026-12-23T09:30:00Z"
pub fn parse_rfc3339(s: Str) -> Result<Instant, Str>
pub fn format(dt: DateTime, pattern: Str) -> Result<Str, Str>            // strftime subset: %Y %m %d %H %M %S %a %b %j %%
```

- **Only reading the clock is an effect.** Arithmetic, calendars, formatting and **zone conversion
  are pure**, because the tz database is embedded and pinned, and its version goes in the trace
  header. Reading `/usr/share/zoneinfo` at run time would make conversion depend on the machine, so
  it would need an effect, and replay could give a different answer. This follows the approach of
  `jiff` in Rust and Temporal in JavaScript (Stage 4 in March 2026): explicit zones, no implicit
  local time. `local_zone()` is the only way to learn the machine's zone, and it is `Env`.
- **No leap seconds**, as Unix time and RFC 3339 profiles in practice. `Instant` is an i64 of
  nanoseconds, which covers 1678 to 2262.
- Records are public so that models can read and build them. `Date { year: 2026, month: 13, day: 1 }`
  can therefore be written. Every function checks its inputs and returns an `Err`, or, for
  `add_days` on an invalid date, stops with R006. RFC 0008's type invariants
  (`invariant month >= 1 and month <= 12`) will make that a static fact later.
- `now_ms()` stays in the prelude, and is the same as `time.now().ns / 1000000`.

### 7. Network: `std.http`, `std.url`, `std.tcp`

#### 7.1 HTTP client

```drics
import std.http

pub type Request { method: Str, url: Str, headers: List<(Str, Str)>, body: Bytes, timeout_ms: Int }
pub type Response { status: Int, headers: List<(Str, Str)>, body: Bytes }

pub fn request(method: Str, url: Str) -> Request                       // pure: no headers, empty body, 30 s
pub fn with_json<T: Data>(req: Request, body: T) -> Request            // pure: body and content-type
pub fn send(req: Request) -> Result<Response, Str> uses Net            // Err only if no response arrived
pub fn send_all(reqs: List<Request>) -> List<Result<Response, Str>> uses Net   // in parallel, results in order
pub fn get(url: Str) -> Result<Response, Str> uses Net
pub fn json<T: Data>(body: Bytes) -> Result<T, Str>                    // a body as UTF-8 JSON, decoded
pub fn header(headers: List<(Str, Str)>, name: Str) -> Option<Str>     // first match, ignoring case
```

The agent's most common program, calling a model API, is a short program in this design:

```drics
import std.http

type Msg { role: Str, content: Str }
type Ask { model: Str, max_tokens: Int, messages: List<Msg> }
type Block { type_: Str, text: Option<Str> }
type Answer { content: List<Block> }

fn ask(key: Str, question: Str) -> Result<Str, Str> uses Net {
    let mut req = http.with_json(http.request("POST", "https://api.example.com/v1/messages"),
        Ask { model: "some-model", max_tokens: 512, messages: [Msg { role: "user", content: question }] })
    req.headers.push(("x-api-key", key))
    let resp = http.send(req)?
    if resp.status != 200 { return Err("HTTP ${resp.status}") }
    let answer: Answer = http.json(resp.body)?
    Ok(answer.content.filter_map(fn(b: Block) -> Option<Str> { b.text }).join(""))
}

fn main() -> Result<Unit, Str> uses Io, Net, Env {
    let key = env_var("API_KEY").ok_or("set API_KEY")?
    print(ask(key, args().join(" "))?)
    Ok(())
}
```

```sh
drics run ask.drc --allow Io,Env:API_KEY,Net:api.example.com:443 "why is the sky blue?"
```

- **HTTP/1.1 over TLS 1.2 and 1.3** (rustls). Certificates are always verified, and v1 has no option
  to turn that off. A test against a local server uses `http://127.0.0.1`, granted by
  `Net:127.0.0.1`.
- **Limits:** a response body of at most 64 MiB (else `Err`), headers of at most 64 KiB, a total
  timeout of `timeout_ms`, and at most 5 redirects, checked as in 3.3.
- **Header values with CR or LF are rejected** (header injection). `with_json` sets `content-type`. A body is read as
  text with `resp.body.utf8()` and as JSON with `http.json(resp.body)`. The client adds `user-agent: drics/<version>` and `accept-encoding: identity`. There is no
  compression in v1.
- **No proxy from the environment.** Reading `HTTPS_PROXY` would be a hidden `Env` read. A
  `proxy: Option<Str>` field can come later.
- `send_all` is how v1 gets parallel requests without tasks. The runtime runs up to 16 at a time.
  RFC 0002's structured concurrency replaces it later for the general case, and it stays as a
  convenience.

#### 7.2 `std.url`

```drics
pub type Url { scheme: Str, host: Str, port: Option<Int>, path: Str, query: List<(Str, Str)>, fragment: Option<Str> }
pub fn parse(s: Str) -> Result<Url, Str>          // absolute URLs (WHATWG host rules, IDNA to ASCII)
pub fn query(s: Str) -> List<(Str, Str)>          // "a=1&b=x%20y" or a request target "/p?a=1"
pub fn path(target: Str) -> Str                   // "/items/7?x=1" gives "/items/7"
pub fn encode_query(pairs: List<(Str, Str)>) -> Str
pub fn escape(s: Str) -> Str                      // percent-encoding of a path segment
```

All pure, written in Drics. Host parsing follows the same rules as the `Net` grant check, which uses
this function, so the two can never disagree about which host a URL names.

#### 7.3 HTTP server

```drics
pub fn serve(addr: Str, handler: Fn(Request) -> Response uses e) -> Result<Unit, Str> uses Net, e
pub fn serve_state<S>(addr: Str, init: S, handler: Fn(S, Request) -> (S, Response) uses e) -> Result<Unit, Str> uses Net, e
pub fn respond(status: Int, body: Str) -> Response                    // text/plain; charset=utf-8
pub fn respond_json<T: Data>(status: Int, body: T) -> Response
```

A server request's `url` is the request target (`"/items/7?x=1"`), and `url.path` and `url.query`
take it apart.

```drics
import std.http
import std.url

type Todo { id: Int, title: Str }

fn handle(todos: List<Todo>, req: http.Request) -> (List<Todo>, http.Response) {
    let parts = url.path(req.url).split("/").filter(fn(s: Str) -> Bool { not s.is_empty() })
    if req.method == "GET" and parts == ["todos"] {
        return (todos, http.respond_json(200, todos))
    }
    if req.method == "POST" and parts == ["todos"] {
        let t: Result<Todo, Str> = http.json(req.body)
        return match t {
            Ok(todo) => {
                let mut next = todos
                next.push(todo)
                (next, http.respond_json(201, todo))
            },
            Err(why) => (todos, http.respond(400, why)),
        }
    }
    (todos, http.respond(404, "not found"))
}

fn main() -> Result<Unit, Str> uses Net {
    http.serve_state("127.0.0.1:8080", [], handle)
}

test "posting a todo returns it" {
    let mut req = http.request("POST", "/todos")
    req.body = "{\"id\": 1, \"title\": \"milk\"}".bytes()
    let (todos, resp) = handle([], req)
    expect resp.status == 201
    expect todos.len() == 1
}
```

- **v1 serves one request at a time**, with keep-alive, a bounded accept queue (128), a 30 s
  per-request timeout, and the same body and header limits as the client. This is honest: Drics has
  no tasks yet, and RFC 0010's reference counts are not atomic until Phase 3. A sequential server is
  enough for agents' tool servers, webhooks, internal services and every test. Concurrent `serve`
  arrives with RFC 0002, with the same signature, and needs no code change for a stateless handler.
- **State is a value, not a global.** `serve_state` threads `S` through the handler. That makes the
  server a pure state machine when the handler is pure, as above. Persistent state belongs in a file
  (`File`) or, later, `Db`.
- **Testing is calling a function.** The test above needs no socket, no grant and no fake. This is
  the cheapest and most deterministic server testing any language in Section 13 offers, and it falls
  out of effects plus value semantics.
- **The journal records exchanges.** `{"exchange": 17, "request": [...], "events": [...], "response":
  [...]}`. `drics replay server.drc trace.json` feeds the recorded requests to the handler, answers
  its effects from `events`, and compares each response with the recorded one (R016 on a
  difference, with the exchange number). A recorded day of traffic becomes a regression suite.
- `serve` stops and returns `Ok(())` on SIGINT or SIGTERM, after the request in progress.
- `Net.listen:8080` binds `127.0.0.1` only. Listening on every interface needs
  `Net.listen:0.0.0.0:8080`, written out.

#### 7.4 `std.tcp`

```drics
pub opaque type Conn
pub opaque type Listener
pub fn connect(host: Str, port: Int) -> Result<Conn, Str> uses Net
pub fn connect_tls(host: Str, port: Int) -> Result<Conn, Str> uses Net
pub fn read(c: Conn, max: Int) -> Result<Bytes, Str> uses Net       // empty Bytes: the peer closed
pub fn write(c: Conn, data: Bytes) -> Result<Unit, Str> uses Net
pub fn close(c: Conn) uses Net
pub fn listen(addr: Str) -> Result<Listener, Str> uses Net
pub fn accept(l: Listener) -> Result<Conn, Str> uses Net
```

- **A handle is a name, not a value.** Copying a `Conn` copies the name, and both copies refer to
  one connection. This is the one place where the library departs from value semantics, and it is
  confined to opaque types that have no fields and cannot be compared. Using a handle after `close`
  is an `Err`. When the last copy is dropped, the runtime closes the connection. Perceus frees are
  deterministic, so that point is the same on the VM and in native code.
- Handles are small integers in a per-run table, `{"$handle": n}` in the trace, so replay returns the
  same numbers. Under `--fakes`, a connection's reads are answered in order, keyed by the `connect`
  that made it.
- UDP, Unix sockets and `select` wait for RFC 0002.

### 8. Processes: `std.proc`

```drics
import std.proc

pub type Command { program: Str, args: List<Str>, env: List<(Str, Str)>, inherit_env: Bool,
                   dir: Option<Str>, stdin: Str, timeout_ms: Option<Int>, max_output: Int }
pub type Output { code: Int, stdout: Str, stderr: Str, timed_out: Bool, lossy: Bool }

pub fn command(program: Str, args: List<Str>) -> Command            // pure: the defaults below
pub fn run(c: Command) -> Result<Output, Str> uses Proc             // Err only if it could not start
```

```drics
fn branch() -> Result<Str, Str> uses Proc {
    let out = proc.run(proc.command("git", ["rev-parse", "--abbrev-ref", "HEAD"]))?
    if out.code != 0 { return Err("git: ${out.stderr.trim()}") }
    Ok(out.stdout.trim())
}
```

- **No shell, ever.** `program` and `args` go to `execve` (or `CreateProcessW`, with Windows'
  argument quoting done by the runtime) as given. There is no `proc.shell("...")`. Shell injection
  is the most common way a tool that runs processes is exploited.
- **The environment is scrubbed by default.** The child gets `PATH`, `HOME`, `LANG` and `TERM` from
  the parent, plus `env`. `inherit_env: true` passes everything, and needs a full `Env` grant in a
  sandboxed run, since it is a read of every variable.
- **Defaults:** stdin is the given text (empty by default), the timeout is none, and
  `max_output` is 16 MiB per stream. If the output is larger, the child is killed and `run` returns
  `Err`. A child killed by a signal has `code` = 128 + the signal number, as shells report it. Output
  that is not UTF-8 is decoded with U+FFFD, and `lossy` is set.
- **The program is resolved when the run starts**, for both the grant and the call. `Proc:git` looks
  `git` up on `PATH` once and fixes its absolute path. A later `PATH` change or a file named `git` in
  the working directory cannot redirect it.
- **The journal** records the whole `Command` and `Output`. Replay does not start the process.
- Long-running children with pipes (`spawn`, streaming `stdout`) need tasks, so they are left to RFC
  0002.

### 9. The rest

#### 9.1 Prelude additions

| Function | Effect | Result |
|---|---|---|
| `args()` | Env | `List<Str>`: the arguments after the program file (`drics run app.drc a b` gives `["a", "b"]`) |
| `env_vars()` | Env | `Map<Str, Str>`: every variable that is valid Unicode, or only the granted keys under `Env:KEY` |
| `cwd()` | Env | `Str`: the current directory |
| `read_line()` | Io | `Option<Str>`: one line of standard input without its line end, `None` at the end |
| `read_stdin()` | Io | `Result<Str, Str>`: all of standard input |
| `exit(code: Int)` | Io | ends the run with that status, after flushing output; recorded in the trace as its last event |

`main` keeps taking no parameters (E013). Passing `args` to `main` as a parameter was considered
(it would need no effect), but it changes `main`'s rules, while `args()` adds a function under an
existing label.

#### 9.2 `std.cli`

```drics
import std.cli

type Opts { pattern: Str, max_count: Option<Int>, ignore_case: Bool, files: List<Str> }

fn main() -> Result<Unit, Str> uses Io, Env, File {
    let opts: Opts = cli.decode(args())?      // grep --ignore-case --max-count=5 'ERR' a.log b.log
    ...
}
```

- `cli.decode<T: Data>(args: List<Str>) -> Result<T, Str>` maps the arguments onto a record. `--name=v`
  or `--name v` sets field `name` (with `-` read as `_`). A `Bool` field is a switch (`--ignore-case`).
  An `Option` field may be left out. The **last** field, if it is a `List<Str>`, takes the positional
  arguments. Every other `Str` field without a flag is positional, in order. An unknown flag is an
  `Err` that lists the known ones, with a "did you mean". `cli.usage<T>() -> Str` prints the flags.
  It needs the type witness without a value, so its form is open (question 9).
- Pure: the effect is only in `args()`.

#### 9.3 Collections, strings and numbers (built-in methods)

- **`Set<T>`** (in PLAN §4.1), ordered like `Map`, with a `Key` element type: `Set()`, `insert`,
  `remove`, `contains`, `len`, `is_empty`, `union`, `intersection`, `difference`, `to_list`, and `for x
  in s`.
- **`Bytes`** (in PLAN §4.1): an immutable byte string. `s.bytes()`, `b.utf8() -> Result<Str, Str>`,
  `b.len()`, `b.get(i) -> Option<Int>`, `b.slice(i, j)`, `b + b`, and `Bytes.from_list(xs)`.
  Its printed form is `b"68 69"`. (`to_str` is taken by the printed form of every value, hence
  `utf8`.)
- **List:** `zip`, `enumerate`, `flat_map`, `filter_map`, `take`, `drop`, `chunks`, `windows`,
  `unique` (first occurrences, `Eq`), `group_by(f) -> Map<K, List<T>>`, `sum_by`, `concat`.
- **Map:** `entries() -> List<(K, V)>`.
- **Str:** `parse_float`, `trim_start`, `trim_end`, `strip_prefix -> Option<Str>`, `strip_suffix`,
  `pad_start(n, ch)`, `pad_end`.
- **Float:** `floor`, `ceil`, `round`, `sqrt`, `pow`, `ln`, `exp`, `sin`, `cos`, `fixed(digits) ->
  Str` (for money and reports: `3.14159.fixed(2)` is `"3.14"`). **Int:** `pow` (checked, R003),
  `clamp(lo, hi)`.

Every method is pure, and every name goes through the guessing probe of 2.4 before it is accepted.

#### 9.4 `std.csv`, `std.base64`, `std.hex`

```drics
// std.csv: RFC 4180 (quotes, doubled quotes, CRLF or LF, a final line end optional)
pub fn parse(text: Str) -> Result<List<List<Str>>, Str>
pub fn decode<T: Data>(text: Str) -> Result<List<T>, Str>   // the first row names the fields
pub fn format(rows: List<List<Str>>) -> Str
pub fn encode<T: Data>(rows: List<T>) -> Str                // header from the field names

// std.base64 (RFC 4648)
pub fn encode(b: Bytes) -> Str
pub fn decode(s: Str) -> Result<Bytes, Str>
pub fn encode_url(b: Bytes) -> Str                          // URL-safe alphabet, no padding
pub fn decode_url(s: Str) -> Result<Bytes, Str>

// std.hex
pub fn encode(b: Bytes) -> Str                              // lowercase
pub fn decode(s: Str) -> Result<Bytes, Str>                 // either case
```

`csv.decode` reads cells into `Int`, `Float`, `Bool` (`true`/`false`) and `Option` (an empty cell is
`None`). Errors are `"line 4, column price: expected Int, found \"abc\""`.

#### 9.5 `std.hash`, `std.crypto`, `std.random`

```drics
// std.hash: pure, from the audited crypto crate (2.5)
pub fn sha256(data: Bytes) -> Bytes
pub fn sha512(data: Bytes) -> Bytes
pub fn legacy_sha1(data: Bytes) -> Bytes     // for git and old protocols; not for security
pub fn legacy_md5(data: Bytes) -> Bytes      // the same

// std.crypto
pub fn hmac_sha256(key: Bytes, message: Bytes) -> Bytes
pub fn equal(a: Bytes, b: Bytes) -> Bool                    // constant time, for tokens and MACs
pub fn password_hash(password: Str) -> Str uses Random      // Argon2id (or PBKDF2), PHC string format
pub fn password_verify(password: Str, hash: Str) -> Bool

// std.random: every function draws from one CSPRNG (ChaCha20, seeded and reseeded from the OS)
pub fn int(lo: Int, hi: Int) -> Int uses Random  requires lo < hi     // lo <= n < hi, no modulo bias
pub fn float() -> Float uses Random                                  // [0, 1)
pub fn bytes(n: Int) -> Bytes uses Random
pub fn shuffle<T>(xs: List<T>) -> List<T> uses Random
pub fn pick<T>(xs: List<T>) -> Option<T> uses Random
pub fn uuid() -> Str uses Random                                     // version 4, RFC 9562
pub fn token(n_bytes: Int) -> Str uses Random                        // URL-safe base64, for secrets

// std.random, pure and seeded, for simulations and reproducible data
pub opaque type Rng
pub fn seeded(seed: Int) -> Rng
pub fn next_int(g: Rng, lo: Int, hi: Int) -> (Int, Rng)
pub fn next_float(g: Rng) -> (Float, Rng)
```

- **One generator, always cryptographic.** Python has `random` and `secrets`, and people use the
  first for tokens. Drics has one source, and it is always a CSPRNG, so the obvious call is the safe
  one. The cost, a few nanoseconds per number for ChaCha20 against a non-cryptographic PRNG, does not
  matter outside simulations, and those use `Rng`.
- `Rng` is a value. Using it means threading it (`let (n, g2) = random.next_int(g, 0, 6)`), and value
  semantics make that correct. It is ChaCha20 too, so it is reproducible across engines and machines.
  It is the integer and float counterpart of RFC 0006's tensor `Key`. Whether to unify them is open
  question 12.
- **What is left out, on purpose:** raw block ciphers, modes, RSA, custom curves, and any key
  derivation besides the password hash. Authenticated encryption (`crypto.seal` and `crypto.open`
  with XChaCha20-Poly1305 or AES-256-GCM) and Ed25519 signatures are the next additions. They come
  from the same crate, in a follow-up, once a real program needs them. **Nothing in `std.crypto` is
  written by the project**: each function is a thin call into the chosen crate, and its review covers
  only argument passing.

### 10. The VM and the native backend

**One implementation, two engines.** The Rust code of every intrinsic lives in one module,
`drics_std`. The VM calls it directly. `drics_rt` (RFC 0010, 0.9.5) links the same module and exposes
each intrinsic through the C ABI. So native and VM results are identical by construction for every
Rust intrinsic, as RFC 0010 §5.2 already argues for float formatting and strings.

| Part | VM | Native (RFC 0010) |
|---|---|---|
| `std/*.drc` (json, csv, url, cli, the record halves) | loaded like user modules, lowered by the VM | compiled to C like user code, monomorphized; `json.decode<Order>` gets its own decoder |
| Pure Rust intrinsics (regex, hash, tz, RFC 3339) | entries in `FUNCTIONS` with no effect | direct calls into `drics_rt`, no `Caps` |
| Effectful intrinsics (Appendix A) | `effect_call`: R012, R015, then the journal, then `drics_std` | **one new `Caps` entry each**; the record, replay and fakes `Caps` tables wrap them, as RFC 0010 §3.4 does for `print` |
| Opaque types | a `Value::Handle(kind, id)` | a counted box holding the Rust object and its drop function; regex objects are `Arc`-free, since counts are not atomic |
| `Data` decoding | a type descriptor passed as a hidden argument | a generated C function per type |
| `--allow` | as today | baked into the binary (RFC 0010, 0.9.7); `Proc:` paths resolved at start-up of the binary, not at build time |

- **`Caps` grows from 6 entries to 49** (Appendix A). They are grouped by label, so a binary
  built without `Net` contains no `Net` functions at all: the linker drops them, and the sandbox has
  nothing to bypass.
- **Differential testing.** `diff_engines.py` and the `tests/vm_fuzz.rs` generator gain the pure
  library (random JSON, regex inputs, dates). Each stage of Section 14 exits only when the two engines
  agree on its tests and on a fuzz run. Effectful intrinsics are compared through traces: a trace
  recorded natively must replay on the VM, and the other way round (RFC 0010 §3.4).
- **Binary size.** The pure Drics modules cost what any Drics code costs. rustls with ring adds about
  1 to 2 MB to a binary that uses `std.http` (an estimate, to be measured in 0.9.16). A program that
  does not use it pays nothing.
- **WASI (RFC 0003 B1).** Each label maps onto WASI 0.3 interfaces: `File` to `wasi:filesystem` with
  preopens, `Net` to `wasi:http` and `wasi:sockets`, `Clock` to `wasi:clocks`, `Random` to
  `wasi:random`. `Proc` has no WASI interface, so it is unavailable there (E234). The short intrinsic
  list is what keeps this mapping small.

### 11. Security

The sandbox's promise ([effects.sandbox.guarantee]) is: a sandboxed run calls no effectful built-in
outside its grants. This RFC adds 43 effectful built-ins, two of which can undo the promise.
The threats, and what each one gets:

| Threat | Defense in this design |
|---|---|
| **A child process does what Drics forbids** | `Proc` is its own label, and is never implied. `Proc:PROGRAM` names one program, resolved to an absolute path at the start. Bare `Proc` gets W700, which says the run is not sandboxed. No shell. The environment is scrubbed. `drics capabilities` lists every program literal. RFC 0007's OS layer (Landlock and seccomp) applies to children too, and is the real wall here. |
| **Shell injection** | There is no shell API. Arguments are a list. |
| **SSRF and DNS rebinding** through a narrow `Net` grant | Hosts are checked before DNS, and resolved addresses are checked against private and metadata ranges unless named (3.3). Redirects are checked per hop. There is no `https` to `http` downgrade. |
| **A server open to the world by accident** | `Net.listen:PORT` binds loopback. Every interface must be written out. |
| **TLS stripped or unverified** | rustls. Verification is always on, and v1 has no `insecure` flag. |
| **Request smuggling and header injection** | A strict HTTP/1.1 parser (`httparse` or an equally fuzzed one). Requests that carry both `Content-Length` and `Transfer-Encoding`, or bare CR or LF in headers, are rejected. Header values containing CR or LF are refused on the way out. |
| **ReDoS** | A linear-time engine. Pattern and compiled-size limits for untrusted patterns. |
| **Resource exhaustion** | Body, header, output, JSON-depth and regex limits are on by default. Every network call has a timeout. Memory and time limits for the whole run stay RFC 0007's `--limits` (not built yet), which matters more now that a run can wait on a network. |
| **Path tricks** in `fs` | The existing resolution rules ([effects.sandbox.path]). `walk` and `remove_tree` never follow symbolic links, and use `openat` and `O_NOFOLLOW` where the OS has them, which closes the time-of-check race for those two functions. The TOCTOU limit in [effects.sandbox.limits] still applies to the others. |
| **Secrets in traces** | Credential headers, password hashes and tokens are redacted by default (3.4). |
| **Crypto misuse** | Only audited implementations. No raw primitives. `crypto.equal` for comparing secrets. One CSPRNG. `legacy_` in the names of SHA-1 and MD5. |
| **A seeded run used for secrets** | `--seed` prints a warning on every run. `random.token` and `crypto.password_hash` under `--seed` print it again at the call. |
| **Supply chain** of the new crates | Vendored and pinned with hashes, in the SBOM (PRODUCTION §6.2). The new crates are the toolchain's first dependencies, so Hardik approves each one (open question 4). `cargo audit` runs in CI. |
| **A memory-safety bug in `drics_rt`** escaping the sandbox | The Rust intrinsics are safe Rust over audited crates, fuzzed under the sanitizers with RFC 0010's campaign. The README keeps saying that `--allow` is no OS sandbox. |

**Default deny.** Three rules make "deny" the default where it matters:

1. **A sandboxed run** (`--allow` given) denies everything not granted, as today.
2. **`drics test` denies `Net` and `Proc`** unless they are granted or answered from fakes (3.5).
3. **A dependency** (RFC 0003, when it exists) gets `Net` or `Proc` only from an explicit grant in
   `drics.toml`, with hosts or programs listed (`net = ["api.stripe.com:443"]`, `proc = ["git"]`).

Plain `drics run` without `--allow` stays as it is, allowing what `main` declares. A CLI tool
written in Drics should run like one written in Go. The signature already showed the user what it
does. Making `Net` and `Proc` ask for a flag on every run was considered (open question 1), but it
would train people to type `--allow Net,Proc` without reading.

### 12. New error codes

The ranges in use are those of RFC 0009 §10, plus E600–E649 and W600–W619 (RFC 0009). RFC 0010's
codes are not numbered yet. This RFC proposes **E700–E749, W700–W719 and R700–R719**, and leaves
E650–E699 free for RFC 0010. Hardik allocates (AGENTS.md). Existing codes are reused where the
meaning is the same: E105 (a type that is not `Data`), E102 (cannot infer the type to decode into),
E443 (a host outside the `Net` grant, reserved since RFC 0007), E600 and E613 (module names).

| Code | Message | Fix |
|---|---|---|
| E700 | the regex `{pattern}` at line {n} is invalid: {why} | for a backreference or look-around: "Drics regexes run in linear time; capture the part and compare it in code"; otherwise the engine's own hint (manual) |
| E701 | `intrinsic` can only be used in the standard library | remove it, and call the standard function that wraps it (manual) |
| E702 | the program `{program}` at line {n} is not one of the granted programs `{grants}` | grant it with `--allow Proc:{program}`, or change the call (manual) |
| E703 | `{name}` is a standard module but is not imported | add `import std.{name}` (machine) |
| W700 | `Proc` is granted for every program: the sandbox does not apply inside child processes | grant only the programs needed: `--allow Proc:git` (manual) |
| W701 | the trace redacted `{what}`; it can be checked but not replayed | record with `--record-secrets` (manual) |
| R700 | the replay needs a value the trace redacted: `{call}` | record again with `--record-secrets` |
| R701 | `json.encode`: the Float at `{pointer}` is {NaN / an infinity}, which JSON cannot represent | check the value before encoding it |

E703 is what makes the library cheap for models. If a model writes `json.decode(...)` without the
import, the fix adds the line, and `drics fix` applies it blindly.

### 13. How the design compares

| | Go | Python | Rust (std + common crates) | Deno / Bun | Roc | **This RFC** |
|---|---|---|---|---|---|---|
| Size of std | large ("batteries"): `net/http`, `encoding/json`, `regexp`, `crypto/*`, `time` | very large, with dead batteries (PEP 594 removed 19 modules in 3.13) | small; JSON, regex, HTTP, time zones and TLS are crates (serde_json, regex, reqwest, jiff/chrono, rustls) | Deno: Web APIs (`fetch`) plus `@std` on JSR; Bun: very large built-ins (`Bun.serve`, `Bun.$`, `bun:sqlite`, `Bun.password`) | tiny builtins; **the platform** provides all I/O | medium: what CLI tools, services and agents need, in 16 modules |
| Effects visible | no | no | no | Deno: per-run permission flags; Bun: none described | effectful functions marked (`!` suffix); the platform decides what exists | in every signature, statically |
| Sandbox | none | none | none | Deno: `--allow-net=host:port`, `--allow-run=git`, `--deny-*`; checked as the program runs | the platform is the sandbox: an app can only call what it exposes | static (E440/E442/E443/E702) **and** at run time (R015) |
| Regex | RE2 syntax, linear time | backtracking (`re`) | `regex`: linear time | JavaScript: backtracking | none built in | RE2 syntax, linear time |
| JSON into types | struct tags, reflection; v2 adds strict defaults | `json` gives dicts; types need pydantic or dataclasses | serde derive | untyped (`JSON.parse`) | `Encode`/`Decode` abilities | the `Data` bound, no annotations |
| Errors | `error` values | exceptions | `Result` with typed errors | exceptions | `Result` with tag unions | `Result<T, Str>`, located messages |
| Crypto | in std, maintained by the Go team, FIPS 140-3 mode | `hashlib`, `hmac`, `secrets` (OpenSSL) | ring, RustCrypto, aws-lc-rs | WebCrypto | platform | audited crates only, narrow API |
| Record and replay | no | no | no | no | no | every effect, including servers |

Lessons taken:

- **From Go:** batteries in std, so there is one answer for models and no package choice; a
  linear-time regex; strict JSON from the start, instead of fixing it in a v2 after twelve years.
- **From Python:** "batteries" go stale. PEP 594 removed 19 modules. So this std is small and
  aimed at today's programs, and anything not on the list waits for a real user. Python's two random
  modules are the cautionary tale behind Drics having one CSPRNG.
- **From Rust:** the crates are excellent, and Drics uses them where audit matters (rustls, ring,
  regex). But a model writing Rust has to choose and version them. Drics ships the choice.
- **From Deno:** the grant vocabulary (`host:port`, named programs, deny by default under a
  sandbox), and Deno's warning that `--allow-run` is equivalent to `--allow-all`. Drics adds the
  static layer, which rejects a run before it starts and names the line.
- **From Bun:** convenience sells. One import gives a server. But Bun's API page describes no
  permission system, and Drics keeps every one of those conveniences behind a label.
- **From Roc:** the platform idea, that an application is pure and a platform provides every
  effect, is what Drics's effectful intrinsics are. They are a small, enumerable host interface that
  each target (VM, native, WASI, a test fake) implements. RFC 0003 B1 already treats targets as
  capability sets. This RFC keeps that interface short (Appendix A) so that a new target is a small
  job.

### 14. Staged rollout

Every stage ships on the VM and in native code together. It ends with its Reference paragraphs, its
README rows, its compact-guide lines, its tests (with `tests/.test-count` updated), a clean
`diff_engines.py` run, and the gate commands of AGENTS.md. One concern per release:

| Version | Delivers | Exit check |
|---|---|---|
| **0.9.10** | **Foundations.** The `std.` prefix and the embedded `std/` source; `intrinsic` (E701) and E703; trace format 2 (new value forms, blobs, header); `Bytes`, `Set`; the prelude additions (`args`, `env_vars`, `cwd`, `read_line`, `read_stdin`, `exit`); the 9.3 methods after the guessing probe; `drics test` seeding `Random`'s future slot and `--clock`. | Version-1 traces still replay; DricsBench Run 10 unchanged or better |
| **0.9.11** | **`std.json`, `std.csv`, `std.base64`, `std.hex`**, the `Data` bound, inference of `T` through `?`, R701. | Round-trip laws pass `--props`; JSONTestSuite (Seriot) accepted and rejected cases all agree with RFC 8259 |
| **0.9.12** | **`std.regex`**, the first vendored crate, E700 for literal patterns. | The ReDoS corpus (`(a+)+$` and friends on 100 KB inputs) runs in linear time; the regex crate's test suite run through the Drics API |
| **0.9.13** | **`std.time`** with the embedded tz database; **`std.random`** with the `Random` label, `--seed`, and the hermetic `drics test` default for it. | Zone conversions agree with the tz test data; a seeded run's trace is byte-identical on two machines |
| **0.9.14** | **`std.path`, `std.fs`**, the `File.read:` and `File.write:` grants. | The sandbox tests of `tests/tooling.rs` extended to every `fs` function, including the link-and-`..` cases of E39 |
| **0.9.15** | **`std.hash`, `std.crypto`**, the crypto crate decision. | Known-answer tests from the standards (FIPS 180-4 vectors, RFC 4231 for HMAC, RFC 9106 for Argon2) |
| **0.9.16** | **`std.http` client and `std.url`**, rustls, the `Net:host:port` grant, E443, the address rules, redaction (W701, R700), `send_all`. | A local test server and a recorded trace; the SSRF cases (rebinding to 127.0.0.1 and 169.254.169.254, redirect to a private address) all denied |
| **0.9.17** | **`std.proc`**, the `Proc` label, `Proc:` grants, E702, W700, and `drics test` denying `Net` and `Proc` by default. | An injection test suite (arguments with `;`, `$()`, quotes and newlines reach the child as bytes); PATH hijack test |
| **0.9.18** | **The HTTP server and `std.tcp`**: `serve`, `serve_state`, exchange journaling and server replay, `Net.listen:`. | `programs/todo` rewritten as a real server; a recorded day of synthetic traffic replays clean; a smuggling test corpus rejected |
| **0.9.19** | **Hardening and the agent tier.** A fuzz campaign over every parser (JSON, CSV, URL, HTTP, RFC 3339) on both engines with the sanitizers; an external review of the Net and Proc sandbox code; **DricsBench "stdlib" tier** (Section 15); the compact guide's library section. | The tier's pass rate within the target of PRODUCTION §8; no open parser finding |

*Note (December 23, 2026): the `std.path` and `std.fs` stage, with the `File.read:` and `File.write:`
grants, shipped as 0.9.12, ahead of `std.regex` and `std.time`, because those two need vendored
crates and data that wait for Hardik.*

*Note (December 23, 2026): `std.regex`, on the vendored `regex` crate 1.13.2, with E700 for literal
patterns, shipped as 0.9.13. Open question 8 was answered as recommended: `find` fills the groups
and there is no `captures`. Unlike the rule above, native code does not have it yet: `drics_rt` links
no crate, so `drics build` refuses it with E651, which names it. The same release took the JSON
decisions Hardik approved that day: `json.Value.Obj` keeps the input order (`List<(Str, Value)>`),
records encode in field order, `json.Value.Big` holds integers outside the Int range exactly, and the
tree-walker and the VM parse and write JSON text in Rust, with the Drics code as the reference that
native code runs. It added E705 (a literal of an opaque type).*

*Note (December 23, 2026): `std.time`, on the vendored `jiff` crate 0.2.46 with its embedded tz
database 2026f, and `std.random`, with the `Random` label, `--seed`, `--clock` and the hermetic
`drics test` default for `Random`, shipped as 0.9.14 (this table's 0.9.13 stage). Zone conversions
agree with 2,700 conversions from Python's `zoneinfo` on the same tz data, and a seeded run's trace is
byte-identical on two runs and on both engines. Three things differ from the text above: the trace
stays version 1, with `seed` and `tzdb` as new header keys that version 1 readers ignore (version 2
waits for blobs and redaction); `random.token` is not yet redacted in traces (that is 0.9.16's W701
and R700); and native code refuses both modules with E651, as for `std.regex`. The generator is
ChaCha20 written with `std` only, documented as not yet for secrets until `std.crypto`. No new code.*

*Note (December 23, 2026): `std.hash` and `std.crypto`, on the vendored `ring` 0.17.14 (open
question 4) and `argon2` 0.5.3 (open question 5, Argon2id), shipped as 0.9.16 (this table's 0.9.15
stage). Known answers pass on both engines: FIPS 180-4's examples for SHA-1, SHA-256 and SHA-512,
RFC 4231's seven HMAC-SHA256 cases, and RFC 9106's Argon2id vector through the crate's API. Choices
where the text above is silent or differs: `password_hash` uses OWASP's m = 19 MiB, t = 2, p = 1, a
16-byte salt and a 32-byte tag; `password_verify` takes only Argon2id strings, up to 256 MiB, 16
passes and 16 lanes; `crypto.equal` is ring's constant-time `hmac::verify` of two HMAC tags under a
per-process key, since ring's slice comparison is deprecated; there is no `legacy_md5`, since no
audited MD5 is vendored. **Secrets are never seeded**: `random.token` and the salt of
`crypto.password_hash` come from the OS CSPRNG (ring) even under `--seed`, unlike Section 11's
"print it again at the call"; only the hermetic `drics test` draws them from its seed. Every other
unseeded draw of `std.random` now comes from the OS through ring too, and seeded draws stay the
ChaCha20 stream, not for secrets. Redaction is brought forward from the 0.9.16 stage for these two
calls only: their results are recorded as `{"$redacted":"sha256:..."}` and the password as
`{"$redacted":"withheld"}`, recording warns with W701, and a replay or `--fakes` that needs one
stops with R700; there is no `--record-secrets`, so no trace keeps them in clear. Native code
refuses both modules with E651 (`drics_rt` links no crate).*

No stage is 0.10 or 1.0. If RFC 0010's stages take more patch numbers than planned, this table
shifts after them.

### 15. How models will use it

- **The guide's library section costs about 900 tokens.** That is one line per module with its key
  functions, plus the three rules that make the rest guessable:
  1. `import std.x` binds `x`.
  2. Errors are `Result<T, Str>`, and a non-200 status or a non-zero exit code is not an error.
  3. Decode by annotating the type: `let o: Order = json.decode(t)?`.

  Run 10's guide was 3,614 tokens, so the total stays under 4,600, and it is cached in the system
  prompt as in Run 10. Full signatures come from `drics context std.http` on demand.
- **Names models already know.** `json.decode`/`encode` (Go), `regex.find`/`find_all` (Python's
  `re`), `http.get`, `fs.list`, `time.now`, `random.int`, `proc.run` (Python's `subprocess.run`), and
  `cli.decode`. Where Drics differs (`type_` for a keyword field, `regex.find(re, s)` rather than
  `re.find(s)`), the error message's fix says so, and the guide's traps section lists it.
- **Fewer ways to be wrong.** There is no shell to quote, no `random` against `secrets` to choose
  between, no "forgot to check the status" exception path, no backtracking regex, and no time zone
  that differs between laptop and CI.
- **The compiler teaches.** E703 adds a missing import. E105 names the field that blocks decoding.
  E700 explains why `\1` is not allowed. E440, E443 and E702 name the grant to add.
- **The DricsBench "stdlib" tier (0.9.19):** 30 tasks with hidden tests, each run with a trace or a
  local fixture so grading stays offline:
  - CLI: grep-like, config merge, CSV report, git summary;
  - service: todo API, webhook receiver;
  - agent: call an API, summarize JSON, retry with backoff.

  Each task is in Drics, Python, Rust and TypeScript. It is graded as Runs 8 to 10 were, with the
  same models, and reports pass rate and cost per language. The RFC's AI checklist box needs the
  first prototype numbers from this tier.

## Checklist (all required before acceptance)

- [ ] **Principles:** visible over implicit: every new effect is in a signature, every grant is
  written out, and the only implicit things are documented defaults (limits, redaction). One way:
  one function per job, no aliases, and `parse` merged into `decode`. Local reasoning: intrinsics
  take narrow values, and module budgets apply to `std` too. The compiler teaches: E700–E703, W700,
  and the reused codes' notes all have fixes.
- [ ] **Reference:** a new chapter, "The standard library", one section per module, and changes to
  effects.md 6.1 (labels), 6.8 (grants), 6.9 (trace format 2, exchanges), builtins.md (prelude and
  methods), types.md (`Data`, `Bytes`, `Set`, opaque types), modules.md (`std.` prefix).
- [ ] **Proof:** `Data` is a new bound with no new typing rule beyond those of `Eq`, `Ord` and
  `Key` (CORE_CALCULUS's bounded type abstraction). Two new labels extend the label set, which
  theorem 3 is parametric in. Inference through `?` changes no rule's soundness argument. Each claim
  needs Hardik's review.
- [ ] **AI:** the DricsBench stdlib tier (Section 15), pass rate and cost before (Python, Rust and
  TypeScript only, since Drics cannot do the tasks today) and after each stage that it covers.
- [ ] **Compatibility:** no program in the repository changes. Outside it, a user type named `Set`,
  `Bytes` or `Data` would become E011. The fix is a rename, which `drics fix` can apply. Version-1
  traces keep replaying.
- [ ] **Cost:** pure Drics modules cost what Drics code costs. TLS adds about 1 to 2 MB only to
  binaries that use it. Compile time grows by the `std` modules imported. The first dependencies
  enter the toolchain.
- [ ] **Security:** Section 11. Net and Proc are new ways out of the sandbox by design. Each is
  narrowed by grants, checked statically for literals and at run time for everything, and Proc is
  flagged as unsandboxable. An external review before 1.0 (PRODUCTION §14).

## Alternatives

- **Do nothing; leave the library to packages.** Every agent program would start by choosing an
  unaudited HTTP or JSON package, and the effect labels of the ecosystem would be whatever packages
  invented. PRODUCTION §9 already rejects this for the 1.0 libraries.
- **A Rust-sized std plus blessed packages.** That is the right model for a language with a
  registry and a decade of crates. Drics has neither, and models do better with one answer
  (Section 13).
- **Fine-grained effects per operation**, as Aver does (`! [Http.get, Console.print]`). More precise,
  but every signature grows, and agents must keep dozens of labels right. Grants give the same
  precision where it matters, at the sandbox, without the cost in every signature.
- **Algebraic effects with user handlers** (Sigil by boldfield, Koka): the most general way to get
  fakes. This is a language change far larger than a library, and PLAN §4.2 chose capability
  passing (review L2), whose `with` fakes this RFC prepares for.
- **Typed error enums per module** (`fs.Error.NotFound(path)`). Richer, but `?` cannot convert them to
  `Str` without the `From` mechanism of PLAN §4.3, so every call would need `.map_err(...)`. Open
  question 13 keeps this alive for a later edition.
- **Writing everything in Rust**, including JSON. Faster on the VM today, but the native backend
  makes Drics code fast. Drics-source modules are identical on both engines without a single extra
  line of C ABI, and they are the best test of the language.
- **Hand-written crypto, TLS or regex, to keep zero dependencies.** Rejected outright for crypto and
  TLS (PRODUCTION §9). For regex, a Pike VM of about 2,000 lines is possible, but the `regex` crate's
  years of fuzzing are worth more than a clean dependency list. Open question 3 lets Hardik take
  `regex-lite` as the middle ground.

## Open questions for Hardik

Each has a recommended answer. Those marked (trusted base) touch effect rules, syntax, error codes
or security.

1. **(trusted base) Default deny in tests.** Should `drics test` deny `Net` and `Proc` unless granted
   or faked, and seed `Random`? *Recommended: yes for all three.* Should plain `drics run` also ask
   for `Net` and `Proc`? *Recommended: no;* the signature is the disclosure, and a flag on every run
   trains people to grant blindly.
2. **(trusted base) The two new labels.** `Proc` and `Random`, named so? *Recommended: yes, and
   `Random` rather than `Rand`, since PLAN §4.2 and RFCs 0002, 0003, 0005 and 0006 already say
   `Random`.* Should `Net` be split into connect and listen labels? *Recommended: no; grants split
   them.*
3. **Regex engine source.** The `regex` crate (full Unicode, fastest), `regex-lite` (smaller, the
   same linear-time guarantee, fewer Unicode classes), or a hand-written Pike VM? *Recommended:
   `regex`.*
4. **(trusted base) The first dependencies.** May the toolchain take vendored, pinned crates for TLS,
   crypto, regex and time zones? Which crypto crate: `ring` (simpler to build) or `aws-lc-rs` (FIPS
   140-3)? *Recommended: yes; `ring`, with `aws-lc-rs` as a build option if a FIPS user appears.*
5. **Password hashing.** Argon2id (OWASP's first choice, RustCrypto crate; its audit status should be
   checked before acceptance) or PBKDF2-HMAC-SHA256 from the audited crypto crate? *Recommended:
   Argon2id if its crate passes review, otherwise PBKDF2 with 600,000 iterations.*
6. **Time zones.** Embed a pinned tz database, so conversion is pure and replayable (about 100 to
   400 KB, only in binaries that convert zones), or read the system's at run time under an effect?
   *Recommended: embed.*
7. **HTTP stack.** `httparse` plus our own small client and server over std sockets, or `hyper` with
   an async runtime? *Recommended: `httparse`; no async runtime until RFC 0002 decides tasks.*
8. **`find` and `captures`.** Merge them into one `find` that always fills groups? *Recommended:
   yes, by Principle 1.*
9. **(trusted base) Field names and type witnesses.** Is the trailing-underscore rule (`type_` for
   `"type"`) enough, or do records need rename attributes, which Drics does not have? And how does
   `cli.usage<T>()` name its type with no value and no type arguments at call sites? *Recommended:
   the underscore rule only in v1; `cli.usage` takes an example value, `cli.usage(Opts {...})`, until
   type arguments at call sites are decided.*
10. **Redaction.** Redact only the listed headers and secret-making functions (proposed), or also
    `env_var` results whose names look like secrets (`*_KEY`, `*_TOKEN`, `*_SECRET`)? *Recommended:
    also env vars by name, since the README's own example of a secret is an API key from `env_var`.*
11. **(trusted base) Raw strings.** Add `r"..."` literals in a separate lexical RFC before 0.9.12, so
    regexes need no doubled backslashes? *Recommended: yes; it is the one syntax change that the
    library makes much easier.*
12. **`Rng` and RFC 0006's `Key`.** One type for both later, or keep `Rng` for scalars and `Key` for
    tensors? *Recommended: keep them separate now, both ChaCha20, and unify when RFC 0006 is built.*
13. **(trusted base) Errors as `Str`.** Accept `Result<T, Str>` with located messages for the whole
    library (proposed), or define typed error enums now? *Recommended: `Str`, with the branching cases
    in the types (`Option` for missing, status codes as data). Revisit with PLAN §4.3's `From`.*
14. **(trusted base) Error code ranges.** E700–E749, W700–W719 and R700–R719 for the library, with
    E650–E699 left for RFC 0010? *Recommended: yes.*
15. **`exit`.** A prelude `exit(code) uses Io` (proposed), or let `main` return an `Int` status,
    which changes what an `Int` from `main` means today? *Recommended: `exit`.*
16. **Sequential server in v1.** Ship `http.serve` one request at a time before RFC 0002, or wait for
    tasks? *Recommended: ship it; the signature does not change when concurrency arrives.*

## Risks

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| The library's size swamps the 0.9.x schedule | High | Medium | Ten one-concern stages. JSON and the HTTP client come first because the benchmarks and agents need them first. Anything not on the list waits for a user. |
| A Net or Proc grant bug becomes a sandbox escape | Medium | High | Static and run-time checks. An SSRF and injection test corpus for each stage. An external review in 0.9.19. The OS sandbox advice stays. |
| A dependency gets a CVE or goes unmaintained | Medium | Medium | Few, widely used crates; vendored and pinned; `cargo audit` in CI. Each is wrapped behind intrinsics, so it can be replaced without an API change. |
| `Data` decoding through `?` complicates inference | Medium | Medium | Prototype it first in 0.9.11. The fallback is the explicit form `let r: Result<Order, Str> = json.decode(t)`. |
| Drics-source JSON is too slow on the VM for large inputs | Medium | Low | Measure in 0.9.11. A Rust fast path for `json.Value` parsing can be added later as a pure intrinsic, with the Drics version kept as the reference. |
| Models misuse the sequential server, or expect a feature it lacks (WebSockets, HTTP/2) | Medium | Low | The guide says what v1 serves. RFC 0002 adds concurrency without a signature change. |
| Trace blobs and redaction make traces harder to share or diff | Low | Low | Blobs only above 64 KiB. Redaction is by hash, so a redacted trace still checks. |

## Appendix A: the effectful intrinsics

These are the only new ways a Drics program can reach the outside world. Each one is a `FUNCTIONS`
entry with its label, one `Caps` entry in native code, and one journal event. Fakes are keyed as
shown.

| Label | Intrinsic (as named in traces) | Fakes key |
|---|---|---|
| `Io` | `read_line`, `read_stdin`, `exit` | sequence |
| `File` | `fs.read_bytes`, `fs.write_bytes`, `fs.append`, `fs.list`, `fs.walk`, `fs.stat`, `fs.exists`, `fs.make_dir`, `fs.remove`, `fs.remove_tree`, `fs.rename`, `fs.copy`, `fs.temp_dir` | path (and target for `rename`, `copy`); `temp_dir` by sequence |
| `Clock` | `time.now`, `time.monotonic`, `time.sleep` | sequence |
| `Env` | `args`, `env_vars`, `cwd`, `time.local_zone` | name |
| `Net` | `http.send`, `http.send_all`, `http.serve`, `http.serve_state` (exchanges), `tcp.connect`, `tcp.connect_tls`, `tcp.read`, `tcp.write`, `tcp.close`, `tcp.listen`, `tcp.accept` | `http.send`: method, URL and body hash; `tcp`: by `connect` host and port, then in order per handle |
| `Proc` | `proc.run` | program and arguments |
| `Random` | `random.int`, `random.float`, `random.bytes`, `random.shuffle`, `random.pick`, `random.uuid`, `random.token`, `crypto.password_hash` (its salt) | sequence |

That is 43 new effectful functions; with the six prelude built-ins of today, 49 in all. Every
other function in the library is pure and deterministic.

## Sources

Drics: docs/PLAN.md §§4.1, 4.2, 4.3, 4.8, 5; docs/PRODUCTION.md §§6.2, 8, 9, 14;
docs/reference/builtins.md, effects.md (6.1, 6.8, 6.9), types.md, functions.md, lexical.md; README
("Built-ins", "Running code you did not write", "Recording and replaying a run", "Property tests");
RFCs 0002 (§8, simulation), 0003 (A4 and B1, dependency and target capabilities), 0006 (§6, `Random`
and `Key`), 0007 (§4, sandbox and policy), 0009 (§§9, 10 and open question 12), 0010 (§§2, 3.4, 5, 6);
bench/RESULTS.md Runs 5 and 8 to 10, bench/multi/RESULTS.md (task 053 forbids `RegExp`),
bench/agent2/RESULTS.md; docs/research/competitors.md (Aver, Sigil, Vera). The Drics claims were
checked against `target/release/drics` 0.9.4: recursive enums, variant names equal to type names,
and assignment to fields of a `let mut` record all work as the examples assume.

Fetched for this RFC (December 23, 2026):

- Deno permissions: [Security and permissions](https://docs.deno.com/runtime/fundamentals/security/)
  ("treat `--allow-run` and `--allow-ffi` as equivalent to `--allow-all`"; subprocesses are not
  sandboxed) and the [permissions reference](https://docs.deno.com/runtime/reference/permissions/)
  (`--allow-net=host:port`, `*.example.com`, `--allow-run=curl,whoami`, `--deny-*` precedence).
- Bun: [Bun APIs](https://bun.com/docs/runtime/bun-apis) (`Bun.serve`, `$`, `Bun.spawn`,
  `Bun.listen`, `Bun.password`, `bun:sqlite`; the page describes no permission system).
- Rust `regex`: [crate documentation](https://docs.rs/regex/latest/regex/) ("worst case O(m * n)
  time"; no look-around or backreferences; size limits for untrusted patterns; iterators O(m * n²)).
- RE2: [README, "Why RE2"](https://github.com/google/re2/blob/main/README.md) (linear time,
  bounded memory, untrusted patterns, backreferences omitted "as a matter of principle").
- Cloudflare: [Details of the Cloudflare outage on July 2, 2019](https://blog.cloudflare.com/details-of-the-cloudflare-outage-on-july-2-2019/)
  (a WAF regex backtracked; 27 minutes), via search results.
- Go JSON v2: [A new experimental Go API for JSON](https://go.dev/blog/jsonv2-exp) (Go 1.25,
  `GOEXPERIMENT=jsonv2`) and the [migration guide](https://go.dev/doc/jsonv2-migration) (stricter
  defaults), via search results. Which release made v2 stable could not be confirmed.
- Temporal: [Igalia, "Temporal Reaches Stage 4"](https://www.igalia.com/2026/03/13/Temporal-Reaches-Stage-4.html)
  (March 2026), via search results.
- Roc: [Glossary](https://github.com/roc-lang/roc/blob/main/Glossary.md) (a platform "provides memory
  management and effects like writing to files, network communication"; functions that call
  effectful functions carry a `!` suffix); basic-cli's scope (files, commands, HTTP, TCP, arguments)
  from the [roc-lang repositories](https://github.com/orgs/roc-lang/repositories), via search
  results. The claim that an app can use only what its platform exposes is this RFC's reading of the
  glossary, not a quotation.

Cited from general knowledge, not fetched this session: Go's [`regexp`](https://pkg.go.dev/regexp)
("guaranteed to run in time linear in the size of the input"); [PEP 594](https://peps.python.org/pep-0594/)
(dead batteries, removed in Python 3.13); Python's [`re`](https://docs.python.org/3/library/re.html)
and [`secrets`](https://docs.python.org/3/library/secrets.html); [rustls](https://github.com/rustls/rustls)
and its 2020 Cure53 audit; [ring](https://github.com/briansmith/ring);
[aws-lc-rs](https://github.com/aws/aws-lc-rs); [jiff](https://docs.rs/jiff); [httparse](https://docs.rs/httparse);
RFC 8259 (JSON), RFC 7493 (I-JSON), RFC 6901 (JSON Pointer), RFC 3339 (timestamps), RFC 4180 (CSV),
RFC 4648 (base64), RFC 9562 (UUIDs), RFC 9106 (Argon2), RFC 4231 (HMAC test vectors), RFC 9110 and
9112 (HTTP); the OWASP Password Storage and SSRF Prevention cheat sheets; Nicolas Seriot's
JSONTestSuite; the WASI 0.3 interfaces named in Section 10.
