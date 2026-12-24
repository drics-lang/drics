# The Drics playground: a plan (0.9.23)

PRODUCTION.md Section 8 asks for "a website that runs the interpreter in the browser, for docs and
bug reports". This is the plan for it. Nothing here is built yet; it needs Hardik's decisions,
listed at the end.

## What was checked (December 24, 2026)

- **The target is installed.** `rustup target list --installed` lists `wasm32-unknown-unknown`
  next to `x86_64-unknown-linux-gnu`, so no `rustup target add` is needed (and none was run).
- **The library does not compile for it as it is.** `cargo check --offline --lib --target
  wasm32-unknown-unknown` (into a scratch directory under `target/`, since removed) stops in
  `getrandom` 0.2.17: "the wasm*-unknown-unknown targets are not supported by default, you may
  need to enable the "js" feature". `cargo tree -i getrandom --target wasm32-unknown-unknown` shows
  that only `ring` 0.17.14 pulls it in, through `drics` itself (std.hash, std.crypto, std.random's
  OS source) and through `rustls` and `rustls-webpki` (std.http's TLS, std.tcp's `connect_tls`).
- **`ring` has C and assembly** that its build script compiles with a C compiler for the target;
  for `wasm32` that is clang with a wasm backend, which is not installed (`which clang` finds
  nothing). The check stopped before ring's build script ran for wasm, so this is not yet proved
  to fail, only expected to.
- Every other dependency is pure Rust: `regex` (and its crates), `jiff` (its bundled tz data
  needs no file system), `httparse`, and `argon2` (with `blake2`, `password-hash`; their
  `rand_core` is used without `getrandom` here).

## What the playground needs

1. **A build of the interpreter without `ring` and `rustls`.** A Cargo feature, say `native-net`,
   on by default, that holds `ring`, `rustls` and `webpki-roots` as `optional = true`
   dependencies, and `#[cfg(feature = "native-net")]` around the modules that use them:
   `stdtls.rs`, the TLS half of `stdhttp.rs` and `stdtcp.rs`, `stdcrypto.rs` (`ring` for HMAC and
   the constant-time compare), the SHA functions of `std.hash`, and the OS source of
   `stdrandom.rs`. Without the feature, those calls stop with a clear run-time error ("not in the
   playground"), and `std.random` is always seeded. This **touches `[dependencies]`**, which only
   Hardik may change. (A `getrandom` "js" feature would instead pull `wasm-bindgen` and `js-sys`
   into the build graph and still leave ring's C; the feature split adds no crate.)
2. **Which modules compile to wasm.** The lexer, parser, checker, typer, formatter, `fix`,
   diagnostics (`diag.rs`, `render_human` and `--json`), the tree-walker and the VM
   (`interp.rs`, `interp/lower.rs`, `interp/vm.rs`), `json.rs`, `text.rs`, `bigint.rs`, `derive.rs`,
   `lost.rs`, `props.rs` (`--props` with a fixed seed), and the pure std modules (`hex`, `base64`,
   `json`, `csv`, `path`, `url`, `regex`, `time`'s pure functions). Left out: `native.rs` (`drics
   build` needs a C compiler), `lsp/`, `mcp/` (stdin servers), `prove.rs` (z3), `stdproc.rs`,
   `stdserve.rs`, `stdtcp.rs`, `stdfs.rs` (no processes, sockets or files in a browser),
   `testrun.rs`'s threads (tests run one at a time: `-j 1`), and `modules.rs`'s disk reads (the
   playground is one buffer, or a few named buffers passed in, with `modules::load_with`).
   `std::time::Instant` and `SystemTime` panic on `wasm32-unknown-unknown`, so the step budget and
   `--clock` must be the only clocks: a fixed fake clock, and no `--profile` times.
3. **A sandbox with no effects, or with fakes.** The playground runs `main` with `Io` only, and
   `Io` is captured, not printed: `print` and `eprint` append to two buffers the page shows. Every
   other effect is denied before the run, with the same E440 and R015 as `--allow Io` gives on the
   command line, which is the sandbox users already know (RFC 0011, 3.3). A second mode answers
   `File`, `Net`, `Clock` and `Random` from a trace pasted into the page, as `drics test --fakes`
   does, so a bug report can carry its effects. The run has a step limit (so a loop cannot hang
   the tab) and runs in a Web Worker, which the page can stop.
4. **A small API across the boundary.** With no `wasm-bindgen`, three `extern "C"` functions over
   a byte buffer: `check(src) -> json` (the diagnostics of `drics check --json`), `run(src, mode,
   trace) -> json` (stdout, stderr, the status, the diagnostics), and `fmt(src) -> text`. The page
   is one static HTML file with an editor (a `<textarea>` first), the three buttons, and a "share"
   link that puts the program in the URL fragment, so nothing is stored on a server.
5. **Hosting**: static files only (the `.wasm`, the page, the Book's examples as a menu), so any
   static host works; no server runs user code.

## The one command

The target is already installed, so once Hardik has approved the feature split of item 1 and it is
written, the playground's interpreter is built with:

```sh
cargo build --release --lib --target wasm32-unknown-unknown --no-default-features
```

(Had the target been missing, the one command would have been
`rustup target add wasm32-unknown-unknown`.)

## Decisions for Hardik

1. Approve the `native-net` feature (optional `ring`, `rustls`, `webpki-roots`), or prefer
   `getrandom`'s "js" feature with `wasm-bindgen` (two more crates, and ring's C still needs clang).
2. The playground's effects: `Io` only, plus pasted traces as fakes (recommended), or `Io` only.
3. Where it is hosted, under which name (the trademark item of Section 14 applies to the domain).
