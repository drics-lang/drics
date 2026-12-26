# Drics: production plan

*Draft 1, December 2026. [PLAN.md](PLAN.md) says **what** Drics is. This document says **how** it gets
built, verified, secured, released and run as a production language, and how we decide whether to keep
going. [REVIEW.md](REVIEW.md) lists the design problems already fixed, and
[CORE_CALCULUS.md](CORE_CALCULUS.md) is the formal model of effects.*

**Contents.**
1. What 1.0 is
2. Specification and proof
3. Compiler engineering
4. Quality: how every change is tested
5. Runtime robustness
6. Security
7. Releases and compatibility
8. Tools and AI support
9. Ecosystem
10. Governance and legal
11. How Drics is built: Hardik and AI
12. Gates and kill criteria
13. Risk register
14. The 1.0 readiness checklist
15. The next 90 days

---

## 1. What 1.0 is

**Positioning.** Drics 1.0 is **one language for every field**: back-end services and command-line
tools, web frontends, mobile and desktop apps, AI and machine learning, IoT and robotics, for code that is
partly written by AI. In such code you want to see, and limit, what each piece can touch, and effects
make that possible on every target. (Hardik's decision of December 26, 2026, which replaces the
servers-only 1.0 of review A4; PLAN.md, "The 1.0 scope".)

| In 1.0 | Not in 1.0 (later releases) |
|---|---|
| Linux x86-64 fully supported (tier 1); macOS, Windows and ARM64 built (tier 2) | Proofs of user contracts (`proved`) |
| HTTP server and client, JSON, SQL (PostgreSQL, SQLite), command-line parsing, logging | Self-hosting (the compiler in Drics) |
| Lightweight tasks, structured concurrency, channels | A REPL with hot reload |
| C foreign function interface behind `Unsafe` | |
| Package manager and registry with effect manifests | |
| Formatter, editor server, debugger support, test runner, docs generator | |
| Web: Wasm with a JavaScript bridge, the `view` UI layer, `#[server]` functions (RFC 0003) | |
| Mobile and desktop: iOS and Android libraries, Swift and Kotlin bindings, `view` on mobile | |
| AI and ML: Python interop, shape-checked tensors (RFC 0006) | |
| IoT, embedded and robotics: `core` on microcontrollers, the real-time profile, units, ROS 2 (RFCs 0004, 0005) | |

**Releases until then** are small 0.9.x steps (0.9.26, 0.9.27, …). There is no beta until every row
above is ready and Hardik says so.

**Users at launch.** Three pilot users or projects, found during Phase 2, each running one Drics service
in production for at least three months before 1.0 is declared.

---

## 2. Specification and proof

### 2.1 Three layers of specification

| Layer | What it is | Who uses it | Model |
|---|---|---|---|
| **The Drics Reference** | Numbered paragraphs, each a testable rule (for example `[expr.binary.overflow]`) | Compiler writers, tool writers, reviewers | The FLS that the Rust project adopted in 2025 |
| **The formal core** | Effects and types in Lean 4, with proofs | Hardik, who reviews the statements; AI writes the proofs | CORE_CALCULUS.md; WebAssembly's mechanized spec |
| **The reference interpreter** | The IR interpreter, which executes the Reference's semantics | Backend testing (Section 4) | WebAssembly's SpecTec, which generates an interpreter that passes the official test suite |

### 2.2 Rules

- **No feature is stable until it is in the Reference.** The Rust project proposed this same requirement
  in 2025; Drics starts with it.
- **Every paragraph has at least one conformance test**, and every conformance test names the paragraph
  that it checks. A script reports untested paragraphs and fails CI if there are any.
- **Diagnostics are part of the spec.** Each error code has a page with an explanation, a wrong example
  and a fixed example. Codes are never reused.
- **Effect rules change only with a proof.** A change to the typing rules in CORE_CALCULUS.md must come
  with an updated Lean proof before it merges.

### 2.3 What gets proved, and what gets tested

| Property | How it is assured |
|---|---|
| Effect safety, contract purity, capability sandboxing | **Proved** in Lean (CORE_CALCULUS.md, theorems 1–6) |
| The compiler's checker matches the proved rules | **Differential testing** against the Lean model's executable checker |
| Backends preserve the IR's meaning | **Differential fuzzing** against the reference interpreter |
| Memory safety of safe Drics code | Runtime written in Rust, with sanitizers, Miri, fuzzing and leak checks |
| Memory safety of the runtime itself | Audit of every `unsafe` block, and an external audit before 1.0, at no cost to the project |

A fully verified compiler, as in Rattle or CompCert, is out of scope: it would cost several times the
whole 1.0 budget. Proof is spent where a hole would break Drics's main promise.

---

## 3. Compiler engineering

### 3.1 Layout

One Rust workspace, with one crate per stage so that each has a narrow interface and its own tests:

```
crates/
  drics_syntax     lexer, parser, concrete syntax tree (lossless, for the formatter and the editor)
  drics_hir        name resolution, desugaring
  drics_types      type and effect inference; the code that the Lean model checks
  drics_ir         the Drics IR, its verifier, and its reference interpreter
  drics_opt        reference-count insertion and reuse, inlining, specialization
  drics_cranelift  debug backend
  drics_llvm       release backend
  drics_runtime    scheduler, allocator, reference counts, stacks (Rust, with audited unsafe)
  drics_std        the standard library, mostly in Drics
  drics_driver     the `drics` command, package manager, build cache
  drics_lsp        editor server, sharing the incremental query engine
```

### 3.2 Engineering rules

- **Incremental from the start:** every stage is a cached query, the `salsa` approach. The editor and the
  compiler share it.
- **Errors never crash the compiler.** Every stage recovers and continues, so one mistake reports one
  error. An internal compiler error is a P1 bug.
- **The IR has a verifier**, run after every pass in debug builds of the compiler.
- **Determinism:** the same inputs produce byte-identical outputs. CI builds twice and compares.
- **Performance budgets** are tests, as in Section 4.

---

## 4. Quality: how every change is tested

### 4.1 The test layers

| Layer | What it catches | When it runs |
|---|---|---|
| Unit tests per crate | Local logic errors | Every commit |
| **Golden diagnostics**: each error code has input files and expected output, in text and JSON | Wording or position regressions in errors | Every commit |
| **Conformance suite**, tied to Reference paragraphs (Section 2.2) | Spec violations | Every commit |
| **Checker vs Lean model**, on random core programs | Effect-rule bugs | Every commit (10k cases); nightly (10M) |
| **Backend vs interpreter**, on random well-typed programs | Miscompilations | Every commit (short); nightly (long) |
| **Grammar and input fuzzing** of the parser, checker and runtime | Crashes and hangs | Continuous |
| **Sanitizers and Miri** on the runtime | Memory errors, data races in the runtime | Nightly |
| **Performance CI**: compile time, run time and binary size on fixed benchmarks | Regressions over 2% | Every commit to main |
| **Ecosystem run**: build and test every registry package with the candidate compiler | Breaking changes | Before every beta and stable release |
| **AI benchmark** ("DricsBench"): models write Drics from task descriptions | Language features that AI gets wrong | Weekly, and before any syntax change |

### 4.2 Gates on every change

A change merges only if all of these pass:

- All per-commit layers in the table above.
- No new internal compiler errors in fuzzing.
- No performance regression over the budget, unless the change is labelled and approved.
- Review by an owner of each crate that it touches.
- A Reference update and conformance tests if it changes the language.

### 4.3 Targets

| Measure | Target at 1.0 |
|---|---|
| Line coverage, compiler | 85% |
| Untested Reference paragraphs | 0 |
| Open miscompilation bugs | 0 |
| Internal compiler errors found by 24 hours of fuzzing | 0 |
| Debug build, 10,000 lines | Under 1 s |
| Incremental rebuild after a one-line edit | Under 100 ms |

---

## 5. Runtime robustness

The runtime is the part that runs in users' production systems, so it gets its own test plan.

- **Scheduler:** stress tests with a million tasks, soak tests that run for 72 hours, and randomized
  scheduling in test builds to expose ordering bugs (the approach of Loom and of deterministic
  simulation testing).
- **Reference counting:** a debug mode that checks every count and reports leaks at exit, and a test for
  the cascading-free queue (review K5) with a bounded pause.
- **Stacks:** tests that hit the guard page on purpose in every supported OS and check the abort message.
- **Panics and aborts:** every abort prints the reason and a symbolized stack trace, and exits with a
  distinct code. A crash-report format is documented so that services can collect them.
- **Observability:** built-in structured logging, metrics hooks (task counts, reference-count traffic,
  allocator usage), and OpenTelemetry export in the standard library.
- **Resource limits:** configurable caps on tasks, stack size and heap, with clean errors when exceeded.

---

## 6. Security

### 6.1 Secure language design

- No undefined behavior in safe code; `Unsafe` is an effect, so every use is visible in signatures and manifests.
- No global variables and no ambient authority, so capability sandboxing holds (CORE_CALCULUS.md, theorem 6).
- Integer overflow, bounds and division are checked in every build profile.

### 6.2 The toolchain's supply chain

| Practice | Level at 1.0 |
|---|---|
| Reproducible builds: anyone can rebuild a release and get the same bytes | Required, checked in CI |
| Signed releases with Sigstore, and a public transparency log | Required |
| SLSA build provenance for the toolchain | SLSA Build Level 3 |
| A software bill of materials for every release | SPDX or CycloneDX |
| Pinned and vendored build dependencies | Required |

### 6.3 The package registry

Trusted publishing (OIDC from CI, no long-lived tokens) and signed provenance are now standard: PyPI,
RubyGems, npm, NuGet and crates.io have adopted it. But 2026 incidents show their limits. A malicious
`keyv` release shipped with valid provenance because the project's own release workflow built it, and
633 malicious npm versions passed Sigstore verification after a maintainer account was compromised.
**Provenance proves where a package was built, not that it is safe.** Drics adds a check that no other
registry has:

- **Effect manifests.** Each package version declares its effects, and the registry verifies them
  against the code. When an update asks for new effects ("this version now uses `Net`"), `drics update`
  stops and asks. A logging library that suddenly wants the network is the typical sign of a
  compromised release, and Drics makes it a visible, blocking event.
- Trusted publishing only, with mandatory two-factor authentication for publishers.
- Provenance attestations on every version.
- Typosquatting checks on new names, malware scanning, and yanking.
- Lock files with hashes, and an offline mirror format for companies.

### 6.4 Vulnerability handling

- `SECURITY.md` with GitHub private vulnerability reporting and a 90-day disclosure policy. Hardik
  handles reports, with AI agents doing triage and drafting fixes.
- CVE identifiers are requested through GitHub Security Advisories, since GitHub is itself a CVE
  Numbering Authority. Becoming a separate authority is not worth it for a one-person project.
- Security fixes are backported to the current stable release and to the LTS release (Section 7).
- An external security audit of the runtime, the registry and the package manager before 1.0: an independent audit at no cost to the project: through an open-source security program that funds audits (such as OSTIF, OpenSSF Alpha-Omega or the Sovereign Tech Agency), or by volunteer security reviewers; never paid by the project (decision of December 26, 2026).

### 6.5 The EU Cyber Resilience Act

The CRA gives open-source "stewards", foundations that support projects used commercially, a lighter
regime: a documented cybersecurity policy, reporting of actively exploited vulnerabilities, and
cooperation with authorities. Reporting duties are in effect now; the main obligations apply from
December 2027. Whether an individual maintainer with no foundation falls under any of this is a question
for the legal review. Either way, the toolchain helps users who are manufacturers comply: SBOM generation is built into `drics build`, and effect manifests document what
each component can do. **This needs a legal review**; the summary here is not legal advice.

---

## 7. Releases and compatibility

- **Channels:** nightly (every day), beta, and stable every **6 weeks**, as Rust does. Unstable features
  are available only on nightly, behind named flags.
- **Compatibility promise after 1.0:** code that compiles with Drics 1.x compiles and behaves the same with
  every later 1.y. The only exceptions are fixes for soundness holes and security bugs, and those come with
  a migration lint one release ahead. This is Go's promise, which has held since 2012.
- **Editions** every 3 years or so for changes that would break code, such as new keywords. Each package
  picks its edition, editions interoperate, and `drics fix` migrates code automatically.
- **Long-term support:** every fourth stable release is an LTS, with security and critical fixes for
  2 years. This matters for companies, and later for robotics certification.
- **Deprecation:** at least two stable releases of warnings, with an automatic fix where possible.

### Platform tiers

Rust's tier policy works well and is adopted as is. Tier 1 is Linux x86-64 only (Hardik's decision of
December 26, 2026: the project uses only free CI runners, and a platform is tier 1 only when CI can
test it fully on every change):

| Tier | Promise | Platforms at 1.0 |
|---|---|---|
| **1** | Built and **fully tested** on every change; official binaries | Linux x86-64 |
| **2** | **Built** on every change; tests not guaranteed; official binaries | Windows x86-64 (tested in CI today), Linux ARM64, macOS ARM64 and x86-64, Windows ARM64, Linux musl, FreeBSD x86-64 |
| **3** | No promises; community maintained | Anything else |

A platform is promoted only when it has named maintainers and CI capacity, and demoted if it stops
meeting its tier.

---

## 8. Tools and AI support

One `drics` command, with no separate installs:

| Tool | 1.0 requirement |
|---|---|
| `drics fmt` | No options; idempotent; used on the whole standard library |
| `drics check --json` | Every diagnostic with a machine-applicable fix (already in the prototype) |
| `drics test` | Parallel, filterable, with coverage, and with `with Db = …` fakes |
| `drics doc` | API docs from comments, with runnable examples that are tested |
| `drics lsp` | Completion, go to definition, rename, hover with effects, quick fixes |
| `drics fix` | Applies fixes and edition migrations |
| Debugging | DWARF for gdb, lldb and Visual Studio Code; symbolized traces on abort |
| Profiling | Sampling profiler output for `perf` and Instruments; reference-count statistics |
| Playground | A website that runs the interpreter in the browser, for docs and bug reports |

### For AI models

Most new Drics code is expected to be written with AI help, and models know nothing about a new language.
So AI support is a product requirement, not an extra:

- **A one-file language reference** under 30 pages, written for models as well as people, and an
  **agent skill** in the Agent Skills format, as Rattle ships.
- **An MCP server** in the toolchain that exposes `check`, `test`, `run` and `explain-error` to agents.
- **DricsBench:** 200 tasks with tests. A model's pass rate in Drics is compared with Go and Rust on the
  same tasks (target: within 10%). It runs weekly, and syntax decisions are tested against it.
- **Effects as a safety net for agents:** a code-generation sandbox can run AI-written Drics with a fixed
  capability set, such as no `Net` and no `File`, enforced by the type checker.

---

## 9. Ecosystem

- **Documentation at 1.0:** the book (a tutorial), Drics by Example, the Reference, the standard library
  API docs, the error index, and migration guides from Go, Rust, TypeScript and Python.
- **Libraries the project maintains for 1.0:** HTTP (server and client), JSON, PostgreSQL, SQLite,
  command-line parsing, logging, metrics, testing utilities, time and dates, and cryptography through the
  FFI to a vetted library rather than a new implementation.
- **Interop:** C first, then generated bindings for Python (for AI/ML), Swift, Kotlin and TypeScript,
  all in 1.0.
- **Community:** a forum, a monthly release blog, office hours for pilot users, and a public roadmap.

---

## 10. Governance and legal

- **License: Apache 2.0** (decided). The full text is in `LICENSE`, and `NOTICE` names the copyright
  holder. Apache 2.0 includes an explicit patent grant, which matters for a compiler that companies will
  build products with. Outside contributions, if any, come in under the same license (inbound equals
  outbound), with a Developer Certificate of Origin sign-off on each commit.
- **Maintainer: Hardik**, the sole maintainer and final decision maker. There is no team: Drics is built
  by Hardik working with AI agents (Section 11).
- **RFC process:** language, standard library and tooling changes of note still go through an RFC (see
  `rfcs/0000-template.md`). With one maintainer, the RFC is the written record of *why* a decision was
  made, and it is the context that AI agents read before working on that area. Hardik accepts an RFC
  after at least **3 days** of cooling off and an independent AI review of it.
- **Owner: Neodrics Technologies** holds the copyright (see `NOTICE`) and will hold the trademark.
- **Name and trademark:** the language is called **Drics** (decided December 22, 2026), from **neo**+**dr**+**a**
  in Neodrics. It replaced "Clear", which another language already uses, and then "Dric", which conflicts
  with a software company in Brazil. A preliminary WIPO Global Brand Database search
  ([TRADEMARK_SEARCH.md](TRADEMARK_SEARCH.md)) found one exact "DRICS" mark, for machinery (class 7) in
  Japan, and none in software, and web searches found no language with the name. No paid filing
  before 1.0 (decision of December 26, 2026): the free searches of the registers (WIPO, the national
  office, USPTO, EUIPO, Nice classes 9 and 42) are repeated before each public release, and a name and
  logo policy is published. Registration (about ₹4,500 a class in India for a small enterprise,
  $350 a class at the USPTO) waits until the project has free funding or a sponsor for it.
- **Foundation: deferred.** A foundation only makes sense once other maintainers or companies are
  involved. Revisit at G3.
- **Code of conduct** from the first public commit, so that outside contributors know the rules.

---

## 11. How Drics is built: Hardik and AI

Drics has no team. Hardik decides, reviews and is accountable; AI agents do most of the implementation,
testing, proving and documentation. The rest of this plan still applies in full, because the gates in
Section 4 are what make AI-written code trustworthy, and with one human reviewer they matter more, not less.

### 11.1 Who does what

| Hardik | AI agents |
|---|---|
| Decides the language design, and accepts or rejects RFCs | Draft RFCs, specs and documentation for Hardik to review |
| Reads and approves the **trusted base** (11.2) | Implement compiler, runtime, standard library and tools |
| Approves merges to `main` | Write tests, conformance cases, fuzzers and benchmarks |
| Owns release signing keys, the registry, the domain and accounts | Write Lean proofs, which the Lean checker verifies |
| Handles security disclosures, legal questions and pilot users | Triage fuzzing failures, CI breakages and bug reports |
| Sets priorities each week | Review each other's changes, independently (11.3) |

### 11.2 What Hardik must read, and what machines check

One person cannot read everything that agents write. So the project separates a small **trusted base**,
which Hardik reads, from everything else, which tools check. This is the same idea as Rattle's
threat model: you trust a verified program by reading its specification, not its proofs.

| Hardik reads in full | Checked by machines instead |
|---|---|
| Theorem **statements** in Lean, and CORE_CALCULUS.md | Lean **proofs** (checked by Lean; `sorry` and new axioms fail CI) |
| Reference paragraphs, and the effect label of every standard library primitive | Conformance tests against those paragraphs |
| CI configuration and the gate thresholds | Everything that the gates run |
| Every `unsafe` block in the runtime | Sanitizers, Miri and fuzzing around them |
| Release, signing and registry security code | Reproducible-build comparisons |
| Changes to public APIs and error messages | Golden diagnostic tests |

### 11.3 How a change gets in

1. **Issue or RFC:** written by Hardik, or drafted by an agent and approved by him. It states the goal and
   the acceptance tests.
2. **Implementation:** an agent works on a branch, following `AGENTS.md`, in small changes.
3. **Gates:** CI runs every per-commit check in Section 4.2.
4. **Independent review:** a *separate* agent session reviews the diff against the issue and the
   Reference. It gets the code, not the author's reasoning, so it isn't anchored on it.
5. **Approval:** Hardik approves every merge to `main` that touches the trusted base. Once the gates have
   run for 3 months without a missed regression, changes confined to tests and docs may merge on green
   CI and a clean review alone.

### 11.4 Guardrails against AI failure modes

AI agents fail in predictable ways. Each one has a mechanical check:

| Failure mode | Guardrail |
|---|---|
| Deleting or weakening a failing test to get green CI | CI fails if the number of tests goes down or a golden file changes without a `golden-update` label that Hardik applies |
| An unfinished proof (`sorry`) or a new axiom | Lean CI rejects both outright |
| Silencing warnings | `#[allow]`, `#[ignore]` and skipped tests need a linked issue, and CI counts them |
| Overfitting to a benchmark | Benchmarks include a hidden set that agents never see; DricsBench tasks rotate |
| Plausible but wrong code | Differential testing against the reference interpreter and the Lean model, not just example tests |
| Drifting from the design | Agents must cite the RFC or Reference paragraph that a change implements |
| Secrets or unsafe actions | Agents never get release keys or registry credentials; those stay with Hardik |

### 11.5 What AI cannot do

These stay with Hardik, and some need outside help or money:

- Legal work: the trademark search, Cyber Resilience Act review, and contributor terms, with free help
  only (no paid trademark filing; see the 1.0 checklist).
- **The external security audit** before 1.0. It stays in the 1.0 checklist, and it must come at no
  cost to the project: an independent audit at no cost to the project: through an open-source security program that funds audits (such as OSTIF, OpenSSF Alpha-Omega or the Sovereign Tech Agency), or by volunteer security reviewers; never paid by the project (decision of December 26, 2026). AI audits help find issues earlier but don't replace it.
- Finding and supporting pilot users.
- Holding signing keys and accounts, and being accountable for security responses.

### 11.6 Time and cost

There are no team-size estimates: progress depends on how fast agents work and how much Hardik can review.
Instead:

- **Gates have no dates.** A gate is passed when its criteria are met.
- **Every 3 months**, a checkpoint records progress toward the next gate, the merged changes per week,
  Hardik's review backlog, and the AI and CI spend. If two checkpoints in a row show no progress toward
  a gate, that gate's "if it fails" column applies.
- **No paid items** (Hardik's decision of December 26, 2026): the project spends nothing. AI work runs
  on the maintainer's own Claude login, CI only on free standard GitHub-hosted runners, the website on
  free hosting; the audit, the trademark and app distribution use free routes only (see the 1.0
  checklist).

---

## 12. Gates and kill criteria

Each gate ends with a written report in `docs/gates/`. Failing a gate means changing the plan, and the
kill criteria say when to stop.

| Gate | Pass if | If it fails |
|---|---|---|
| **G0: Design validated** | Three real programs written in the prototype; DricsBench pilot shows a model passes 60% or more of 30 tasks (**met** December 2026: 30/30 for three models; see [gates/G0.md](gates/G0.md)) | Revise the syntax and the effect design, and rerun |
| **G1: Front end and proof** | Theorems 1–4 proved in Lean; static types with effect variables; Reference v0.1 with conformance tests | Simplify the effect system (for example, drop effect variables for closures) |
| **G2: Native code** | Within 3x of Rust on the benchmarks; no backend mismatches in a week of fuzzing; at least 2 pilot users committed | Reconsider reference counting; if no pilot users, **narrow or stop** |
| **G3: 1.0 beta** | Every item in Section 14 met except the production soak | Delay 1.0; do not cut the checklist |
| **G4: 1.0** | Pilots in production for 3 months with no P0 bug open; external audit findings fixed | Delay |

**Kill criteria**, any of which ends or narrows the project:

- At G2, no one is willing to pilot Drics.
- DricsBench stays more than 25% below Go after two design revisions. A language that AI can't write
  fails Drics's main goal.
- The effect system can't be proved sound in a form that people can use.
- Hardik's review backlog grows for two checkpoints in a row even after narrowing what needs his review.
  The project is then too large for one maintainer, and must narrow or find co-maintainers.

Narrowing means keeping what works, for example "a sandboxed language for AI-written tools", rather than
pursuing every platform.

---

## 13. Risk register

Hardik owns every risk.

| Risk | Likelihood | Impact | Early warning | Response |
|---|---|---|---|---|
| **One maintainer** (if Hardik stops, the project stops) | High | High | Knowledge that exists only in chat history | Every decision in an RFC or gate report; `AGENTS.md` kept current so any person with AI can continue; offsite backups; a written plan for handing over keys and accounts |
| **Review overload**: agents produce more than one person can review | High | High | Review backlog growing at a checkpoint | Keep the trusted base small; strengthen gates so more can merge on green CI; narrow scope |
| **AI-introduced subtle bugs** or test gaming | Medium | High | Bugs found by users that tests "covered" | The guardrails in 11.4; differential testing; the external audit |
| AI writes Drics poorly | High | High | DricsBench below 60% at G0 | Familiar syntax, better reference, model-specific feedback |
| Effect soundness hole | Medium | High | Lean proof stalls; checker disagrees with the model | Simplify the rules; never ship unproved rule changes |
| Reference counting too slow | Medium | High | Over 3x Rust at G2 | Reuse analysis, `own`/`borrow`, thread-local counts |
| Supply-chain attack through the registry | Medium | High | Suspicious effect diffs | Effect manifests, trusted publishing, fast advisories |
| Breadth: 1.0 covers every field (December 26, 2026) | High | High | A field with no tests, or a release step too big to review | Small 0.9.x steps, one field part at a time, each with its RFC and tests; no beta until every field is ready |
| AI and CI costs exceed the budget | Medium | Medium | Spend over budget at a checkpoint | Cheaper models for routine work, CI caching, nightly-only heavy jobs |
| Legal: name or CRA | Low | Medium | Trademark search; CRA guidance | Early legal review |

---

## 14. The 1.0 readiness checklist

1.0 ships only when every box is checked.

**Language and proof**
- [ ] Reference complete for every stable feature, with zero untested paragraphs
- [ ] Lean proofs of theorems 1–6 in CORE_CALCULUS.md, and the checker differential test clean for 30 days
- [ ] Compatibility promise and edition policy published

**Compiler and runtime**
- [ ] No open miscompilation or soundness bugs
- [ ] 24 hours of fuzzing with no internal compiler errors; a week of backend differential fuzzing clean
- [ ] Performance comparable to Go and Swift on the public benchmark set
- [ ] 72-hour runtime soak tests pass on every tier-1 platform

**Security**
- [ ] External audit done, at no cost to the project, and its findings fixed
- [ ] Reproducible, signed releases with SLSA Build Level 3 provenance and SBOMs
- [ ] SECURITY.md, private vulnerability reporting and a tested advisory process in place
- [ ] Registry with trusted publishing, effect manifests and malware scanning

**Tools, docs and ecosystem**
- [ ] Every tool in Section 8 meets its requirement
- [ ] Book, Reference, error index, API docs and migration guides published
- [ ] DricsBench within 10% of Go
- [ ] Three pilot services in production for 3 months

**Organization**
- [x] License chosen: Apache 2.0
- [x] Name chosen: Drics
- [ ] "Drics" name cleared by a free search of the trademark registers and protected by a published name
  and logo policy (no paid registration before 1.0: decision of December 26, 2026), legal review of the
  CRA done, and a written handover plan for keys and accounts

---

## 15. The next 90 days

| Weeks | Work | Output |
|---|---|---|
| 1–2 | Effect variables and capability passing in the prototype; `enum` types | Prototype 0.2 (**done** December 2026: also maps, closures, `break`/`continue`, string methods, and the v0.1 bugs found by the Reference) |
| 3–4 | Three real programs (JSON parser, to-do API, text adventure); DricsBench pilot with 30 tasks | **Gate G0** report |
| 3–8 | Lean model of CORE_CALCULUS.md: syntax, typing, semantics; theorems 1–2 | Lean project with progress and preservation |
| 5–8 | Reference v0.1: lexical structure, expressions, effects; conformance suite skeleton | Spec draft with tests |
| 5–12 | Phase 1 front end: lossless syntax tree, name resolution, type and effect inference with incremental queries | `drics check` with static types |
| 9–12 | Theorems 3–4; executable checker; differential test against the compiler | Effect safety proved |
| 1 | Put the project in git with the CI workflow, `AGENTS.md` and the test-count guardrail | Every later change goes through the 11.3 workflow |
| 9–12 | Trademark search for "Drics"; add SECURITY.md and a code of conduct | Project ready to be public |

## Sources

- Specification: [Adopting the FLS (Rust blog)](https://blog.rust-lang.org/2025/03/26/adopting-the-fls/) and [the Rust project goal to integrate it](https://rust-lang.github.io/rust-project-goals/2025h1/spec-fls-integration.html)
- Mechanized specifications: [SpecTec adopted by WebAssembly](https://webassembly.org/news/2025-03-27-spectec/), [Bringing the WebAssembly standard up to speed with SpecTec](https://spiral.imperial.ac.uk/entities/publication/6acb6725-f43d-4fcd-a7b2-2ba397f75490), [WebAssembly mechanization project](https://vtss.doc.ic.ac.uk/research/webassembly.html), [Mechanising and verifying the WebAssembly specification](https://www.cl.cam.ac.uk/~caw77/papers/mechanising-and-verifying-the-webassembly-specification.pdf)
- Platform tiers: [Rust target tier policy](https://doc.rust-lang.org/rustc/target-tier-policy.html) and [RFC 2803](https://rust-lang.github.io/rfcs/2803-target-tier-policy.html)
- Supply chain: [Package provenance](https://socket.dev/glossary/package-provenance), [npm provenance and Sigstore](https://dev.to/dataformathub/npm-security-2025-why-provenance-and-sigstore-change-everything-2m7j), [633 malicious npm versions passed verification](https://gcn.com/green-checkmark-cleared-633-malicious-npm/23962/), [release trust evidence in registries](https://arxiv.org/pdf/2606.22593), [PyPI blog](https://blog.pypi.org/author/di/)
- Cyber Resilience Act: [BCLP on open-source obligations](https://www.bclplaw.com/en-US/events-insights-news/the-cyber-resilience-acts-obligations-for-open-source-software.html), [Red Hat on the CRA](https://www.redhat.com/en/blog/eu-cyber-resilience-acts-impact-open-source-security), [Linux Foundation CRA guide](https://bestpractices.linuxfoundation.org/cra/introduction.html), [GitHub on the CRA](https://github.blog/open-source/maintainers/what-the-eus-new-software-legislation-means-for-developers/)
- From general knowledge, not checked this session: Rust's 6-week release train and editions, Go's compatibility promise, SLSA levels, Loom and deterministic simulation testing, and the CRA's December 2027 date.
