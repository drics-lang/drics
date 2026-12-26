# Drics tasks: every piece of work to 1.0

*Started December 26, 2026. This file is the master list of the work between today's `main` and
Drics 1.0, as PLAN.md ("The 1.0 scope") defines it: backend and command-line tools, web frontend,
mobile and desktop, AI and machine learning, IoT and embedded, and robotics, in small 0.9.x steps
with no beta until every field is ready.*

**This file is the source of truth for tasks.** GitHub issues opened from the maintainer's account
are hidden by GitHub at the moment (an account flag), so the issues will mirror this file later, not
the other way round. When an issue exists for a task, its number is in the task's **Issue** field.

**How status is kept.** Every task has one status: `todo`, `doing` (someone has said they are on it),
`review` (built, on a branch, waiting to merge), `done` (merged to `main`), or `blocked` (waiting on a
decision or on something outside the project; the task says what). The pull request that changes a
task's state changes it here, in the same pull request. The table in "Status" is updated with it.

Task IDs are a track letter and two digits (M01 is a task; M1 is a metric). Other IDs: M1–M9 and
G1–G11 are the scorecard metrics and SMART goals of [RANK-1.md](RANK-1.md); FS-P1–FS-P20 are the
proposals P1–P20 of [research/full-stack.md](research/full-stack.md), written with "FS-" so they
are not confused with this file's P tasks; "row N" is a row of [gates/G3.md](gates/G3.md) (the
gate, not RANK-1's goal G3); "§14" is the 1.0 checklist of [PRODUCTION.md](PRODUCTION.md).

## How to take a task

1. **Pick** the lowest-numbered `todo` task in a track whose **Depends on** tasks are all `done`.
   Tracks are independent; inside a track, the order is the order to do them.
2. **Say so** before you start: a comment on the task's issue, or, when it has none, a draft pull
   request titled with the task ID (for example `B03: typed routes`). Set the status to `doing` in
   that pull request.
3. **Follow [AGENTS.md](../AGENTS.md) and [CONTRIBUTING.md](../CONTRIBUTING.md):** one concern per
   change; tests for every behavior change (language changes in `tests/language.rs`); new error codes
   in the README's diagnostics table; never weaken or skip a test; raise `tests/.test-count` when you
   add tests; sign commits (`git commit -s`); say if an AI helped. Run the four checks of AGENTS.md
   ("Before you finish") and report their results.
4. **Approval.** A task marked **Approval: yes** touches the trusted base (typing or effect rules,
   built-in effect labels, CI, `tests/.test-count`, public syntax, error codes or messages, security,
   or a new public name). It needs Hardik's own "yes" before it merges, recorded in
   [APPROVALS.md](APPROVALS.md). "given (date)" means the approval is already recorded.
5. **Finish.** The pull request that completes a task sets its status to `done` here, updates the
   status table, adds a line to [CHANGELOG.md](../CHANGELOG.md) under "Unreleased", and updates every
   document the change affects (README, guide, reference, API pages, website).
6. **Bugs.** A bug you find while working becomes a new task in track X (Bugs), with the next free ID,
   in the same pull request, even if you do not fix it.
7. **Releases.** The **Release** numbers in tracks B and W are the planned order of the full-stack
   steps. A code task in another track takes the next free 0.9.x when it merges, and the planned
   numbers after it move up by one; CHANGELOG.md is the record of what each number got. "—" means the
   task changes docs, benchmarks or settings only and is not a release.

Sizes: **S** one day or less; **M** two to five days; **L** one to three weeks; **XL** more (split it
before starting).

## Status

Percent done = done tasks ÷ all tasks in the track, by count (a small task and a large one count the
same). `blocked` tasks are counted as todo.

| Track | Tasks | Done | Doing / review | Todo | Done % |
|---|---|---|---|---|---|
| Q · Quality and releases | 16 | 1 | 1 | 14 | 6% |
| A · AI benchmark and the guide for models | 11 | 1 | 1 | 9 | 9% |
| B · Backend | 24 | 1 | 0 | 23 | 4% |
| W · Web frontend | 16 | 0 | 1 | 15 | 0% |
| D · Developer tools, packages and registry | 10 | 1 | 0 | 9 | 10% |
| P · Performance | 10 | 0 | 1 | 9 | 0% |
| S · Security | 9 | 0 | 1 | 8 | 0% |
| M · Mobile and desktop | 9 | 0 | 0 | 9 | 0% |
| L · AI and machine learning | 9 | 0 | 0 | 9 | 0% |
| I · IoT and embedded | 10 | 0 | 0 | 10 | 0% |
| R · Robotics | 7 | 0 | 0 | 7 | 0% |
| C · Community and starter tasks | 22 | 0 | 0 | 22 | 0% |
| X · Bugs | 4 | 3 | 1 | 0 | 75% |
| **All** | **157** | **7** | **6** | **144** | **4%** |

This counts only the work still ahead (and today's bug fixes). What Drics already has (the language
core, the checker, the VM, the native compiler through C at about Go's speed, 16 `std` modules
including the HTTP client and server, JSON, TCP, crypto, processes and files, packages with grants,
locks, vendoring, audit and semver, the LSP, the MCP server, the Lean proofs of effect soundness, the
website and the version history) is done and is not listed task by task.

---

## Q · Quality and releases

### Q01 · Quiet-machine benchmark of 0.9.26
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** none yet
- **Why:** the speed numbers in docs/BENCHMARKS.md were taken with the fuzz clocks loading 4 CPUs; preview-freeze.md, December 27.
- **What:** pause the fuzz clocks, check the load is under 1, run the speed suite pinned and best of 10, restart the clocks, and update the docs from the results.
- **Done when:** `python3 -I bench/perf/run_perf.py --native --release --pin 3 --best --runs 10 --name 0.9.26-quiet` has written `results/0.9.26-quiet*.json`; docs/BENCHMARKS.md and the README's speed rows quote it (native/Go, VM/Python, and the honest misses); `bench/timers/status.sh` shows every clock active again.
- **Start here:** docs/gates/preview-freeze.md ("December 27"), bench/timers/POLICY.md.

### Q02 · Freeze 0.9.26
- **Status:** todo · **Release:** 0.9.26 · **Size:** S · **Depends on:** Q01 · **Approval:** given (December 25, freeze steps) · **Issue:** none yet
- **Why:** the private preview starts from a frozen binary that the quality clocks have tested; preview-freeze.md, December 28.
- **What:** set the version, turn "Unreleased" in CHANGELOG.md into "0.9.26: December 28, 2026", run every check, write the SBOM, copy the frozen binaries into `bench/timers/bin/`, and restart every clock from zero on them.
- **Done when:** the checks of preview-freeze.md step 3 pass (including `bench/run_all.py` 200/200 and 2,000 native fuzz seeds); `docs/sbom/drics-0.9.26.cdx.json` exists; `bin/VERSION` is `0.9.26`; RUNNING.md records the restart. No tag, binary or announcement.
- **Start here:** docs/gates/preview-freeze.md, scripts/sbom.py, bench/timers/RUNNING.md.

### Q03 · Seven clean days on 0.9.26
- **Status:** todo · **Release:** — · **Size:** S (daily checks) · **Depends on:** Q02 · **Approval:** no · **Issue:** none yet
- **Why:** the preview waits for 7 days with no clock failure (Hardik, December 25).
- **What:** run `status.sh` once a day and record seeds, hours and failures. A failure is reproduced, fixed with a test, refrozen and becomes a task in track X; the preview date moves by the days lost.
- **Done when:** RUNNING.md shows 7 consecutive days with 0 failures on every clock running 0.9.26 (or on its refrozen successor).
- **Start here:** bench/timers/status.sh, bench/timers/POLICY.md.

### Q04 · No memory run-aways in the fuzz clocks for 7 days (G4)
- **Status:** doing · **Release:** — · **Size:** S · **Depends on:** X01, X02 · **Approval:** no · **Issue:** none yet
- **Why:** M7: the tree-vs-VM clock had 3 OOM kills on December 26, each logged as a failure; RANK-1 G4.
- **What:** the generator fixes (X01, X02) are in; run the clock on them, and triage any new kill outside the clocks with a larger limit, as a task in track X.
- **Done when:** `status.sh` shows 0 OOM kills over 7 days of the tree-vs-VM clock; X03 is closed or still open with its cause written down.
- **Start here:** bench/timers/RUNNING.md, tests/vm_fuzz.rs, RANK-1.md Section 3 (M7).

### Q05 · 24 hours of ICE fuzzing and a week of backend fuzzing clean on the frozen binary (rows 5a, 5b)
- **Status:** todo · **Release:** — · **Size:** S (calendar: 7 days) · **Depends on:** Q02 · **Approval:** no · **Issue:** none yet
- **Why:** §14 "24 hours of fuzzing with no internal compiler errors; a week of backend differential fuzzing clean"; the earlier runs certify 0.9.18 only.
- **What:** let clocks (a) and (b) run on 0.9.26 (or the binary the beta will be cut from); record the result in G3.
- **Done when:** G3 rows 5a and 5b say "met" with the quoted clock output on the frozen binary's sha256.
- **Start here:** docs/gates/G3.md ("Clocks"), bench/timers/fuzz.sh, bench/timers/ice_fuzz.py.

### Q06 · 72-hour soak clean on every tier-1 platform (row 7)
- **Status:** todo · **Release:** — · **Size:** S (calendar: 3 days per platform) · **Depends on:** Q02 · **Approval:** no · **Issue:** none yet
- **Why:** §14 "72-hour runtime soak tests pass on every tier-1 platform".
- **What:** run soak clock (c) on the frozen binary on Linux x86-64, the only tier-1 platform. A soak cannot pause, so it must not cross a machine move.
- **Done when:** G3 row 7 is "met" with 72 h and 0 failures quoted for each tier-1 platform, native RSS flat.
- **Start here:** bench/timers/RUNNING.md, docs/gates/G3.md row 7.

### Q07 · Checker differential clean for 30 days (row 2b)
- **Status:** todo · **Release:** — · **Size:** S (calendar: 30 days) · **Depends on:** Q02 · **Approval:** yes (the clock rules and the restart-on-candidate proposal are Pending) · **Issue:** none yet
- **Why:** §14 "the checker differential test clean for 30 days"; the 30-day clock is the longest item before opening Drics to everyone.
- **What:** run clock (e), `diff_clock.sh`, on the frozen binary and `drics-core-check`, 720 hours, pauses recorded.
- **Done when:** G3 row 2b is "met": 720 h with no UNSOUND, UNEXPECTED or RUST result on the frozen binary.
- **Start here:** bench/timers/diff_clock.sh, proofs/README.md, docs/gates/G3.md row 2b.

### Q08 · Hardik answers the Pending rows of APPROVALS.md
- **Status:** todo · **Release:** — · **Size:** M (Hardik's reading) · **Depends on:** none · **Approval:** yes (this task is the approvals) · **Issue:** none yet
- **Why:** G3 rows 1, 2a, 4, 12c, 12d, 12e–12h, 12k and the review fixes G1–G4 are "met-pending-approval" until he does.
- **What:** an agent prepares one short summary per Pending row (what changed, the test, the risk); Hardik answers each; the answers go into APPROVALS.md with his words.
- **Done when:** the Pending table of APPROVALS.md is empty, and G3 rows resting on it move to "met" or back to "not met".
- **Start here:** docs/APPROVALS.md (Pending), docs/gates/G3.md ("Recommendation").

### Q09 · No open miscompilation or soundness bug (row 4)
- **Status:** todo · **Release:** next 0.9.x · **Size:** S · **Depends on:** Q08 · **Approval:** yes (E107's texts; the 0.9.18 native `return` fix, security) · **Issue:** none yet
- **Why:** §14 "No open miscompilation or soundness bugs".
- **What:** once E107 and the native `return` fix are approved, re-run the clocks' findings list and the regression tests, and record that no bug of this class is open (every such bug found later is a task in X).
- **Done when:** G3 row 4 is "met"; track X has no open task labelled miscompilation or soundness.
- **Start here:** docs/gates/G3.md row 4, proofs/FINDINGS.md, tests/native_regress.rs.

### Q10 · Proof documents brought up to date (row 2a)
- **Status:** done · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** none yet
- **Why:** proofs/README.md and FINDINGS.md still call Amendment B, C1 and F-17 "pending", though they are approved (G3 row 2a).
- **What:** correct the status words; link each approval in APPROVALS.md.
- **Done when:** `proofs/check.sh` prints "OK: all checks passed" and no approved item is called pending.
- **Start here:** proofs/README.md, proofs/FINDINGS.md, docs/APPROVALS.md.

### Q11 · Lean model extended for every new effect and typing rule before 1.0
- **Status:** todo · **Release:** — · **Size:** L · **Depends on:** B15, W10, I02, R02 · **Approval:** yes (CORE_CALCULUS.md) · **Issue:** none yet
- **Why:** §14 "Lean proofs of theorems 1–6"; the fields add effects (`Task`, `Alloc`, `Block`, `Python`, `Sense`, `Actuate`) and rules (targets, the route auth rule) that the proofs do not cover yet.
- **What:** for each new effect or rule, extend the core calculus and the Lean model, re-prove theorems 1–6, and record the change in CORE_CALCULUS.md.
- **Done when:** `proofs/check.sh` passes with no `sorry` and the standard axioms only, and CORE_CALCULUS.md lists every built-in effect in `src/builtins.rs`.
- **Start here:** docs/CORE_CALCULUS.md, proofs/, src/builtins.rs (`EFFECTS`).

### Q12 · G3 rows for every field
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** yes (gate definitions) · **Issue:** none yet
- **Why:** G3 holds only the backend part of 1.0; the other fields' rows are "added as their phases start" (G3 header).
- **What:** add rows for web, mobile and desktop, AI/ML, IoT and robotics, each with its PLAN Section 6 exit criterion and the tasks here that meet it; mark the G3 known-limits list where it is out of date (LSP completion, stack traces and `drics fix --edition` exist now).
- **Done when:** G3 has one row per field, each pointing at task IDs in this file.
- **Start here:** docs/gates/G3.md, docs/PLAN.md Section 6.

### Q13 · Linux ARM64 and Windows x86-64 as tier 2
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** none · **Approval:** yes (CI configuration) · **Issue:** none yet
- **Why:** tier 1 is Linux x86-64 only (Hardik, December 26, 2026); PRODUCTION §1 and §7 list Linux ARM64 and Windows x86-64 as tier 2: built on every change, with official binaries.
- **What:** add a free Linux ARM64 runner job; on Windows, close the gaps G3 lists (`std.proc` group kill and signals, `fs.walk`'s inode check); run the full suite on both.
- **Done when:** CI builds on Linux ARM64 and Windows x86-64 on every change, and runs the tests there while free minutes allow; COMPATIBILITY.md's tier table is updated.
- **Start here:** .github/workflows/, docs/COMPATIBILITY.md, PRODUCTION.md §7.

### Q14 · macOS ARM64 built and tested where free (tier 2)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** Q13 · **Approval:** yes (CI) · **Issue:** none yet
- **Why:** tier 1 is Linux x86-64 only (Hardik, December 26, 2026); macOS is tier 2: built on every change. iOS work (M04) needs a Mac build.
- **What:** build `drics` for macOS ARM64 on a free standard runner if one is available (GitHub's standard `macos-latest` is free for public repositories); run the tests there when it fits the free minutes; fix what fails (starter issue #12 gives the first report).
- **Done when:** CI builds macOS ARM64 on every change; PRODUCTION §7 lists it as tier 2.
- **Start here:** the `ci-macos-optional` branch on origin, C14 (#12).

### Q15 · Reproducible-build check and signed releases with SLSA provenance (rows 9a, 9b)
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** Q13 · **Approval:** yes (CI and release settings: Hardik's) · **Issue:** none yet
- **Why:** §14 "Reproducible, signed releases with SLSA Build Level 3 provenance and SBOMs".
- **What:** a release workflow (draft for Hardik) that runs `scripts/repro_check.sh`, builds on GitHub's hosted runners, signs keylessly with Sigstore and writes SLSA provenance and the SBOM. Agents draft; Hardik turns it on.
- **Done when:** a dry-run of the workflow on a test tag produces identical hashes twice, a Sigstore bundle and a provenance file; G3 rows 9a and 9b are "met".
- **Start here:** scripts/repro_check.sh, scripts/sbom.py, PRODUCTION.md §6.

### Q16 · Cut 1.0.0-beta.1, then 1.0.0
- **Status:** todo · **Release:** 1.0.0-beta.1 · **Size:** S · **Depends on:** every other task marked as a 1.0 requirement in "Coverage" · **Approval:** yes (only on Hardik's own words) · **Issue:** none yet
- **Why:** PLAN "The 1.0 scope": no beta until every field is ready and Hardik says so; 1.0.0 after G4 (three pilots for 3 months, audit findings fixed).
- **What:** when the Coverage table is all `done`, report readiness and wait. On Hardik's word, cut the beta, restart every clock on it, then, after G4, 1.0.0.
- **Done when:** Hardik has said so in his own words for each of the two versions, recorded in APPROVALS.md.
- **Start here:** docs/gates/G3.md, PRODUCTION.md §12 and §14.

---

## A · AI benchmark and the guide for models

### A01 · Finish Run 13 and publish the overall ranking (G1)
- **Status:** done (Dec 26: Drics 3rd of 5, 99.3% of Go first try, 1.32× Python's cost; bench/RESULTS.md Run 13) · **Release:** — · **Size:** M · **Depends on:** none · **Approval:** given (run through Hardik's Claude login) · **Issue:** none yet
- **Why:** M1 and M2 need a baseline on 200 tasks, 5 languages and 3 models; G3 row 14 needs a 200-task run.
- **What:** finish the queue in `target/run13/` with the current guide; run `bench/multi2/ranking.py`; write the results.
- **Done when:** bench RESULTS.md, docs/BENCHMARKS.md, the README and the website show the overall ranking (first-try rate as a share of Go's, cost as a multiple of Python's) per model, with the guide's and the binary's hashes.
- **Start here:** bench/multi2/ranking.py, RANK-1.md G1.

### A02 · Guide for models v2 (G2)
- **Status:** doing · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** yes (the guide's token cap, see A05) · **Issue:** none yet
- **Why:** M3: models think 3.0× as long as for Python, on what the guide does not say (recursive types, characters and codes, string ordering, `split`, tuples, collections in functions, `std.random`, `result` reserved).
- **What:** on branch `guide-next`: answer each item from the probe, with a worked tier-2 example (a small parser). Keep only what Run 14 (A03) shows helps.
- **Done when:** the branch has the guide v2 and `bench/` can run it; A03 has measured it.
- **Start here:** branch `guide-next` (commit 5153d15), docs/guide/drics-for-models.md, RANK-1.md Section 3.

### A03 · Run 14: measure guide v2 (G2)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** A01, A02 · **Approval:** yes (plan usage: ask Hardik before a large run) · **Issue:** none yet
- **Why:** a guide change counts only if it moves M3 (target ≤ 2.0× Python on haiku), M2 (≤ 1.5×) and M1 (≥ 98% first try).
- **What:** Drics only, 3 models, 200 tasks, the same binary as Run 13 (one change at a time).
- **Done when:** bench RESULTS.md has Run 14 against Run 13 on M1, M2, M3 per model, and RANK-1.md records the before and after.
- **Start here:** bench/multi2/, RANK-1.md Section 5 (rules).

### A04 · Merge the guide that won, everywhere models read it
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** A03 · **Approval:** no (unless A05 changes the cap) · **Issue:** none yet
- **Why:** the guide is in `llms.txt`, the agent skill and the website; they must match.
- **What:** merge `guide-next` (or the parts that helped), update llms.txt, docs/skill/drics/, and rebuild the website.
- **Done when:** one guide text in all places; `python3 -I docs/reference/check_reference.py` passes; CHANGELOG line added.
- **Start here:** docs/guide/drics-for-models.md, llms.txt, docs/skill/drics/.

### A05 · The guide's token cap and `drics context` (row 12k)
- **Status:** todo · **Release:** next 0.9.x (if built) · **Size:** S · **Depends on:** A03 · **Approval:** yes (a decision for Hardik) · **Issue:** none yet
- **Why:** the guide is 7,104 tokens against RFC 0011 §15's 4,600 cap, and the skill names a `drics context` command that does not exist (G3 row 12k).
- **What:** from Run 14's data, propose a new cap (or a cut); propose building `drics context` (the guide plus the program's shape in few tokens) or removing it from the skill. Do what Hardik decides.
- **Done when:** APPROVALS.md records the decision; the skill and RFC 0011 match it; G3 row 12k can be "met".
- **Start here:** rfcs/0011-standard-library.md §15, docs/skill/drics/SKILL.md, rfcs/0007-ai-native-tooling.md.

### A06 · Probe sonnet and opus (G3 of RANK-1)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** A01 · **Approval:** no (small run) · **Issue:** none yet
- **Why:** the guide-gap probe was run on haiku only.
- **What:** run the probe with `--model` on sonnet and opus for the 20 tasks with the most extra thinking in Run 13.
- **Done when:** a list of guide gaps per model, by frequency, in bench RESULTS.md; new gaps feed A02 or A07.
- **Start here:** `target/probe/probe.py`, RANK-1.md Section 3.

### A07 · A library or diagnostic fix where the guide is not enough (G6)
- **Status:** todo · **Release:** 0.9.x (January) · **Size:** M · **Depends on:** A03, A06 · **Approval:** yes (RFC; new `std` name or diagnostic) · **Issue:** none yet
- **Why:** M3 target ≤ 1.2× Python; some thinking (for example on characters) may need a clearer `std` function or error, not more guide text.
- **What:** for the feature with the most remaining thinking, write an RFC from `rfcs/0000-template.md`; after approval, build it with tests and rerun the affected tasks.
- **Done when:** the RFC is accepted, the change is merged, and a Drics-only rerun shows the metric moved (or the change is reverted with the reason written down).
- **Start here:** rfcs/0000-template.md, RANK-1.md G6.

### A08 · The stdlib-tier model run (row 14)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** A04 · **Approval:** yes (plan usage) · **Issue:** none yet
- **Why:** G3 row 14 also names a run on the `std` task tier.
- **What:** `run_stdlib.py --model` on the 3 models with the merged guide.
- **Done when:** results in bench/stdlib/ and BENCHMARKS.md; G3 row 14 updated.
- **Start here:** bench/stdlib/, docs/gates/G3.md row 14.

### A09 · DricsBench runs every week
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** A04 · **Approval:** yes (plan usage, schedule) · **Issue:** none yet
- **Why:** PRODUCTION §8: "It runs weekly, and syntax decisions are tested against it."
- **What:** a small fixed weekly subset (for example 40 tasks, Drics and Go, one model) through the Claude login, with results appended to a history file and a drop flagged.
- **Done when:** four weekly entries in the history file; the script and its schedule are documented.
- **Start here:** bench/multi2/, bench/HISTORY.md.

### A10 · DricsBench full-stack web tier (FS-P20)
- **Status:** todo · **Release:** 0.9.38 · **Size:** M · **Depends on:** B03, W02, B05, W04 · **Approval:** no · **Issue:** none yet
- **Why:** RFC 0003's checklist names a web tier; M1 and M2 must measure Drics where it is used (RANK-1 Section 4).
- **What:** tasks for a CRUD API with validation, a paginated query, a form, a package grant fix from E270, and "add labels to Crew"; reference solutions in Drics and a Python baseline (Flask or similar).
- **Done when:** `bench/run_all.py` passes every new reference; one model run is recorded with first-try rate and cost.
- **Start here:** rfcs/0003-web-and-ui.md (Checklist, AI), bench/tasks/.

### A11 · Meet M1 and M2 on every tier before the beta
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** A07, A10, M09, L03, I10, R07 · **Approval:** yes (plan usage) · **Issue:** none yet
- **Why:** §14 "DricsBench within 10% of Go" and RANK-1's 1.0 targets: M1 ≥ 100% of Go (1st or tied), M2 ≤ 1.00× Python.
- **What:** a full run on all tiers (algorithms, std, web, mobile, AI/ML, IoT, robotics), 5 languages, 3 models; each gap that remains becomes a task in A.
- **Done when:** G3 row 14 is "met" with that run quoted; RANK-1's scorecard shows the values.
- **Start here:** RANK-1.md Section 2, bench/multi2/.

---

## B · Backend

### B01 · One type end to end: `Wire` is the `Data` bound (FS-P1)
- **Status:** done · **Release:** 0.9.28 · **Size:** S · **Depends on:** none · **Approval:** given (December 26) · **Issue:** none yet
- **Why:** FS-P1, ranked first: routes, forms, rows and clients share one type.
- **What:** found already done: the `Data` bound of 0.9.11 (auto-derived, one JSON encoding fixed by `std.json`, E105 naming the field). No second name; RFC 0003 B3 and full-stack.md say `Wire` = `Data`.
- **Done when:** done (commit 70ba901; APPROVALS.md, December 26).
- **Start here:** README ("Generics", `T: Data`), rfcs/0003-web-and-ui.md B3.

### B02 · RFC 0003 Part A ready to build
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** yes (RFC acceptance; FS-P8's route auth rule is a typing rule) · **Issue:** none yet
- **Why:** RFC 0003 is a draft (its version staging was moved to 1.0 on December 26, 2026, Hardik's request); FS-P8's rule belongs in A1 as an amendment.
- **What:** update the RFC: staging per PLAN Section 1, the FS-P8 amendment with the `public` marker (open question 2), the builder-not-templates choice for HTML, and the codes E231–E239 it reserves. Ask Hardik to accept Part A.
- **Done when:** APPROVALS.md records Part A accepted; the RFC's status line says so.
- **Start here:** rfcs/0003-web-and-ui.md, docs/research/full-stack.md Sections 7 and 10.

### B03 · Typed routes, handler `requires` as 400, `drics routes` (FS-P2)
- **Status:** todo · **Release:** 0.9.30 · **Size:** M · **Depends on:** B02 · **Approval:** yes (E231, E232, E239; route typing) · **Issue:** none yet
- **Why:** FS-P2: validation becomes one declaration; FS-P20: agents read the app's shape from `drics routes --json`; RANK-1 G7.
- **What:** routes with typed path and query parameters (E231), conflicting routes (E232), links checked against routes (E239); a handler's `requires` failing returns 400 with the contract's text; `drics routes` in text and `--json`, listing each route's effects.
- **Done when:** tests in tests/language.rs (E231, E232, E239) and an HTTP test that a failing `requires` returns 400; `drics routes --json` output for an example is checked in a test; README diagnostics table and reference updated.
- **Start here:** rfcs/0003-web-and-ui.md A1–A2, src/stdserve.rs, src/std/http.drc.

### B04 · Secure defaults in `std.http` (FS-P5)
- **Status:** todo · **Release:** 0.9.31 · **Size:** S · **Depends on:** B03 · **Approval:** yes (security defaults) · **Issue:** none yet
- **Why:** FS-P5: CSRF, cookie flags, CSP and limits on by default, and turning one off is visible in code.
- **What:** Origin/`Sec-Fetch-Site` check on every non-GET; `SameSite=Lax; HttpOnly; Secure` cookies; a strict default CSP and security headers; body-size and time limits; one named way to relax each.
- **Done when:** one test per default (cross-site POST refused, headers present, oversized body refused, slow client timed out); the API page and the guide list the defaults.
- **Start here:** src/stdserve.rs, docs/research/full-stack.md Section 4.

### B05 · SQLite in `std` behind `Db`, literal queries (FS-P6)
- **Status:** todo · **Release:** 0.9.33 · **Size:** M · **Depends on:** B02 · **Approval:** yes (C code inside std, new effect use, E238) · **Issue:** none yet
- **Why:** FS-P6: the database for the reference app and one-VM deployment; PRODUCTION §1 lists SQLite in 1.0; RANK-1 M8.
- **What:** bundle the SQLite amalgamation (public domain) behind the `Db` effect; a query must be a string literal (a built `Str` is E238), values are parameters; rows decode into `Data` records; works under `drics run` and `drics build`.
- **Done when:** tests for E238, parameter binding, row decoding into a record and a decode error; a fuzz target over the boundary; the same program gives the same output on the VM and natively.
- **Start here:** rfcs/0003-web-and-ui.md A3–A4, full-stack.md Section 7 notes ("P6 and the C toolchain").

### B06 · `drics db migrate` with checksums and a drift check (FS-P7)
- **Status:** todo · **Release:** 0.9.34 · **Size:** S · **Depends on:** B05 · **Approval:** yes (new command and error codes) · **Issue:** none yet
- **Why:** FS-P7: removes a separate migration tool.
- **What:** `migrations/NNNN_name.sql` applied in order, forward only, checksums in a table; an edited applied file or an unknown schema change is an error; the same at start-up when asked.
- **Done when:** tests for in-order apply, an edited file refused, drift refused, and a column added to a table with data.
- **Start here:** full-stack.md FS-P7 and Section 2.6.

### B07 · `Secret<T>` (FS-P9)
- **Status:** todo · **Release:** 0.9.35 · **Size:** S · **Depends on:** B01 · **Approval:** yes (new public type in a `std.` module; security) · **Issue:** none yet
- **Why:** FS-P9: a secret can never reach a client, a response or a log.
- **What:** a type that is not `Data` (so it cannot be encoded), redacted in `Display` and traces, made only from `Env` or a secrets file.
- **Done when:** tests that encoding it is a check-time error, printing it shows a redaction, and the journal does not record it.
- **Start here:** full-stack.md FS-P9; the 0.9.19 redaction in CHANGELOG.md.

### B08 · `std.auth`: password hashing, sessions, and the route auth rule (FS-P8)
- **Status:** todo · **Release:** 0.9.35 · **Size:** M · **Depends on:** B05, B07 · **Approval:** yes (typing rule on routes; security) · **Issue:** none yet
- **Why:** FS-P8: auth is the most copied and most broken part of web apps; a route that writes `Db` without a `Session` or an explicit `public` marker is a check-time error.
- **What:** Argon2id hashing (from `std.crypto`), server-side sessions in SQLite, a login rate limit, and the route rule with its error code and fix.
- **Done when:** tests for hashing and verify, session expiry, rate limit, and the rule (refused route, accepted with `Session`, accepted with `public`); reference paragraph and README code entry.
- **Start here:** full-stack.md FS-P8 and Section 10 item 2; src/std/crypto.drc.

### B09 · In-process HTTP test client (FS-P11)
- **Status:** todo · **Release:** 0.9.36 · **Size:** S · **Depends on:** B03, B05 · **Approval:** yes (new public names) · **Issue:** none yet
- **Why:** FS-P11: handler tests with no socket, and a fresh in-memory SQLite per test, run in `drics test -j`.
- **What:** `http.test(routes).post(path, body)` returning a response value; an in-memory database per test.
- **Done when:** tests that use it in parallel with no shared state; an example in the API page.
- **Start here:** full-stack.md FS-P11, src/std/http.drc.

### B10 · `drics test` with `Db` fakes (row 12c2)
- **Status:** blocked (Hardik decides whether trace fakes meet the item) · **Release:** next 0.9.x · **Size:** S · **Depends on:** B05 · **Approval:** yes · **Issue:** none yet
- **Why:** PRODUCTION §8 asks for `with Db = …` fakes; 1.0 has no `with` (C2(a)) and std had no `Db`.
- **What:** with `Db` real (B05), propose either recorded traces (`--fakes TRACE`) or the in-memory database of B09 as the 1.0 answer, and record the decision.
- **Done when:** APPROVALS.md records it; G3 row 12c2 is "met" under the decided wording.
- **Start here:** docs/gates/G3.md row 12c2, tests/journal.rs.

### B11 · Static build and `drics package --oci`; measured in CI (FS-P14)
- **Status:** todo · **Release:** 0.9.37 · **Size:** M · **Depends on:** B05 · **Approval:** yes (CI) · **Issue:** none yet
- **Why:** FS-P14: deploy as one artifact and prove the cost claims with numbers (full-stack.md Section 10 item 5).
- **What:** `drics build --release --static` (musl); `drics package --oci` writes a `FROM scratch` image tarball with no Docker; a systemd unit and a one-VM guide; CI records binary size, idle memory, start-up and requests per second.
- **Done when:** the image runs under a free OCI runtime in a test; CI prints the four numbers; docs/BENCHMARKS.md has them against Go and Node on the same machine.
- **Start here:** full-stack.md FS-P14 and Section 3.

### B12 · Native code for the system `std` modules
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** none · **Approval:** yes (the sandbox in native code; linking crates into the runtime) · **Issue:** none yet
- **Why:** `drics build` refuses `std.fs`, `std.proc`, `std.time`, `std.random`, `std.http`, `std.tcp`, `std.url`, `std.regex`, `std.hash` and `std.crypto` (E651), so a server cannot ship as a native binary yet (G3 "Known limits").
- **What:** one module per pull request, starting with `fs`, `time` and `random` (the journal and `--seed` natively), then `url`, `http` and `tcp`, then `regex`, `hash` and `crypto`; each with the native-against-VM fuzz extended to it.
- **Done when:** no E651 for any `std` module; `examples/` and `programs/` that use them build and give the same output natively and on the VM in a test.
- **Start here:** src/interp/native.rs (the refusals), src/stdregex.rs, tests/native_regress.rs.

### B13 · OpenAPI and TypeScript clients from routes (FS-P15)
- **Status:** todo · **Release:** 0.9.39 · **Size:** M · **Depends on:** B03 · **Approval:** yes (new command flags) · **Issue:** none yet
- **Why:** FS-P15: an existing React, Next.js, Swift or Kotlin frontend can use a Drics backend today; PRODUCTION §9 lists TypeScript bindings.
- **What:** `drics routes --openapi` and `--typescript` from the routes and `Data` types.
- **Done when:** the OpenAPI document validates against the 3.1 schema in a test; the generated TypeScript compiles with `tsc --strict` and calls a test server.
- **Start here:** full-stack.md FS-P15.

### B14 · Server-Sent Events (FS-P12)
- **Status:** todo · **Release:** 0.9.40 · **Size:** S · **Depends on:** B03 · **Approval:** yes (new public names) · **Issue:** none yet
- **Why:** FS-P12: real-time updates over plain HTTP, before WebSockets; Crew needs live task lists.
- **What:** an SSE response type in `std.http` with keep-alive and reconnect ids.
- **Done when:** a test that a client receives three events in order and reconnects with `Last-Event-ID`.
- **Start here:** full-stack.md FS-P12.

### B15 · Concurrency, step 1: `Task`, `scope`, `spawn`, channels (RFC 0002)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** none · **Approval:** yes (RFC acceptance; a new built-in effect; E200–E204) · **Issue:** none yet
- **Why:** PRODUCTION §1 lists lightweight tasks, structured concurrency and channels in 1.0; jobs (B17) and the browser (W11) need them.
- **What:** get RFC 0002 accepted; then its implementation step 1: the `Task` effect, `scope`/`spawn`/`join` run in sequence at `join` or scope end, channels as a deterministic queue, E200–E204.
- **Done when:** tests in tests/language.rs for each code; the RFC's examples run; reference chapter added.
- **Start here:** rfcs/0002-concurrency.md ("Implementation plan").

### B16 · Concurrency, step 2: the seeded `Sim` scheduler
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** B15 · **Approval:** no · **Issue:** none yet
- **Why:** deterministic simulation testing before any native runtime (RFC 0002 §8).
- **What:** a seeded scheduler in the interpreter that switches tasks at every `Wait` operation.
- **Done when:** a test where two seeds give two interleavings and the same seed always gives the same one; `drics test --seed` documented.
- **Start here:** rfcs/0002-concurrency.md §8.

### B17 · Background jobs in the database: `std.jobs` (FS-P13)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** B05, B15 · **Approval:** yes (new public names) · **Issue:** none yet
- **Why:** FS-P13: background work without another service; Crew's daily digest.
- **What:** jobs stored in SQLite, run in structured tasks, retried with back-off.
- **Done when:** tests for run, retry with back-off, and survive-restart (a job enqueued before a restart runs after it).
- **Start here:** full-stack.md FS-P13.

### B18 · Concurrency, native: M:N scheduler, guard-paged stacks, shared counts
- **Status:** todo · **Release:** next 0.9.x · **Size:** XL (split before starting) · **Depends on:** B16, B12 · **Approval:** yes (runtime; security) · **Issue:** none yet
- **Why:** RFC 0002 steps 3–4 and PLAN 4.4–4.5 (K1, K2, K4): no function colouring, atomic counts only for shared values.
- **What:** mark-on-send reference counts; an M:N scheduler with 256 KiB lazily committed stacks and guard pages; blocking calls hand off the thread; then `timeout`, `race`, `select`, revocable capabilities and `supervise`.
- **Done when:** native-against-VM fuzz with tasks clean for 7 days; a stack overflow aborts cleanly in a test; the soak (Q06) includes a concurrent server workload.
- **Start here:** rfcs/0002-concurrency.md §§2–7, docs/REVIEW.md K1–K6.

### B19 · Graceful shutdown: signal handling (review G5)
- **Status:** blocked (Hardik decides: `libc` as a direct dependency or `unsafe` FFI) · **Release:** next 0.9.x · **Size:** S · **Depends on:** none · **Approval:** yes (dependency; security) · **Issue:** none yet
- **Why:** a server ends cleanly only through `max_requests`; Ctrl-C leaves a `proc.run` child alive (REVIEW-0.9.24 G5).
- **What:** catch SIGTERM and SIGINT, stop accepting, finish in-flight requests within a limit, and kill child process groups.
- **Done when:** tests that SIGTERM drains a server and that Ctrl-C ends a running child; G5 closed in the review.
- **Start here:** docs/security/REVIEW-0.9.24.md (G5), src/stdserve.rs.

### B20 · Logging: `std.log`
- **Status:** todo · **Release:** next 0.9.x · **Size:** S · **Depends on:** none · **Approval:** yes (new `std` module) · **Issue:** none yet
- **Why:** PRODUCTION §1 and §9 list logging in 1.0.
- **What:** structured logs (level, message, fields) as JSON lines or text, through an effect so tests can capture them; `Secret` values redacted (after B07).
- **Done when:** tests for levels, fields, JSON output and capture in a test; API page.
- **Start here:** rfcs/0011-standard-library.md, PRODUCTION.md §9.

### B21 · Metrics: `std.metrics`
- **Status:** todo · **Release:** next 0.9.x · **Size:** S · **Depends on:** B03 · **Approval:** yes (new `std` module) · **Issue:** none yet
- **Why:** PRODUCTION §9 lists metrics among the libraries the project maintains for 1.0.
- **What:** counters, gauges and histograms, served in the Prometheus text format on a route.
- **Done when:** a test scrapes the route and parses the output; API page.
- **Start here:** PRODUCTION.md §9.

### B22 · PostgreSQL client over `std.tcp`
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** B05, B12 · **Approval:** yes (new `std` module; security; TLS to the server) · **Issue:** none yet
- **Why:** PostgreSQL is in 1.0 (Hardik, December 26, 2026; PRODUCTION §1 and §9). It comes after SQLite, which the reference app uses first.
- **What:** the wire protocol (startup, SCRAM auth, extended query with parameters), the same literal-query rule (E238) and row decoding as B05.
- **Done when:** tests against a local PostgreSQL in CI (free service container); the fuzz target over the message parser runs 24 h clean.
- **Start here:** full-stack.md Section 7 notes ("PostgreSQL"), B05's code.

### B23 · C foreign function interface behind `Unsafe` (RFC 0005 steps 2–3)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** none · **Approval:** yes (RFC acceptance; public syntax; security; E340–E346, E351) · **Issue:** none yet
- **Why:** PRODUCTION §1 lists the C FFI in 1.0; mobile (M), Python (L), embedded (I) and ROS 2 (R) build on it.
- **What:** `extern "C"` declarations, boundary types, `unsafe "reason"` blocks, per-package `Unsafe` with `allow` in the manifest; then `#[export(c)]` with generated headers.
- **Done when:** tests for each new code; a program calls a C library (for example zlib's `crc32`) and a C program calls an exported Drics function, natively, in CI.
- **Start here:** rfcs/0005-ffi-and-robotics.md §§1–3 and "Implementation plan".

### B24 · WASI HTTP component for the edge (FS-P16)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** W01, B03 · **Approval:** yes (new target) · **Issue:** none yet
- **Why:** FS-P16 and PLAN 4.7: backend and edge as a WASI 0.3 component whose imports are its effects.
- **What:** `drics build --target wasi` of a program with routes produces an HTTP component; deployable to wasmtime or Spin.
- **Done when:** a test serves a request through `wasmtime serve` (or the equivalent) with the same response as the native server.
- **Start here:** rfcs/0010-native-backend.md (1.5), the `wasm` branch.

---

## W · Web frontend

### W01 · `drics build --target wasi` (the `wasm` branch)
- **Status:** review · **Release:** 0.9.29 · **Size:** M · **Depends on:** P01 (merges after 0.9.27) · **Approval:** given (December 26: E654, the CI change, test count 747) · **Issue:** none yet
- **Why:** RANK-1 G5 and M6, M8: the first WebAssembly target.
- **What:** merge the branch after 0.9.27, with its CI (zig, wasmtime), CHANGELOG lines, README, guide and website.
- **Done when:** on `main`, CI builds and runs the WASI tests green; the README's WebAssembly row says it ships in 0.9.29; M6 records the size of a small program.
- **Start here:** branch `wasm`, docs/APPROVALS.md (December 26 rows).

### W02 · Safe HTML by type: `std.html` and `TrustedHtml` (FS-P3)
- **Status:** todo · **Release:** 0.9.31 · **Size:** S · **Depends on:** B02 · **Approval:** yes (E237; new `std` module; security) · **Issue:** none yet
- **Why:** FS-P3: a frontend without Wasm or a JavaScript framework, with XSS closed by type.
- **What:** a builder of functions (no template syntax) where text is always escaped; raw HTML is `TrustedHtml`, made only by the sanitizer or with `Unsafe` (E237).
- **Done when:** tests for escaping in text and attributes, E237 for a `Str` passed as HTML, and the sanitizer on a corpus of XSS payloads; fuzz target over the sanitizer.
- **Start here:** rfcs/0003-web-and-ui.md A3, full-stack.md FS-P3.

### W03 · Embedded static assets and `drics new web` (FS-P4, FS-P20)
- **Status:** todo · **Release:** 0.9.32 · **Size:** S · **Depends on:** W02 · **Approval:** yes (new command; new names) · **Issue:** none yet
- **Why:** FS-P4: one binary with API, pages and assets; FS-P20: one fixed layout so models know where things go.
- **What:** `std.http.static_dir("public")` embedded at build time (pure, so E272 holds), content hashes, compression at build time; `drics new web` creates `main.drc`, `routes.drc`, `migrations/`, `public/`.
- **Done when:** a test that a hashed asset is served with long cache headers from the binary alone; `drics new web` output builds and passes its own test.
- **Start here:** full-stack.md FS-P4 and FS-P20.

### W04 · Forms from types: `std.form` (FS-P10)
- **Status:** todo · **Release:** 0.9.36 · **Size:** S · **Depends on:** W02, B03 · **Approval:** yes (new `std` module) · **Issue:** none yet
- **Why:** FS-P10: one declaration gives decoding, per-field errors from `requires`, and the rendered form; works with no JavaScript.
- **What:** `form.decode<T: Data>(req)` returns `T` or per-field errors; `html.form_for` renders inputs and errors.
- **Done when:** tests for a valid form, each field error and a round trip through render and decode.
- **Start here:** full-stack.md FS-P10.

### W05 · Crew v1, part 1: accounts, workspaces, projects and tasks
- **Status:** todo · **Release:** 0.9.38 · **Size:** L · **Depends on:** B06, B08, B09, W03, W04 · **Approval:** no · **Issue:** none yet
- **Why:** full-stack.md Section 9: the reference app proves the pieces work together; RANK-1 G7, M8.
- **What:** Crew items 1–6 and 9–11: sign-up and sessions, workspaces with two roles and invite links, projects and tasks with filters and pagination, forms with field errors, the activity log, the JSON API, three migrations, handler and security tests. In `drics-lang/examples` or `programs/crew`.
- **Done when:** its tests pass (handler, migration, one per security default); under 2,000 lines including tests; no dependency outside `std`.
- **Start here:** docs/research/full-stack.md Section 9.

### W06 · Crew v1, part 2: live updates, digest, deployment and numbers
- **Status:** todo · **Release:** 0.9.38+ · **Size:** M · **Depends on:** W05, B14, B17, B11, B13 · **Approval:** no · **Issue:** none yet
- **Why:** Crew items 7, 8, 12, 13; PLAN Phase 3 exit ("a REST API with a database"), measured.
- **What:** SSE task-list updates, the daily digest webhook as a job, the generated OpenAPI and TypeScript client, one static binary and a `FROM scratch` image, `drics effects` and `drics capabilities --deps` output checked in.
- **Done when:** deployed on a free tier or small VM; binary size, idle memory, requests per second and start-up published in BENCHMARKS.md; the success criteria of Section 9 checked one by one in its README.
- **Start here:** docs/research/full-stack.md Section 9.

### W07 · RFC 0003 Part B: design finished and accepted
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** B02 · **Approval:** yes (RFC acceptance) · **Issue:** none yet
- **Why:** Part B (targets, browser Wasm, `#[server]`, `ui`) is 1.0 work now (staging updated December 26, 2026) but still a draft; the native path is C and zig, not LLVM as the RFC assumes.
- **What:** update B1–B4 to the C/zig path, pick JSPI or the state-machine transform per browser, settle E230–E236, and the Wasm size target.
- **Done when:** APPROVALS.md records Part B accepted; the RFC's checklist items for Reference and Proof have owners (tasks here).
- **Start here:** rfcs/0003-web-and-ui.md Part B, rfcs/0010-native-backend.md.

### W08 · Targets are capability sets (RFC 0003 B1)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** W07 · **Approval:** yes (typing rule; E234) · **Issue:** none yet
- **Why:** the compiler, not convention, keeps server-only code (`Db`, `Env`) out of the browser.
- **What:** `drics build --target web|server|...` checks the entry point against the target's effects; E234 names the path that reaches a missing effect.
- **Done when:** tests in tests/language.rs for E234 on each target; reference `targets.md`.
- **Start here:** rfcs/0003-web-and-ui.md B1.

### W09 · Browser Wasm target with a JavaScript bridge
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** W01, W08 · **Approval:** yes (new target; security) · **Issue:** none yet
- **Why:** PLAN 4.7 and Phase 4: core Wasm in the browser with a thin generated bridge to the DOM.
- **What:** `drics build --target web` emits a `.wasm` and a small generated JavaScript loader; `Io` maps to the console; DOM calls go through the bridge.
- **Done when:** a headless-browser test (free Chromium or Firefox) runs a program and checks its DOM output; the bridge's size is recorded.
- **Start here:** the `wasm` branch, rfcs/0003-web-and-ui.md B1.

### W10 · Waiting in the browser: JSPI or the state-machine transform
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** W09, B15 · **Approval:** yes (codegen of effects) · **Issue:** none yet
- **Why:** PLAN 4.5 and RFC 0002 step 5: only functions that can wait pay, and Firefox and Safari need the transform.
- **What:** use JSPI where available; otherwise transform exactly the `Wait` functions into state machines.
- **Done when:** the same network-calling program passes in Chromium (JSPI) and Firefox (transform) headless tests.
- **Start here:** rfcs/0002-concurrency.md §1, PLAN.md 4.5.

### W11 · `#[server]` functions (RFC 0003 B2)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** W08, W10, B08 · **Approval:** yes (public syntax; E233, E235; security) · **Issue:** none yet
- **Why:** FS-P17: one call site, contracts checked on both sides, endpoints listed in `drics routes` and under FS-P8's auth rule.
- **What:** `#[server]` functions with `Data` parameters, a generated browser stub that cannot include server code, `From<RpcError>` (E235).
- **Done when:** tests that a `requires` fails in the browser and on the server, that the stub contains no server code, and that an unauthenticated `Db` write is refused.
- **Start here:** rfcs/0003-web-and-ui.md B2.

### W12 · The `ui` layer: pure views and updates, server-rendered first (RFC 0003 B4)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** W02, W07 · **Approval:** yes (new names; E230, E236) · **Issue:** none yet
- **Why:** FS-P18 and PLAN 4.7 "the `view` layer": one UI model for web, then mobile and desktop.
- **What:** `View<Msg>`, pure `update`, commands as values; render to HTML on the server through `std.html`; keyed lists (E236).
- **Done when:** a todo app renders on the server in a test; E230 and E236 tested; reference `ui.md`.
- **Start here:** rfcs/0003-web-and-ui.md B4.

### W13 · Hydrate `ui` in the browser
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** W12, W09 · **Approval:** no · **Issue:** none yet
- **Why:** FS-P18: the same view runs in the browser after a server render.
- **What:** the Wasm runtime diffs views and patches the DOM through the bridge.
- **Done when:** a headless-browser test clicks through the todo app; the todo app is under 150 KB compressed (RFC 0003 Checklist, Cost), measured in CI.
- **Start here:** rfcs/0003-web-and-ui.md B4–B5.

### W14 · Wasm source maps
- **Status:** todo · **Release:** next 0.9.x · **Size:** S · **Depends on:** W09 · **Approval:** no · **Issue:** none yet
- **Why:** PLAN Section 5 (review A5): Wasm source maps in Phase 4.
- **What:** map Wasm code back to `.drc` lines for browser devtools; abort traces in the browser name Drics functions.
- **Done when:** a test checks the map for a small program; the guide says how to debug in the browser.
- **Start here:** PLAN.md Section 5.

### W15 · Checked i18n (FS-P19)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** W02 · **Approval:** yes (new error codes; new module) · **Issue:** none yet
- **Why:** FS-P19: a missing key or a wrong placeholder is a compile error.
- **What:** message catalogs as Drics data; plural rules from CLDR data compiled in.
- **Done when:** tests for a missing key, a wrong placeholder and plurals in two languages.
- **Start here:** full-stack.md FS-P19.

### W16 · Crew v2: the board in the browser (Phase 4 exit)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** W06, W11, W13 · **Approval:** no · **Issue:** none yet
- **Why:** PLAN Phase 4 exit: "a full-stack app sharing types between server and browser".
- **What:** the task board as a `ui` view in Wasm with drag and drop; `#[server]` functions replace the form posts; offline reading of the last loaded board.
- **Done when:** headless-browser tests pass; the shared types are one declaration used by both sides; G3's web row (Q12) is "met".
- **Start here:** full-stack.md Section 9 ("Version 2").

---

## D · Developer tools, packages and registry

### D01 · Check speed on a 10,000-line project
- **Status:** done (December 26, 2026: all three targets met; docs/BENCHMARKS.md) · **Release:** next 0.9.x (if code changes) · **Size:** M · **Depends on:** none · **Approval:** no · **Issue:** none yet
- **Why:** PLAN Section 8: debug build under 1 s, edit-to-error under 100 ms; RFC 0012 stage N+3 (incremental checking).
- **What:** generate a 10,000-line project; measure `drics check`, `drics build` (debug) and an LSP edit; if a target is missed, build incremental checking (RFC 0012 B.3 steps 1–2) with the per-module versus merged differential test.
- **Done when:** the three numbers are in BENCHMARKS.md and meet the targets, or a task in P says what is left.
- **Start here:** rfcs/0012-packages-and-editor-tooling.md B.3, src/lsp/mod.rs.

### D02 · `drics grant` and run-time narrowing of grants
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** none · **Approval:** yes (security; `drics grant` is Pending) · **Issue:** none yet
- **Why:** G3 row 11a: run-time narrowing (`Net:host`) is not built; agents running AI code need "only this host" (PLAN 4.8, AI agents).
- **What:** `Net:host[:port]` and `File:path` grants checked at the built-ins; `drics grant` for people only (needs a terminal).
- **Done when:** tests that a call to another host is refused with its code, on the VM and natively.
- **Start here:** RFC 0012 A.1–A.2 and A.6, src/builtins.rs.

### D03 · Registry, read side and client (RFC 0012 stage N+6)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** D02 · **Approval:** yes (security; E277–E279, E285, W275–W278; signing) · **Issue:** none yet
- **Why:** §14 "Registry with trusted publishing, effect manifests and malware scanning"; G3 row 11a.
- **What:** index, archives and the checksum log as static files; Ed25519 log verification; cooldown; `file://` mirrors.
- **Done when:** a mirror copied with `cp -r` builds offline; a tampered archive, a forked log and a blocked version are each refused with the right code (RFC 0012 exit check).
- **Start here:** rfcs/0012-packages-and-editor-tooling.md C.1 and A.7–A.10.

### D04 · Registry, publishing (RFC 0012 stage N+7)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** D03 · **Approval:** yes (security; E287; keys) · **Issue:** none yet
- **Why:** §14 registry item; G3 row 11b.
- **What:** trusted publishing from CI, staging with passkey approval, re-derivation from the commit (E287), Sigstore bundles, name checks, yank and block, `drics publish`.
- **Done when:** the red-team exercise of RFC 0012 C.1 passes on a test instance; every parser fuzzed 24 h with no crash.
- **Start here:** rfcs/0012-packages-and-editor-tooling.md A.10 and C.1.

### D05 · Hosting the registry (row 11b)
- **Status:** blocked (Hardik: hosting, domain, OIDC, a free malware-scanning option) · **Release:** — · **Size:** M · **Depends on:** D04 · **Approval:** yes · **Issue:** none yet
- **Why:** §14 registry item; the project spends nothing, so the host must be free (static files suit free hosting).
- **What:** Hardik chooses the host; agents deploy the static index and the publish service there.
- **Done when:** `drics add` fetches a package from the hosted registry; G3 rows 11a and 11b are "met".
- **Start here:** docs/gates/G3.md row 11b.

### D06 · Playground in the browser (row 12i)
- **Status:** blocked (Hardik: the optional `native-net` feature, the playground's effects, hosting and name) · **Release:** next 0.9.x · **Size:** M · **Depends on:** none · **Approval:** yes (a `[dependencies]` change) · **Issue:** none yet
- **Why:** PRODUCTION §8: a website that runs the interpreter in the browser, for docs and bug reports.
- **What:** make `ring`, `rustls` and `webpki-roots` optional so the library builds for `wasm32-unknown-unknown`; a static page with the interpreter and no `Net` or `File`.
- **Done when:** the playground runs every example of the book's first chapter; G3 row 12i is "met".
- **Start here:** docs/playground-plan.md.

### D07 · VS Code extension
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** C09 · **Approval:** no · **Issue:** none yet
- **Why:** PRODUCTION §8 (`drics lsp` for editors) and §8 debugging in Visual Studio Code; RFC 0012 stage N+1 names an extension outside this repository.
- **What:** an extension that starts `drics lsp`, bundles the TextMate grammar (C09) and a debug configuration for native builds.
- **Done when:** installed from a `.vsix`, it shows diagnostics, hover, completion and highlighting on `examples/`, and stops at a breakpoint in a `-g` build.
- **Start here:** src/lsp/mod.rs, RFC 0012 B.1.

### D08 · Debugger and profiler meet PRODUCTION §8 (rows 12g, 12h)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** none · **Approval:** yes (crash-report format; new output) · **Issue:** none yet
- **Why:** §8 asks for DWARF in gdb, lldb and VS Code, symbolized traces on abort (done), the crash-report format (PRODUCTION §5, not written), and sampling-profiler output for `perf`.
- **What:** variables and stepping checked in gdb and lldb on a `-g` build; the crash-report format written and produced on abort; `drics run --profile` able to emit a format `perf` tools read (or folded stacks).
- **Done when:** tests for the crash report and the profile output; the guide documents each.
- **Start here:** docs/gates/G3.md rows 12g, 12h; PRODUCTION.md §5.

### D09 · Drics by Example
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** none · **Approval:** no · **Issue:** none yet
- **Why:** PRODUCTION §9 lists it in the 1.0 documentation; G3 row 13 notes it is missing.
- **What:** short, runnable pages, one per topic (values, enums, effects, errors, contracts, each `std` module, packages, web), tested like the book.
- **Done when:** a checker script runs every example; the website publishes it.
- **Start here:** docs/book/check_book.py, docs/api/.

### D10 · Docs published from the tagged release (row 13)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** Q16 · **Approval:** no · **Issue:** none yet
- **Why:** G3 row 13 is "met once rebuilt from the tagged beta"; the website must show what a release contains.
- **What:** build the website from the tag, with a version selector or a "development" banner on `main`.
- **Done when:** the site shows the release's docs; book, reference, API and migration checks pass on the tag.
- **Start here:** the website's `tools/build.drc`, docs/gates/G3.md row 13.

---

## P · Performance

### P01 · `std.hashmap` (RFC 0013 stage 2)
- **Status:** review · **Release:** 0.9.27 · **Size:** M · **Depends on:** Q02 (merges after the preview starts) · **Approval:** given (December 25) · **Issue:** none yet
- **Why:** native `map` is about 2.35× Go (an ordered B-tree against a hash table); M4.
- **What:** merge the `hashmap` branch with its CHANGELOG lines (module, `hashmap.from_map`, the `Eq` rule, the native random seed, the fuzzer's hash maps) and the docs it touches (guide, Reference 7.20, API pages, llms.txt, website).
- **Done when:** on `main` with test count 751 or more; the speed suite's `map` row re-measured in BENCHMARKS.md.
- **Start here:** branch `hashmap`, docs/gates/preview-freeze.md, rfcs/0013-faster-maps.md.

### P02 · RFC 0014 accepted
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** Q02 · **Approval:** yes (RFC acceptance; stage 4 is security-relevant) · **Issue:** none yet
- **Why:** M5: the VM is 1.06× CPython's time; target ≤ 0.5× (RANK-1 G8). Work starts after the freeze.
- **What:** answer the RFC's open questions (the profiler route: Hardik's `perf_event_paranoid` or the VM's own sampling) and ask for acceptance.
- **Done when:** APPROVALS.md records it.
- **Start here:** rfcs/0014-faster-interpreter.md.

### P03 · VM superinstructions (RFC 0014 stage 2)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** P02, C12 · **Approval:** no · **Issue:** none yet
- **Why:** M5; chosen from the instruction counts of stage 1 (C12, starter issue #14).
- **What:** fuse the most frequent pairs the profile shows.
- **Done when:** the suite's VM geomean improves by at least 5% (or the stage is dropped, as the RFC says); full suite, tree-vs-VM fuzz and DricsBench 200/200 pass.
- **Start here:** rfcs/0014-faster-interpreter.md, src/interp/vm.rs.

### P04 · Calls without a new `run` frame (RFC 0014 stage 3)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** P03 · **Approval:** no · **Issue:** none yet
- **Why:** M5; `fib` and `closures` are call-bound.
- **What:** one dispatch loop with an explicit frame stack and a register window.
- **Done when:** ≥ 5% geomean gain; same checks as P03; traces unchanged (tests/traces.rs).
- **Start here:** rfcs/0014-faster-interpreter.md stage 3.

### P05 · Checks paid once (RFC 0014 stage 4)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** P04 · **Approval:** yes (security: F-07) · **Issue:** none yet
- **Why:** M5; run-time argument checks the static types already guarantee.
- **What:** drop them for checked direct calls only; effect checks at function-value boundaries stay.
- **Done when:** ≥ 5% gain; a note in proofs/FINDINGS.md on why F-07 still holds; same checks as P03.
- **Start here:** rfcs/0014-faster-interpreter.md stage 4, proofs/FINDINGS.md (F-07).

### P06 · 16-byte values, and M5 measured (RFC 0014 stage 5)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** P05 · **Approval:** no · **Issue:** none yet
- **Why:** M5 target ≤ 0.5× CPython; done only if stages 1–4 leave it unmet.
- **What:** shrink `Value` from 32 to 16 bytes; then measure M5 on a quiet machine.
- **Done when:** BENCHMARKS.md and RANK-1's scorecard show M5 from a quiet-machine run, at or under 0.5×, or the gap explained.
- **Start here:** rfcs/0014-faster-interpreter.md stage 5.

### P07 · Native calls: `fib` and `parser` against Rust (G9)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** Q01 · **Approval:** no · **Issue:** none yet
- **Why:** M4: native is 1.77× Rust; `fib` (1.88× Go) and `parser` (1.78× Go) are the slowest rows.
- **What:** profile the generated C for each; fix one cause per pull request (call overhead, overflow checks, reference counts in hot loops).
- **Done when:** each program's ratio drops on a quiet-machine run, recorded in BENCHMARKS.md; native-against-VM fuzz clean.
- **Start here:** bench/perf/progs/, docs/BENCHMARKS.md.

### P08 · Native: the rest of the suite against Rust, and M4 measured (G9)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** P07, P01 · **Approval:** no · **Issue:** none yet
- **Why:** M4 targets ≤ 1.0× Go and ≤ 1.3× Rust for 1.0.
- **What:** the same loop for `spectral`, `map` (after P01) and any row over 1.3× Rust.
- **Done when:** a quiet-machine geomean at the targets, or each remaining gap written down with its cause.
- **Start here:** docs/BENCHMARKS.md, RANK-1.md G9.

### P09 · Sizes and speed per release, with no regression (M6)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** W01 · **Approval:** yes (CI) · **Issue:** none yet
- **Why:** M6: binary and Wasm sizes "published per release, no regression".
- **What:** a CI job records native and WASI sizes of a fixed program set and fails when one grows more than an agreed limit without a CHANGELOG note.
- **Done when:** the job runs on every change; BENCHMARKS.md has a size table per release.
- **Start here:** RANK-1.md M6.

### P10 · Comparable to Swift re-checked on the 20-program suite (row 6)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** Q01 · **Approval:** no · **Issue:** none yet
- **Why:** §14 "Performance comparable to Go and Swift"; row 6 was measured on the 10-program set; the suite now has 20.
- **What:** run the 20 programs against Go and Swift on a quiet machine.
- **Done when:** G3 row 6 quotes the 20-program geomeans within 1.5× of each.
- **Start here:** bench/perf/SWIFT.md, bench/perf/GO.md.

---

## S · Security

### S01 · Security fixes G1–G4 and the review's open items approved
- **Status:** review · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** yes (security) · **Issue:** none yet
- **Why:** G3 row 8: the internal review's fixes G1–G4 are built but Pending.
- **What:** part of Q08: a one-page summary per fix for Hardik.
- **Done when:** APPROVALS.md records each; REVIEW-0.9.24.md marks them approved.
- **Start here:** docs/security/REVIEW-0.9.24.md.

### S02 · SECURITY.md and private reporting in place (row 10)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** yes (security; Hardik's address) · **Issue:** none yet
- **Why:** §14 "SECURITY.md, private vulnerability reporting and a tested advisory process in place".
- **What:** agents: mark approved items in SECURITY.md and ADVISORY-PROCESS.md as approved. Hardik: the `security@` address and GitHub private reporting turned on.
- **Done when:** no "Proposed" left on approved items; a test report through private reporting reaches Hardik; G3 row 10 "met" except 18b.
- **Start here:** SECURITY.md, docs/security/ADVISORY-PROCESS.md.

### S03 · Whole-run limits for sandboxed runs (RFC 0007 `--limits`)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** none · **Approval:** yes (security; new flags) · **Issue:** none yet
- **Why:** running AI-written code with a fixed capability set needs memory and time limits too (G3 "Known limits"; PRODUCTION §8 "Effects as a safety net for agents").
- **What:** `drics run --limits mem=…,time=…,output=…` enforced on the VM and natively.
- **Done when:** tests that each limit stops a program with its code; the MCP server uses them by default.
- **Start here:** rfcs/0007-ai-native-tooling.md.

### S04 · OS sandbox layer for MCP runs on Linux
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** S03 · **Approval:** yes (security; maybe a dependency) · **Issue:** none yet
- **Why:** RFC 0012 stage N+3 and C.2: until Theorem 6 is checked end to end, a granted child process is not confined.
- **What:** Landlock and seccomp (or namespaces) around `drics mcp` runs and `proc.run` children.
- **Done when:** the hostile-input suite of RFC 0012 stage N+2 passes with a child that tries to escape.
- **Start here:** rfcs/0012-packages-and-editor-tooling.md B.2 and C.2.

### S05 · Security review of the web stack
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** B08, W04, B11 · **Approval:** yes (security) · **Issue:** none yet
- **Why:** full-stack.md Section 4 (XSS, CSRF, SQL injection, secrets, server actions); PRODUCTION §6.
- **What:** a review like REVIEW-0.9.24 of `std.http`, `std.html`, SQLite, `std.auth`, `std.form` and `Secret`; each finding becomes a task in X.
- **Done when:** `docs/security/REVIEW-web.md` exists; every finding is fixed or a task.
- **Start here:** docs/security/REVIEW-0.9.24.md (the format).

### S06 · 24-hour fuzzing of every new parser
- **Status:** todo · **Release:** — · **Size:** S per parser · **Depends on:** W02, B05, B22, D03 · **Approval:** no · **Issue:** none yet
- **Why:** PRODUCTION §4 and the 0.9.24 campaign: every input parser is fuzzed before 1.0.
- **What:** add targets for the HTML sanitizer, the SQLite and PostgreSQL boundaries, forms, the registry index and `.drcpkg`; run each 24 h.
- **Done when:** bench/timers/PARSER_FUZZ.md lists each target with 24 h and 0 crashes.
- **Start here:** bench/timers/PARSER_FUZZ.md.

### S07 · External security audit at no cost (row 8)
- **Status:** todo · **Release:** — · **Size:** L · **Depends on:** S05, D04 · **Approval:** yes · **Issue:** none yet
- **Why:** §14 "External audit done, at no cost to the project, and its findings fixed". No paid items (Hardik, December 26, 2026); a commercial audit averages about $70,000–75,000 (OSTIF's published figures), so it must be funded from outside or done by volunteers.
- **What:** agents prepare a scope (runtime, sandbox, `drics mcp`, Net and Proc, std parsers, the registry, the web stack) and the threat model; Hardik applies to the programs that fund audits of open-source projects at no cost to them (OSTIF, OpenSSF Alpha-Omega, the Sovereign Tech Agency) and asks volunteer reviewers; meanwhile OSS-Fuzz (free) runs the fuzz targets.
- **Done when:** an independent audit report exists and every finding is fixed (tasks in X); G3 row 8 "met".
- **Start here:** docs/gates/G3.md row 8, docs/security/REVIEW-0.9.24.md.

### S08 · Name protection without paid filing, and the CRA (rows 18a, 18b)
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** none · **Approval:** yes · **Issue:** none yet
- **Why:** §14 Organization row. No paid trademark filing before 1.0 (Hardik, December 26, 2026); filing would cost about ₹4,500 a class in India (small enterprise, online) or $350 a class at the USPTO.
- **What:** repeat the free searches (WIPO, India, USPTO, EUIPO; classes 9 and 42) and record them in TRADEMARK_SEARCH.md; write and publish a name and logo policy; collect, from free sources, whether the CRA applies to a free open-source language and what SECURITY.md should say.
- **Done when:** G3 rows 18a and 18b "met" as reworded; the policy is on the website.
- **Start here:** docs/TRADEMARK_SEARCH.md, PRODUCTION.md §6.5.

### S09 · Handover plan for keys and accounts filled in (row 18c)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** yes (Hardik only) · **Issue:** none yet
- **Why:** §14 "a written handover plan for keys and accounts".
- **What:** Hardik fills in HANDOVER.md's template outside the repository (password manager, offline copy, successors, offsite backup). Agents never see the filled copy.
- **Done when:** Hardik says it is done; G3 row 18c "met".
- **Start here:** docs/HANDOVER.md.

---

## M · Mobile and desktop

### M01 · RFC 0003 Part C (mobile and desktop): stage design finished
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** W07 · **Approval:** yes (RFC) · **Issue:** none yet
- **Why:** PLAN Phase 5 is 1.0 now; Part C is a page of B5. The rest of this track is refined from it.
- **What:** write Part C: native libraries via the C path and zig (iOS, Android, desktop), the generated Swift and Kotlin bindings, the patch-operation protocol between `ui` and the host shells, desktop's shell choice, and the store rules (no JIT on iOS).
- **Done when:** APPROVALS.md records Part C accepted; this track's tasks are updated from it.
- **Start here:** rfcs/0003-web-and-ui.md B5, PLAN.md 4.7.

### M02 · Native libraries for Android and iOS
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** M01, B23 · **Approval:** yes (new targets) · **Issue:** none yet
- **Why:** PRODUCTION §1 "iOS and Android libraries".
- **What:** `drics build --lib --target android-arm64|ios-arm64` produces a static or shared library with a C header (from `#[export(c)]`).
- **Done when:** an Android emulator test (free, in CI) calls an exported function; the iOS library links in a test on a Mac (blocked by Q14 until then).
- **Start here:** RFC 0005 §3, the `wasm` branch (zig cross-compiling).

### M03 · Kotlin bindings
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** M02 · **Approval:** yes (new command) · **Issue:** none yet
- **Why:** PLAN 4.7 and PRODUCTION §9: share business logic with existing Android apps first.
- **What:** `drics bind kotlin` generates JNI glue and Kotlin types for `Data` records and exported functions.
- **Done when:** an Android sample app's unit test calls Crew's validation logic through the bindings.
- **Start here:** PLAN.md 4.7.

### M04 · Swift bindings
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** M02, Q14 · **Approval:** yes (new command) · **Issue:** none yet
- **Why:** as M03, for iOS and macOS.
- **What:** `drics bind swift` generates a Swift package over the C header.
- **Done when:** `swift test` in the sample package calls the exported logic.
- **Start here:** PLAN.md 4.7.

### M05 · Compose host shell for `ui`
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** M03, W12 · **Approval:** no · **Issue:** none yet
- **Why:** RFC 0003 B5: native widgets driven by Drics's pure `update` and `view`.
- **What:** a generated Jetpack Compose shell that applies the runtime's patch operations.
- **Done when:** the todo app runs on an Android emulator in CI with a UI test.
- **Start here:** rfcs/0003-web-and-ui.md B5.

### M06 · SwiftUI host shell for `ui`
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** M04, W12 · **Approval:** no · **Issue:** none yet
- **Why:** as M05, for iOS.
- **What:** a generated SwiftUI shell applying the same patch operations.
- **Done when:** the todo app runs in the iOS simulator with a UI test.
- **Start here:** rfcs/0003-web-and-ui.md B5.

### M07 · Desktop apps
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** M01, W12 · **Approval:** yes (shell choice) · **Issue:** none yet
- **Why:** PLAN 1.0 scope: "mobile and desktop apps"; PLAN 4.8 "then `view` on mobile and desktop".
- **What:** the shell M01 chooses (for example a webview with the Wasm `ui`, or a native toolkit) on Linux and Windows, then macOS.
- **Done when:** the todo app runs on Linux and Windows desktops with a UI test in CI.
- **Start here:** M01's design.

### M08 · Crew v3 on Android and iOS (Phase 5 exit)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** M05, M06, W16 · **Approval:** yes · **Issue:** none yet
- **Why:** PLAN Phase 5 exit, reworded December 26, 2026 (no paid items): an app sharing its logic with the web version, installable on Android and running on iOS, with no paid store accounts (Apple charges $99 a year, Google $25 once).
- **What:** Crew's model, update and `#[server]` stubs shared with the web version, in both shells; an Android APK on the GitHub release and in F-Droid (free); iOS in the simulator and on a device signed with a free personal team.
- **Done when:** the app passes UI tests on both platforms; the APK installs from the release page; the iOS build runs in the simulator in CI.
- **Start here:** full-stack.md Section 9 ("Version 3").

### M09 · DricsBench mobile tier
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** M05 · **Approval:** no · **Issue:** none yet
- **Why:** RANK-1: every new target adds tasks, so M1 and M2 measure Drics where it is used.
- **What:** 10–20 tasks (a `ui` screen, an update function, a binding call), with references and Kotlin/Swift baselines.
- **Done when:** references pass; one model run recorded.
- **Start here:** bench/tasks/.

---

## L · AI and machine learning

### L01 · RFC 0006: stage design finished for 1.0
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** none · **Approval:** yes (RFC) · **Issue:** none yet
- **Why:** RFC 0006's version staging was moved to 1.0 on December 26, 2026 (Hardik's request), but what each stage contains is still a draft. The rest of this track is refined from it.
- **What:** restage the RFC for 1.0 (what is in: Python interop both ways, shape-checked tensors, serving a trained model without Python, AD, one GPU path); answer its open questions and conflicts.
- **Done when:** APPROVALS.md records the restaged RFC accepted; this track's tasks are updated from it.
- **Start here:** rfcs/0006-python-interop-and-tensors.md ("Implementation plan", "Conflicts").

### L02 · Shape-checked `Tensor` in the checker, CPU tensor in the interpreter
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** L01 · **Approval:** yes (typing rules; E400–E439; behind `--unstable tensors`) · **Issue:** none yet
- **Why:** PLAN 4.8: shape errors become compile errors; RFC 0006 step 1.
- **What:** `Tensor<D, S>` with shapes as types; matmul, elementwise, reductions, reshape on the CPU.
- **Done when:** tests for each shape error code; the RFC's examples run.
- **Start here:** rfcs/0006-python-interop-and-tensors.md §3.

### L03 · DricsBench AI/ML tier
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** L02 · **Approval:** no · **Issue:** none yet
- **Why:** RFC 0006 says to test tensors with DricsBench before building anything else.
- **What:** 15–20 tasks (shapes, a small MLP forward pass, data loading), with NumPy baselines.
- **Done when:** references pass; one model run recorded with first-try rate and cost.
- **Start here:** rfcs/0006 Checklist (AI).

### L04 · Calling Python: the `Python` effect and `drics py bind`
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** B23, L01 · **Approval:** yes (new effect; security) · **Issue:** none yet
- **Why:** PLAN 4.8: Python interop first; PRODUCTION §1.
- **What:** the embedded provider on the C FFI; typed bindings generated by `drics py bind`; values at the boundary.
- **Done when:** a test calls NumPy from Drics and gets the same numbers; a program without the grant is refused.
- **Start here:** rfcs/0006 §1.

### L05 · Exporting Drics to Python: `#[python]`
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** L04 · **Approval:** yes (public syntax) · **Issue:** none yet
- **Why:** PLAN 4.8 "export Drics functions to Python".
- **What:** a Python extension module from `#[python]` functions.
- **Done when:** `pytest` imports the module and calls a Drics function in CI.
- **Start here:** rfcs/0006 §2.

### L06 · Reproducible randomness and the isolated Python provider
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** L04 · **Approval:** yes (security; effect labels) · **Issue:** none yet
- **Why:** RFC 0006 §6 and step 3: effects keep model code reproducible; Python runs out of process on Linux.
- **What:** `Key` and `Random.fixed`, the effect journal for Python calls, and the isolated provider.
- **Done when:** the same seed gives the same training run twice in a test; the isolated provider passes the same tests as the embedded one.
- **Start here:** rfcs/0006 §§1, 6.

### L07 · Serve a PyTorch-trained model from a Drics binary with no Python (Phase 6 exit 1)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** L02, B23 · **Approval:** yes (dependency on ONNX Runtime or AOTInductor output) · **Issue:** none yet
- **Why:** PLAN Phase 6 exit and 4.8: "production inference ships without a Python runtime".
- **What:** path B of RFC 0006 §7: load an exported model through the C FFI and serve it from a `std.http` route.
- **Done when:** a test serves a small exported model and matches PyTorch's outputs within tolerance, in a container with no Python.
- **Start here:** rfcs/0006 §7.

### L08 · Automatic differentiation and one GPU path (Phase 6 exit 2)
- **Status:** todo · **Release:** next 0.9.x · **Size:** XL (split after L01) · **Depends on:** L02, L01 · **Approval:** yes (typing; new built-ins) · **Issue:** none yet
- **Why:** PLAN Phase 6 exit: "a small model trained in Drics on a GPU".
- **What:** `grad` on the Drics IR; `accelerate` for pure functions through the GPU path L01 chooses.
- **Done when:** gradients match finite differences in tests; a small model trains on a GPU (or, without one on the free runners, on a documented machine run).
- **Start here:** rfcs/0006 §§4–5.

### L09 · Calling model APIs with a narrow grant and a token budget
- **Status:** todo · **Release:** next 0.9.x · **Size:** S · **Depends on:** D02, W06 · **Approval:** no · **Issue:** none yet
- **Why:** PLAN 4.8 (AI agents and tool use) and Crew v3's "summarize this project" feature; the few-tokens goal.
- **What:** an example and API page: a model call through `std.http` with a `Net` grant limited to one host and a token budget, plus running AI-written code with no `Net` and no `File`.
- **Done when:** a test (against a local fake server) shows the call works and a call to another host is refused.
- **Start here:** full-stack.md Section 9 ("Version 3").

---

## I · IoT and embedded

### I01 · RFC 0004: stage design finished for 1.0
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** none · **Approval:** yes (RFC) · **Issue:** none yet
- **Why:** PLAN Phase 7 is 1.0 now; the RFC predates the C backend. The rest of this track is refined from it.
- **What:** restage the RFC: the C/zig path to Cortex-M and RISC-V, which board, the `core`/`alloc`/`std` split, MQTT and BLE scope, and what of WCET analysis is in 1.0.
- **Done when:** APPROVALS.md records it accepted; this track updated from it.
- **Start here:** rfcs/0004-embedded-and-realtime.md.

### I02 · `Alloc` and `#[no_alloc]` (RFC 0004 step 1)
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** I01 · **Approval:** yes (internal effect; E300) · **Issue:** none yet
- **Why:** PLAN 4.8: functions that must not allocate are checked like effects.
- **What:** infer `Alloc` for list and map literals, `push`, `insert`, string `+` and interpolation; `#[no_alloc]` with E300.
- **Done when:** tests in tests/language.rs; reference paragraph; README code entry.
- **Start here:** rfcs/0004 §2.

### I03 · Fixed-width integers, hex and binary literals, bit operators
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** I01 · **Approval:** yes (public syntax; E314, E315) · **Issue:** none yet
- **Why:** PLAN 4.1 (`I8`–`U64`, `F32`) and RFC 0004 step 2: registers and protocols need them.
- **What:** the types, checked narrowing returning `Option`, named wrapping methods, the literals and operators.
- **Done when:** tests per type and code, on the VM and natively; the fuzzer generates them.
- **Start here:** rfcs/0004 §§4, 8; PLAN.md 4.1.

### I04 · Units of measure
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** I03 · **Approval:** yes (typing; E310–E313) · **Issue:** none yet
- **Why:** PLAN 4.8: adding meters to seconds is a compile error, at no run-time cost; robotics needs it (R03).
- **What:** unit-annotated numbers with `Meters`, `Seconds`, `Radians` and derived units.
- **Done when:** tests per code; native code shows no extra instructions in a test.
- **Start here:** rfcs/0004 §9.

### I05 · Library layers: `core`, `alloc`, `std`
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** I02 · **Approval:** yes (library structure) · **Issue:** none yet
- **Why:** PLAN 4.4 (K7): `core` has no allocator, runtime or OS.
- **What:** split the runtime and `std` so a program can build against `core` only.
- **Done when:** a `core`-only program builds with no `malloc` in the linked output (checked in a test).
- **Start here:** PLAN.md 4.4, rfcs/0004 §1.

### I06 · `core` on ARM Cortex-M and RISC-V
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** I05 · **Approval:** yes (new targets) · **Issue:** none yet
- **Why:** PLAN Phase 7: `core` on microcontrollers.
- **What:** cross-compile through C to `thumbv7em` and `riscv32imc`; a board package for one board; `drics flash` and `drics monitor`.
- **Done when:** a program runs under QEMU for both targets in CI and prints over the emulated UART.
- **Start here:** rfcs/0004 §§1, 5, 11.

### I07 · The real-time profile: `#[realtime]` and `Block`
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** I02 · **Approval:** yes (typing; internal effect) · **Issue:** none yet
- **Why:** PLAN 4.8: marked functions cannot allocate, lock or block.
- **What:** `Block` as an internal effect; `#[realtime]` checks no `Alloc` and no `Block`; hardware effects (RFC 0004 §3).
- **Done when:** tests for each refusal with its code and fix.
- **Start here:** rfcs/0004 §§2–3.

### I08 · A 1 kHz control loop with no allocation (Phase 7 exit 1)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** I06, I07, I04 · **Approval:** no · **Issue:** none yet
- **Why:** PLAN Phase 7 exit: "a control loop that meets a 1 kHz deadline on a microcontroller with no allocation".
- **What:** the `firmware` item and a static executor on the chosen board; stack and WCET bounds for the loop (RFC 0004 §6) as far as I01 decides.
- **Done when:** the loop meets 1 kHz on hardware or a cycle-accurate simulator, measured and recorded; `#[no_alloc]` on the loop passes.
- **Start here:** rfcs/0004 §§5–7.

### I09 · MQTT client and compact messages
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** B12, I01 · **Approval:** yes (new `std` module) · **Issue:** none yet
- **Why:** PLAN 4.8 (IoT): sensor protocols (MQTT) and compact messages; a device can be denied `Net` entirely.
- **What:** an MQTT 3.1.1/5 client over `std.tcp` for gateways; a compact binary encoding of `Data` values if I01 keeps it.
- **Done when:** tests against a local free broker (Mosquitto) in CI; fuzz target over the packet parser.
- **Start here:** PLAN.md 4.8 (IoT row).

### I10 · DricsBench IoT tier
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** I07 · **Approval:** no · **Issue:** none yet
- **Why:** RANK-1: every field adds its own tasks.
- **What:** 10–20 tasks (bit fields, a ring buffer with no allocation, a protocol frame parser, units), with C or Rust baselines.
- **Done when:** references pass; one model run recorded.
- **Start here:** bench/tasks/.

---

## R · Robotics

### R01 · RFC 0005 robotics part: stage design finished for 1.0
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** B23 · **Approval:** yes (RFC) · **Issue:** none yet
- **Why:** PLAN Phase 7 is 1.0 now. The rest of this track is refined from it.
- **What:** restage §§5–6 of RFC 0005: which ROS 2 distribution and C API, `drics bind c`, `Sense`/`Actuate`, envelopes, replay, and what micro-ROS work is in 1.0.
- **Done when:** APPROVALS.md records it accepted; this track updated.
- **Start here:** rfcs/0005-ffi-and-robotics.md.

### R02 · `Sense` and `Actuate`, with safety envelopes
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** R01 · **Approval:** yes (new effects; E347, E348) · **Issue:** none yet
- **Why:** RFC 0005 §6.1–6.2: code that moves hardware is visible in its signature, and commands stay inside declared limits.
- **What:** the two effects and actuator envelopes with their codes.
- **Done when:** tests per code; reference paragraphs.
- **Start here:** rfcs/0005 §6.

### R03 · `drics bind c`
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** B23 · **Approval:** yes (new command) · **Issue:** none yet
- **Why:** RFC 0005 §4: bindings for C libraries (SQLite was the RFC's first example; ROS 2's `rcl` next).
- **What:** generate `extern "C"` declarations from a header, with `unsafe` reasons left for a person.
- **Done when:** bindings for a real header compile and pass a test calling the library.
- **Start here:** rfcs/0005 §4.

### R04 · ROS 2 bindings and a ROS 2 node in Drics (Phase 7 exit 2)
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** R03, I04, B15 · **Approval:** yes (new module) · **Issue:** none yet
- **Why:** PLAN Phase 7 exit: "a ROS 2 node in Drics".
- **What:** `drics bind ros` with units on message fields; publishers, subscribers and timers over `rcl`.
- **Done when:** in a free ROS 2 container in CI, a Drics node talks to a C++ or Python node both ways.
- **Start here:** rfcs/0005 §5.

### R05 · Record, replay and fault injection; `#[deterministic]`
- **Status:** todo · **Release:** next 0.9.x · **Size:** M · **Depends on:** R02, B16 · **Approval:** yes (E349) · **Issue:** none yet
- **Why:** RFC 0005 §§6.3–6.4: deterministic tests by providing effects; flight recording.
- **What:** `Record`, `Replay`, `Faults`; `#[deterministic]` with E349.
- **Done when:** a recorded run replays bit for bit in a test; an injected sensor fault is handled.
- **Start here:** rfcs/0005 §6.3–6.4.

### R06 · micro-ROS and the `ros2_control` shim
- **Status:** todo · **Release:** next 0.9.x · **Size:** L · **Depends on:** R04, I06 · **Approval:** no · **Issue:** none yet
- **Why:** RFC 0005 step 4: robotics code on the microcontroller and in the standard controller framework.
- **What:** a micro-ROS client on the I06 board (or QEMU) and a `ros2_control` hardware interface written in Drics.
- **Done when:** both run in CI against a ROS 2 container.
- **Start here:** rfcs/0005 "Implementation plan".

### R07 · DricsBench robotics tier
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** R02 · **Approval:** no · **Issue:** none yet
- **Why:** RANK-1: every field adds its own tasks.
- **What:** 10–20 tasks (a PID step with units, an envelope, a sensor filter), with Python or C++ baselines.
- **Done when:** references pass; one model run recorded.
- **Start here:** bench/tasks/.

---

## C · Community and starter tasks

C01–C15 are the starter issues posted on December 25 (docs/community/starter-issues.md holds their
full text). They are in the order docs/community/README.md recommends, from trying Drics to changing
it. None touches the trusted base; where a proposal would, the maintainer decides.

### C01 · Speed: a Drics program much slower than its Python twin
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #13
- **Why:** this is how the quadratic `s[i]` was found (M4, M5).
- **What:** write the same small program in Drics and Python; time `drics run` and `drics build`; report a large gap.
- **Done when:** the issue has both programs, the times and the machine.
- **Start here:** docs/community/starter-issues.md.

### C02 · Diagnostics: an error message that confused you
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no (the final text is Hardik's) · **Issue:** #7
- **Why:** "the compiler teaches" (PLAN Section 3).
- **What:** an issue with the program, the message, what you expected, and a proposed text.
- **Done when:** the issue has all four.
- **Start here:** README diagnostics table.

### C03 · `drics fmt`: a surprising format
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #8
- **Why:** the formatter has no options, so its output must look right (row 12a).
- **What:** reduce a surprising case to the smallest input; a fix with a test is a bonus.
- **Done when:** the issue has a reduced example.
- **Start here:** tests/fmt.rs.

### C04 · Native builds: a program `drics build` refuses
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #9
- **Why:** feeds B12 and track X.
- **What:** reduce it and report both outputs.
- **Done when:** the issue has a reduced example and both outputs.
- **Start here:** README `E651`.

### C05 · Docs: read a book chapter as someone new to effects
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #5
- **Why:** effects are the idea most readers have not met (chapters 6 and 7).
- **What:** fix what stopped you.
- **Done when:** `python3 docs/book/check_book.py` passes.
- **Start here:** docs/book/.

### C06 · Docs: a worked example for `std.cli` and `std.proc`
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #4
- **Why:** the API pages list functions but show little of a whole program.
- **What:** a doc-comment example in `src/std/` for each.
- **Done when:** `python3 docs/api/check_api.py` passes and the examples run.
- **Start here:** docs/api/std.cli.md, docs/api/std.proc.md.

### C07 · Reference: an example for a paragraph that has only text
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #15
- **Why:** row 1: every stable feature, zero untested paragraphs.
- **What:** add an example in the existing format.
- **Done when:** `python3 docs/reference/check_reference.py` passes with it counted.
- **Start here:** docs/reference/.

### C08 · Examples: a small, real program
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #10
- **Why:** real programs find friction (PLAN "The next four weeks", item 5).
- **What:** a CLI tool, a log filter or a static-site step in `drics-lang/examples`, with `drics.toml`, tests and a README.
- **Done when:** `drics test` passes in its folder.
- **Start here:** the `drics-lang/examples` repository.

### C09 · Editors: a TextMate grammar
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #6
- **Why:** there is a language server but no highlighting; D07 bundles it.
- **What:** `.tmLanguage.json` in a new `editors/` folder: keywords, interpolated strings, comments, numbers, types, effects.
- **Done when:** every file in `examples/` highlights correctly in VS Code.
- **Start here:** examples/.

### C10 · Speed suite: a program for an area it does not cover
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #2
- **Why:** M4 is measured on this suite.
- **What:** a JSON-like parser, anagram groups or a matrix multiply in all six languages, added to `PROGRAMS`.
- **Done when:** `python3 bench/perf/run_perf.py` runs it everywhere with matching output.
- **Start here:** bench/perf/run_perf.py.

### C11 · Tests: a feature the fuzzer does not generate
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #16
- **Why:** M7 and row 5b: the differential fuzzer only checks what it generates.
- **What:** add a feature (for example `Set` operations) to the generator; run 2,000 seeds.
- **Done when:** `DRICS_FUZZ_SEEDS=2000 cargo test --release --test vm_fuzz` passes with it.
- **Start here:** tests/vm_fuzz.rs.

### C12 · Interpreter: count instructions by kind (RFC 0014 stage 1)
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #14
- **Why:** every later VM stage (P03–P06) is chosen from this profile.
- **What:** an opt-in counter per instruction kind and per function, printed at exit when an environment variable is set, free when it is not.
- **Done when:** counts print for `bench/perf/progs/fib.drc`; suite times unchanged with it off.
- **Start here:** src/interp/vm.rs, rfcs/0014-faster-interpreter.md.

### C13 · Windows: run the test suite and report
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #11
- **Why:** feeds Q13.
- **What:** `cargo test` and `cargo run -- test examples/shop.drc` on your machine; report failures with the Windows and C compiler versions.
- **Done when:** the issue lists failures or says all passed.
- **Start here:** CONTRIBUTING.md.

### C14 · macOS: run the test suite and report
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** #12
- **Why:** feeds Q14; `tests/native_regress.rs` matters most.
- **What:** as C13, on Apple silicon or Intel.
- **Done when:** the issue lists failures or says all passed.
- **Start here:** CONTRIBUTING.md.

### C15 · DricsBench: port the tasks to Java (or Kotlin)
- **Status:** todo · **Release:** — · **Size:** M · **Depends on:** none · **Approval:** no · **Issue:** #3
- **Why:** M1 compares more languages people would otherwise use.
- **What:** port the references of tasks 001–055 with a runner in `bench/xlang/`.
- **Done when:** every ported reference passes its task's tests.
- **Start here:** bench/xlang/, bench/tasks/.

### C16 · Private preview
- **Status:** todo · **Release:** 0.9.26 · **Size:** S · **Depends on:** Q03 · **Approval:** yes (only on Hardik's go, in his words) · **Issue:** none yet
- **Why:** RANK-1 G11, M9; the community plan's Phase 1, about January 4–5.
- **What:** final invitation text, install steps and known gaps (map speed, the VM against CPython); Hardik invites 5–10 people.
- **Done when:** APPROVALS.md records the go; invitations sent; the first preview issue is triaged.
- **Start here:** docs/community/preview.md, docs/community/welcome.md.

### C17 · Mirror this file as GitHub issues
- **Status:** blocked (GitHub hides issues from the maintainer's account until the flag is lifted) · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** none yet
- **Why:** contributors look for issues; this file stays the source of truth.
- **What:** one issue per `todo` task with its ID in the title, its text as the body, and the number written back into the **Issue** field; put them on the Roadmap to 1.0 board; reconcile Roadmap 01–13 (#17–#29) with the task IDs here.
- **Done when:** every open task has an issue number; the board matches this file.
- **Start here:** the Roadmap to 1.0 board, docs/community/README.md.

### C18 · Monthly release notes and a public roadmap page
- **Status:** todo · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** none yet
- **Why:** PRODUCTION §9: a monthly release blog and a public roadmap.
- **What:** a "News" page on the website written from CHANGELOG.md each month, and a roadmap page generated from this file's status table.
- **Done when:** both pages are live and rebuilt with the site.
- **Start here:** the website's `tools/build.drc`, CHANGELOG.md.

### C19 · GitHub wiki
- **Status:** blocked (needs Hardik's approval of the wiki plan) · **Release:** — · **Size:** S · **Depends on:** none · **Approval:** yes · **Issue:** none yet
- **Why:** docs/community/wiki-plan.md (not started).
- **What:** what the plan says, once approved.
- **Done when:** the wiki exists as the plan describes.
- **Start here:** docs/community/wiki-plan.md.

### C20 · Open to everyone (community Phase 2)
- **Status:** todo · **Release:** 0.9.x · **Size:** S · **Depends on:** Q07, Q12, C16 · **Approval:** yes (Hardik's word) · **Issue:** none yet
- **Why:** M9; the community plan: after the 30-day checker differential and the backend part of G3.
- **What:** announcement posts drafted; the site registered with search engines; office hours for early users.
- **Done when:** Hardik has said go and the posts are up.
- **Start here:** docs/community/README.md (Phases).

### C21 · Three pilot users (row 15, G4)
- **Status:** todo · **Release:** — · **Size:** L (months) · **Depends on:** C20, W06 · **Approval:** yes (Hardik finds them) · **Issue:** none yet
- **Why:** §14 "Three pilot services in production for 3 months"; PLAN Phase 3 exit; M9.
- **What:** Hardik finds three pilots; agents support them (office hours, fixes as tasks in X).
- **Done when:** three services have run in production for 3 months with no P0 bug open.
- **Start here:** PRODUCTION.md §1 ("Users at launch").

### C22 · Ten outside contributors (M9)
- **Status:** todo · **Release:** — · **Size:** L · **Depends on:** C20 · **Approval:** no · **Issue:** none yet
- **Why:** RANK-1 M9's 1.0 target; PRODUCTION §13 (one maintainer is a risk).
- **What:** keep 15–20 starter tasks open at all times (new ones written in this track), review within a week.
- **Done when:** ten people outside the project have a merged pull request.
- **Start here:** docs/community/starter-issues.md.

---

## X · Bugs

Every bug found while working is a task here, with the next free ID, in the pull request that finds it.

### X01 · Fuzz generator: `Str` doubled in a loop runs out of memory
- **Status:** done · **Release:** 0.9.26 · **Size:** S · **Depends on:** none · **Approval:** no (a test-generator fix) · **Issue:** none yet
- **Why:** seeds 1030861267 and 1032333532 fed a loop's `Str` back into itself (`v = v + v`), doubling it to gigabytes; OOM kills on December 26 (M7).
- **What:** the generator no longer feeds a loop's value back into itself; language and engines unchanged.
- **Done when:** done: the batches that died pass under the clock's 500 MB limit (CHANGELOG.md, Unreleased, Fixes).
- **Start here:** tests/vm_fuzz.rs.

### X02 · Fuzz generator: `push` inside a `for` over the same list
- **Status:** done · **Release:** 0.9.26 · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** none yet
- **Why:** seed 1021726969 pushed into the list it was iterating, doubling it each round (M7).
- **What:** as X01, for lists.
- **Done when:** done: the batch passes under 500 MB (CHANGELOG.md, Unreleased, Fixes).
- **Start here:** tests/vm_fuzz.rs.

### X03 · Seed 1000074103 takes over 700 MiB
- **Status:** done (0d8f0d5; 31 MB, 0.11 s with the fixed generator) · **Release:** next 0.9.x · **Size:** S · **Depends on:** none · **Approval:** no · **Issue:** none yet
- **Why:** RUNNING.md (December 23) records this seed alone over 700 MiB; RANK-1 G4 names it; it is not listed among the seeds X01 and X02 fixed.
- **What:** run the seed with the fixed generator under a larger limit; if it still grows, find whether the generator or an engine is at fault and fix it with a regression test.
- **Done when:** the seed runs under 500 MB, with a test, or the cause is recorded here.
- **Start here:** bench/timers/RUNNING.md, tests/vm_fuzz.rs.

### X04 · `a_background_process_that_closed_its_output_ends_with_the_call` failed once under load
- **Status:** review (branch `x04-proc-kill`, needs Hardik's approval: security code) · **Release:** next 0.9.x · **Size:** S · **Depends on:** none · **Approval:** yes (`std.proc`'s group kill is security code) · **Issue:** none yet
- **Why:** found while doing D01 (December 26, 2026): it failed once in a full `cargo test` with the machine at load 12 (DricsBench running), then passed 5 of 5 times alone and in its file. A test that fails sometimes hides real failures.
- **What:** find whether the 5-second wait for the background `sleep` to die is too short under load, or whether `std.proc`'s group kill can race with the child's `&`; fix the cause, not the wait, if it is a race.
- **Done when:** the test passes 200 times in a row under `stress`-like load (for example while `cargo build` runs), or the cause is recorded here.
- **Start here:** tests/proc.rs (`a_background_process_that_closed_its_output_ends_with_the_call`), src/std/proc.drc and the run-time's process code.
- **Found (Dec 26):** not reproduced: 0 failures in 200 runs of the test one after another with 10 busy CPU loops, and 0 in 60 runs of the whole proc test file. The likely cause is in `kill_group` (src/stdproc.rs): it starts `/bin/kill` to kill the group and ignored a failure to start it; the machine was short of memory that day (171 out-of-memory lines in the kernel log), and a failed start leaves the background process running. Fix on the branch: try starting `kill` up to six times (5 to 160 ms apart). A stronger fix, calling `kill(2)` directly, needs unsafe code: for Hardik to decide.

---

## Coverage: every 1.0 requirement and its tasks

Sources: PLAN.md "The 1.0 scope" and Section 6 (phase exits); PRODUCTION.md §1, §8, §9 and §14;
gates/G3.md (rows not yet met).

| Requirement | Source | Tasks |
|---|---|---|
| Backend services: HTTP, typed routes, validation | PLAN scope; PROD §1 | B01, B03, B04, B09, B14, B19 |
| SQL: SQLite and PostgreSQL | PROD §1, §9 | B05, B06, B22 |
| Auth, sessions, secrets | full-stack FS-P8, FS-P9 | B07, B08 |
| Logging, metrics | PROD §1, §9 | B20, B21 |
| Lightweight tasks, structured concurrency, channels | PROD §1 | B15, B16, B18, B17 |
| C FFI behind `Unsafe` | PROD §1 | B23, R03 |
| Native binaries for every `std` module | PLAN 4.7; G3 known limits | B12 |
| Deployment as one artifact | full-stack FS-P14 | B11, W03 |
| Phase 3 exit: REST API with a database at a pilot | PLAN §6 | W05, W06, C21 |
| Command-line tools | PLAN scope | done today; B12 (native std), Q13 (platforms) |
| Web frontend: Wasm, JS bridge, `view`/`ui`, `#[server]` | PLAN scope; PROD §1 | W01, W02, W07–W14 |
| Phase 4 exit: full-stack app sharing types | PLAN §6 | W16 |
| Edge: WASI components | PLAN 4.7 | W01, B24 |
| Mobile and desktop: libraries, Swift and Kotlin bindings, `view` | PLAN scope; PROD §1, §9 | M01–M07 |
| Phase 5 exit: an app in both stores | PLAN §6 | M08 |
| TypeScript and OpenAPI clients | PROD §9 | B13 |
| AI and ML: Python interop, shape-checked tensors | PLAN scope; PROD §1, §9 | L01, L02, L04, L05, L06 |
| Phase 6 exit: model served without Python; trained on a GPU | PLAN §6 | L07, L08 |
| AI agents and tool use | PLAN 4.8 | L09, D02, S03, S04 |
| IoT and embedded: `core`, real-time profile, units | PLAN scope; PROD §1 | I01–I07, I09 |
| Phase 7 exit: 1 kHz loop; ROS 2 node | PLAN §6 | I08, R04 |
| Robotics: ROS 2, `Sense`/`Actuate`, replay | PROD §1; RFC 0005 | R01–R06 |
| Few tokens (DricsBench per field) | PLAN scope; RANK-1 M1–M3 | A01–A11, M09, L03, I10, R07 |
| Platforms: Linux, macOS, Windows; x86-64 and ARM64 | PROD §1, §7 | Q13, Q14, Q06 |
| Reference complete, zero untested paragraphs (row 1) | §14 | Q08, C07 |
| Lean proofs of theorems 1–6 (row 2a) | §14 | Q08, Q10, Q11 |
| Checker differential 30 days (row 2b) | §14 | Q07 |
| Compatibility promise (row 3) | §14 | met; Q13 updates its tier table |
| No open miscompilation or soundness bug (row 4) | §14 | Q09, X track |
| 24 h ICE fuzzing; a week of backend fuzzing (rows 5a, 5b) | §14 | Q05, Q04, C11 |
| Comparable to Go and Swift (row 6) | §14 | P10, P07, P08, P01 |
| 72-hour soak on every tier-1 platform (row 7) | §14 | Q06 |
| External audit and its findings fixed (row 8) | §14 | S07, S05, S01 |
| Reproducible, signed releases, SLSA L3, SBOMs (rows 9a, 9b) | §14 | Q15, Q02 |
| SECURITY.md, private reporting, advisory process (row 10) | §14 | S02 |
| Registry with trusted publishing, manifests, scanning (rows 11a, 11b) | §14 | D02, D03, D04, D05 |
| `drics test` parallel, filterable, coverage, `Db` fakes (rows 12c, 12c2) | §8, §14 | Q08, B10, B09 |
| `drics doc`, `drics lsp`, `drics fix` (rows 12d, 12e, 12f) | §8, §14 | Q08, D01, D07 |
| Debugging and profiling (rows 12g, 12h) | §8, §14 | D08 |
| Playground (row 12i) | §8, §14 | D06 |
| One-file reference under 30 pages, agent skill (row 12k) | §8, §14 | A02, A04, A05 |
| MCP server; sandbox for agents (row 12j) | §8 | met; S03, S04 |
| Book, Reference, error index, API docs, migration guides published; Drics by Example (row 13) | §9, §14 | D09, D10, C05, C06 |
| DricsBench within 10% of Go, 200 tasks, weekly (row 14) | §8, §14 | A01, A03, A08, A09, A11 |
| Three pilots for 3 months (row 15) | §1, §14 | C21 |
| Trademark, CRA review, handover plan (rows 18a–18c) | §14 | S08, S09 |
| Community: forum, monthly notes, office hours, public roadmap | PROD §9 | C18, C20, C17 (Discussions: done) |
| Runtime speed targets (M4, M5) | RANK-1 | P01–P08 |
| Sizes per release (M6) | RANK-1 | P09, W13 |
| Reliable clocks (M7) | RANK-1 | Q03, Q04, X01–X03 |
| No beta until every field is ready; then 1.0 | PLAN scope | Q16 |
