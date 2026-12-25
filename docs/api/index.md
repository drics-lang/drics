# API documentation

| Module | Summary |
|---|---|
| [`std.base64`](std.base64.md) | Bytes as base64 text (RFC 4648), and back (RFC 0011, 9.4). Pure, and written in Drics, so it behaves the same on every engine. |
| [`std.cli`](std.cli.md) | Command-line arguments onto a record (RFC 0011, 9.2). Pure, and written in Drics, so it behaves the same on every engine; the effect is only in `args()`. |
| [`std.crypto`](std.crypto.md) | MACs, constant-time comparison and password hashes (RFC 0011, 9.5; release 0.9.16). Every function is a thin call into a vendored, audited crate (`ring`, `argon2`): nothing here is written in the toolchain, and there are no raw ciphers to misuse. |
| [`std.csv`](std.csv.md) | Comma-separated values (RFC 4180), and records of them (RFC 0011, 9.4). Pure, and written in Drics, so it behaves the same on every engine. |
| [`std.fs`](std.fs.md) | Files and directories (RFC 0011, 2.1 and Appendix A; release 0.9.12). Every function uses `File`, and each one is a single effect call: the sandbox checks it, and the journal records it (as `fs.list`, and so on), so `drics replay` answers it from the trace. |
| [`std.hash`](std.hash.md) | Cryptographic hashes (RFC 0011, 9.5; release 0.9.16). Pure. Every hash is the vendored `ring` crate's, so none is written in the toolchain. |
| [`std.hashmap`](std.hashmap.md) | A map that keeps its keys in the order they were first inserted, found by hashing (RFC 0013, stage 2). Pure. |
| [`std.hex`](std.hex.md) | Bytes as hexadecimal text, and back (RFC 0011, 9.4). Pure, and written in Drics, so it behaves the same on every engine. |
| [`std.http`](std.http.md) | The HTTP client (RFC 0011, 7.1; release 0.9.19) and server (7.3; 0.9.21). `send`, `serve` and the functions that call them use `Net`; building requests and responses, and reading them, is pure. |
| [`std.json`](std.json.md) | JSON text (RFC 8259) to Drics values and back (RFC 0011, 4). Pure, and written in Drics, so it behaves the same on every engine. |
| [`std.path`](std.path.md) | Paths as text (RFC 0011, 2.1; release 0.9.12). Pure, and written in Drics, so it behaves the same on every engine. Paths are separated by `/`. |
| [`std.proc`](std.proc.md) | Running a program (RFC 0011, 8; release 0.9.20). `run` uses `Proc`; building a command is pure. |
| [`std.random`](std.random.md) | Random numbers (RFC 0011, 9.5; release 0.9.14). Every function but the `Rng` ones uses the `Random` effect, so a function that draws says so in its signature, and a pure function, a contract or `--props` never sees a draw. |
| [`std.regex`](std.regex.md) | Regular expressions with a linear-time engine (RFC 0011, 5; release 0.9.13). Pure. The engine is the vendored `regex` crate: every search takes time linear in the text, so no pattern makes a run hang (no ReDoS). The syntax is RE2's, the common part of every regex dialect, without backreferences (`\1`) or look-around (`(?=...)`), which need backtracking. |
| [`std.tcp`](std.tcp.md) | Byte streams over TCP (RFC 0011, 7.4; release 0.9.21). Every function uses `Net`. |
| [`std.time`](std.time.md) | Instants, durations, dates and time zones (RFC 0011, 6; release 0.9.14). Only reading the clock is an effect (`Clock`: `now`, `monotonic`, `sleep`), and learning the machine's zone (`Env`: `local_zone`). Everything else is pure, zone conversion included: the IANA tz database is embedded in the toolchain (version 2026f, through the vendored `jiff` crate), so a conversion gives the same answer on every machine, engine and replay. |
| [`std.url`](std.url.md) | URLs (RFC 0011, 7.2; release 0.9.19). Pure. |
