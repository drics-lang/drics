# Making Drics first: the scorecard and the SMART plan (December 26, 2026)

*How Drics measures its rank, where it stands today, and the improvements that move it, one at a
time. It replaces the order of work in [research/PLAN-TO-RANK-1.md](research/PLAN-TO-RANK-1.md)
(December 22), which was written before the native compiler, the 200-task benchmark and the
1.0 scope of [PLAN.md](PLAN.md) ("every field"). Numbers here come from commands in the repository;
a number without one is not in this file.*

## 1. The structure: one loop per improvement

Every improvement is one small release (0.9.x) and goes through the same five steps:

1. **Measure.** Run the scorecard metric it is meant to move (Section 2), on the current `main`.
2. **Diagnose.** Find the cause in the data, not by guessing: records, profiles, probes.
3. **Fix.** One concern per change, with tests, docs and a CHANGELOG line (CONTRIBUTING.md).
4. **Measure again**, with the same command, and keep the raw data.
5. **Record** the before and after here and in the benchmark's RESULTS.md. A change that does not
   move its metric is reverted or kept only for another reason, which is written down.

A goal is done when its metric reaches the target on a run recorded in the repository.

## 2. The scorecard

"Rank" is per area, against the languages people would otherwise use. Today's values, December 26.

| # | Area | Metric (command) | Drics today | Best today | Target for 1.0 |
|---|---|---|---|---|---|
| M1 | AI writes it right | DricsBench first-try pass rate, 200 tasks, 3 models, as a share of Go's (`bench/multi2/ranking.py`) | **99.3% of Go**, 3 models; **3rd of 5** after the retry (Run 13) | Python, Go | ≥ 100% of Go, **1st or tied** |
| M2 | AI writes it cheaply | DricsBench cost, as a multiple of Python's (same command) | **1.32×** (haiku 1.71×, sonnet 1.52×, opus 1.22×; Run 13) | Python 1.00× | ≤ 1.00× |
| M3 | Why it costs more | Thinking tokens, as a multiple of Python's (records' `thinking_tokens`) | 2.3× haiku, 2.9× sonnet, 2.2× opus (Run 13); the code itself is about as long as Python's | Python | ≤ 1.2× |
| M4 | Native speed | Geomean of the speed suite against Go and Rust (docs/BENCHMARKS.md) | 1.03× Go, 1.77× Rust | Rust | ≤ 1.0× Go, ≤ 1.3× Rust |
| M5 | Interpreter speed | `drics run` against CPython (docs/BENCHMARKS.md) | 1.06× CPython's time | CPython, Lua | ≤ 0.5× (RFC 0014) |
| M6 | Small and fast to deploy | Size of a small program: native, WebAssembly (`drics build`, `--target wasi`) | WebAssembly about 90 KB (`wasm` branch) | Go, Rust | published per release, no regression |
| M7 | Reliable | Days the quality clocks run clean (bench/timers/status.sh) | the tree-vs-VM clock had 3 OOM kills on December 26 | | 7 clean days per release, 30 for the checker |
| M8 | Every field | Fields with a working, tested target: backend, CLI, web, mobile, AI/ML, IoT, robotics | 2 of 7 (backend, CLI); web started | | 7 of 7 |
| M9 | Used by people | Pilot users with Drics in production; outside contributors | 0; 0 (the preview starts about January 4–5) | | 3 pilots; 10 contributors |

## 3. What the data says today

**M2 and M3, the largest gap.** On haiku, Drics answers cost 2.02× Python's. The cost is not the
code: apart from thinking, Drics answers are 183,000 output tokens against Python's 186,000.
It is **thinking**: 892,000 tokens against 295,000. 72% of the extra thinking is on the 68 tier-2
tasks (parsers, interpreters, graph algorithms). A probe (`target/probe`, December 26: haiku,
the current guide, 8 of those tasks, "list where you are unsure, do not solve") names what the
model could not settle from the guide, by how often it came up: mutation of collections passed to
functions (20), characters and their codes (19), how strings compare (12), recursive enums (12),
tuples (12), `split` and empty fields (11). The guide says nothing about recursive types and little
about characters. Of haiku's 10 first-try misses, 3 called `random_int` (no such function: the old
guide did not list `std.random`) and 3 named a variable `result` (reserved for `ensures`).

**M1.** First try is within 10% of Go (96.9%), the PRODUCTION §8 bar, but last of five.

**M7.** The tree-vs-VM fuzz clock is killed at its 500 MB limit by some generated programs
(bench/timers/RUNNING.md, December 23: "seed 1000074103 alone takes over 700 MiB"). Each kill is
logged as a failure.

## 4. The SMART goals, in order

Each is Specific, Measurable (metric and command), Achievable (one release or less), Relevant
(the metric it moves) and Time-bound. Dates assume one maintainer with agents; a slip moves the
date, never the target.

| # | Goal | Measure: from → to | Steps | Release, date |
|---|---|---|---|---|
| G1 | **Done Dec 26.** **Finish Run 13** with the current guide, all 3 models and 5 languages; publish the overall ranking | M1, M2 on 3 models: baseline | queue in `target/run13/`; `ranking.py`; RESULTS.md, BENCHMARKS.md, README, website | docs, December 27 |
| G2 | **Guide v2: answer what models think about.** Add recursive types, characters and codes, string ordering, `split` and empty fields, escapes, tuples, collections in functions, `std.random`, `result` reserved; a worked tier-2 example (a small parser) | M3: 3.0× → ≤ 2.0× Python on haiku; M2: ≤ 1.5×; M1: ≥ 98% first try | edit on the `guide-next` branch; then **Run 14**, Drics only, 3 models, 200 tasks, same binary; keep only what helps | docs, January 3 |
| G3 | **Probe every model**, not only haiku: the same probe on sonnet and opus for the 20 tasks with the most extra thinking | list of guide gaps per model | `target/probe/probe.py` with `--model` | January 3 |
| G4 | **Fix the fuzz clock's memory run-away** (seed 1000074103 and the December 26 kills) | M7: 0 OOM kills in 7 days | triage outside the clocks with a larger limit; fix the tree-walker or VM; regression test | 0.9.27 or 0.9.28, January 6 |
| G5 | **Ship WebAssembly** (`--target wasi`, the `wasm` branch, approved) | M8: web started → WASI target released; M6 recorded | merge after 0.9.27; CI with zig and wasmtime | 0.9.29, January 8 |
| G6 | **Language or library fixes the guide cannot make**: where Run 14 still shows heavy thinking on one feature (for example character handling), propose a `std` function or a clearer diagnostic, through an RFC | M3: ≤ 1.2× Python | one RFC per feature, Hardik approves | 0.9.30+, January |
| G7 | **The server-rendered web steps** of docs/research/full-stack.md (typed routes, safe HTML, SQLite, migrations, sessions, forms), one per release, then the "Crew" reference app | M8: web from "started" to "a deployed full-stack app" | as listed there, each with its approval | 0.9.30 to 0.9.38, February |
| G8 | **A faster interpreter** (RFC 0014) | M5: 1.06× → ≤ 0.5× CPython | the RFC's stages | after G7, March |
| G9 | **Native code closer to Rust**: profile the speed suite's slowest programs against Rust | M4: 1.77× → ≤ 1.3× Rust | one program at a time | in parallel with G7, March |
| G10 | **The other fields**, each as its own track with an RFC already drafted: mobile (0003 Part C), AI/ML (0006), IoT and robotics (0004, 0005) | M8: 2 → 7 of 7 | one target at a time, each with a benchmark task tier of its own | 2027 |
| G11 | **People**: the private preview, then opening to everyone when Hardik says | M9 | docs/community/README.md | January 4–5 onward |

**DricsBench grows with the fields.** Every new target adds tasks (web, mobile, AI/ML, IoT), so M1
and M2 keep measuring Drics where it is used, not only on algorithms.

## 5. Rules for this plan

- A goal's metric and command are fixed before the work starts.
- Benchmark runs use the Claude login only, never the API, and record the guide's and binary's
  hashes; a run that changes two things at once (guide and binary) does not count.
- Every goal that changes the language, a diagnostic, CI or security needs Hardik's approval
  (AGENTS.md), and goes through an RFC when it is more than a fix.
