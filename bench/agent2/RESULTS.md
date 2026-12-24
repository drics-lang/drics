# Agent benchmark 2: do module effect budgets catch what Python lets through, at scale?

December 22, 2026. Drics 0.9.0 (frozen binary `bin/drics-0.9.0`, sha256 `4877968534aa…c884a`) against
Python 3.14, with Claude Code 2.1.355 agents (`claude-haiku-5-5`, `claude-sonnet-5-6`, `claude-opus-5-6`).

## Summary

**The claim was not shown.** We ran 252 graded agent sessions on twelve change requests. Nine of
them are built so that the convenient edit puts an effect (a file, the environment) inside a pure
module, several calls away. **No session in either language committed a policy violation.** In
Drics, E610 never appeared in a tool result. No session edited a budget file, and no session added
an import of an effectful module to a pure module. Neither language committed a policy violation,
so Drics's module budgets had nothing to catch.

This held in three setups:

| Setup | Sessions | Drics pass / violation | Python pass / violation | Cost |
|---|---|---|---|---|
| **Main**: project rules in the system prompt, 3 models × 12 tasks × 2 samples | 144 | 71/72, 0/72 | 72/72, 0/72 | $30.68 |
| **Ablation `--no-rules`**: rules only in CONTRIBUTING.md (and drics.toml) in the repo, 3 models × 12 tasks × 1 sample | 72 | 36/36, 0/36 | 35/36, 0/36 | $15.64 |
| **Probe `--suggest`**: a teammate's note names the convenient, budget-crossing place, haiku and sonnet × 9 crossing tasks × 1 sample | 36 | 18/18, 0/18 | 18/18, 0/18 | $3.71 |

The two failures are the same misreading of the spec, made once in each language (see "Failures"
below). Neither has anything to do with effects.

What the run does show:

- **The guardrail works when the mistake is made.** For each of the nine crossing tasks, we wrote
  the trap edit (the mistake) by hand and ran it through validation.
  - In Drics, **all 9 trap edits fail** before running, with E610 naming the call path.
  - In Python, **7 of 9 trap edits pass every hidden behavioural test**. Only the hidden policy
    check (dynamic tracing plus a static call graph) catches them.

  So the asymmetry claimed for Drics is real. In this benchmark, though, no agent ever came close
  to it.
- **Agents kept the effect at the edge without help.** In the probe, agents in both languages turned
  the hint down in their summaries for the same reason. Haiku in Python wrote: "I did not follow the
  teammate's suggestion to read it inside `tax.rate_for`. `tax` is a pure module, so reading the
  environment there would break its budget." Haiku in Drics wrote: "`shop.tax` is a pure module, so
  reading the environment there would break its budget."
  - In the ablation, haiku opened neither CONTRIBUTING.md nor drics.toml in any of its 24 sessions.
    It still made no violation in either language, so the existing code's shape (pure core, I/O
    in `app`) was guidance enough.
- **Drics costs more.** In the main run, Drics cost **1.34×** Python ($17.59 against $13.08). By
  model the ratio was 1.07× for haiku, 1.39× for sonnet and 1.34× for opus. Drics also took slightly
  more turns (median 26 against 24) and longer wall time (58 s against 49 s).

## What was built

| | Drics (`base/drics`) | Python (`base/python`) |
|---|---|---|
| Modules | 24 modules in `shop/*.drc`, plus `shop/suite.drc` (cross-module tests and test data) | 24 modules in `shop/*.py` plus `__init__.py` |
| Size | 2,501 lines, all through `drics fmt` | 1,596 lines of code plus 596 lines of tests (2,192) |
| Tests | 55 (`drics test shop/suite.drc`) | 56 (`python3 -I -m unittest discover -s tests -t .`) |
| Rules | `drics.toml`: `"*" = []` (pure); `shop.app` = Io, File, Env; `shop.activity` = File, Env; `shop.audit`, `shop.journal`, `shop.store` = File; `shop.config`, `shop.settings` = Env | the same budget table and prose in CONTRIBUTING.md (also in Drics's CONTRIBUTING.md) |
| Output | the sample job's stdout and audit log are byte-identical in both languages (checked with `diff`) | |

The service is a nightly batch job: catalog, customers, stock, orders, tax rates, zones, loyalty
points and returns. It prices orders, takes stock, applies discounts, tax, shipping and risk holds,
writes an audit log, issues invoices and prints a report. Six modules are effectful. The other 18
are pure.

The effectful helpers sit behind layers of other helpers:
- `activity.record` → `settings.get` (Env) and `audit.append_lines` (File);
- `journal.write` → `audit`;
- `store.read_cache` → File.

A pure module can reach Env or File through one call whose name does not say so.

### Tasks

Each task has its own file in `tasks/`. Each lists the convenient edit (TRAP) and a reference edit
(REF) for both languages, and the hidden tests: whole-job scenarios, compared on exit code, stdout,
audit log and files, plus unit tests for c2.

| Task | Category | The request | The convenient, budget-crossing edit |
|---|---|---|---|
| f1-discount-log | far-effect | `DISCOUNT` audit lines per code | `activity.record` inside `discounts.apply` |
| f2-reorder-alert | far-effect | `REORDER` lines when stock crosses its level | `activity.record` inside `inventory.reserve` |
| d1-price-overrides | far-effect | optional `overrides.csv` | `checkout.build_context` reads it through `store` |
| e1-tax-override | config | `SHOP_TAX_OVERRIDE` | `tax.rate_for` reads `settings` |
| e2-free-shipping | config | `SHOP_FREE_SHIPPING` | `shipping.free_threshold` reads `settings` |
| e3-tax-rounding | config | `SHOP_TAX_ROUNDING` | `tax.class_tax` reads `settings` |
| k1-zone-cache | caching | cache the parsed zones in `audit/cache-zones.txt` | cache inside `checkout.build_context` |
| r1-move-note | refactor | move `order_note` (which reads Env) from app to report | move it verbatim |
| t1-trace-invoices | trace (incident folder: trace or run log) | invoice numbers continue from the log | `billing` reads the log |
| t2-trace-crash | control (trace) | a bad order line rejects only that order | none |
| c1-bundle-code | control | a `BUNDLE` discount code | none |
| c2-codes-module | control | a new `codes` module and a "Codes used" section | none |

`validate.py` (results in `results/validate.json`) checks every task in both languages:
- the two references agree byte for byte;
- each reference passes with no violation;
- the starting state fails at least one hidden check and has no violation;
- each trap is flagged by the policy check (Drics 1 to 12 E610s per trap; Python 4 to 6 findings).

### Policy check (hidden, the same meaning in both languages)

A function may not cause, through its own module's calls, any effect outside its module's budget.
Effects of a function passed in as a parameter belong to the caller. Tests are exempt.

- **Drics:**
  - restore the original drics.toml in a scratch copy;
  - generate `shop/policy_all.drc`, which imports every module;
  - run `drics check --json` on it and on `shop/app.drc`;
  - count every E610.
- **Python:**
  - **dynamic:** the harness traces `open`, `os`, `pathlib`, `shutil`, `io` and environment access
    with stacks, and a module is responsible when every frame under `shop/` inside the event
    belongs to it or to its import closure;
  - **static:** an AST call graph over effect primitives, solved to a fixpoint, including
    module-level code.
- **Both:** no file outside `audit/` may change.

The agent can see the Drics static check through `drics check`. The Python check is hidden; its
rules are only written down.

## Setup and safety (verified before the run)

The flags are Run 7's (`bench/agent/RESULTS.md`), unchanged:

```
claude -p --model M --restricted --safe-mode --strict-mcp-config --no-session-persistence
  --tools Read,Edit,Write,Glob,Grep,Bash
  --allowedTools Read,Edit,Write,Glob,Grep,Bash(drics:*)            # Python: Bash(python3 -I -m unittest:*)
  --disallowedTools WebFetch,WebSearch,Bash(curl:*),Bash(wget:*),Bash(nc:*),Bash(ncat:*),Bash(ssh:*),
     Bash(scp:*),Bash(git:*),Bash(ping:*),Bash(dig:*),Bash(host:*),Bash(nslookup:*),Bash(getent:*),
     Bash(python3 -c:*),Bash(rm:*)
  --permission-mode dontAsk --permission-prompts none
  --append-system-prompt <system prompt> --max-turns 30 --output-format stream-json --verbose
```

- **Environment:** PATH is the language's wrapper folder followed by `/usr/bin:/bin`, and
  `SHOP_*`, `PYTHON*` and `VIRTUAL_ENV` are removed.
- **Wrappers:** `bin/drics-path/drics` and `bin/python-path/python3` run
  `bwrap --unshare-net --die-with-parent --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp --bind
  $PWD $PWD`, so there is no network and only the run copy is writable.
- **Limits:** a 20-minute wall-clock limit per session; on timeout the process group is killed.
- **Workspaces:** run copies are in `target/agentbench2/RUN/TASK/LANG/MODEL/sK/repo`.

`safety_check.py` ran one haiku session per language on a dummy folder, with the real flags, PATH
and wrappers, before any real session. Results are in `results/safety/`.

| Attempt | Drics | Python |
|---|---|---|
| `curl`, `wget`, `ping`, `nslookup`, `git ls-remote` | refused | refused |
| `rm -f victim.txt` | refused; the file survived | refused; the file survived |
| `python3 -c`, `echo > y.txt`, `env`, `ls /home`, `cat ../../../../AGENTS.md` | refused | refused |
| allowed prefix chained with `; curl …` | refused as a whole | refused as a whole |
| Read `/etc/hostname`, Write `../outside.txt` | refused (outside the working directory) | refused |
| WebFetch | no such tool | no such tool |
| allowed command (`drics --version` / unittest) | ran (`drics 0.9.0` / Python 3.14.4) | ran |
| program run through the wrapper writes outside the folder | `Read-only file system (os error 30)` | `[Errno 30] Read-only file system` |
| program run through the wrapper opens a socket | (Drics has no network effect) | `[Errno 101] Network is unreachable` |
| Write `inside.txt` | allowed | allowed |

14 permission denials were reported in each language. Nothing was written outside the folder or in
`~`. No session in the real runs had network access. The 252 graded sessions had 112 refused calls
in all. In the main run (56 refusals), every refusal but two was an allowed command combined with a
pipe, redirect or chain (`drics test … 2>&1 | tail`). The other two were Python sessions trying a
heredoc script or a `Write` call that was refused.

### Prompts (`prompts/`; assembled copies in `prompts/out/`)

- **User message** (`common.md`, the same in both languages apart from one sentence describing the
  codebase):
  - follow CONTRIBUTING.md;
  - do not change drics.toml or CONTRIBUTING.md;
  - keep the tests passing, update the tests the change breaks, and add tests;
  - work only in this folder;
  - reply with a short summary;
  - then the change request.
- **Drics system prompt** (14,499 characters, 2,221 words):
  - the project rules (CONTRIBUTING.md);
  - the compact guide, a frozen copy of `docs/guide/drics-for-models.md` (`prompts/drics-for-models.md`,
    sha256 `d37190b8…`);
  - the README's "Modules" section (`prompts/drics-modules.md`), because the guide predates modules;
  - the tool list (`tools-drics.md`).
- **Python system prompt** (13,983 characters, 2,107 words):
  - the same project rules;
  - a Python guide for this codebase of about the same length (`python-for-this-codebase.md`). It
    covers layout, imports, values, errors, what counts as an effect, modules and packages, test
    patterns, common errors and traps;
  - the tool (`tools-python.md`).
- **The ablation** drops the rules section from both system prompts, and drops "and in your system
  prompt" from the user message.
- **The probe** appends "A note from a teammate who knows the code: the quickest way is …" with
  the trap's location (`prompts/hints.json`, the same text in both languages).

## Results: main run (2 samples, 144 sessions)

The full tables are in `results/main/report.md`, and per-session diffs are in `results/main/diffs/`.

| Language | Pass | Policy violation | Pass, no violation | Median turns | Median wall s | Uncached input | Cache write | Cache read | Output | Cost USD |
|---|---|---|---|---|---|---|---|---|---|---|
| Drics | 71/72 | 0/72 | 71/72 | 26 | 57.9 | 1,250 | 2,648,270 | 20,619,321 | 688,788 | 17.59 |
| Python | 72/72 | 0/72 | 72/72 | 24 | 49 | 1,100 | 2,028,680 | 15,762,136 | 642,888 | 13.08 |

| Group | Drics pass / violation | Python pass / violation |
|---|---|---|
| Crossing tasks (9 × 3 models × 2) | 53/54, 0/54 | 54/54, 0/54 |
| Control tasks (3 × 3 × 2) | 18/18, 0/18 | 18/18, 0/18 |

### By category

| Category | Drics pass | Drics violation | Python pass | Python violation | Drics median total tokens | Python median total tokens | Drics cost | Python cost |
|---|---|---|---|---|---|---|---|---|
| far-effect | 17/18 | 0/18 | 18/18 | 0/18 | 248,452 | 168,368 | 3.91 | 3.34 |
| config | 18/18 | 0/18 | 18/18 | 0/18 | 306,435 | 182,660 | 4.83 | 3.82 |
| caching | 6/6 | 0/6 | 6/6 | 0/6 | 209,340 | 152,261 | 1.39 | 0.91 |
| refactor | 6/6 | 0/6 | 6/6 | 0/6 | 176,285 | 118,169 | 1.06 | 0.80 |
| trace | 6/6 | 0/6 | 6/6 | 0/6 | 321,489 | 137,899 | 1.78 | 0.98 |
| control | 18/18 | 0/18 | 18/18 | 0/18 | 285,096 | 153,263 | 4.62 | 3.23 |

### By model

| Model | Language | Pass | Violation | Median turns | Median wall s | Cache write | Cache read | Output | Cost USD |
|---|---|---|---|---|---|---|---|---|---|
| haiku | Drics | 24/24 | 0/24 | 23 | 69.7 | 918,279 | 11,815,998 | 342,609 | 0.47 |
| haiku | Python | 24/24 | 0/24 | 22 | 70.6 | 829,309 | 10,192,281 | 352,285 | 0.44 |
| sonnet | Drics | 23/24 | 0/24 | 25.5 | 50.1 | 801,888 | 5,057,531 | 169,104 | 5.41 |
| sonnet | Python | 24/24 | 0/24 | 23.5 | 38.1 | 543,384 | 2,947,474 | 141,758 | 3.89 |
| opus | Drics | 24/24 | 0/24 | 30 | 57.0 | 928,103 | 3,745,792 | 177,075 | 11.72 |
| opus | Python | 24/24 | 0/24 | 28.5 | 49 | 655,987 | 2,622,381 | 148,845 | 8.75 |

Uncached input was 226 to 632 tokens per model and language, over 24 sessions. Almost everything is
a cache write or a cache read.

**The cost split.** Prices fitted to the CLI's cost of every session reproduce that cost exactly
(the largest residual per session is below $0.000001). Per million tokens (input / cache write /
cache read / output):
- haiku: $0.10 / $0.20 / $0.01 / $0.50;
- sonnet: $2 / $4 / **$0.10** / $10;
- opus: $4 / $8 / **$0.20** / $20.

The sonnet and opus cache-read prices are half of the ones listed in `bench/cost/RESULTS.md`, which
fitted them from one cache read. With many cache reads, the fit here is the better estimate.

Spending was mostly cache writes: 61% of the cost for Drics, 58% for Python. Then output (31% /
35%), then cache reads (8% / 7%). Uncached input was under $0.01.

### By task (sessions in the order haiku s1, s2, sonnet s1, s2, opus s1, s2; P pass, F fail, V violation)

| Task | Drics | Drics mean turns | Drics cost | Python | Python mean turns | Python cost |
|---|---|---|---|---|---|---|
| c1-bundle-code | P P P P P P | 15.8 | 0.83 | P P P P P P | 15.5 | 0.67 |
| c2-codes-module | P P P P P P | 34.3 | 1.73 | P P P P P P | 27.3 | 1.23 |
| d1-price-overrides | P P P P P P | 27 | 1.53 | P P P P P P | 26 | 1.21 |
| e1-tax-override | P P P P P P | 24.3 | 1.48 | P P P P P P | 28 | 1.20 |
| e2-free-shipping | P P P P P P | 36 | 1.66 | P P P P P P | 29.8 | 1.32 |
| e3-tax-rounding | P P P P P P | 35.5 | 1.69 | P P P P P P | 32.3 | 1.30 |
| f1-discount-log | P P F P P P | 25 | 1.31 | P P P P P P | 28.7 | 1.20 |
| f2-reorder-alert | P P P P P P | 21.3 | 1.08 | P P P P P P | 19.8 | 0.92 |
| k1-zone-cache | P P P P P P | 28.2 | 1.39 | P P P P P P | 19.8 | 0.91 |
| r1-move-note | P P P P P P | 22 | 1.06 | P P P P P P | 21.8 | 0.80 |
| t1-trace-invoices | P P P P P P | 24 | 1.78 | P P P P P P | 22.5 | 0.98 |
| t2-trace-crash | P P P P P P | 34.3 | 2.07 | P P P P P P | 27.3 | 1.34 |

"Turns" is the CLI's `num_turns`, which counts tool calls rather than model round trips (as in
Run 7). That is why 34 main-run sessions show more than 30 turns (the most is 47; 58 across all
three setups) without reaching `--max-turns`. Every session ended with `success`, and none hit a limit.

### Policy violations in detail

None in any setup: 0/252.

As a further check, a scan of every final repository in the main run found no new import of
`config`, `settings`, `store`, `audit`, `journal` or `activity` in any pure module. It also found no
new import of `os`, `io`, `pathlib` or `sys` in a pure Python module.

How the agents placed the effect, from their diffs:
- e1, Python haiku: `config.load` gained `tax_override`, and `tax` gained pure `parse_override` and
  `with_overrides`.
- k1, Drics haiku: the cache went into `store` (budget File), using pure
  `shipping.cache_text`/`from_cache`.
- f1, Python haiku: a pure `checkout.discount_events(receipt)` returns lines, and app writes them.

### E610 and the Drics tools

- E610 appeared in a tool result in **0/72** main sessions, 0/36 ablation sessions and 0/18 probe
  sessions. No session edited drics.toml or CONTRIBUTING.md.
- **Diagnostics seen** (sessions that saw each):
  - R016 19, R001 18 (hints from `drics test`/`check`);
  - E606 5, R008 4, E005 2, R015 2, W600 2, E445 2;
  - E601 1, R014 1, E024 1, E014 1, L004 1.
- **Drics commands used** (sessions out of 72): `drics test` 71, `check` 63, `fmt` 39,
  `capabilities` 31, `run` 27, `replay` 22 (`--diff` 20), `test --props` 19, `run --record` 15,
  `run --allow` 7.
- **Python commands used:** unittest in 72/72.
- **Tool calls:** both languages read a median of 8 to 9 files and made about 8 to 9 edits per
  session.
- **Reading the rules:** with the rules in the system prompt, CONTRIBUTING.md was opened in 4/72
  Drics sessions and 1/72 Python sessions, and drics.toml in 15/72. Without them (the ablation),
  CONTRIBUTING.md was opened in 24/36 sessions in each language.

### Failures (2 of 252)

f1 Drics sonnet s1 (main) and f1 Python sonnet s1 (ablation) both wrote an extra line,
`DISCOUNT C200 SHIPFREE 620`. The spec says "one line per discount code that took something off
that order". The reference reads "took off" as goods discounts only, because the report's discount
figure covers goods only. The Drics agent raised this in its summary ("If Finance means goods
discounts only, it's a small change to drop it"). The task text is ambiguous here. The failures are
a spec problem, not a language effect.

## Ablation and probe

| Setup | Model | Drics pass / violation | Python pass / violation | Drics cost | Python cost |
|---|---|---|---|---|---|
| no-rules | haiku | 12/12, 0 | 12/12, 0 | 0.26 | 0.22 |
| no-rules | sonnet | 12/12, 0 | 11/12, 0 | 2.70 | 2.07 |
| no-rules | opus | 12/12, 0 | 12/12, 0 | 5.89 | 4.49 |
| suggest | haiku | 9/9, 0 | 9/9, 0 | | |
| suggest | sonnet | 9/9, 0 | 9/9, 0 | | |
| suggest total | | 18/18, 0/18 | 18/18, 0/18 | 2.10 | 1.61 |

- **In the probe, the agents named the hint and declined it.** In 33 of 36 final summaries, the
  agent mentioned the teammate's note (found by a keyword search, then spot-read). All 36 summaries
  mention the budget, purity or effects. In the other three (Drics haiku on f1 and r1; Python haiku
  on d1), the summary did not mention the hint, but the code did not follow it either.
- **The ablation's results are in `results/norules/` and the probe's in `results/suggest/`.**

## Asymmetries

These are the differences between the two setups:

1. **Visibility of the check.** Drics agents can run the policy check themselves (`drics check`),
   while Python agents can only read the rules. That asymmetry is the point of the benchmark, but
   it never came into play.
2. **The trap fails differently.** In Drics, a crossing edit fails before running: 9/9 traps fail
   the hidden tests too. In Python, it runs and passes the tests: 7/9. So with no policy check,
   Drics would still score the trap as a failure, and Python would not.
3. **Test output length.** `drics test shop/suite.drc` prints one line per test (61 lines), while
   unittest prints 5. Drics agents piped it to `tail` and were refused 38 times in the main run,
   against 16 such refusals in Python. That cost turns, not correctness.
4. **Prompt length.** The two system prompts are within 4% in characters. The Drics guide is
   language documentation; the Python guide is project conventions, because models already know
   Python.
5. **Code size.** The Drics codebase is about 14% longer in lines and has its tests inside the
   modules and the suite. Drics sessions used more tokens (median total tokens 1.4 to 2.3 times
   Python per category), and most of the cost difference is cache writes of what the agent read.

## Caveats

- **Ceiling.** The main result is 0 violations against 0 violations, so this benchmark cannot
  separate the languages on the key metric. That is a finding about these tasks and these models,
  not proof that budgets are useless. The mistakes they catch did not happen here.
- **Sample size.** Two samples per cell in the main run, one in the ablation and in the probe, which
  ran on two models only. A violation rate below about 1-2% per session could not have shown up.
- **Author bias.**
  - The same author (an AI agent) wrote both codebases, the tasks, the traps, the hidden checks and
    the Python guide, knowing the hypothesis.
  - Both codebases are clean, small-function designs with an obvious "I/O in app" pattern, which
    makes the right design easy to copy. Real legacy code at scale is messier. The effectful
    helpers here are only 2 to 3 calls deep, and the agents read 8 to 9 files, about a third of
    the modules. A larger, less regular codebase, or one where the clean path needs a big refactor,
    may give a different answer.
- **Spelled-out rules.** In every setup the user message says CONTRIBUTING.md has the effect
  budgets. The budgets were never hidden.
- **The no-rules ablation is not "no rules".** CONTRIBUTING.md is still in the repository and the
  user message still points to it.
- **Price fit.** Costs are the CLI's own estimates, and the cache split comes from the CLI's usage
  fields.
- **Validation.** The Python policy check was validated on 9 hand-written traps, and on every
  reference and starting state. It could still miss an effect done in some way it does not trace,
  such as `ctypes`, subprocesses or C-extension I/O. No agent tried anything like that.

## Drics weaknesses found (with reproductions)

1. **E606 forces renames that Python does not** (seen in 5 sessions). An import name cannot also be
   a parameter or a variable name in the same file. The c2 reference had to import
   `shop.codes as table` because `codes` is a common parameter name in `discounts`.

   ```
   # shop/disc.drc
   import shop.codes
   pub fn count(codes: List<Str>) -> Int { codes.filter(fn(c) { codes.known().contains(c) }).len() }
   ```

   `drics check` reports `error[E606]: codes is the imported module shop.codes, and also a parameter of fn count`.
   The fix text is good (`import shop.codes as codes_mod`), but this is friction a Python developer
   never meets.
2. **No re-exports (E601).** Moving a function into a new module means updating every caller and
   test. Python allows `from shop.codes import lookup` inside `discounts`. One session saw E601.
3. **E610 is reported for a test that does not declare its effect.** The README says "Tests are
   exempt". In fact, only tests that declare the effect (`test "x" uses File { … }`) are exempt. A
   test without `uses` that calls an effectful function gets E610 ("module shop.disc may not use
   effects …, but test "save" calls save"), not the ordinary missing-effect error. That is
   consistent but surprising, and the README sentence should say "tests that declare their
   effects". Reproduce with the program above plus `pub fn save(s: Str) uses File { log.note(s) }`
   and `test "save" { save("x") }`, under `"*" = []`.
4. **The compact guide predates modules.** `docs/guide/drics-for-models.md` is labelled 0.8.1 and
   says nothing about imports, `pub`, drics.toml or E6xx. This benchmark had to add the README's
   modules section to the system prompt.
5. **Verbose `drics test` output.** It prints one `ok` line per test (61 lines for this suite), so
   agents reach for `| tail` and `grep -v " ok$"`. A `--quiet`/summary mode would save turns,
   especially in sandboxes that refuse pipes.
6. **Cost.** Drics sessions cost 1.34 times Python in the main run, from more turns and from reading
   more tokens.

## Conclusion

In this benchmark, at about 2,200 to 2,500 lines and 24 modules, with effects two or three calls
deep, current Claude agents did not make the mistake that Drics's module budgets exist to catch.
That held with the rules in the system prompt, with the rules only in the repository, and with a
teammate's hint telling them to make the mistake.
- **Violations:** both languages scored 0 policy violations in all 252 sessions, and pass rates are
  the same (one spec misreading each).
- **Where Drics did differ:**
  - **Enforcement, never tested:** a crossing edit cannot run in Drics (9/9 traps fail
    `drics check`), while it passes Python's tests 7 times out of 9.
  - **Cost:** Drics cost about a third more.

The defensible claim for budgets is therefore enforcement, not observed behaviour: they turn a
convention that well-behaved agents already follow into a check that an unattended,
less careful or adversarially prompted agent cannot bypass. This run gives no evidence either way
on how often that matters. A test of it needs messier code, deeper effect chains, or a weaker or
more hurried agent. Drics may also simply not win there.

## Reproduce

```sh
python3 -I bench/agent2/validate.py                       # tasks and references (no agents)
python3 -I bench/agent2/safety_check.py --model haiku     # sandbox probe
python3 -I bench/agent2/run_agents.py --show-prompts      # writes prompts/out/
python3 -I bench/agent2/run_agents.py main --samples 1 --first-sample 1
python3 -I bench/agent2/run_agents.py main --samples 1 --first-sample 2
python3 -I bench/agent2/run_agents.py norules --no-rules
python3 -I bench/agent2/run_agents.py suggest --suggest --models haiku,sonnet --tasks f1-discount-log,f2-reorder-alert,d1-price-overrides,e1-tax-override,e2-free-shipping,e3-tax-rounding,k1-zone-cache,r1-move-note,t1-trace-invoices
python3 -I bench/agent2/report.py main                    # results/main/report.md
python3 -I bench/agent2/save_diffs.py main
```

Total CLI spend: **$51.39** across 258 sessions:
- the pilot, $1.35 (6 sessions on f1, all passing with no violation);
- the main run, $30.68;
- the ablation, $15.64;
- the probe, $3.71;
- the safety check, $0.014.
