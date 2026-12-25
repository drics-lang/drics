# Drics benchmarks: speed and AI code generation

This page collects what has been **measured** about Drics, as of prototype 0.9.25
(December 25, 2026). Each number links to its raw data and can be reproduced with one command.
Where Drics loses, this page says so.

**In short:**

| Question | Answer (measured) |
|---|---|
| How fast is native Drics? | About Go's speed: **1.03× Go**, 1.77× Rust, and about **14× faster than CPython** (geomean of 10 programs) |
| How fast is the Drics VM (`drics run`)? | About CPython's speed: **1.06× Python** |
| Do AI models write working Drics? | Yes: **55 of 55 tasks after one fix round, for all three models**, as with Go, Python, Rust and TypeScript; first try 52, 55 and 55 |
| Does Drics use fewer AI tokens? | **Not yet.** It costs **1.17 to 1.51× Python** and **1.35 to 1.47× Go**, mostly because of the language guide sent with every prompt |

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
- **`fib`, 1.88× Go**: on 0.9.18 the same program was 0.81× Go (0.015 s against 0.033 s now). This
  may be noise from the clocks sharing the CPUs or a slowdown since 0.9.18; it is open and will be
  re-measured on a quiet machine.
- **`parser`, 1.78× Go**, and every program against Rust, which is fastest on most rows.
- **The VM** is an interpreter: 16× slower than Go. Use `drics build` for speed.

**Reproduce:**

```sh
cargo build --release
python3 -I bench/perf/run_perf.py --drics target/release/drics --native -O2 --release \
    --pin 0-7 --best --runs 10 --summary --langs Drics,Python,Rust,Go,JavaScript
```

## 2. AI code generation: DricsBench

[DricsBench](../bench/) asks AI models to write the same programs in Drics, Python, Rust,
TypeScript and Go, then runs each answer against hidden tests. A failed answer gets one retry, with
the compiler's or the test's message. It measures what matters for an AI-native language: the
**successful tasks per token**, not the shortest syntax.

### Latest run (Run 11, December 24, 2026)

55 tasks (001–055), one sample per task, three models (`claude-haiku-5-5`, `claude-sonnet-5-5`,
`claude-opus-5-5`), Drics 0.9.25 with its model guide
([docs/guide/drics-for-models.md](guide/drics-for-models.md)) in the system prompt.

| Language | First try (haiku / sonnet / opus) | After one retry | Cost relative to Python (haiku, sonnet, opus) |
|---|---|---|---|
| **Drics** | 52 / 55 / 55 | **55 / 55 / 55** | 1.51, 1.40, 1.17 |
| Python | 55 / 55 / 55 | 55 / 55 / 55 | 1, 1, 1 |
| Rust | 55 / 55 / 55 | 55 / 55 / 55 | 1.27, 1.14, 1.21 |
| TypeScript | 55 / 55 / 55 | 55 / 55 / 55 | 1.34, 1.12, 1.09 |
| Go | 55 / 55 / 55 | 55 / 55 / 55 | 1.03, 1.00, 0.87 |

- **Correctness:** every model finished every task in Drics after one retry. Haiku's three first-try
  misses were each fixed by `drics check`'s message (`abs(n)` for `n.abs()`; the literal
  `-9223372036854775808`; an unclosed `${` in a string).
- **Cost:** Drics is the most expensive language here, mostly because of the guide in every prompt,
  and its source is long: the 55 reference answers are **1.57× Python's tokens** (Rust 1.47×,
  TypeScript 1.21×). Drics does not yet use fewer tokens than Python or Go, and this page does not
  claim it does.
- **Limits:** 55 tasks, one sample each, one vendor's models. The 1.0 goal is 200 tasks.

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

- Cut the model guide and let agents look details up through `drics mcp`, then measure the cost
  again: the target is a total cost no higher than Go's.
- Grow DricsBench from 55 to 200 tasks.
- Re-measure `fib` and the rest on a quiet machine, and find the cause if the slowdown is real.
