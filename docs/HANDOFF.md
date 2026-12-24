# Handoff: where Drics stands (December 23, 2026, about 23:00 IST)

This file lets a new Claude Code session on the new laptop continue exactly where the old one
stopped. Read it whole, then AGENTS.md, docs/APPROVALS.md, docs/gates/G3.md and docs/PLAN-0.9.md.

## Prompt for the new session

Paste this into Claude Code, opened in `~/Desktop/neodrics-repos/drics`:

> Read docs/HANDOFF.md fully, then AGENTS.md, docs/APPROVALS.md, docs/gates/G3.md and
> docs/MOVE.md. You are the coordinator for Drics: check that steps 1–6 of docs/MOVE.md pass on this
> laptop, report what fails, then continue the plan in HANDOFF.md section "Next work" from the first
> item not done. Validate every release hands-on as product owner before reporting. Follow every
> standing rule in HANDOFF.md.

## Who and what

- **Hardik** is the sole developer and works only with AI agents; his company is Neodrics Technologies. Never plan by team size.
- **Drics** is a programming language: `.drc` files, the `drics` command, Rust, Apache 2.0.
  Earlier names were Clear, Dric and Neodra.
- **The project is at `~/Desktop/neodrics-repos/drics`** (new laptop), in git:
  `git@github.com:drics-lang/drics.git`, branch `main`, public since December 24, 2026 (moved from `neodrics/drics` to the `drics-lang` organization the same day; run `git remote set-url origin git@github.com:drics-lang/drics.git`, or keep the SSH alias with the new path).

## Standing rules (from Hardik; all still apply)

0. **Free and open source only; no spending on development** (Hardik, December 24, 2026: "NO
   AMOUNT WE SPEND FOR DEVELOP THIS", "WE ARE BUILDE OPENSOURCE SO COVER ALL FREE AND OPENSOURCE
   AND FREE AND BUILD"). Drics is built and tested only with free, open-source tools (Rust, Lean,
   z3, GCC/Clang, Go, Python, Node) and free services (GitHub Free, its free standard runners).
   Model calls only through Claude with Hardik's own login (the `claude` CLI on his plan,
   which is how `run_multi2.py` and `run_stdlib.py --model` call models), **never the Claude API**
   or an API key (Hardik, Dec 24: "YOU CAN USE CLAUDE BUT NOT CLAUDE api"). No paid runners, hosting, registries or other paid services. A new
   dependency must be free and under an open-source licence compatible with Apache 2.0. Large
   DricsBench runs use a lot of plan usage: ask Hardik before starting one.
1. **Git and GitHub are in use** since December 24, 2026, set up early at Hardik's request. `neodrics` is a GitHub user
   account, not an organization. Commit or push only when Hardik asks.
2. **Blocking work first**, then independent work in parallel.
3. **Act as product owner:** test every release hands-on before reporting, then continue.
4. **Never put his company name or personal details in web searches or outside requests.**
5. **No beta version until Hardik says so** (Hardik, December 24, 2026: "do not create beta version till i say"). Stay on 0.9.x patches even when G3 looks met; report readiness and wait for his word.
   **Versions:** 0.9.x patches now. The G3 candidate becomes **1.0.0-beta.1**, then -beta.2, and so on.
   **Plain 1.0.0 only when every item of PRODUCTION.md Section 14 is met and Hardik decides.**
6. **The repository is public** (Hardik, December 24, 2026: "make repo public this project is opensource").
   **No release or preview** (tags, binaries, announcements) until 100% ready and tested.
   CI only while it is 100% free: standard GitHub-hosted runners, never larger ones.
   Never commit secrets or personal details: the repository is public.
7. **AGENTS.md rules:**
   - Never touch keys or release settings.
   - Never delete, weaken or skip tests. `tests/.test-count` never goes down.
   - Never reuse codes. No `#[allow]` or `#[ignore]`.
   - The trusted base needs Hardik's approval. That includes no new prelude names: new things go in `std.` modules.
8. **Approvals:** only Hardik's own words count, never an agent's report. Record every approval in
   docs/APPROVALS.md, with the date and his words. A bare "continue" is not an approval.
9. **Agents never install packages or crates.** Hardik installs; give him the exact commands.
   `.cargo/config.toml` points at `vendor/`, so to add a crate, Hardik moves it aside, runs
   `cargo add`, runs `cargo vendor vendor > .cargo/config.toml`, then builds with `--offline`.
10. **Temporary files** go under `target/`, never `/tmp`, and are deleted after use. Watch the disk:
    it filled up once, on December 23.
11. **The language is frozen until 1.0,** except what std needs or Hardik approves.
    Retiring L004 and adding the `\r` escape were approved exceptions.

## State at handoff

**Update, December 24, 2026, about 12:00 IST.** This section below still describes 0.9.18; the
current state is:
- **Version 0.9.25**, all on GitHub (`drics-lang/drics` `main`); CI green on Linux (full checks)
  and Windows (format, lints, build). macOS was removed from CI (Hardik, Dec 24); test a Mac by
  hand with `scripts/setup-macos.sh`.
- **Tests:** 683 (`tests/.test-count`). fmt, clippy, `shop.drc`, the reference (589/589) pass.
- **Fixed today:** the native float fold (seed 1000050644), E107 strict positivity (F-11), the
  `memmem` Windows build, F-19 (a checker bug found by clock (e), approved and fixed).
- **G3 (docs/gates/G3.md, updated for 0.9.25):** rows 3 and 9a met; 12e–12h, 12k met pending
  approval; agent work left: 11a (registry), 14 (Run 11, then more DricsBench tasks).
- **Clocks on the old laptop (frozen 0.9.18):** the soak ends Dec 27 00:01; the week fuzz Dec 31;
  clock (e) is stopped (F-19, fixed), to restart on the candidate with E107 classed as expected.
- **The move:** December 27, after the soak ends. Copy `bench/timers/state`, `bench/timers/logs`
  and `drics-core-check-0.9.18` (bench/timers/bin/SHA256SUMS) to the new laptop; the code is
  already on GitHub. The working copy on the old laptop is `~/Desktop/hkp/drics-git`.


- **Version 0.9.18** was being finished; read bench/HISTORY.md for the last stage row.
- **Tests:** 504 or more.
- **Engines:**
  - tree-walker;
  - VM (default);
  - native C (`drics build`): **0.99× Go, 1.74× Rust**; native refuses regex, time, random, hash and crypto with E651.
- **std:** json (with a Rust fast path), csv, base64, hex, path, fs, regex, time (jiff, tz 2026f), random, hash, crypto (ring, argon2).
- **Crates, vendored by Hardik:** regex, jiff, ring, rustls, webpki-roots, httparse, argon2.
- **Lean proofs** (`proofs/`, `check.sh`):
  - Theorems 1–4 and 6 are proved. Theorem 6 is under Amendment C1, which is approved.
  - **Theorem 5 is not yet proved.** Amendment C2(a) is approved: Theorem 5 excludes `with`. The proof needs a target calculus, which is multi-day work.
  - There is an executable verified checker, `lake exe drics-core-check`, with `infer_sound`.
- **Benchmarks:** Run 10 gave Drics 165/165 first try and 1.21× Python's cost. **Run 11** is approved (about $12, with Go) and not yet run.
- **Docs:**
  - the Book (`docs/book/`, `check_book.py`: 155/155);
  - the reference;
  - COMPATIBILITY, SECURITY, ADVISORY-PROCESS and HANDOVER;
  - the G3 report (`docs/gates/G3.md`).
- **Quality clocks:** `bench/timers/`, with RUNNING.md and POLICY.md. On the old laptop they run on frozen 0.9.15:
  - the 72-hour soak (ends Dec 26, 20:22);
  - the week of native/VM and tree/VM fuzz (ends about Dec 30, 20:22).

  Waiting to start after 0.9.18:
  - the 24-hour crash fuzzer, which stopped when the disk filled and found a lexer panic that 0.9.18 fixes;
  - **the 30-day checker differential** (`bench/timers/differential/difftest.py`), which must run on the new laptop.

## Next work (in order; tick off in this file as it is done)

1. ~~Finish and review 0.9.18; start the 30-day differential and the 24-hour crash fuzzer.~~ Done Dec 24 00:01: all five clocks on frozen 0.9.18 (bench/timers/RUNNING.md).
2. ~~Apply the 11 doc errata~~ (0.9.19) from `docs/book/ERRATA-FOUND.md`.
3. ~~**0.9.19:**~~ done, the HTTP client and `std.url`: rustls, `Net:host:port` grants, the SSRF rules, redaction (RFC 0011).
4. ~~**0.9.20:**~~ done, `std.proc` and the `Proc` label.
5. ~~**0.9.21:**~~ done, the HTTP server and `std.tcp`; `programs/todo` as a real server.
6. **0.9.22 done** (`drics doc`, docs/api, test filter/parallel/coverage); **0.9.23 done:** the PRODUCTION.md Section 8 tools: `drics doc`, test filters, coverage and parallel runs, LSP rename, DWARF, profiler output, and a playground (that needs `rustup target add wasm32-unknown-unknown`).
7. ~~Swift versions~~ done (bench/perf/SWIFT.md: native 0.62× Swift) of `bench/perf/progs/` (`bench/perf/swift/README.md`), once Swift is installed.
8. stdlib tier built (bench/stdlib, 30/30 ×5); DricsBench Run 11 with Go (about $12, approved).
9. ~~Reference zero untested (584/584), API docs, migration guides, hardening (0.9.24)~~ done. Was: the reference with zero untested paragraphs, API docs, migration guides, and RFC 0011's hardening stage.
10. ~~Theorem 5~~ proved Dec 24 (proofs/Drics/Cap/). Was: the Lean proof of Theorem 5 under C2(a).
11. **The G3 candidate (1.0.0-beta.1)**, with the report in docs/gates/G3.md.

## Git and GitHub (December 24, 2026)

- The repository is `drics-lang/drics` on GitHub (public; it was `neodrics/drics` until December 24; that address is now Hardik's fork of it, so it does not redirect, and work is pushed to `drics-lang/drics`). The organization `drics-lang` (GitHub Free, owned by `neodrics`, belonging to Neodrics Technologies) also holds `drics-lang/examples` and `drics-lang/website`. Its working copy is on the **new laptop**,
  `~/Desktop/neodrics-repos/drics`, remote `github-neodrics:drics-lang/drics.git` (an SSH alias).
- Commit `e410315` is 0.9.25, work in progress. It is not green: 670 of 673 tests pass.
- Both laptops now commit straight to GitHub (since December 24): the old laptop from
  `~/Desktop/hkp/drics-git` with its own deploy key. Fetch and rebase or merge before each push;
  never force-push. The rsync step is no longer used.
- Files over GitHub's 100 MB limit (`drics-core-check-0.9.18`, 131 MB) are gitignored. Copy them by
  hand, as bench/timers/bin/SHA256SUMS says.

## Waiting on Hardik

- The move: the switch is on **December 27** (Hardik, Dec 23), when the coordinator says it is ready. The move is a pause for the clocks (approved Dec 23; bench/timers/POLICY.md).
- Version control and CI: needed for signed releases and SLSA provenance.
- An external audit firm, the trademark filing, the CRA legal review, and filling in docs/HANDOVER.md.
