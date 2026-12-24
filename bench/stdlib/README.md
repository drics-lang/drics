# DricsBench "stdlib" tier

The tier that RFC 0011 (`rfcs/0011-standard-library.md`) §15 asks for. It has 30 whole programs that
need a standard library: files, JSON, CSV, regex, time zones, hashing, HTTP clients and servers, and
subprocesses. Each one is graded offline against hidden tests in **Drics, Python, Rust, TypeScript and
Go**. Run 10's tiers (`bench/tasks`) test the core language. This tier tests what the RFC adds: the
`std.*` modules and the effect grants that guard them.

Everything here is offline. Network access goes only to fixture servers on `127.0.0.1` at port 0, and
processes only to a fixture program. Building and checking this tier made no model calls.

## Layout

| Path | What it is |
|---|---|
| `tasks/NNN-slug.json` | The public statement, the same for every language: `id, title, group, difficulty, tier: "stdlib", kind, service, description, example, notes, drics_allow, tags` |
| `hidden/NNN-slug.json` | The hidden cases (`{id, cases, timeout_s}`): 170 cases, about 6.6 MB, mostly generated large inputs |
| `tasks_cli.py`, `tasks_service.py`, `tasks_agent.py` | The source of both: statements, cases, and the oracles that compute the expected output of the large inputs |
| `build_tasks.py` | Rewrites `tasks/` and `hidden/` from those three files: `python3 -I bench/stdlib/build_tasks.py` |
| `fixtures.py` | The loopback HTTP fixture server, which logs every request, and the fixture program for 027 |
| `run_stdlib.py` | The harness: grades a folder, grades the references (`--dry-run`), prints prompts, runs a model (Run 11) |
| `estimate_cost.py` | The Run 11 cost estimate below, from Run 10's measured costs (no model calls) |
| `reference/{drics,python,rust,ts,go}/` | One passing reference per task and language |

## Running it

```sh
# All five reference sets (about 1 min 45 s on CPUs 0-7 with --jobs 6):
taskset -c 0-7 python3 -I bench/stdlib/run_stdlib.py --dry-run --jobs 6
# One language, some tasks:
taskset -c 0-7 python3 -I bench/stdlib/run_stdlib.py --dry-run drics --tasks 015,016 --jobs 4
# A folder of answers named NNN-slug.EXT (a missing file counts as a fail):
python3 -I bench/stdlib/run_stdlib.py go path/to/answers --jobs 4 [--json] [--keep]
# What a model would be sent:
python3 -I bench/stdlib/run_stdlib.py --prompt rust 027-proc-safe
```

The toolchains:
- **Drics:** `DRICS`, or `target/release/drics`. Answers are checked with `drics check` and run with
  `drics run main.drc --allow GRANTS -- ARGS`.
- **Python:** this interpreter, run as `-I`.
- **TypeScript:** `node`. The static check strips the types with `module.stripTypeScriptTypes`, exactly
  as `node main.ts` does, then runs `node --check` on the result.
- **Rust:** `rustc --edition 2021 -O`, standard library only, as in Run 10. The repo's `vendor/` is
  not offered, because `run_multi2` builds Rust with plain `rustc`.
- **Go:** `GO`, or the `go` on PATH, with `GOPROXY=off GOTOOLCHAIN=local GOTELEMETRY=off CGO_ENABLED=0`
  and its caches under `target/stdlib-go/` (about 110 MB, safe to delete).

Scratch goes to `target/stdlib/` and is removed unless `--keep`.

## How a task is graded

Each hidden case runs the program as `PROG ARGS...` in a new folder that holds only the case's files.
The environment holds `PATH`, `HOME`, `LANG=C.UTF-8`, `TZ=UTC`, and the variables the task names.
A case can check any of these:
- stdout: exact, with trailing newlines stripped, or compared as JSON;
- the exit status;
- text in stderr, case-insensitive;
- files written (as text or base64), and files that must be absent;
- what the fixtures logged: method, path, query, headers and body of each request, the request count,
  the time between requests (for backoff), and the argv and environment of each tool call.

**Service tasks (015–022)** run each case twice, and both runs must pass:
- `PROG handle`: requests arrive on stdin as JSON lines `{method, path, headers, body}`, and the program
  prints one `{status, headers, body}` line per request. This tests the handler with no socket.
- `PROG serve PORT`: the same requests over loopback HTTP, once the port accepts connections.

021 also has one case run only in serve mode: a binary PNG.

A task passes only when its program builds and every case passes. There is no partial credit.

**Drics grants.** Each Drics run gets exactly the grants in `drics_allow`, with `$DIR`, `$PORT`,
`$FPORT` (the fixture's port), `$DEADPORT` (a closed port) and `$TOOL` filled in. A program that asks
for more fails, which is part of the test. The other languages run with no sandbox. Their prompts say
the same rules in words.

**Checking the tests.** Broken Python versions of 006, 008, 016, 017, 021, 024, 025, 026 and 027 were
graded and all failed. The faults were: `shell=True`, an unencoded cursor, no backoff sleep, no
path-traversal check, a signature check that always passes, a reversed time order, no sorting, and no
conversion to UTC.

## The tasks

| Id | Group | Title | Cases | Drics grants |
|---|---|---|---|---|
| 001-grep | CLI | grep for fixed strings | 16 | Io,Env,File:$DIR |
| 002-config-merge | CLI | Merge configuration layers | 11 | Io,Env,File:$DIR |
| 003-csv-report | CLI | CSV sales report | 7 | Io,Env,File:$DIR |
| 004-git-summary | CLI | Summarize a git log (from a fixture) | 7 | Io,Env,File:$DIR |
| 005-cli-args | CLI | Parse command-line flags (std.cli) | 11 | Io,Env |
| 006-path-walk | CLI | List a directory tree | 7 | Io,Env,File:$DIR |
| 007-regex-extract | CLI | Extract emails, order ids and amounts | 5 | Io,Env,File:$DIR |
| 008-tz-report | CLI | Meeting times across time zones | 5 | Io,Env,File:$DIR |
| 009-checksums | CLI | SHA-256 checksums | 6 | Io,Env,File:$DIR |
| 010-access-log | CLI | Web server log statistics | 5 | Io,Env,File:$DIR |
| 011-json-to-csv | CLI | Convert JSON records to CSV | 7 | Io,Env,File:$DIR |
| 012-duplicate-files | CLI | Find duplicate files | 4 | Io,Env,File:$DIR |
| 013-template | CLI | Fill in a text template | 11 | Io,Env,File:$DIR |
| 014-business-days | CLI | Count business days | 10 | Io,Env,File:$DIR |
| 015-todo-api | Service | To-do list HTTP API | 2 | Io,Env,Net.listen:$PORT |
| 016-webhook-hmac | Service | Webhook receiver with HMAC signatures | 2 | Io,Env,Net.listen:$PORT |
| 017-rate-limiter | Service | Token-bucket rate limiter | 2 | Io,Env,Net.listen:$PORT |
| 018-json-validate | Service | JSON validation endpoint | 1 | Io,Env,Net.listen:$PORT |
| 019-kv-etag | Service | Key-value store with ETags | 1 | Io,Env,Net.listen:$PORT |
| 020-url-shortener | Service | Link shortener | 2 | Io,Env,Net.listen:$PORT |
| 021-static-files | Service | Safe static file server | 2 | Io,Env,File:$DIR,Net.listen:$PORT |
| 022-search-api | Service | Search API with pagination | 1 | Io,Env,File:$DIR,Net.listen:$PORT |
| 023-call-api | Agent | Call a weather API | 10 | Io,Env,Net:127.0.0.1:$FPORT,Net:127.0.0.1:$DEADPORT |
| 024-summarize-json | Agent | Summarize orders as JSON | 5 | Io,Env,File:$DIR |
| 025-retry-backoff | Agent | Retry with exponential backoff | 7 | Io,Env,Clock,Net:127.0.0.1:$FPORT,Net:127.0.0.1:$DEADPORT |
| 026-paginate | Agent | Follow a paginated API | 4 | Io,Env,Net:127.0.0.1:$FPORT |
| 027-proc-safe | Agent | Run a program once per file, safely (injection-proof argv) | 4 | Io,Env,File:$DIR,Proc:$TOOL |
| 028-post-records | Agent | Create records through an API | 4 | Io,Env,File:$DIR,Net:127.0.0.1:$FPORT |
| 029-batch-fetch | Agent | Fetch a list of URLs | 4 | Io,Env,File:$DIR,Net:127.0.0.1:$FPORT,Net:127.0.0.1:$DEADPORT |
| 030-download-verify | Agent | Download a file and verify its checksum | 7 | Io,Env,File:$DIR,Net:127.0.0.1:$FPORT |

A service case is a whole sequence of requests (up to 29, in order, sharing state), so service tasks have
few cases.

## The references: 30/30 in every language

`--dry-run` on drics 0.9.23, Python 3, rustc (std only), Node 26 and Go 1.27.5 gives **drics 30/30,
python 30/30, rust 30/30, ts 30/30, go 30/30**.

- **005-cli-args** uses `std.cli` (`cli.decode(args())`, RFC 0011 §9.2). The tier was first written
  against a binary without it, which failed with E600. `target/release/drics` now has `src/std/cli.drc`,
  and the reference passes. `reference/drics/005-cli-args.nocli.drc` parses the flags by hand and also
  passes. It is kept for binaries built before `std.cli`, and `--dry-run` ignores it.
- The harness can still mark a reference as pending, through `reference/LANG/PENDING.json`
  (`{"NNN-slug": {"reason": ...}}`). No reference is pending now.

## Fairness

- Every language gets the same statement. The only parts that differ are how `PROG` is run, the
  toolchain and library rules, and, for Drics, the grants.
- **Rust is graded with its standard library only**, as in Run 10. That forces it to write its own
  JSON, HTTP/1.1 server and client, SHA-256, HMAC, CSV, percent-encoding, RFC 3339 and TZif
  (`/usr/share/zoneinfo`) handling. Its references are 7–8× the size of the others' (about 700 lines
  of helpers per file). This measures a real cost of the language, but it is a choice of the benchmark.
  Report Rust's stdlib results separately from its Run 10 results.
- Python, TypeScript (only `node:` built-ins) and Go are graded with their standard libraries only. Go's
  `net/http` answers a malformed request target with its own plain-text 400 (seen in 021), so the Go
  references use a small HTTP server over `net.Listen`. A model's answer may hit the same problem, and
  that is a fair failure.
- Time zones come from the system tzdata (2026f) for Python, Go, Rust and Drics, and from Node's ICU
  for TypeScript. All five agree on every case. The zones tested (Lisbon, Halifax, Lord_Howe, Dublin,
  and so on) have rules that are stable in both.

## Run 11: including this tier

`--model LANG MODEL` runs the Run 10 pipeline unchanged on this tier. It reuses `bench/multi2/run_multi2.py`
(`ask`, `solve`, the record format, and the guide frozen into `OUT/guide-prompt/`):
- One prompt per task, with no tools. Every call goes through `claude -p --system-prompt`.
- **Drics:** Run 10's system prompt followed by `<drics-guide>` and the guide given by `--guide`. The
  default is `docs/guide/drics-for-models.md`, which must describe the `std.*` modules used here. The
  user message says "Its guide is in the system prompt". Using the guide's cache, as in Run 10, is what
  keeps Drics's prompt cost close to Python's.
- **Python, Rust, TypeScript:** Run 10's system prompts, unchanged. **Go** gets the same instruction
  with "Go" in it.
- **One retry, only when the static check rejects the answer.** The retry shows the check's output
  (`drics check`, Python's `compile`, rustc, Node, `go build`). Hidden test results are never shown.

```sh
for M in haiku sonnet opus; do for L in drics python rust ts go; do
  taskset -c 0-7 python3 -I bench/stdlib/run_stdlib.py --model $L $M --jobs 4 \
      --out target/stdlib/run11; done; done
```

The records go to `OUT/LANG/MODEL/records/`, in Run 10's format, so `bench/multi2/report.py`-style
tables work on them. Records already there are skipped, so a stopped run can be resumed. This path was
checked offline, with `ask` replaced by a stub that answers with the references and gives one broken
first answer. All five languages wrote records, took the retry, and passed. No model was called.

## Cost estimate for Run 11 (`python3 -I bench/stdlib/estimate_cost.py`)

Method: Run 10's measured cost per task (`target/multi2/report.json`, with the CLI prices fitted
exactly) is split into a prompt part and an output part.
- The prompt part is scaled by this tier's prompt size. Prompts average 2,829–3,110 characters against
  Run 10's 1,636. For Drics the guide counts too: it has grown from 8,196 to 15,641 characters.
- The output part is scaled by the size of this tier's references over Run 10's references in the same
  language: Drics 2.3×, Python 3.3×, TypeScript 3.3×.
- Go has no Run 10 data, so it uses Python's figures scaled by Go's references.
- Rust is given as a range:
  - the low end scales like Python, for a model that writes only the helpers it needs;
  - the high end scales by Rust's own references (19.7×), for a model that writes helpers as complete
    as the references'.
- Retries are not modelled. Run 10 had 2 retries in 660 answers.

| Model | Drics | Python | Rust | TypeScript | Go | All 5 |
|---|---|---|---|---|---|---|
| haiku | $0.11 | $0.09 | $0.11 to $0.58 | $0.12 | $0.11 | $0.53 to $1.00 |
| sonnet | $0.94 | $0.77 | $0.92 to $4.22 | $0.86 | $0.96 | $4.45 to $7.75 |
| opus | $1.92 | $2.16 | $2.80 to $14.23 | $2.20 | $2.78 | $11.86 to $23.28 |
| **All 3** | $2.97 | $3.01 | $3.83 to $19.02 | $3.17 | $3.86 | **$16.84 to $32.03** |

These are per pass of 30 tasks. For a budget, plan on **about $35 for every model and language**, or
**about $18 without Rust on opus**. Opus's high Rust figure is the most uncertain number in the table.
If the budget is tight, run Rust on opus last. The estimate is an extrapolation from Run 10, not a
measurement. A haiku pilot on 2 tasks per language costs well under $0.10, and would calibrate the
output scale before the full run.
