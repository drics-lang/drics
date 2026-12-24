# Stage history

One line per `python3 -I bench/stage_check.py` run.

| when | label | version | tests | fmt | clippy | shop | bench | saved | programs | guide | docs | speed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2026-12-22 21:48 | 0.9.1 baseline | 0.9.1 | 248 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | - |
| 2026-12-22 23:17 | 0.9.2 perf | 0.9.2 | 256 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | geomean Drics/Python = 2.17, Drics/Rust = 41 |
| 2026-12-23 00:18 | 0.9.3 vm | 0.9.3 | 265 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | geomean Drics/Python = 0.97, Drics/Rust = 21 |
| 2026-12-23 00:53 | 0.9.4 errata | 0.9.4 | 279 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | geomean Drics/Python = 0.95, Drics/Rust = 21 |
| 2026-12-23 07:39 | 0.9.5 native-1 | 0.9.5 | 291 | ok | FAIL | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | geomean Drics/Python = 0.95, Drics/Rust = 22 |
| 2026-12-23 07:43 | lsp-1 | 0.9.5 | 311 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | geomean Drics/Python = 0.97, Drics/Rust = 20 |
| 2026-12-23 07:47 | 0.9.5 lsp+e004 | 0.9.5 | 312 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | geomean Drics/Python = 0.97, Drics/Rust = 20 |
| 2026-12-23 08:07 | mcp-1 | 0.9.5 | 10 (3 failed) | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | geomean Drics/Python = 0.96, Drics/Rust = 21 |
| 2026-12-23 09:20 | 0.9.6 native-2 | 0.9.6 | 342 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | - | geomean Drics/Python = 0.98, Drics/Rust = 19 |
| 2026-12-23 11:48 | 0.9.7 native-3 | 0.9.7 | 349 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | ok | geomean Drics/Python = 0.89, Drics/Rust = 23 |
| 2026-12-23 12:39 | 0.9.8 soundness | 0.9.8 | 360 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | ok | geomean Drics/Python = 1.00, Drics/Rust = 21 |
| 2026-12-23 13:44 | 0.9.9 dogfood | 0.9.9 | 379 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 | ok | ok | geomean Drics/Python = 0.93, Drics/Rust = 17 |
| 2026-12-23 14:55 | 0.9.10 std-1 | 0.9.10 | 401 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.96, Drics/Rust = 22 |
| 2026-12-23 16:10 | 0.9.11 std-json | 0.9.11 | 412 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.97, Drics/Rust = 21 |
| 2026-12-23 17:11 | 0.9.12 std-fs | 0.9.12 | 429 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.97, Drics/Rust = 18 |
| 2026-12-23 18:13 | 0.9.13 regex-json | 0.9.13 | 441 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.98, Drics/Rust = 18 |
| 2026-12-23 19:15 | 0.9.14 time-random | 0.9.14 | 464 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.92, Drics/Rust = 19 |
| 2026-12-23 20:18 | 0.9.15 fixes-cost | 0.9.15 | 480 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.96, Drics/Rust = 22 |
| 2026-12-23 20:49 | 0.9.16 crypto | 0.9.16 | 494 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 1.07, Drics/Rust = 24 |
| 2026-12-23 22:02 | 0.9.17 soundness-2 | 0.9.17 | 504 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.97, Drics/Rust = 19 |
| 2026-12-23 23:56 | 0.9.18 ice-diff | 0.9.18 | 511 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 1.02, Drics/Rust = 20, Drics/Go = 12 |
| 2026-12-24 00:53 | 0.9.19 http-client | 0.9.19 | 548 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.87, Drics/Rust = 21, Drics/Go = 13 |
| 2026-12-24 01:25 | 0.9.20 proc | 0.9.20 | 568 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/15 | ok | ok | geomean Drics/Python = 0.98, Drics/Rust = 24, Drics/Go = 13 |
| 2026-12-24 02:15 | 0.9.21 http-server | 0.9.21 | 597 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/9 | ok | ok | geomean Drics/Python = 0.86, Drics/Rust = 26, Drics/Go = 15 |
| 2026-12-24 03:07 | 0.9.22 tools-1 | 0.9.22 | 605 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/9 | ok | ok | geomean Drics/Python = 0.95, Drics/Rust = 24, Drics/Go = 12 |
| 2026-12-24 03:46 | 0.9.23 tools-2 | 0.9.23 | 617 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/9 | ok | ok | geomean Drics/Python = 0.87, Drics/Rust = 25, Drics/Go = 13 |
| 2026-12-24 04:58 | 0.9.24 hardening | 0.9.24 | 641 | ok | ok | 5 passed, 0 failed | tier 1: 40/40  tier 2: 15/15 | h40+14 s40+15 o40+15 | 18/15/17 props 7/7/14/4/3/9 | ok | ok | geomean Drics/Python = 0.90, Drics/Rust = 22, Drics/Go = 12 |
| 2026-12-24 07:23 | 0.9.25 baseline | 0.9.25 | 167 (1 failed) | ok | FAIL | 5 passed, 0 failed | tier 1: 110/110  tier 2: 36/60 | hNone+None sNone+None oNone+None | 18/15/17 props 7/7/14/4/3/9 | ok | ok | geomean Drics/Python = 0.96, Drics/Rust = 23, Drics/Go = 12 |
