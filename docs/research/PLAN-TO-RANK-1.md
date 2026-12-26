# Making Drics first: the combined plan (December 22, 2026, revised the same day)

> **December 26, 2026:** the measured scorecard and the current order of work are in
> [../RANK-1.md](../RANK-1.md). This file keeps the research behind them.

> **Positioning, in one line: "Truss proves what code computes; Drics controls what code can do."**

*Revision 2 (after prototype 0.5 and two more reports):* static types and generics are done (RFC 0001,
prototype 0.5); the rankings now count the competitors in [competitors.md](competitors.md) where they
are ahead (Aver ships allowlists and replay; Vera has cross-language benchmark evidence and static
contract proofs); the order of work in Section 5 is new; Section 7 adds the lessons from
[dotnet.md](dotnet.md); and [RFC 0008](../../rfcs/0008-verified-contracts.md) (verified contracts) is
added.

This brings together five research reports and seven RFC drafts:

- [backend-web-mobile.md](backend-web-mobile.md), with RFCs [0002 concurrency](../../rfcs/0002-concurrency.md) and [0003 web and UI](../../rfcs/0003-web-and-ui.md)
- [iot-robotics-systems.md](iot-robotics-systems.md), with RFCs [0004 embedded and real-time](../../rfcs/0004-embedded-and-realtime.md) and [0005 FFI and robotics](../../rfcs/0005-ffi-and-robotics.md)
- [ai-ml-tooling.md](ai-ml-tooling.md), with RFCs [0006 Python interop and tensors](../../rfcs/0006-python-interop-and-tensors.md) and [0007 AI-native tooling](../../rfcs/0007-ai-native-tooling.md)
- [competitors.md](competitors.md) (Truss, Vow, Sigil, Aver, Vera), with RFC [0008 verified contracts](../../rfcs/0008-verified-contracts.md)
- [dotnet.md](dotnet.md) (what to learn from .NET, and whether to target the CLR)

RFC [0001 static types](../../rfcs/0001-static-types.md) is accepted and implemented in prototype 0.5.
The other seven RFCs are **drafts**. Nothing in them is built yet, and every ranking below is a judgement from the
sources, not a measurement.

## 1. The one idea behind every win

All three reports reached the same conclusion on their own: **Drics wins wherever it matters that every
effect is visible in the signature and is a capability that can be granted, narrowed, faked or recorded.**
Python, Go, Rust, C++ and TypeScript cannot add this later, because their libraries assume that any code may
do anything. So every area plan below is the same mechanism applied to a different domain:

| The effect system used as... | ...gives | Area |
|---|---|---|
| a **permission** | packages that cannot use `Net` unless the app grants it (stops supply-chain worms); AI-written code run with only the effects you allow | security, AI agents, backend |
| a **fake** | deterministic simulation tests: swap `Clock`, `Net`, the scheduler, sensors and actuators | backend, robotics |
| a **recording** | a journal of every effect result, so a run (training, a robot, a bug) can be replayed exactly | ML, robotics, debugging |
| a **proof** | `#[no_alloc]` and `#[realtime]` checked at compile time; pure views and pure model graphs | IoT, robotics, UI, ML |
| a **target** | code that uses `Db` cannot be built for the browser; firmware cannot use `Net` | web, mobile, embedded |
| a **label of authority** | `uses Actuate` only by name in the manifest; hardware labels per driver | robotics, IoT |

## 2. Rankings by area: today, and what the plan can reach

"Reachable" assumes the listed RFCs are built. The honest notes come from the research reports.
"Leader today" counts what is **shipped**, so an agent-first competitor that ships a feature Drics
only plans is named, even where it is a small project.

| Area | Leader today | Drics today | Reachable | Key RFCs | Honest note |
|---|---|---|---|---|---|
| Backend services | Go, Elixir | not usable (interpreter) | **1st** | 0001, 0002, 0003 | needs the native compiler and libraries; the ecosystem is the gap |
| Supply-chain security | none strong | design only | **1st** | 0003 (E270–E273) | nobody else can do per-package capabilities |
| Running AI-written code safely | **Aver** (run-time allowlists for hosts, paths and env keys in `aver.toml`) | shipped in 0.6 (`--allow`, E440; Section 5) | **1st** | 0007 (E440–E444) | Aver is ahead today; Drics's edge is rejecting *before* the run (static) and, later, per package |
| Errors an AI agent can act on | Rust; Vera and Truss among agent languages (registry, `goal`) | strong: every code has a fix, JSON | **1st** | 0007 | needs machine-applicable fixes, which 0.6's `drics fix` starts |
| Reproducible runs and replay | **Aver** (`--record`, `replay --diff`, cross-backend) | shipped in 0.7 (`--record`, `replay`, `test --fakes`; Section 5) | **1st** | 0006 part 5, journal next after 0.6 | Aver shipped it first; Drics's claim lasts only if the journal ships soon and covers fakes in tests |
| Evidence that models write it well | **Vera** (VeraBench: 60 problems, 9 models, Python and TypeScript baselines) | own benchmark, 3 models, no baseline | **tie for 1st** | bench/xlang (in progress) | 40/40 without a baseline proves nothing against Vera's 98%; the cross-language run decides |
| Static checking of contracts | **Vera** (Z3, tiered), Vow (ESBMC), Truss (own prover); Rattle (Anthropic research preview, proofs down to x86, 2026-12-17; [landscape](language-landscape-2026.md)) | run time, plus `--prove` tier 1 with z3 (0.8; Section 5) | 2nd–3rd | 0008 | not the lead on purpose: property tests first, an optional solver later |
| Robot simulation and deterministic tests | Python tools | design only | **1st** | 0005 | nobody makes the robot code itself replayable |
| Robot control and ROS 2 nodes | C++ | none | **1st for new projects** | 0004, 0005 | C++ owns existing frameworks |
| Real-time firmware | C, Ada | none | **1st for new projects** | 0004 | vendor SDKs stay C |
| ML deployment and inference | C++ | none | **1st** | 0006 | through `torch.export` import and pure graphs |
| Cloud (single binary, cold start, Wasm) | Go, Rust | none | **tie for 1st** | 0003 + native compiler | |
| CLI tools | Python, Go | **works today**, statically typed since 0.5 | **1st or 2nd** | 0001 (done) | three real CLI programs already written |
| Web frontend | TypeScript | none | 3rd–4th | 0003 | the JavaScript ecosystem cannot be replaced |
| Mobile apps | Swift, Kotlin, Flutter | none | 3rd | 0003 (host shell) | a shared core with native widgets |
| Hobby IoT | MicroPython | none | 2nd | 0004 (simulator board) | the on-device REPL keeps MicroPython first |
| Certified safety-critical | C (MISRA), SPARK | none | not first for years | 0004 | needs a qualified compiler |
| ML research, training, notebooks, GPU kernels | Python, CUDA | none | **not first** | 0006 (interop) | aim to be the best thing Python researchers *ship to* |

**Average:** if the plan is built, Drics could be first or tied for first in up to 12 of the 18 areas.
That count includes two areas where it is first only for new projects, one tie that depends on a
benchmark not yet run, and CLI tools, where it is first or second. It is in the top three of 15 or 16
areas, depending on web frontend. In two of the "1st" areas (safe runs, replay) a small competitor,
Aver, is ahead today, so those are races, not leads. That is a projection about a language that does not exist yet as a compiler. The two areas it
cannot win (ML research and certified safety-critical code) depend on ecosystems and certification, not on
language design.

## 3. Competitors that appeared during this research

[competitors.md](competitors.md) has the full comparison. Where they are ahead of Drics **today**: Aver
on shipped tooling (allowlists, record/replay, skill installer, LSP, `llms.txt`); Vera on evidence
(cross-language benchmark) and static contract proofs; Truss on proofs, packages and attention; Vow on
static contract checking with counterexamples. Drics is not behind on familiar syntax, effect variables
on function values, and diagnostics that carry fixes.

- **Aver** (github.com/jasisz/aver): a Rust-based language for auditable AI-written code with explicit
  effects. It is the closest design to Drics found so far.
- **Vera** (github.com/aallan/vera): a language aimed at LLM-written code.
- **Veris** (github.com/CloudWide851/veris): a verification-first, agent-oriented prototype; 0.1.2,
  compiler in C++, Apache-2.0, 3 stars on 2026-12-22. Not the unrelated vighriday/Veris MCP tool.
- **Truss** (github.com/finiteloop/truss): open-sourced by Bret Taylor, Apache 2.0; the repository was
  created 2026-11-30 (GitHub API, accessed 2026-12-22). A language built around agent-written code, with
  packages organised around contracts and proofs. Its focus is proofs, where Drics's is effects as
  capabilities. It was the most visible competitor until Rattle (next).
- **Rattle** (github.com/anthropics/rattle): published by Anthropic on 2026-12-17, Apache 2.0, a
  Rust-like, dependently typed language whose contracts are proved down to x86 machine code; an
  unmaintained research preview, x86-64 Linux only, no published numbers on models writing it; 30,886
  stars on 2026-12-22. Now the most visible proof-first language. See
  [language-landscape-2026.md](language-landscape-2026.md) section 7.1.
- **Vow** (github.com/vow-lang/vow): an agent-first language with contracts checked by bounded model checking.
- **Sigil**: at least two languages under this name aimed at AI coding agents.

Apart from Truss and Rattle, these are small, early projects. They show that the idea is getting attention, so speed matters. They
should be added to the comparison tables and, if their syntax allows it, to DricsBench.

## 4. The ten ideas that move the ranking most

Ranked by how much they help per unit of work, across all three reports:

| # | Idea | RFC | Cost | Can start in the prototype now? |
|---|---|---|---|---|
| 1 | **Effect-sandboxed run**: `drics run --allow Io,File.read=data/` rejects a program that needs more, before it runs (E440) | 0007 | small | **done (0.6)** |
| 2 | **Machine-applicable fixes** in `--json`, and a transactional `drics fix` that keeps a change only if errors go down | 0007 | small | **done (0.6)** |
| 3 | **Fake effects in tests**: `test "..." with Clock = fake(0), Net = fake(...)` | 0002, 0005 | medium | **yes** |
| 4 | **Static types and generics** | 0001 | large | **done (0.5)** |
| 5 | **Package capabilities** in `drics.toml`, with effect diffs on upgrade | 0003 | medium (needs modules) | after modules |
| 6 | **Effect journal**: `drics run --record` and `drics replay --check` | 0006 | medium | **yes**, in the interpreter |
| 7 | **`drics mcp`**, an MCP server for coding agents, plus `drics context` (signatures only, about a fifth of the tokens) | 0007 | medium | **yes** |
| 8 | **Uncoloured concurrency**: structured `scope`/`spawn`, cancellation as revoking capabilities | 0002 | large | partly (scheduler in the interpreter) |
| 9 | **`#[no_alloc]` and `#[realtime]`** as inferred effects | 0004 | medium | **yes** (E300) |
| 10 | **Units of measure** (`F64<m/s>`) | 0004 | medium | after RFC 0001 |

Ideas 1, 2, 3, 6, 7 and 9 can be built in the prototype interpreter without the compiler. Built together,
they would make Drics measurably the best language for AI coding agents, which is its strongest early
story (PRODUCTION.md names this niche).

## 5. Recommended order

Revised after prototype 0.8 (December 22, 2026). Each step is one shippable prototype change.

### Done

| Step | What shipped | Where |
|---|---|---|
| **The effect sandbox** (idea 1) | 0.6: `drics run/test --allow`, `drics capabilities`, E440, E442, E444, R015; the `..`-after-a-link escape (erratum E39) fixed | RFC 0007 section 4; Reference [effects.md 6.8](../reference/effects.md#68-sandboxed-runs) |
| **`drics fix`** (idea 2) | 0.6: machine-applicable `edit`s in `--json` and a `drics fix` that keeps a change only if it helps; `write-back` (W008) in 0.7, `fill-hole` (E031) in 0.8 | RFC 0007 section 3; [tooling.md 12.6](../reference/tooling.md#126-drics-fix) |
| **The effect journal** (idea 6) | 0.7: `drics run --record`, `drics replay [--check] [--diff]`, `drics test --fakes`, trace format v1, E445, R016, R017 | RFC 0006; [effects.md 6.9](../reference/effects.md#69-the-effect-journal) |
| **Property tests from contracts** | 0.7: `drics test --props [--seed] [--cases] [--only]`, shrinking, the `counterexample` object, W500–W502, R501 | RFC 0008 part A; [functions.md 5.9](../reference/functions.md#59-checking-contracts-before-running) |
| **The compact guide for models** | `docs/guide/drics-for-models.md` (about 3,000 tokens) and `llms.txt`. With it, all three models pass 165/165 DricsBench tasks (the README gave 160/165), at about half the README's total tokens, but still 2.5 to 3.0 times Python's | [bench/guide/RESULTS.md](../../bench/guide/RESULTS.md) |
| **The Python comparison** (step 3 of the earlier order) | DricsBench tiers 1–2 in Drics and Python, same models and grader: Drics 160/165 first try, Python 165/165; Drics 5 to 7 times the total tokens with the README | [bench/xlang/RESULTS.md](../../bench/xlang/RESULTS.md) |
| **The trap benchmark** | 24 tasks with a trap that one language's tools might catch: no difference (Drics 70/72, Python 71/72 first try); the models walked around the traps in both, so the checker had nothing to catch | [bench/traps/RESULTS.md](../../bench/traps/RESULTS.md) |
| **W007 and W008** | 0.6 and 0.7: a thrown-away result, and a change to a copy that nothing reads, two mistakes that come from expecting reference semantics | Reference [stmt.dropped-result], [stmt.lost-update] |
| **The formatter** | 0.8: `drics fmt [--check] [--diff]`, no options, checked to keep the program and its comments | [tooling.md 12.11](../reference/tooling.md#1211-drics-fmt) |
| **Typed holes** | 0.8: `?name` and `_`, E031 with the expected type, the effects allowed, the names in scope and up to 5 candidates, the JSON `hole` object, `fill-hole` | [expressions.md 3.15](../reference/expressions.md#315-typed-holes) |
| **`--prove`, tier 1** | 0.8: `drics check --prove` with z3; every counterexample replayed in the interpreter; E510–E513, W510, W512, W513; no run-time check removed. 0.8.1: functions with effects, code around a loop, shrunk counterexamples | RFC 0008 part C; [functions.md 5.9](../reference/functions.md#59-checking-contracts-before-running) |

### Next, in this order

1. **0.8.1: fix what the 0.8 Reference found.** The 0.8.1 build already has the hole guard as R018,
   contract text on one line, trailing comments kept on their line, `--prove` for functions with
   effects and past loops, and shrunk `--prove` counterexamples. Still open (errata E44 to E48 in
   [docs/reference/index.md](../reference/index.md#errata)): E512 and E513 only in functions with
   other obligations, `ensures true` left unknown, a hole that suggests `_`, a trailing comment in a
   parameter list that `drics fmt` refuses, and a silent `--prove --only` with an unknown name.
2. **Make Drics cheaper per task.** The two benchmarks agree: models write correct Drics and Python
   at about the same rate, and the trap benchmark found no mistake for the checker to catch, so
   today's cost (2.5 to 3.0 times Python's total tokens with the guide) is the gap that matters. Measure
   the guide's tools section, then `drics context` (signatures only) and `drics mcp` (idea 7), so an
   agent sends less and asks the checker instead (holes, `--json`, `capabilities`).
3. **A trap benchmark that can tell the languages apart**: harder tasks, several samples, and agent
   runs that use the tools (`--props`, `--prove`, `--allow`, `--record`), since one-shot answers
   walked around every trap. Without this, the claim that the checker catches what Python lets
   through has no evidence.
4. **Agent onboarding in one command**: `drics skill install` (project and global), `llms-full.txt`,
   docs embedded in the binary (RFC 0007 section 2). `llms.txt` and the guide exist.
5. **`--prove` tier 2 and RFC 0008 part B**: bounded search for loops (W511), type invariants
   (`invariant`, E500–E502, R500, E514), and `--prove=safety` for overflow, bounds and missing keys.
6. **Declared fakes in tests** (idea 3, `with Clock = fake(0)`), now that recorded fakes exist, and a
   one-shot `drics audit` gate (check, fmt, props, prove, capabilities).

After these: `#[no_alloc]` (idea 9); then Phase 1's modules and packages with package capabilities
(idea 5); then Phase 2, the native compiler, concurrency (RFC 0002) and the HTTP library (RFC 0003 part
A); later, C FFI and ROS 2 (RFC 0005), Python interop (RFC 0006), embedded (RFC 0004), and web and mobile
(RFC 0003 parts B and C).

## 6. Decisions for Hardik

The RFCs propose these changes to earlier decisions. Each is a trusted-base change. None has been made.

**New effect labels**

- `Task` (and the internal `Wait`), from RFC 0002.
- 12 hardware labels, plus `Sense`, `Actuate` and `Ros`, from RFCs 0004 and 0005.
- `Python` and `Accel`, from RFC 0006.
- The internal, inferred `Alloc` and `Block`, from RFC 0004.

**New bounds, besides RFC 0001's `Eq`, `Ord` and `Key`**

- `Wire` (RFC 0003) and `Diff` (RFC 0006).

**Changes to earlier decisions**

- `unsafe "reason" { }` blocks that remove only `Unsafe`, with trust tracked per package (RFC 0005).
  This changes REVIEW A2, and restates Theorem 6 to cover packages without `unsafe`.
- Bounded priority-ceiling locks allowed in `#[realtime]` code (RFC 0004, against PLAN 4.8).
- A broken HTTP handler `requires` returns status 400 instead of stopping the program (RFC 0003).
  This is an exception to the contract rules.
- `#[unique]` non-copyable types, for hardware handles only (RFC 0004). This is an exception to value semantics.
- `Router` values instead of `server` blocks (RFC 0003, against PLAN 4.7).
- Native widgets through a host shell for mobile (RFC 0003, against PLAN 4.7, which left it open).
- The function form `scope(fn(s) ...)` instead of a `scope { }` block (RFC 0002, against PLAN 4.5).

**Syntax and numbers**

- Hex and binary literals and bitwise operators (RFC 0004, against [lex.int]).
- `F16` and `BF16` for tensors (RFC 0006).
- Unit spelling `F64<m/s>` (RFC 0004).

**From RFC 0008 (draft):** the code ranges E500–E549, W500–W519 and a first R range, R500–R509; the
`invariant` keyword; reserving `old` in contracts; and whether a proved clause may ever lose its
run-time check.

**Already decided:** static types and generics with the bounds `Eq`, `Ord` and `Key`, done in prototype
0.5 with the decisions in RFC 0001's Status section. Inferring a function literal's effects. It is done in prototype 0.4, and the RFCs that
list it as open can be updated.

**Needed by several RFCs, but not yet designed:**

- record update syntax (`R { ..r, x: 1 }`);
- a `Duration` type;
- modules.

## 7. Lessons from .NET ([dotnet.md](dotnet.md))

- **No CLR backend**, neither as the main one nor as an extra one. Effects cannot be enforced across .NET
  calls, so every NuGet package would be an `Unsafe` grant; the CLR's garbage collector conflicts with
  Perceus reference counting, value semantics and `#[no_alloc]`; and a third backend breaks review A1.
  Reach .NET users instead with C# bindings over the C ABI (`drics bind csharp`) in Phase 3, which carry
  effects across as explicit capability handles.
- **Hardware shadow stacks are a risk for RFC 0002.** Windows CET (and Intel CET or Arm GCS on Linux)
  track return addresses in a protected stack, and .NET's own green-threads experiment named CET as a
  blocker. Switching task stacks must also switch shadow stacks. RFC 0002 needs a design note on this
  before Phase 3, and a test on CET-enabled Windows.
- **Build-time plugins must be pure.** Roslyn analyzers, source generators and MSBuild targets run
  unsandboxed with developer privileges, and malicious NuGet packages have used them. Keep RFC 0003's
  E272 and extend it: third-party lints and code generators are pure Drics functions with no `uses`, and
  there are no build or install scripts. Then running the toolchain on unreviewed, agent-written code is
  safe, which `dotnet format` explicitly is not.
- **Trusted publishing from day one.** nuget.org moved to OIDC trusted publishing and short-lived keys in
  2025–2026. The Drics registry should start that way: no long-lived tokens, content hashes in the lock
  file. It protects the publishing step, not the content, so per-package capabilities remain the main
  defense.

## 8. What no design can fix

The ecosystem. Python, JavaScript, Rust and Go have libraries for everything; Drics has none. Every area
ranked "reachable 1st" above also needs years of libraries, documentation and users. The plan's answer is
interop (C, Python, WASI) and AI agents that can write bindings and libraries quickly, but this remains the
largest risk, and it is not a language-design problem.
