# Version history

Every change merged into `main` adds a line here, in the same pull request, and updates the
documents it affects (the maintainer's rule, December 25, 2026). Nothing has been released yet:
a version here is an internal freeze, tested on the quality clocks, not a download. Error codes
in **bold** are new.

Format: one section per version, newest first; inside it **Language**, **Tools**, **Standard
library**, **Native and VM**, **Fixes**, **Docs and project**. Each line says what changed for
someone using Drics, and links the RFC or issue when there is one.

## Unreleased: frozen as 0.9.26 on December 28, 2026

Everything on `main` since the 0.9.25 commit (b97f522, December 24). Tests 679 → 744.

### Tools

- `drics lsp` re-checks after an edit only the open programs that read the edited file, each on its
  own thread, and keeps the others' diagnostics. On a 10,000-line project with four files open, an
  edit now shows its error in 65 ms instead of 170 ms (TASKS.md D01; docs/BENCHMARKS.md has the
  numbers, and the debug build of that project takes 0.9 s, under the 1 s target). Test count 744.
- Packages, RFC 0012 stage 0.9.(N+4): local dependencies (`[dependencies]` with `path`,
  `[grants]`; **E270**, **E274**, **E281**, **E282**, **E286**), `drics.lock` and `.drcpkg` with
  hashes (**E271**, **E276**, **E289**, **W279**, `--locked`, `drics update`), `drics vendor`
  and `vendor --check` (**E275**, **E280**), `drics capabilities --deps`, `drics add --path`,
  `drics remove`, git sources with full commits (**E284**), the cache, `--offline` and
  `drics fetch`.
- Packages, RFC 0012 stage 0.9.(N+5): `drics semver` and the API diff (**E288**),
  `drics capabilities --diff REV` (and a CI job running it on `programs/`), `drics audit` from a
  local advisory file (**W277**, **E278**, **W278**), and `drics grant` (pending approval).
- LSP completion: E031's suggestions first at a hole; members after a call or an index.

### Native and VM

- Maps: one walk to insert, B-tree deletion instead of a rebuild (RFC 0013 stage 1).
- Native: records and tuples of up to eight words are flat structs (was four); records, enum
  values and map nodes up to 128 bytes from free lists; Int printing by hand; strings grown in
  power-of-two blocks; calls as fast as 0.9.18 again.
- Native strings: `s[i]`, `s.len()` and `s.slice()` no longer count from the start (were
  quadratic); `contains` uses Rust's substring search, as the VM does (20× faster).
- VM: cheaper variants and matches (binary_trees 1.10 s → 0.81 s); `chars()` and `s[i]` share
  one string per ASCII character.
- BigInt: one-pass multiply by a one-limb number, two limbs a step; printing by divide and
  conquer (about 3× faster).
- Native builds: a portable `memmem` for C runtimes without it (Windows).

### Fixes

- `std.proc`: when the machine is short of memory, starting the `kill` that ends a finished
  program's process group could fail, and a background process it started kept running. The
  start is now tried again (TASKS.md X04).
- F-19: a label beside an effect variable in a written `uses` no longer hides what the variable
  takes (the Rust checker accepted an ill-typed function literal).
- A checker crash on a variant starting with a non-ASCII letter.
- The runtime library cache is written under a name unique to each thread, so builds running
  at once never link a half-written library (91deb23), with a test (e67a50f).
- The tree-vs-VM fuzz clock no longer runs out of memory: its program generator could feed a
  loop's Str or List back into itself (`v = v + v`, or `push` inside a `for` over a list) and
  double it each round, to gigabytes (seeds 1030861267, 1032333532, 1021726969; three OOM kills
  on December 26, 2026). The three batches that died now pass under the clock's 500 MB limit.
  A test-generator fix only: the language and engines are unchanged.

### Docs and project

- DricsBench Run 13, the first on all 200 tasks (5 languages, 3 models, 3,000 answers): Drics is
  3rd of 5, 598/600 after one retry, first try 99.3% of Go's, cost 1.32× Python's. Gate G3 row 14
  is met. bench/RESULTS.md, docs/BENCHMARKS.md, the README and docs/RANK-1.md show it.
- proofs/README.md and FINDINGS.md: items Hardik approved on December 23, 2026 (Amendment B,
  Amendment C1, C2(a), F-16's fixes, F-17) no longer say "pending"; only F-18's target calculus is
  still pending (TASKS.md Q10).
- Decisions recorded (December 26, 2026): **no paid items** (the external audit is kept, at no cost
  to the project; no paid trademark filing or store accounts before 1.0), **Linux x86-64 is the only
  tier-1 platform** (Windows, ARM64 and macOS are tier 2), and **PostgreSQL is in 1.0**. PRODUCTION.md,
  PLAN.md, gate G3 and TASKS.md updated.
- RFCs 0002–0006 and PLAN.md's risk table restaged to the 1.0 scope of December 26, 2026: no field
  is left for "2.0" or "3.0"; each RFC names its track in docs/TASKS.md. Designs are unchanged.
- **docs/TASKS.md**: the master task list to 1.0, 156 tasks in 13 tracks (quality, AI benchmark,
  backend, web, tools, performance, security, mobile, AI/ML, IoT, robotics, community, bugs), each
  with status, release, size, dependencies, approval, why, what, done-when and where to start. It
  is the source of truth while GitHub hides issues opened from the maintainer's account.
- The website, https://drics.neodrics.com, built from these docs by a Drics program.
- README rewritten as a short front page; the language tour moved to `docs/guide/language.md`;
  `docs/BENCHMARKS.md`; the logo and its guide.
- The speed suite has 20 programs; the preview targets approved.
- DricsBench: 200 tasks (171–200 added; 135 and 138 fixed); Runs 11 and 12; the guide for
  models answers what Run 12's models spent thinking on.
- RFC 0014 drafted: an interpreter at least as fast as CPython.
- Contributors: CONTRIBUTING, the code of conduct, governance, issue and pull request templates,
  starter issues, the Roadmap to 1.0 board.
- The repositories are public on GitHub, in the `drics-lang` organization; CI on Linux and
  Windows, pinned to Rust 1.97.1; macOS removed (no runner available).
- This file.
- **The 1.0 scope** (Hardik's decision, December 26): 1.0 covers every field (backend, web
  frontend, mobile and desktop, AI/ML, IoT, robotics), with few tokens, security and ease of
  learning as goals. Until then releases are small 0.9.x steps and there is no beta. PLAN.md
  ("The 1.0 scope"), PRODUCTION.md §1, review A4, gate G3 and the community plan are updated.
- Research: `docs/research/full-stack.md`, the problems of building and deploying full-stack apps
  today and 20 proposals for Drics, ranked, with an order of 0.9.x steps and a reference app ("Crew",
  a small team task tracker). RFC 0003 notes that its Parts B and C are now 1.0 work.
- The shared type of the web plan (`Wire`, approved) is the `Data` bound Drics already has; RFC
  0003 says so, and no second name is added (Hardik confirmed the name `Data`).
- `docs/RANK-1.md`: the scorecard (nine metrics, each from a command) and the SMART plan, one
  improvement per release. First finding: on haiku, Drics costs 2.02× Python because models think
  3× as long; the code itself is as long as Python's.
- README: the 1.0 scope, the WebAssembly target (on the `wasm` branch, for 0.9.29) and the plan
  for the other fields.
- DricsBench: the tier-1 prompt shows an example that a contract stops (task 086 crashed before).
- DricsBench: the Rust grader caps every rustc at 8 GB and builds tasks with huge test literals
  without optimization (rustc -O used 10-12 GB on three tasks and took the machine down).

## 0.9.25: December 24, 2026

Tests 641 → 679.

- **Language:** strict positivity for recursive types (**E107**, F-11, option 1): a type that
  holds a function taking itself is rejected at check time.
- **Tools:** `drics fix FILE --edition YEAR` and `[package] edition` in `drics.toml`; LSP
  completion; the agent skill.
- **Native:** `exp`, `ln`, `sin`, `cos` and `pow` call the interpreter's Rust functions, so
  native results match the VM to the bit (GCC folded `cos(123456.0)` one bit off at `-O2`).

## 0.9.18 to 0.9.24

From the per-version table in [docs/gates/G3.md](docs/gates/G3.md); the full rows, with what each
needs approved, are in [docs/APPROVALS.md](docs/APPROVALS.md).

- **0.9.24** (tests → 641): `std.cli`; the derived intrinsic `__fields`; `-- --help`; HTTP
  response parser fixes and the security review's fixes G1–G4; the parser fuzz campaign.
- **0.9.23** (→ 617): LSP references and rename; `drics build -g` (DWARF);
  `drics run --profile`.
- **0.9.22** (→ 605): doc comments; `drics doc`; `drics test --doc`, `--filter`, `--list`, `-j`
  with per-test isolation, `--coverage`; the std API pages.
- **0.9.21** (→ 597): the HTTP server and `std.tcp` (11 `Net` intrinsics), `Net.listen` grants,
  **R711**.
- **0.9.20** (→ 568): the `Proc` effect and `Proc:PROGRAM` grants (**E702**, **W700**, **R709**,
  **R710**); `std.proc`; `http.text`.
- **0.9.19** (→ 548): the `Net` effect and its grants (**E443**, **R703**–**R708**); HTTPS and
  SSRF defaults; trace redaction; `std.url`.
- **0.9.18** (→ 511): a native `return` copy fix (security); the checker differential test and
  its classification rules.

Versions before 0.9.18 are described in [docs/PLAN.md](docs/PLAN.md) and
[docs/REVIEW.md](docs/REVIEW.md).
