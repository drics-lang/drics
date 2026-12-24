# Competitors: languages built for AI agents (December 22, 2026)

> **Naming.** The language was called Neodra until December 22, 2026; it is now **Drics** (`drics run`,
> DricsBench, `.drc` files).

This compares Drics with the five agent-first languages that appeared in the research for
[PLAN-TO-RANK-1.md](PLAN-TO-RANK-1.md): **Truss, Vow, Sigil, Aver and Vera**. Every fact comes from
the project's own repository, documentation or benchmark, read on December 22, 2026, and links to it.
Lines marked **Inference:** are my judgement, not something the source says. Star counts are as GitHub
showed them on that day. No competitor's code was installed or run.

> **Update (2026-12-22, [language-landscape-2026.md](language-landscape-2026.md)):** a larger
> verification-first entrant appeared after this comparison was scoped: **Rattle**, published by
> Anthropic at [github.com/anthropics/rattle](https://github.com/anthropics/rattle) on 2026-12-17
> (GitHub API `created_at`), a research preview with 30,886 stars on 2026-12-22. See section 7.1 there.

Drics, for reference: prototype 0.4 when this was written; prototype 0.8.1 now (static types shipped in
0.5; see [PLAN-TO-RANK-1.md section 5](PLAN-TO-RANK-1.md#5-recommended-order)). A Rust interpreter with no dependencies. Effects in signatures
(`uses File, Net`) checked statically; `requires`/`ensures` checked at run time; value semantics; `Result`
with `?`; stable error codes with fixes and `--json`. DricsBench: Haiku, Sonnet and Opus score 40/40 on
tier 1 and 14–15/15 on tier 2 ([bench/RESULTS.md](../../bench/RESULTS.md)). Static types and generics
([RFC 0001](../../rfcs/0001-static-types.md)) were being implemented then and shipped in prototype 0.5.

---

## 1. Truss

**Sources:** [README](https://github.com/finiteloop/truss),
[getting started](https://github.com/finiteloop/truss/blob/main/docs/language/01-getting-started.md),
[effects](https://github.com/finiteloop/truss/blob/main/docs/language/08-effects-and-host-interfaces.md),
[writing contracts](https://github.com/finiteloop/truss/blob/main/docs/language/09-writing-contracts.md),
[proving a contract](https://github.com/finiteloop/truss/blob/main/docs/language/10-proving-a-contract.md),
[toolchain reference](https://github.com/finiteloop/truss/blob/main/docs/language/reference-toolchain.md),
[AGENTS.md](https://github.com/finiteloop/truss/blob/main/AGENTS.md); press coverage:
[AI Weekly](https://aiweekly.co/alerts/bret-taylor-open-sources-truss-a-programming-language-designed-around-agent),
[emergent.sh](https://emergent.sh/news/truss-bret-taylor-s-language-agent-written),
[zeli.app (HN digest)](https://zeli.app/story/50733838.md).

**What I read**

- **Goal:** a language for software written by AI agents, which "favors verification and correctness
  over authoring convenience". Bret Taylor calls it "just a prototype, but I was hoping to start a
  conversation about the platforms we need to design" for provably correct software.
- **Status:** prototype, no published release, 22 commits on the public repository, **945 stars, 62 forks**,
  Apache 2.0. Coverage says the docs claim no benchmarks, no production users and no stability promise.
- **Packages are contracts plus providers.** A `contract` block publishes signatures, effects and proof
  clauses; an `implementation X of Y` supplies the body; the checker validates the provider against the
  declaration. A package depends on a contract (`requires ReplaceElement from "replace-element" version
  "1.0.0"`), and a contract such as `Map` can have several providers (`InlineMap`, `SortedMap`).
- **Proof-carrying packages.** Each provider ships a `package.proof` (`truss proof update`); consumers
  replay it (`truss proof check`), which the README says can be "an order of magnitude faster" than
  finding it. The installer "replays the compiler's retained proofs".
- **Syntax** (Rust-like, explicit fixed-width types, borrows):

  ```truss
  function main() -> UInt8 effects { write_stdout } {
      write_byte('H')
      write_byte('i')
      write_byte('\n')
      0
  }
  ```

  A contract from the proof chapter: `requires input.len <= output.len`,
  `ensures result == input.len and same_bytes(output, 0, old(input), 0, result)`, with a loop
  `invariant ...` and `decreases to_natural(input.len) - to_natural(copied)`.
- **Types:** `UInt8`, `UInt64`, `&mutable Slice<UInt64>`; chapters on ownership and borrowing, records and
  enums, generics and collections, concurrency, an HTTP service.
- **Effects** are per-function permissions, including **memory effects on borrowed parameters**:
  `effects { read(words), write(words) }`. "A write effect grants permission." Host effects
  (`read_stdin`, `write_stdout`, `host_io` and named access effects) are checked "against the target's
  audited operations". An annotation `preserves_stdout` makes the compiler check the reachable call graph.
  No package-level restriction of effects is described.
- **Contracts and proofs:** `requires`, `ensures`, `old(...)`, `terminates` (each loop needs a decreasing
  measure), loop invariants, `proof { assert ... }` blocks, lemmas with `instantiate(...)` and `apply`.
  Checked **statically**; proofs and assertions "erase before native lowering", so no run-time cost. The
  toolchain describes its own proof search producing certificates that a checker "replays ... against
  those exact premises and goal". **No external solver (Z3, cvc5) is named.** The README says the compiler
  "proves that its translation preserves the body's observable behavior".
- **Agent support:** `AGENTS.md`, a `skills/truss-package-author` skill. JSON diagnostics with
  `--diagnostic-format=json` (`code`, `message`, `primary`, `related`, **`goal`**), dotted error codes
  such as `proof.postcondition`, `proof.call-precondition`, `source.undeclared-effect`. No MCP server.
- **Tooling:** a self-hosted compiler `truss` plus `truss-bootstrap` (Rust, with an "independent
  executable verifier"); native executables for Linux ELF and ARM64 Mach-O; `truss format` (no options);
  `truss lock`, `fetch --locked`, `update`, `outdated`; `truss test` with `--affected`. No LSP mentioned.
- **Published numbers on models writing it:** none.

**Inference:** Truss is a verification language in the Dafny/Verus family, aimed at agents because
agents, unlike people, will tolerate writing invariants. Its weakness is the open question the press
raises: how often agents can produce valid proofs, and at what token cost. Its strength is attention:
945 stars in its first weeks is more than every other project here combined. (Update 2026-12-22:
Anthropic's Rattle, a verification-first language published 2026-12-17, had 30,886 stars by then, per the
[GitHub API](https://api.github.com/repos/anthropics/rattle); see
[language-landscape-2026.md](language-landscape-2026.md).)

## 2. Vow

**Sources:** [README](https://github.com/vow-lang/vow),
[design doc](https://github.com/vow-lang/vow/blob/main/docs/vow_design.md),
[benchmarks](https://github.com/vow-lang/vow/tree/main/benchmarks).

**What I read**

- **Goal:** "An agent-first programming language with formal verification." The loop is CEGIS: "write
  code → compile → verify → read counterexamples → fix → iterate".
- **Status:** active (2,580 commits, 153 issues), **10 stars**, MIT, no version on the README; the
  latest GitHub release is **v0.11.0 (2026-10-11)**
  ([releases](https://github.com/vow-lang/vow/releases), accessed 2026-12-22).
  "Only `geometry` currently passes `vow verify`"; other standard-library contracts are "enforced at
  runtime in `--mode debug`". Prebuilt for Linux x86_64/arm64 and macOS arm64.
- **Syntax:**

  ```vow
  fn divide(x: i64, y: i64) -> i64 vow {
      requires: y != 0,
      ensures: result == x / y
  } {
      x / y
  }
  ```

- **Types:** "small, nominal, and decidable". **No user-defined generics**, traits, closures or macros;
  a closed set of built-ins (`Option<T>`, `Result<T, E>`, `Vec<T>`, `HashMap<K, V>`, `String`).
  **Linear types:** "`linear struct` values ... must be consumed exactly once."
- **Effects:** "Every function has an explicit effect signature. A function with no effect annotation is
  pure." Effects: `[io]`, `[read]`, `[write]`, `[panic]`, `[unsafe]`. Contract expressions must be pure.
- **Contracts:** `requires`, `ensures`, `invariant` (loops). Statically "verified by ESBMC bounded model
  checking"; in debug mode compiled to run-time checks. A native verifier using **Bitwuzla** is in
  progress. Quantifiers and module-level contracts are planned. Counterexamples are "first-class repair
  inputs".
- **Agent support:** a Claude Code skill (`vowc skill install --local|--global`, `SKILL.md` plus reference,
  examples and JSON schemas), `vowc skill print --bundle` for a system prompt, JSON output, stable error
  codes and "blame categories", machine-readable `--help`. No MCP.
- **Tooling:** self-hosted compiler (`build/vowc`, Rust stage 0), **Cranelift** code generation. No module
  search path yet; no formatter, LSP or package manager mentioned.
- **Numbers:** a 40-task benchmark (15 easy, 15 medium, 10 hard, 17 marked "stretch"), modelled on the
  Vericoding paper ([arXiv 2509.22908](https://arxiv.org/abs/2509.22908)), whose baselines it cites
  (Dafny 82%, Verus 44%, Lean 27%). **No Vow results are published.**

**Inference:** Vow is the most serious about static contract checking among the small projects, but it
has bought decidability by removing generics and closures, which real programs need. Its benchmark design
(skeleton with contracts, the agent writes the body, scored by "Verified") is worth copying.

## 3. Sigil (two projects, plus a third with the name)

There are several unrelated languages called Sigil. Two are agent-first languages.

### 3a. Sigil by inerte ("a programming language for Claude Code and other AI agents")

**Sources:** [site](https://inerte.github.io/sigil/),
[philosophy](https://inerte.github.io/sigil/docs/philosophy),
[repo](https://github.com/inerte/sigil), [Show HN](https://hn.jakechampion.name/item/47652386).

- **Goal:** "Machine-first programming language designed for canonical code generation"; "There is
  exactly ONE way to write it", because "LLMs hallucinate less when there is only one correct answer".
- **Status:** **4 stars**, MIT, 687 commits; Show HN in April 2026 (5 points). The author says no compiler
  code was written by hand (Claude Code and Codex).
- **Syntax:** `λadd(a:Int,b:Int)=>Int=a+b`, and `λmain()=>Bool=§list.sum([1,2,3,4,5])=15`. The compiler
  prints one canonical form and **rejects any source that does not match it**; parameters, effects,
  declarations and record fields must be alphabetical; no shadowing; single-use pure intermediates must
  be inlined; no imports (rooted references).
- **Types:** bidirectional, no null or `any`, ADTs, `Option[T]`/`Result[T,E]`; **refinement types**
  (`t InventoryCount=Int where value≥0`) and `requires`/`ensures`, **backed by Z3** with "no proof
  scripts or user-facing SMT language" (author on HN).
- **Effects:** capabilities `Fs`, `Http`, `Log`, `Process`, `Tcp`, `Clock`, `Timer`. External dependencies
  are declared once and bound per environment ("World"), which gives mocks. Concurrency only in named
  regions with explicit policy (`concurrent urlAudit@5:{windowMs:Some(1000)}{...}`).
- **Agent support:** `sigil docs` ships an embedded corpus (guides, spec, grammar) inside the binary;
  `sigil inspect` to query the compiler; compiler-owned trace, replay, breakpoints and stepping; tests with
  a JSON result schema; every project function must be tested. `.agents/skills` in the repo.
- **Tooling:** Rust compiler, **emits TypeScript**, runs on Node.js; Homebrew; `sigil package` with exact
  versions, npm as transport.
- **Numbers:** a token corpus, **21.1% fewer tokens than TypeScript** overall (17.0% on algorithms, 40.1%
  on "language-shaped" code). No LLM correctness results; ">99% syntax correctness" is a target.

### 3b. Sigil by boldfield ("designed to be reliably authored by large language models — not humans")

**Source:** [repo](https://github.com/boldfield/sigil).

- **Goal:** invalid patterns should fail to **parse**; favours redundancy and unfamiliar syntax; "Not more
  human-ergonomic than Python".
- **Status:** "late v1", 388 commits, **0 stars**, compiler Apache 2.0, runtime Apache 2.0 with LLVM
  exception.
- **Syntax:**

  ```sigil
  fn fib(n: Int) -> Int ![] {
    match n {
      0 => 0,
      1 => 1,
      _ => fib(n - 1) + fib(n - 2),
    }
  }
  ```

- **Types:** Hindley–Milner with parametric polymorphism, but annotations on every binding; no shadowing;
  exhaustive `match` with counterexamples.
- **Effects:** **algebraic effects** as row types (`![IO]`, `![Raise]`), `perform E.op(...)`, `handle ... with
  { return(v) => ..., op(args, k) => ... }`, row-polymorphic handlers, no function colouring. Effects include
  `Raise`, `State`, `Choose`, `IO`, `Env`, `Random`, `Clock`, `Fs`, `Process`. Handlers are the testing seam.
- **Contracts:** none.
- **Tooling:** native code via **Cranelift**, Boehm GC; JSON Lines diagnostics on stderr by default;
  `sigil explain <code>`. `CLAUDE.md` and `SIGIL_FOR_LLMS.md`.
- **Numbers:** none.

### 3c. Others named Sigil

[Daemoniorum's Sigil](https://docs.rs/crate/sigil-parser/1.0.0/source/README.md) (MIT) has
"evidentiality" types (`let data~ = api.fetch(url)` marks untrusted external data) and a large list of
agent frameworks; its 1.0.0 crate is yanked and its docs are inconsistent. Not a serious competitor, but
**Inference:** its *provenance* idea (marking data that came from outside) answers the HN criticism of
inerte's Sigil, that correct code can still send an SSN to the wrong place.

**Inference on Sigil as a whole:** two small projects, no adoption, no correctness numbers. Each has one
idea worth taking: the canonical form enforced by the compiler (inerte) and docs embedded in the binary
(inerte). The name collision itself is a warning: a language name must be unique to be searchable.

## 4. Aver

**Sources:** [README](https://github.com/jasisz/aver),
[CLI reference](https://github.com/jasisz/aver/blob/main/docs/cli.md),
[benchmarks](https://github.com/jasisz/aver/blob/main/docs/bench.md),
[author's article](https://jasisz.github.io/aver-language/).

**What I read**

- **Goal:** "designed for AI to write and humans to review"; "Aver is optimized for AI to generate code
  that humans can inspect, constrain, test and ship." "A prompt is a request. A language is the law."
- **Status:** very active (**4,036 commits**), **79 stars**, MIT; the latest release is **v0.40.0
  (2026-12-22)** ([releases](https://github.com/jasisz/aver/releases), accessed 2026-12-22; this file
  earlier said 0.18); a separate `aver-cert` verifier at 0.1.0.
- **Syntax** (indentation-based, `?` intent line, `!` effects):

  ```aver
  fn charge(account: String, amount: Int) -> Result<String, String>
      ? "Charges account. Returns txn ID or a human-readable error."
      match amount
          0 -> Result.Err("Cannot charge zero")
          _ -> Result.Ok("txn-{account}-{amount}")
  ```

  "No `if`/`else`. No loops. No exceptions. No nulls. No implicit side effects." No closures, lambdas or
  mutable variables; recursion with automatic tail calls; `decision` blocks record design rationale
  (`chosen`, `rejected`, `reason`, `impacts`) next to code; `module` / `depends` / `exposes`.
- **Types:** static, `Result`/`Option`, sum types with qualified constructors (`Shape.Circle`), immutable
  bindings. Generics are not described.
- **Effects:** granular method-level effects in signatures, `! [Http.get, Console.print]`, or a whole
  namespace `! [Http]`. "A missing declaration is a type error", and the runtime enforces the same boundary.
  **`aver.toml` policy narrows effects at run time**: `[effects.Http] hosts = [...]` (wildcards),
  `[effects.Disk] paths = [...]`, `[effects.Env] keys = [...]`. `aver capabilities` prints, per target, which
  capability is provided, host-bound or unsupported, with `--json`.
- **Record and replay (shipped):** `aver run file.av --record dir/`, `aver replay dir/ --test --diff`.
  "Recordings are byte-compatible across the VM, self-host and wasm-gc backends." The author: "The
  recommended path is record/replay — verify is primarily for pure functions." Effect "oracles" are
  explicit stubs.
- **Verification:** every non-trivial pure function must have a `verify` block (examples
  `f(x) => y`); `verify ... law ...` checks a law over an explicit finite domain (at most 10,000 cases, no
  random sampling). `aver check` fails on a missing `verify`. `aver proof` **exports laws to Lean 4**, where
  supported law shapes "become real universal theorems". `aver-cert` binds a Lean-checked certificate to the
  exact bytes of a Wasm artifact. No SMT solver.
- **Agent support:** `aver agent-connect` writes `.claude/skills/aver/SKILL.md` and
  `.claude/skills/aver-tooling/SKILL.md` and adds a section to `AGENTS.md`; `llms.txt` and `llms-full.txt`;
  `--json` on `check`, `verify`, `capabilities`, `audit`; `aver context --depth --budget` for a budgeted
  overview; `aver audit` as one CI gate (static checks + `verify` + `format --check`).
- **Tooling:** bytecode VM, self-hosted interpreter, Rust code generation, wasm-gc, WASI 0.2 components;
  `aver-lsp` with VS Code and Sublime extensions; formatter; distribution through `cargo install`.
- **Numbers:** the README cites "intent-trace", a legibility benchmark over 108 AI-reviewed code changes
  against Python, without figures. **Vera's benchmark measures Aver at 92.4%** average on five models
  (section 5). AI agents reportedly said it "feels like straitjacket, but in a good way" and asked for
  closures.

**Inference:** Aver is the closest design to Drics, and it is **ahead in shipped tooling**: the effect
allowlists, record/replay, skill installer, LSP and Wasm targets that Drics has only in RFCs, Aver has
today. Its weakness is the restricted language (no loops, no `if`, no closures), which scores lowest of
the zero-training-data languages in the only cross-language measurement.

## 5. Vera

**Sources:** [README](https://github.com/aallan/vera),
[SKILL.md](https://github.com/aallan/vera/blob/main/SKILL.md),
[VeraBench](https://github.com/aallan/vera-bench).

**What I read**

- **Goal:** "a programming language designed for large language models to write." "The model doesn't need
  to be right; it needs to be checkable."
- **Status:** active (3,459 commits, 101 open issues), **431 stars**, MIT; on PyPI as `veralang`; the
  compiler works and the specification is a draft; the latest release is **v0.2.11 (2026-12-10)**, also
  `veralang` 0.2.11 on PyPI ([releases](https://github.com/aallan/vera/releases),
  [PyPI](https://pypi.org/project/veralang/), accessed 2026-12-22; this file earlier said 0.2.0).
  VeraBench used v0.1.8.
- **Syntax:** **no variable names**; bindings are typed De Bruijn indices (`@Int.0` is the latest `Int`):

  ```vera
  public fn safe_divide(@Int, @Int -> @Int)
    requires(@Int.1 > 0)
    ensures(@Int.result == @Int.0 / @Int.1)
    effects(pure)
  {
    @Int.0 / @Int.1
  }
  ```

  Every function must have `requires()`, `ensures()` and `effects()`; recursion needs `decreases()` or the
  `Diverge` effect; `?` is a **typed hole** ("When you do not know the right expression to write, use `?`
  rather than guessing").
- **Types:** ADTs, exhaustive match, **refinement types**, constrained generics with **`Eq`, `Ord`, `Hash`,
  `Show`**, modules, checked `@Nat` and `@Int` arithmetic.
- **Effects:** **algebraic effects**, pure by default: `IO`, `Http`, `HttpServer`, `State`, `Exn`, `Async`,
  **`Inference`** (calling an LLM is an effect), `DB`, `Random`, `Diverge`. Handlers compile only for
  `State` and `Exn` so far. SQL built by string concatenation is rejected (E207).
- **Contracts:** checked by **Z3**, in tiers: Tier 1 proved statically ("VERIFIED (Tier 1)"), Tier 3
  checked at run time by `vera test` trials; "a contract the solver cannot decide becomes a runtime
  check". Division by zero, bounds, `Nat` underflow and `INT_MIN / -1` become proof obligations with
  run-time traps as fallback. Unsatisfiable preconditions are refused (E538). 10 s per query by default.
- **Agent support:** `SKILL.md` (about 170 KB), `AGENTS.md`, `CLAUDE.md`, `DE_BRUIJN.md`, `TOOLCHAIN.md`;
  stable codes grouped by phase (E0xx parse ... E9xx CLI), each with a fix and a spec reference; `--json`;
  `vera errors --json` prints the whole code registry; `vera lsp` keeps a warm incremental Z3 session with
  "proof-delta" methods for agents; `--explain-slots`. A verified MCP tool server is "the flagship goal" on
  the roadmap, not built.
- **Tooling:** compiles to **WebAssembly** (wasmtime), browser bundles, WASI 0.2 components, a `wasi:http`
  server; `vera fmt`, `vera test`, `vera serve`; VS Code, Vim and TextMate support; CI on three OSes.
- **Published numbers (VeraBench, 60 problems, 5 tiers, 9 models, pass@1, one run, SKILL.md in context):**

  | Model | Vera | Vera NL | Python | TypeScript |
  |---|---|---|---|---|
  | Claude Fable 5 | 100% | 97% | 97% | 97% |
  | GPT-5.6 Sol (pro) | 100% | 90% | 95% | 100% |
  | Claude Opus 5 | 100% | 95% | 95% | 100% |
  | Claude Opus 4.8 | 93% | 93% | 98% | 100% |
  | GPT-5.6 Sol | 98% | 92% | 95% | 100% |
  | Kimi K3 | 100% | 92% | 100% | 100% |
  | Claude Sonnet 5 | 97% | 87% | 98% | 100% |
  | GPT-5.6 Terra | 100% | 92% | 95% | 100% |
  | Kimi K2.6 | 100% | 93% | 97% | 100% |

  "Vera" gives the model the signature and contracts; "Vera NL" gives only the English problem, so the
  model writes its own contracts. Averages: Vera 98.7%, Python 96.7%, TypeScript 99.7%; among
  zero-training-data languages, **Vera 98.2%, AILANG 96.8%, Aver 92.4%** (five-model subset). Only 6 of 539
  compiled Vera programs were wrong (about 1.1%). The authors say the benchmark is saturated and that the
  Python gap may partly be grader issues.

**Inference:** Vera is the strongest competitor on evidence: it is the only one that publishes
cross-language, multi-provider numbers, and it has static contract proving that degrades gracefully to run
time. Its weakness is readability for people: no names, every function needs three clauses.

---

## 6. Feature comparison

Legend: **yes** shipped; *plan* designed but not built; — absent or not described in the sources.
"Drics planned" names the RFC (all drafts except 0001, which is accepted and in progress).

| | Truss | Vow | Sigil (inerte) | Sigil (boldfield) | Aver | Vera | Drics today (0.4) | Drics planned |
|---|---|---|---|---|---|---|---|---|
| License | Apache 2.0 | MIT | MIT | Apache 2.0 | MIT | MIT | Apache 2.0 | — |
| Stars (Dec 22) | 945 | 10 | 4 | 0 | 79 | 431 | not public | — |
| Status | prototype | active, partial verify | active | late v1 | very active, 0.18 | active, 0.2 | prototype interpreter | — |
| Syntax family | Rust-like | Rust-like | λ, symbols, canonical | Rust/ML-like | indentation, no if/loops | De Bruijn slots | Rust/Swift-like, loops, `mut` locals | same |
| Static types | yes | yes | yes | yes (HM) | yes | yes | at call/return only | yes (0001) |
| User generics | yes | **no** | yes | yes | not described | yes, `Eq Ord Hash Show` | — | yes, `Eq Ord Key` (0001) |
| Closures | not described | **no** | yes | yes | **no** | yes | yes, capture copies | yes |
| Memory model | ownership, borrows | linear types | GC (JS) | GC (Boehm) | immutable | immutable | value semantics | + `#[unique]` handles (0004) |
| Effects in signatures | yes, incl. `read(x)`/`write(x)` | yes, 5 labels | yes | yes, algebraic rows | yes, method-level | yes, algebraic | yes, `uses` labels | + `Task`, hardware, `Python` (0002, 0004, 0006) |
| Effect polymorphism | not described | — | not described | row-polymorphic | — | rows | yes, `uses e` | yes |
| User effect handlers | — | — | per-environment bindings | yes | oracles (stubs) | `State`, `Exn` only | — | fakes via `with`, not handlers (0002, 0005) |
| Run-time capability policy (hosts, paths) | — | — | — | — | **yes**, `aver.toml` | — | — | *plan* `--allow`, E440 (0007) |
| Per-package capability limits | — (checks host ops) | — | — | — | — | — | — | *plan*, effect diffs on upgrade (0003) |
| Record / replay of effects | — | — | yes (debugger) | — | **yes**, cross-backend | — | — | *plan* journal (0006) |
| Fakes in tests | — | — | World bindings | handlers | oracles | handlers | — | *plan* (0002, 0005) |
| Contracts | yes, `old`, `terminates` | yes, + loop invariants | yes, + refinements | — | `verify` examples and laws | yes, required, + `decreases` | `requires`/`ensures` | + property tests (0007) |
| Static proof of contracts | **yes**, own prover + certificates | **yes**, ESBMC (BMC) | yes, Z3 | — | Lean export of laws | **yes**, Z3, tiered | — | PLAN Phase 8 (SMT), no RFC |
| Run-time contract checks | for tests only | debug mode | not described | — | yes | fallback tier | **yes** (R001/R002) | yes |
| Termination | `terminates` + measures | — | `decreases` (total) | — | — | `decreases` / `Diverge` | inferred `Div` in calculus only | `#[total]` (CORE_CALCULUS) |
| Typed holes | — | — | — | — | — | **yes** | — | — |
| Stable error codes + JSON | yes, with `goal` | yes, blame categories | test JSON | JSON Lines default | yes | yes, + registry | **yes, with fixes** | applicable fixes, `fix` (0007) |
| Agent skill / installer | skill (package authors) | `skill install` | embedded `sigil docs` | `SIGIL_FOR_LLMS.md` | `agent-connect`, `llms.txt` | `SKILL.md` | README + AGENTS.md | `skill install`, CI-tested (0007) |
| MCP server | — | — | — | — | — | roadmap | — | *plan* (0007) |
| Context / signature view | — | — | `inspect` | — | `context --budget` | — | — | *plan* `context` (0007) |
| Grammar for constrained decoding | — | — | grammar in docs | — | — | — | — | *plan* (0007) |
| Formatter | yes, no options | — | **canonical, enforced** | — | yes | yes | — | PLAN Phase 1 |
| LSP | — | — | — | — | yes | yes, warm Z3 | — | PLAN Phase 1 |
| Package manager | yes, lockfiles, proofs | — | yes (npm transport) | — | — | modules | — | after modules (0003) |
| Backend | native (own) | Cranelift | TypeScript | Cranelift | VM, Rust, Wasm, WASI | Wasm, WASI | tree-walking interpreter | native (PLAN Phase 2), Wasm (0003) |
| Self-hosted | yes | yes | — | — | yes (interpreter) | — | — | PLAN Phase 8 |
| Published model numbers | — | — (benchmark, no results) | tokens vs TS only | — | via VeraBench: 92.4% | **yes, 9 models, vs Python/TS** | **yes, 3 models, own bench, no baseline** | tokens-to-green (0007) |

## 7. Where each competitor is ahead of Drics today

Drics is a prototype interpreter. Most of its distinctive tooling exists only as RFC drafts. Measured
against what is **shipped**:

> **Stale as of 2026-12-22:** prototypes 0.6–0.8.1 have since shipped the effect sandbox (`--allow`,
> `capabilities`), the effect journal (`--record`, `replay`), property tests (`--props`), `drics fmt`,
> typed holes and `--prove` tier 1 with z3 ([PLAN-TO-RANK-1.md section 5](PLAN-TO-RANK-1.md#5-recommended-order)).
> The comparisons below, and the "Drics today (0.4)" column in section 6, describe 0.4.

- **Vera is ahead on evidence and verification.** It publishes a 60-problem, 9-model, 3-provider benchmark
  *with Python and TypeScript baselines*. DricsBench's 40/40 has no baseline, so it cannot say Drics is
  easier than Python; Vera can say it is about as easy. Vera also proves contracts with Z3 today, has an
  LSP, a formatter, Wasm output, typed holes, and an error registry. Its 100% scores on six models mean
  Drics's 40/40 is **not** a differentiator by itself.
- **Aver is ahead on exactly the features Drics calls its lead.** Run-time effect allowlists for hosts,
  paths and environment keys (`aver.toml`), a capability report per target, and **record/replay of effect
  traces** are shipped. These are ideas 1 and 6 of PLAN-TO-RANK-1. Aver also has an LSP, a skill installer,
  `llms.txt`, a budgeted context command, a one-shot `audit` gate, four backends, and Lean export.
- **Truss is ahead on proofs, packages and attention.** Static proofs with replayable certificates,
  contracts separated from implementations, proof-carrying packages with lockfiles, `old()` and termination,
  native code, a package manager, and 945 stars. Its JSON diagnostics carry the unproved `goal`.
- **Vow is ahead on static contract checking and compilation.** Bounded model checking with
  counterexamples fed back to the agent, loop invariants, Cranelift native code, a self-hosted compiler, and
  a contract-skeleton benchmark design.
- **Sigil (inerte) is ahead on canonical form and self-contained docs**: one accepted text per program,
  docs and grammar embedded in the binary, a debugger with replay, Z3-backed refinement types, and a
  measured token saving against TypeScript.
- **Sigil (boldfield) is ahead on effect generality**: real algebraic effect handlers with row
  polymorphism and native code. (Drics has decided against general handlers; see REVIEW L2.)

Where Drics is **not** behind today: its syntax is the most familiar of the six (loops, `if`, named
variables, local `mut`, closures); its diagnostics already carry fixes, not just codes; it has effect
variables on function values, which Aver and Vow lack because they have no closures; and its three-model
results include a tier of harder multi-function tasks.

## 8. What Drics should adopt or improve, ranked

Ranked by impact on Drics's position (against these competitors and for PLAN-TO-RANK-1's "best language
for AI agents" claim), with cost and whether it fits the prototype now.

| # | Idea | Shown by | Fit in Drics | Cost | In the prototype now? |
|---|---|---|---|---|---|
| 1 | **Publish a cross-language benchmark.** Run DricsBench tiers 1–2 in Drics, Python and TypeScript with the same models and grader; add a "spec mode" (signature and contracts given) and an "NL mode" (the model writes its own contracts, as Vera NL); port a sample of VeraBench and Vow's 40 contract problems; report pass@1 over several samples, feedback rate, and **tokens to green**. Without a baseline, no ranking claim is credible. | Vera (VeraBench), Vow (skeleton tasks), Sigil (token corpus) | bench/, process; extends RFC 0007 section 5 | small–medium | **yes** |
| 2 | **Ship the effect sandbox with attenuated grants now**, and go one step past Aver: reject *before* running (static), not only at run time; grants by host, path prefix and env key; `drics capabilities --json` listing what a program and each function needs. Aver already has the run-time half. | Aver (`aver.toml`, `capabilities`) | RFC 0007 (E440–E444); manifest form from RFC 0003 | small | **yes** |
| 3 | **Ship the effect journal**: `drics run --record dir/`, `drics replay dir/ --check --diff`, and `drics test` able to use a recording as a fake. Make the journal format stable and documented. Aver has this; Drics's claim to "replay" as a differentiator expires otherwise. | Aver (record/replay), Sigil (compiler-owned replay) | RFC 0006 part 5 today; better moved into RFC 0007 or a small new RFC, since it is not ML-specific | medium | **yes** (all effects go through `builtins.rs`) |
| 4 | **Tiered static contract checking.** Prove what an SMT solver can (linear integer arithmetic, lengths, bounds, `Option`/`Result` tags), report "proved", "checked at run time" or "counterexample" per clause, and feed counterexamples to the agent as JSON. Never require proofs: unknown stays a run-time check, as today. This keeps Drics's ease while matching Vera's and Vow's guarantees on simple code. | Vera (Z3 tiers), Vow (ESBMC, CEGIS loop), Sigil (Z3, no proof scripts) | **New RFC 0008** "contract verification"; PLAN Phase 8 already plans SMT; R001/R002 stay the fallback | large (medium for an arithmetic-only first tier) | partly: an optional `z3` subprocess, off by default, keeps the no-dependency rule |
| 5 | **Property tests from contracts, first.** `drics test --props` generates inputs that satisfy `requires` and checks `ensures`, with shrinking and a JSON counterexample. It gives most of #4's value to agents at a fraction of the cost, and it is the "Tier 3" of #4. | Vera (Tier 3 trials), Aver (`verify ... law` over domains) | RFC 0007 section 8 | small–medium | **yes** |
| 6 | **Agent onboarding in one command**: `drics skill install` (project and global), `llms.txt`/`llms-full.txt`, docs and grammar embedded in the binary (`drics docs`), a skill tested in CI. Every competitor has some of this; Drics has none shipped. Table stakes. | Aver (`agent-connect`), Vow (`skill install`, `--bundle`), Sigil (`sigil docs`), Vera (`SKILL.md`) | RFC 0007 section 2 | small | **yes** |
| 7 | **Richer contract language**: `old(expr)` in `ensures`, bounded quantifiers over collections (`all(i in 0..xs.len(): ...)`, or reuse `xs.all(fn ...)`), and type invariants (`type Percent = Int where self >= 0 and self <= 100`) checked at construction. Needed for #4 and #5 to say anything about mutation and collections. | Truss (`old`), Vera and Sigil (refinements), Vow (invariants) | New RFC 0008 (with #4); type invariants touch RFC 0001 and RFC 0005's actuator envelopes | medium | **yes** for `old` and quantifiers at run time |
| 8 | **Typed holes**: `?` (or `todo()`) where the agent does not know the expression; the checker reports the expected type, the effects allowed there, and the in-scope values of that type, as JSON. Lets an agent write a skeleton that checks, then fill it. | Vera | RFC 0001 follow-up (needs static types) | small after 0001 | after RFC 0001 lands |
| 9 | **One CI gate and a canonical formatter**: `drics fmt` with no options (and `--check`), and `drics audit` = check + test + fmt --check + capability report, with one JSON summary. A single accepted layout also lowers token variance. Do not adopt Sigil's alphabetical ordering or inlining rules, which fight readable code. | Aver (`audit`), Sigil (canonical form), Truss (option-less format) | PLAN Phase 1 (formatter), RFC 0007 | small–medium | **yes** |
| 10 | **Contract-carrying packages and effect/contract diffs on upgrade.** A package's public signatures, `uses` and contracts are its published interface; `drics update` shows "this upgrade adds `Net` to `parse`" or "weakens an `ensures`", and fails unless accepted. Truss shows contracts as the unit of dependency; Drics can do it with effects, which agents and people read more easily than proofs. | Truss (contracts and providers, `package.proof`) | RFC 0003 (package capabilities) | medium | after modules |
| 11 | **An `Llm` (or `Model`) effect** for calls to AI models, so agent code that calls a model is visible in signatures, can be denied, faked in tests and recorded for replay, which matters most for exactly this effect because it is non-deterministic and costs money. | Vera (`Inference` effect) | RFC 0007 or 0006; a trusted-base change (new label) | small in the interpreter (fake and record only) | **yes**, as a fake-only built-in |
| 12 | **Diagnostics with the goal and blame**: add `goal` (the clause that failed, with values), `blame` (`caller` / `callee`, already implicit in R001/R002), and `drics errors --json` printing the whole registry with fixes and Reference links. | Truss (`goal`), Vow (blame categories), Vera (registry, spec links) | RFC 0007 | small | **yes** |
| 13 | **A browser playground** by compiling the interpreter to Wasm: a zero-install way to try Drics, and later the Wasm target. The interpreter has no dependencies, so this is cheap. | Vera and Aver (Wasm targets) | RFC 0003 part B later; the playground needs no RFC | small–medium | **yes** |
| 14 | **Intent and decision records**, lightly: require a `///` doc line on public functions (warning, not error), include it in `drics context`, and allow an optional `decision` comment block exported by `drics context --decisions`. Helps review of agent code; keep it optional so it is not ceremony. | Aver (`?` intent, `decision` blocks) | RFC 0007 (`context`) | small | **yes** |
| 15 | **Provenance for untrusted data** (later): values from `Net`, `Env` or files marked untrusted until validated, so a value cannot reach `Db` or a shell without a check (Vera's E207 for SQL is one instance). | Daemoniorum Sigil, Vera (E207), Sigil HN discussion | new RFC; relates to RFC 0003's SQL layer | large | no |

**Deliberately not adopted:**

- **Names replaced by De Bruijn slots** (Vera), **no `if`/loops/closures** (Aver), **λ symbols and
  alphabetical ordering** (inerte's Sigil), **unfamiliar syntax on purpose** (boldfield's Sigil). Drics's
  bet is that familiar syntax transfers model knowledge; DricsBench supports it, and Vera's data shows the
  opposite bet also scores near 100% on easy tasks. **Inference:** the deciding evidence will be harder
  tasks and reading cost for people, which is another reason for #1.
- **Mandatory proofs** (Truss) and **removing generics for decidability** (Vow). Drics keeps contracts
  optional to prove and always checkable at run time.
- **General algebraic effect handlers** (boldfield's Sigil, Vera). REVIEW L2 chose capability fakes
  instead; the competitors' own status (Vera compiles handlers for two effects only) supports keeping it.
- **Memory effects on borrowed parameters** (Truss's `read(x)`/`write(x)`). Value semantics make them
  unnecessary in safe Drics; they may matter for RFC 0005's FFI.

**Order:** #2, #6, #12 (days each) and #1 (the measurement that everything else is judged by) first;
then #3, #5, #9, #11, #13; then #7 and #8 after RFC 0001; then RFC 0008 (#4) and #10 with modules.

## 9. Where Drics is genuinely different and ahead

1. **Effects as capabilities across the whole lifecycle, as one mechanism.** Others have pieces: Aver
   has run-time allowlists and replay, Truss has per-function permissions, Sigil has per-environment
   bindings. Only Drics's design uses the same `uses` labels for static checking, run-time grants,
   per-package limits in the manifest, test fakes, replay journals, compile targets (code using `Db` cannot
   build for the browser), cancellation (revoking a capability) and real-time guarantees (`#[no_alloc]`
   as an effect). That breadth is planned, not built: today only the static check exists.
2. **Per-package capability limits with upgrade diffs.** None of the five restricts what a *dependency*
   may do; Aver's policy is per application, Truss checks host operations. This is the strongest
   security story and nobody else has designed it.
3. **Familiar syntax with full effect polymorphism.** Loops, `if`, named variables, closures and
   `Fn(...) uses e`: effect variables on function values, which Aver and Vow cannot express and Vera
   expresses in a syntax people find hard to read.
4. **Diagnostics that already carry fixes.** All competitors have codes; Drics's have suggested fixes
   today, and RFC 0007 makes them machine-applicable with `drics fix`.
5. **Breadth of target domains.** Concurrency without colouring, robotics with `Sense`/`Actuate`,
   embedded real-time, Python interop and tensors (RFCs 0002–0006). No competitor plans beyond general
   or web programming.

**One sentence for the README:**

> Drics is a language for code written by AI agents and read by people: every signature says what the
> function may touch, and the toolchain turns that into permissions you grant, fakes you test with and
> recordings you replay, in syntax models already know.

(Until the sandbox and the journal ship, the honest present-tense version is: "every signature says
what the function may touch, and the checker enforces it.")

## 10. Risks

- **Truss gets the attention, and "agent-first" comes to mean "proof-first".** Bret Taylor's name gives
  Truss reach none of the others have. (Update 2026-12-22: Anthropic's Rattle, published 2026-12-17 with
  30,886 stars by 2026-12-22, now holds most of the attention on the proof-first axis;
  [language-landscape-2026.md](language-landscape-2026.md) section 7.1.) *What Drics must do:* position on a different axis, not compete on
  proofs: "Truss proves what code computes; Drics controls what code can do." Ship the sandbox (#2) and the
  journal (#3) quickly, because they are visible in a demo in a way proofs are not ("this agent-written
  script was refused before it ran, because it needed `Net`"). Publish numbers (#1) on how often models
  succeed in Drics, since Truss has none; if proofs turn out costly for agents, Drics is the obvious
  alternative. Keep a door open: contracts in Drics should be expressible enough (#7) that a future
  prover or a Truss-style certificate could check them.
- **Aver ships Drics's ideas first.** Aver already has allowlists and replay and is moving fast (4,000+
  commits). *What Drics must do:* ship #2 and #3 in the prototype now, and lead on what Aver's design
  cannot reach: per-package limits, effect polymorphism and familiar syntax. Credit Aver in the docs; the
  comparison table above is the honest version of that.
- **Vera owns the evidence.** If Vera's benchmark becomes the standard, every agent-first language will be
  judged on it. *What Drics must do:* run its own cross-language benchmark and, where licences permit, port
  VeraBench problems so results can be compared.
- **The benchmark is saturated everywhere.** Vera, and DricsBench, both report near 100% on easy tasks.
  Ease of writing small functions no longer separates languages. *What Drics must do:* measure tokens to
  green, harder multi-module tasks, effect-safety violations caught, and how quickly a person can review the
  result.
- **"Built for AI agents" is a crowded label.** At least six projects use it, and three share the name
  Sigil. *What Drics must do:* lead with the capability story, not with "for AI", and make sure the new
  name is unique and searchable (see [TRADEMARK_SEARCH.md](../TRADEMARK_SEARCH.md)).
- **Prototype versus shipped.** Every competitor except Truss has a compiler or a VM with more shipped
  tooling than the Drics interpreter. Plans do not count against shipped features. *What Drics must do:*
  follow the order in section 8 and finish RFC 0001; each item there that says "yes" can be built in the
  interpreter without waiting for the native compiler.
