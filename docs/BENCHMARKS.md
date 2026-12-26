# Drics benchmarks: speed and AI code generation

This page collects what has been **measured** about Drics, as of prototype 0.9.25
(December 25, 2026). Each number links to its raw data and can be reproduced with one command.
Where Drics loses, this page says so.

**In short:**

| Question | Answer (measured) |
|---|---|
| How fast is native Drics? | About Go's speed: **1.03× Go**, 1.77× Rust, and about **14× faster than CPython** (geomean of 10 programs) |
| How fast is the Drics VM (`drics run`)? | About CPython's speed: **1.06× Python** |
| Do AI models write working Drics? | Yes: on all 200 DricsBench tasks, **598 of 600 answers after one fix round** (Go and Python 599, TypeScript 597, Rust 584); first try **99.3% of Go's** (Run 13) |
| Does Drics use fewer AI tokens? | **Not yet.** It costs **1.32× Python** overall (1.22× on opus, 1.71× on haiku; Run 13): models *think* 2.2–2.9 times as long before writing Drics; the code they write is about as long as their Python |

## 1. Speed

### Machine and method

| | |
|---|---|
| CPU | 13th Gen Intel Core i7-1355U (10 cores, 12 threads, up to 5.0 GHz), laptop |
| Memory | 30 GiB |
| OS | Linux (Ubuntu), x86-64 |
| Toolchains | Python 3.14.7 (CPython), rustc 1.97.1, Go 1.27.5, Node.js (JavaScript), gcc 15.2.0 (the C compiler behind `drics build`) |
| Drics | 0.9.25, `target/release/drics`; *Native* is `drics build FILE.drc -O2 --release` |
| Runs | Each program 10 times per language, the **fastest** wall time kept, start-up included, every run pinned to CPUs 0–7 (`taskset -c 0-7`) |
| Checks | The runner compares every language's output byte for byte and stops if any differs |
| Noise | The repository's long-running fuzz and soak clocks were running on the same machine. Single numbers can move by tens of percent between runs (in an earlier run `loop_sum` went from 1.35× to 0.67× Go); compare geomeans, not single rows |

The ten programs ([bench/perf/progs/](../bench/perf/progs/)) are the same algorithm, sizes and
output in every language: an integer loop, recursive `fib`, a merge sort, string building, a map of
counts, records, closures, a small expression parser, spectral norm, and list operations. They
test the language core, not libraries such as NumPy.

### Results (wall seconds, fastest of 10)

| program | Drics VM | Drics native | Python | Rust | Go | JavaScript | Native / Go | Native / Python |
|---|---|---|---|---|---|---|---|---|
| start-up (hello) | 0.004 | 0.002 | 0.028 | 0.001 | 0.002 | 0.048 | 0.73 | 0.06 |
| loop_sum | 0.224 | 0.007 | 0.417 | 0.006 | 0.007 | 0.084 | 1.02 | 0.02 |
| fib | 0.573 | 0.033 | 0.348 | 0.011 | 0.018 | 0.079 | 1.88 | 0.10 |
| sort | 0.310 | 0.118 | 0.597 | 0.038 | 0.138 | 0.510 | 0.85 | 0.20 |
| strings | 0.277 | 0.048 | 0.203 | 0.058 | 0.084 | 0.138 | 0.58 | 0.24 |
| map | 0.340 | 0.105 | 0.316 | 0.027 | 0.044 | 0.144 | 2.35 | 0.33 |
| records | 0.668 | 0.011 | 0.593 | 0.012 | 0.012 | 0.083 | 0.89 | 0.02 |
| closures | 0.330 | 0.021 | 0.350 | 0.010 | 0.033 | 0.106 | 0.64 | 0.06 |
| parser | 0.574 | 0.018 | 0.333 | 0.007 | 0.010 | 0.132 | 1.78 | 0.06 |
| spectral | 0.321 | 0.006 | 0.249 | 0.004 | 0.004 | 0.062 | 1.36 | 0.02 |
| listops | 0.508 | 0.023 | 0.461 | 0.019 | 0.051 | 0.116 | 0.46 | 0.05 |
| **geomean** (10 programs, not hello) | | | | | | | **1.03** | **0.07** |

Other geomeans of the same run: native / Rust **1.77** (1.56 with `map` against Rust's `BTreeMap`,
the same kind of ordered map Drics uses); native / JavaScript 0.21; VM / Python **1.06**; VM / Go 16;
VM / Rust 28. Raw data: [bench/perf/results/0.9.25-i7.json](../bench/perf/results/0.9.25-i7.json).
Earlier runs on the same machine: 0.99× Go on 0.9.18 ([bench/perf/GO.md](../bench/perf/GO.md)) and
0.98× Go on 0.9.24.

**Where Drics is behind:**

- **`map`, 2.35× Go**: Drics maps are ordered B-trees (keys come out sorted); Go and Rust's
  `HashMap` are hash tables. Against Rust's ordered `BTreeMap` the gap is 1.07×.
- **`fib`, 1.88× Go**: a real slowdown in 0.9.25, now found and fixed. 0.9.25 added a shadow call
  stack, so that a native program that fails prints its stack trace; each call updated a shared
  counter, which made `fib` 1.9 times as slow (43 ms against 0.9.18's 22 ms, alternating runs on
  one CPU). The stack is now indexed by the call depth every function already receives, and the
  same `fib` takes 26 ms, with the same stack traces (`tests/traces.rs`). The table above is
  from before the fix.
- **`parser`, 1.78× Go**, and every program against Rust, which is fastest on most rows.
- **The VM** is an interpreter: 16× slower than Go. Use `drics build` for speed.

**The same run by median, and how much it varied.** The table uses the fastest of 10 runs, which
favours no language but hides noise. By the median of the 10 runs the conclusions hold: native /
Go **1.04**, native / Rust 1.84, native / Python 0.077 (13× faster), VM / Python 1.02. The runs
varied a lot: the coefficient of variation (standard deviation over mean) of the native times was
12% to 33% per program, because the machine's load average was 17 on 12 CPUs (the fuzz and soak
clocks). This run is therefore an estimate, not a publication-grade result: see "Next" below.

**Reproduce:**

```sh
cargo build --release
python3 -I bench/perf/run_perf.py --drics target/release/drics --native -O2 --release \
    --pin 0-7 --best --runs 10 --summary --langs Drics,Python,Rust,Go,JavaScript
```

### Tools on a 10,000-line project (TASKS.md D01)

PLAN.md Section 8 sets two targets: a debug build of a 10,000-line project in under 1 second, and
under 100 ms from an edit to an error. Measured on December 26, 2026, on the same 12-core Linux machine
while DricsBench ran (load average 12, so these are upper bounds), with a generated project of 20
modules and 10,224 lines, each module importing the one before (`bench/perf/gen_big_project.py`):

| What | Time | Target |
|---|---|---|
| `drics check main.drc` (the whole program) | 0.06–0.10 s, 21 MB | — |
| `drics build -g main.drc` (native, debug information) | 0.90 s, 67 MB | under 1 s: **met** |
| `drics build main.drc` | 0.76 s | — |
| Editor: edit to diagnostics, one file open (`bench/perf/lsp_edit_time.py`, median of 20) | 5 ms (first module) to 51 ms (`main.drc`) | under 100 ms: **met** |
| Editor: four files open, editing the module all four import | 77 ms median, 98 ms max (was 127 ms median) | under 100 ms: **met** |
| Editor: four files open, editing `main.drc` | 65 ms median (was 170 ms) | under 100 ms: **met** |

The editor numbers before the fix are 0.9.25's: it re-checked every open file's program after every
edit, one after another. It now re-checks only the programs that read the edited file, on one
thread each, and keeps the others' diagnostics. Incremental checking (RFC 0012, B.3) is therefore
not needed for these targets yet; it is worth measuring again at 50,000 lines.

## 2. AI code generation: DricsBench

[DricsBench](../bench/) asks AI models to write the same programs in Drics, Python, Rust,
TypeScript and Go, then runs each answer against hidden tests. A failed answer gets one retry, with
the compiler's or the test's message. It measures what matters for an AI-native language: the
**successful tasks per token**, not the shortest syntax.

### Latest run (Run 13, December 26, 2026): all 200 tasks

All 200 tasks (001–200), one sample per task, three models (`claude-haiku-5-5`, `claude-sonnet-5-6`,
`claude-opus-5-6`), five languages, 3,000 answers; Drics 0.9.25 with its model guide
([docs/guide/drics-for-models.md](guide/drics-for-models.md)) in the system prompt.

| Rank | Language | First try (of 600) | After one retry | First try vs Go | Cost vs Python (all; haiku, sonnet, opus) |
|---|---|---|---|---|---|
| 1 | Python | 596 | 599 | 100.5% | 1.00× |
| 2 | Go | 593 | 599 | 100.0% | 0.96× (1.10, 1.13, 0.89) |
| 3 | **Drics** | 589 | **598** | **99.3%** | 1.32× (1.71, 1.52, 1.22) |
| 4 | TypeScript | 595 | 597 | 100.3% | 1.07× (1.31, 1.16, 1.03) |
| 5 | Rust | 582 | 584 | 98.1% | 1.34× (1.33, 1.29, 1.36) |

- **Correctness:** sonnet and opus finish all 200 tasks in Drics after one retry; haiku finishes 198.
  Drics is within 1% of Go on the first try, and ahead of TypeScript and Rust after the retry.
- **Cost:** Drics is still dearer than Python, Go and TypeScript, and the cause is **thinking**: models
  think 2.2–2.9 times as long before writing Drics as before writing Python (haiku 3,390 against
  1,446 tokens per answer, sonnet 462 against 161, opus 380 against 171). The next guide answers what
  they think about (TASKS.md A02) and Run 14 measures it.
- **Limits:** one sample per task, one vendor's models, the CLI's cost estimate (not a bill).

### Run 12 (December 25, 2026): tasks 001–055

55 tasks (001–055), one sample per task, three models (`claude-haiku-5-5`, `claude-sonnet-5-5`,
`claude-opus-5-5`), Drics at commit 1da945c with its model guide
([docs/guide/drics-for-models.md](guide/drics-for-models.md)) in the system prompt.

| Language | First try (haiku / sonnet / opus) | After one retry | Cost relative to Python (haiku, sonnet, opus) | Run 11 |
|---|---|---|---|---|
| **Drics** | 54 / 54 / 55 | **55 / 55 / 55** | 1.53, 1.37, **1.03** | 1.51, 1.40, 1.17 |
| Python | 55 / 55 / 55 | 55 / 55 / 55 | 1, 1, 1 | 1, 1, 1 |
| Rust | 55 / 55 / 55 | 55 / 55 / 55 | 1.32, 1.10, 1.21 | 1.27, 1.14, 1.21 |
| TypeScript | 55 / 55 / 55 | 55 / 55 / 55 | 1.38, 1.08, 0.94 | 1.34, 1.12, 1.09 |
| Go | 55 / 55 / 55 | 55 / 55 / 55 | 1.10, 1.01, 0.82 | 1.03, 1.00, 0.87 |

- **Correctness:** every model finished every task in Drics after one retry; the two first-try
  misses were fixed by `drics check`'s message.
- **Code length:** the models' Drics answers, without comments and tests, are 1.09, 1.09 and 1.06
  times as long as their Python answers (a rough local count; Run 10 measured 1.14–1.24 with the
  CLI's count). Run 10's largest gap came from a guide that did not mention BigInt, so every model
  wrote its own big-number type; today's guide lists it.
- **Cost:** for opus Drics now costs about what Python does. For haiku and sonnet it is still the
  most expensive language, and the cause is **thinking**, not code:

  | Thinking per answer | Python | Drics | Drics, Run 10 |
  |---|---|---|---|
  | haiku | 645 | **1,574** | 2,091 |
  | sonnet | 116 | **261** | 308 |
  | opus | 133 | **193** | 276 |

  The guide in the system prompt is cached, so its ~3,600 tokens cost about a tenth of their size.
  Drics does not yet use fewer tokens than Python or Go, and this page does not claim it does.
- **Limits:** 55 tasks, one sample each, one vendor's models. The 1.0 goal is 200 tasks (all 200
  now exist, with reference answers in Drics and Python).

Every run, with its prompts, answers and costs: [bench/RESULTS.md](../bench/RESULTS.md).

## 3. What Drics checks that the others do not

These are not speed or token numbers. They are what a program's author, or the agent writing it,
gets from the checker in Drics and must otherwise get from libraries, review or tests:

| Checked before the program runs | Drics | Python | Rust | Go |
|---|---|---|---|---|
| Types | yes | with an optional checker (mypy, pyright) | yes | yes |
| What each function may do (`uses Io, Net, File, ...`) | **yes** | no | no | no |
| What each dependency may do (`[grants]`, E270), and when that grows (E271) | **yes** | no | no | no |
| Contracts (`requires`, `ensures`), tested on generated inputs or proved with z3 | **yes** | with libraries | with libraries | no |
| No null, no exceptions (`Option`, `Result`, `?`) | yes | no | yes | no (nil, panics) |
| Every diagnostic with a machine-applicable fix, as JSON | **yes** | no | partly | partly |

## 4. Next

An outside review of this page (December 25, 2026) asked for a stronger method. Done, or planned:

| Asked for | State |
|---|---|
| Median, spread and all raw times | **Done**: the results file keeps all 10 times; `run_perf.py` now also saves `max_s`, `stdev_s` and `cv`, and the median figures are above |
| Peak memory, build time, binary size | **Done in `run_perf.py`** (0.9.25): peak RSS from one more run under GNU time, and the build time and size of each Native, Rust and Go binary; first numbers below, full table with the next run |
| An idle machine | **Planned for December 27**, when the 72-hour soak ends: the fuzz clocks pause during the run (a pause does not reset them), 30 runs, median first |
| More programs (30 to 50) and more AI tasks (200) | Planned: DricsBench to 200 tasks is a 1.0 gate; more speed programs after it |
| Faster maps | Open: Drics maps are ordered B-trees; 1.07× Rust's ordered `BTreeMap`, but 2.35× Go's hash map. A hash map in `std` is a candidate RFC (it would be a new type, which needs the maintainer's approval) |
| Other AI vendors | Not now: the project spends nothing, and other vendors' models cost money to call |
| Fewer tokens | Measured: the cost is the models' extra **thinking**, not the guide (cached) or the code's length. Next: read the models' thinking on the hard tasks, find what they are unsure of, and answer it in the guide; then measure again |

First resource numbers (3 runs, the same loaded machine, so indicative only):

| program | Native | Rust | Go | Python | Drics VM |
|---|---|---|---|---|---|
| `fib` peak memory | 1.8 MiB | 2.2 MiB | 2.0 MiB | 10.4 MiB | 8.3 MiB |
| `map` peak memory | 7.8 MiB | 8.7 MiB | 8.3 MiB | 36.5 MiB | 25.6 MiB |
| binary size (geomean) | **19 KiB** | 4,263 KiB | 2,298 KiB | | |
| build time (geomean) | 0.44 s | 0.20 s | 0.10 s | | |

Native Drics binaries are small: they link the system C library dynamically, and the linker drops
unused sections and symbols (`--gc-sections`, `-S`); Rust and Go link their standard libraries
statically. Native builds are the slowest, mostly the C compiler's time.
