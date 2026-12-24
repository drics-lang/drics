# The parser fuzz campaign as a clock (0.9.24)

`tests/parser_fuzz.rs` is the hardening release's fuzzer of every parser (RFC 0011, Section 14):
std.json, std.csv, std.url, std.time (RFC 3339 and `time.format` patterns), std.base64, std.hex,
std.regex, std.cli, the server's HTTP request parser (`src/stdserve.rs`), the client's response
parser (`src/stdhttp.rs`) and the `--allow` grant parser (`src/sandbox.rs`). It needs no crate
beyond std. Each target checks for no panic, no hang (a watchdog; `DRICS_PFUZZ_LIMIT_MS`, 10 s),
the same output on the tree-walker and the VM (and std.json's Drics reference), native code with
AddressSanitizer, UBSan and LeakSanitizer for `json`, `csv` and `cli`, and the round-trip laws.

This file only says how to run it as a clock. It is **not** one of the running clocks, and the
clock units (`start.sh`, `fuzz.sh` and the rest) are unchanged; adding it to them is a decision for
Hardik (POLICY.md).

## Freeze a binary

```sh
CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 taskset -c 0-7 \
    cargo test --release --test parser_fuzz --no-run
cp target/release/deps/parser_fuzz-<hash> bench/timers/bin/parser_fuzz-0.9.24
sha256sum bench/timers/bin/parser_fuzz-0.9.24 >> bench/timers/bin/SHA256SUMS
```

The native targets also need the `drics` binary of the same build next to it, since the test
calls `drics build --emit-c` through the path cargo compiled in (`target/release/drics`), and a C
compiler with the sanitizers (gcc or clang).

## Run one target

```sh
DRICS_PFUZZ_TARGET=json DRICS_PFUZZ_SECS=86400 DRICS_PFUZZ_NATIVE=1 DRICS_PFUZZ_SEED=1000 \
    taskset -c 10 nice -n 19 bench/timers/bin/parser_fuzz-0.9.24 \
    --nocapture --test-threads 1 --exact fuzz_std_json_decode
```

| Target | Test name | Native |
|---|---|---|
| `json` | `fuzz_std_json_decode` | yes |
| `csv` | `fuzz_std_csv_parse_and_decode` | yes |
| `cli` | `fuzz_std_cli_decode` | yes |
| `url` | `fuzz_std_url_parse` | no (E651) |
| `time` | `fuzz_std_time_rfc3339_and_format` | no (E651) |
| `base64` | `fuzz_std_base64_decode` | no (Bytes) |
| `hex` | `fuzz_std_hex_decode` | no (Bytes) |
| `regex` | `fuzz_std_regex_compile` | no (E651) |
| `http_request` | `fuzz_the_http_request_parser` | Rust only |
| `http_response` | `fuzz_the_http_response_parser` | Rust only |
| `allow` | `fuzz_the_allow_grant_parser` | Rust only |

A clock should use a new `DRICS_PFUZZ_SEED` for each restart (the generator is deterministic for a
seed), at most one target per CPU, and CPUs 8 to 11 as POLICY.md says. Memory: the Drics targets
stay under 300 MiB; the interpreter reserves address space for its stack, so limit with the
unit's `MemoryMax`, not `ulimit -v`.

## Read the results

- Progress every 5,000 inputs on stderr: `json: 15000 inputs, 73888 execs, 0 findings, 302 s`.
- At the end, `target/pfuzz/stats-<target>.json`: inputs, execs (one per engine run, plus native
  runs), inputs accepted by the parser, native inputs, findings. The test fails if there is a
  finding.
- Every finding's input goes to `target/pfuzz/repro/<target>-finding-<hash>.bin`, a hang's to
  `<target>-hang-<hash>.bin`; the process exits with status 3 on a hang.
- To replay a saved input by hand, run the target's program (the `const` of that target in
  tests/parser_fuzz.rs, saved as a file) with `drics run prog.drc -- "$(cat input)"` on
  `DRICS_ENGINE=tree` and `vm`, or for the Rust targets call the entry point
  (`stdserve::parse_requests`, `stdhttp::parse_response`, `sandbox::Grants::parse`) in a test.

The results of the 0.9.24 campaign are in docs/security/REVIEW-0.9.24.md, Section 6.
