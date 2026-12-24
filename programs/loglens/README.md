# loglens

A web-server access log analyser written in Drics 0.3. It is one of the three real programs for
gate G0 ([docs/gates/G0.md](../../docs/gates/G0.md)).

It reads an access log, skips malformed lines and reports their line numbers. Then it prints the totals,
the requests per status class, the error rate (4xx + 5xx), the p50 and p95 durations, the top 5 paths
(with query strings removed) and the 5 slowest requests.

## Run it

From the `drics` folder:

```sh
cargo build --release
./target/release/drics run   programs/loglens/loglens.drc                  # reads programs/loglens/sample.log
LOGLENS_FILE=/var/log/app/access.log \
./target/release/drics run   programs/loglens/loglens.drc                  # reads your log
./target/release/drics test  programs/loglens/loglens.drc                  # 18 tests, in five modules
./target/release/drics check programs/loglens/loglens.drc
```

The default path, and the path in the sample-log test, are relative to the current directory, so run
these commands from the `drics` folder.

## Log format

Each line is the Common Log Format with one extra field at the end, the duration in milliseconds:

```
203.0.113.7 - - [01/Dec/2026:10:00:01 +0000] "GET /index.html HTTP/1.1" 200 5120 12
```

A `-` for bytes means 0. Blank lines are counted and ignored. Every other line that does not parse
is reported with its line number and the reason, one of the `ParseError` variants: no timestamp, bad
timestamp, no request, bad request, unknown method, bad status (it must be 100 to 599), bad number,
or the wrong number of fields. `sample.log` has 56 lines: 48 good, 7 malformed and 1 blank.

## Layout

Since Drics 0.9, loglens is five modules (RFC 0009). `loglens.drc` is the entry, so the commands
above are unchanged. `drics.toml` gives every module but the entry an empty effect budget, so the
checker refuses an effect in any of them (E610):

| Module | Contents | Budget |
|---|---|---|
| `model.drc` | `Method`, `StatusClass`, `ParseError`, `Request`, `BadLine`, `Parsed`, `PathCount`, `Report`, and the small conversions | pure |
| `parse.drc` | `digits` … `parse_line`, `parse_log`, `route` | pure |
| `stats.drc` | `top_n`, `count_by`, `percentile`, `analyse` | pure (`count_by` passes on the effects of its key function) |
| `report.drc` | `pad_left` … `render`, which gives a list of lines | pure |
| `loglens.drc` | `log_path` (`uses Env`) and `main` (`uses Io, File, Env`) | `Io, File, Env` |

Each module's tests are next to its code; `drics test` names them with their module
(`test stats: percentiles use the nearest rank ... ok`), and the test that reads the sample log is
in the entry. `drics capabilities programs/loglens/loglens.drc` prints each module's budget.

Percentages are Int tenths of a percent (`permille`), because Drics has no fixed-decimal Float
formatting. Percentiles use the nearest-rank method.
