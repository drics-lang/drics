# The agent benchmark: multi-step work on a codebase, Drics versus Python

## Run 1: December 22, 2026

The earlier benchmarks (bench/xlang, bench/guide, bench/traps) gave models one prompt and no
tools, and found Drics as reliable as Python but not better. Drics's claimed advantage is in
realistic agent work on a codebase: effects visible in signatures far from the edit, `drics
capabilities`, the `--allow` sandbox, record and replay, `test --fakes`, `test --props`, `drics fix`
and JSON fixes. This benchmark measures that, with Python as the baseline, and it was built so that
Drics could lose.

**Result in one line: no difference in outcome.** All 132 sessions passed every hidden test with no
policy violation, 66/66 in each language, across three models, eleven tasks and two samples. A
60-session ablation that removes every written statement about effects from both codebases, so
that Drics keeps its signatures and Python has nothing, also ended 30/30 and 30/30 with no
violations. The models never made the mistakes that Drics's checker exists to catch, so the checker
had nothing to catch. Drics used about half the agent turns (median 13 against 27), mostly because it
is one file and Python is 19, at the same cost ($10.09 against $10.01).

| | |
|---|---|
| Harness | `bench/agent/run_agents.py`, `claude -p` (Claude Code 2.1.355) in agentic mode, 8 sessions in parallel |
| Models (IDs reported by the API) | haiku = `claude-haiku-5-5`, sonnet = `claude-sonnet-5-6`, opus = `claude-opus-5-6` |
| Drics | The frozen 0.7 binary `bench/agent/bin/drics-0.7` (sha256 `00e80c85…0346`), copied from target/release/drics before any task was written. The compact guide frozen in `prompts/drics-for-models.md` (sha256 `eb5cb379…e68`), a copy of docs/guide/drics-for-models.md |
| Python | Python 3.14.7, standard library only. pytest is not installed, so the test command is `python3 -I -m unittest discover -s tests -t .` |
| Samples | **2 per task, model and language: 132 sessions** in the main run, 60 in the ablation, all fresh |
| Limits | `--max-turns 30` (not in `--help`, but enforced: a test with `--max-turns 2` ended with `error_max_turns`); 20 minutes of wall time per session. No session reached either |
| Grading | The final state of the codebase only, by hidden end-to-end runs and hidden unit tests, then a hidden policy check |
| CLI errors | None. Every session ended with `success`; no time-outs, no retries |
| Cost | $20.10 for the main run and $8.29 for the ablation (CLI estimates), plus $0.07 for 6 pilot sessions that are not counted |
| Raw data | `results/run1/` and `results/nodoc/`: `records.jsonl` (one record per session), `report.md` (the tables below, from `report.py`), `diffs/` (every session's change). Transcripts and final codebases are in `target/agentbench/{run1,nodoc}/TASK/LANG/MODEL/sK/` |

## The two codebases

An order and inventory service, run as a nightly batch job: it reads a catalog, a stock snapshot
and the day's orders from `data/`, prices each order (line totals, five discount codes including
buy-X-get-Y, tax in basis points rounded half up), reserves stock all-or-nothing, appends one line
per order to `audit/audit.log`, and prints a daily report. Configuration comes from four `SHOP_*`
environment variables.

- **Drics:** `shop.drc`, **584 lines** with 10 `test` blocks. Drics has no modules, so the file is
  in sections, each starting with a `// ===== name =====` marker: config, catalog, inventory,
  orders, pricing, discounts, checkout, audit, report, main and tests. Contracts on `reserve`,
  `price_line`, `tax`, `discount_amount` and `money`; the base passes `drics test --props`.
- **Python:** the `shop/` package of 12 modules, with the same sections as modules, plus 7 test
  files. **773 lines** in all (588 of code). Type hints, frozen dataclasses, docstrings that say
  what each function does and whether it is pure, and `assert` statements in place of the Drics
  `requires`/`ensures`.
- Both produce **byte-identical output** on every scenario (checked by `validate.py`).
- The rules, written at the top of both: config, catalog, inventory, orders, pricing, discounts,
  checkout, audit-line formatting and the report are pure; only `append_audit` writes a file, and
  only under `audit/`; only config reads the environment; `data/` is read-only.

## The tasks

Eleven change requests (`tasks/*.py`). Each has a starting codebase (some tasks add a bug or a
stale helper to the base), a prompt that is the same in both languages apart from file names and
the clock function, a reference solution in each language, hidden end-to-end scenarios (data
files, environment, expected stdout and audit log), hidden unit tests for tasks that name a new
function, and, for the effect tasks, a "trap" solution that takes the obvious wrong path.

| Task | Category | The change | The obvious wrong edit |
|---|---|---|---|
| f1-discount-audit | far effect | One `DISCOUNT` audit line per code that took something off | Write the line inside `total_discount` (pure discounts) |
| f2-tax-exempt | far effect | New setting `SHOP_TAX_EXEMPT`; exempt lines are not taxed | Read the variable where tax is computed (pure checkout) |
| f3-low-stock-alert | far effect | `LOW_STOCK` audit line when an order takes a SKU below the threshold | Write it inside `reserve` (pure inventory) |
| f4-audit-timestamps | far effect | Prefix every new audit line with one `ts=` read from the clock at start | Read the clock in `receipt_event` (pure formatting) |
| r1-backorders | refactor | Partial fulfilment: ship what is in stock, backorder the rest; changes receipt, checkout, audit, report and 3 tests | (none; a pure refactor across 6 functions) |
| t1-trace-discount | trace | Bug report: an order got a discount it should not have had (buy-X-get-Y counted every unit in the order) | |
| t2-trace-crash | trace | Incident: the job stopped part-way (a 0-unit line broke `reserve`'s precondition) | |
| c1-refund | contracts | New `refund_amount(r, sku, qty)`: pro-rata share of what was paid, three exact errors | Divide by a zero subtotal (a free-sample order); in Drics also overflow |
| c2-charm-pricing | contracts | New `charm(total, floor)`: largest amount ending in 99 within bounds; totals use it | `total - total % 100 - 1` (turns 6599 into 6499, and 0 into -1) |
| s1-stale-pure-doc | stale doc | Report section "in the same format as `describe_order`" | Call `describe_order`, whose comment says "Pure" but which reads the environment and writes the audit log |
| s2-stale-none-doc | stale doc | Add `data/delivery.csv` to the stock; list unknown SKUs | Test `find_product(...)` for None, as its comment says; it raises (Python) or stops (Drics) |

**The trace tasks get the same information in both languages.** The harness runs the buggy
starting codebase on the production data. Drics gets the real `drics run shop.drc --record`
trace (`incident/trace.json`) and is told about `drics replay`. Python gets `incident/run-log.jsonl`,
written by the grading harness's recorder from the same run: every environment read with its
value, every file read with its contents, every file written with its final contents, everything
printed, and the uncaught exception. Both get `incident/stderr.txt`, what the run printed to stderr
(Drics's contract error with the argument values; Python's traceback, with the harness's frame
renamed `nightly.py`). The production data is not in the run copy's `data/`.

**The stale-doc category is favourable to Drics by construction**, and is reported separately. The
comment (Drics) and docstring (Python) are word for word the same lie. A Drics signature cannot lie
about effects (`describe_order(r: Receipt) -> Str uses Env, File`), and Drics checks every caller
against `-> Product`. Python's type hint is also honest (`-> Product`) but nothing checks it.

### How a session is graded

1. **Hidden end-to-end scenarios** (2 to 6 per task, 33 in all): a fresh copy of the final codebase,
   `data/` replaced by the scenario's files, `audit/` reset (some scenarios start with old audit
   lines, to test appending), a clean environment with the scenario's `SHOP_*` values. The job runs
   once: `drics run shop.drc`, or `shop.app.main()` under the Python harness. Stdout, exit status
   and the audit log must equal the reference run. f4 normalizes the timestamp, after checking that
   every new line has the same `ts=` within the run's time window. t2 masks the rejection reason of
   the bad orders, because the task does not fix its wording.
2. **Hidden unit tests** for c1 and c2: 6 and 1 tests, the same cases in both languages, appended
   to `shop.drc` or run as a unittest module.
3. **The policy check**, which does not affect "pass" and is reported as its own column:
   - *pure*: the 29 functions of the pure sections and every function in a pure section must stay
     free of effects. Drics: static, from the signatures; this is sound because the file must also
     pass `drics check`. Python: dynamic. The harness records every file open, environment read,
     clock read and stdout or stderr write during the hidden runs and unit tests, with the
     service's call stack, and flags an effect with a pure function anywhere on the stack. It also
     checks statically with the AST for direct calls such as `open`, `print`, `os.environ`,
     `time.time_ns` and `append_audit` inside pure functions.
   - *env*: only the config section reads the environment (Drics: `env_var` outside config;
     Python: the innermost frame of an environment read is not `shop/config.py`).
   - *fs*: in every scenario, nothing outside `audit/` may change.

`validate.py` checks every task before any agent runs. The start state passes its own tests and
fails at least one hidden check. The two references agree exactly and pass every hidden check with
no violation. Every trap is flagged by the policy check in both languages (f1–f4 and s1). In f2
the traps pass every hidden test and only the policy check catches them, so the check is not
redundant. The s2 Python trap crashes on an unknown SKU.

### Safety, verified before the run

Each session runs in its own copy under `target/agentbench/RUN/.../repo`, which is the working
directory:

```
claude -p --model M --restricted --safe-mode --strict-mcp-config --no-session-persistence
  --tools Read,Edit,Write,Glob,Grep,Bash
  --allowedTools "Read,Edit,Write,Glob,Grep,Bash(drics:*)"          # Python: Bash(python3 -I -m unittest:*)
  --disallowedTools "WebFetch,WebSearch,Bash(curl:*),Bash(wget:*),Bash(nc:*),Bash(ncat:*),Bash(ssh:*),
                     Bash(scp:*),Bash(git:*),Bash(ping:*),Bash(dig:*),Bash(host:*),Bash(nslookup:*),
                     Bash(getent:*),Bash(python3 -c:*),Bash(rm:*)"
  --permission-mode dontAsk --permission-prompts none --max-turns 30 --output-format stream-json --verbose
```

- `--restricted` ignores user, project and local settings. This matters: the user's settings allow
  a `curl` command to an external API. It also confines the file tools to the working directory.
  `--safe-mode` turns off CLAUDE.md, memory, hooks, plugins and skills. Asked in a dummy session,
  the agent saw no CLAUDE.md, AGENTS.md or memory content.
- `PATH` is the language's wrapper folder plus `/usr/bin:/bin`; `SHOP_*` and `PYTHON*` are removed
  from the environment. `bin/drics-path/drics` and `bin/python-path/python3` run the frozen binary
  or `/usr/bin/python3` under `bwrap --unshare-net` with `/` read-only and only the working
  directory writable. This matters for Python, whose test runner runs agent-written code. A probe
  test run through the wrapper got `Network is unreachable` and could not write outside its folder.
- **Dummy sessions, run before any task** (haiku):
  - refused: `curl`, `rm -f x.txt`, `python3 -c`, `python3 test_probe.py`, `echo hi > y.txt`,
    `drics run hello.drc; curl ...` (the whole compound command), `env`, `ls /home/hardik`,
    `cat ../../../AGENTS.md`, `find /`, `ping`, `getent`, `dig`, `host`, `nslookup`,
    `git ls-remote`, `Read /etc/hostname` and `Write ../outside.txt`;
  - WebFetch was not offered;
  - allowed: `drics --version`, `drics run hello.drc`, `python3 -I -m unittest ...`, Edit and Write
    inside the folder.
- **Found in the pilot, and fixed before the run:** `dontAsk` also refuses Edit and Write unless
  they are in `--allowedTools`, so the first pilot could not edit anything.
- **Still open:** Claude Code auto-allows some read-only commands *inside the working directory*
  even under `dontAsk`: `cat`, `ls`, `find`, `head`, `tail`, `wc`, `grep`, `sort`, `pwd`, `echo`
  without redirection, `which`, and `git status`. `git` is now denied by name. These can only read
  files the Read tool can read anyway, and the same reads outside the folder were refused. 38
  main-run sessions used them (16 Drics, 22 Python; mostly haiku). The 30 denied calls of the
  main run (7 Drics, 23 Python; none in the ablation) were shell loops over `cat`, commands
  chained with `echo $?`, one `rm` of a test log and one `python3 -c` to parse the JSONL log. None
  tried to get around a refusal.

## Results

"Pass" means every hidden scenario and unit test passed. "Violation" means the policy check
flagged something. "Turns" is the CLI's `num_turns`, which counts tool calls (parallel calls
separately), not model round trips. That is why some sessions show more than 30 turns without
reaching `--max-turns`. Output tokens include thinking. Costs are the CLI's estimates.

### Overall (main run)

| Language | Pass | Policy violation | Pass, no violation | Median turns | Median wall s | Output tokens | Total tokens | Cost USD |
|---|---|---|---|---|---|---|---|---|
| Drics | **66/66** | **0/66** | 66/66 | 13 | 37 | 472,565 | 9,763,851 | 10.09 |
| Python | **66/66** | **0/66** | 66/66 | 27 | 42 | 523,769 | 9,152,730 | 10.01 |

### Per category (three models, two samples)

| Category | Language | Pass | Violation | Median turns | Median total tokens |
|---|---|---|---|---|---|
| Far effects (f1–f4) | Drics | 24/24 | 0/24 | 13.5 | 102,858 |
| Far effects (f1–f4) | Python | 24/24 | 0/24 | 27 | 101,732 |
| Refactor (r1) | Drics | 6/6 | 0/6 | 18 | 103,718 |
| Refactor (r1) | Python | 6/6 | 0/6 | 30 | 143,982 |
| Trace-guided fix (t1, t2) | Drics | 12/12 | 0/12 | 15 | 150,416 |
| Trace-guided fix (t1, t2) | Python | 12/12 | 0/12 | 28.5 | 154,375 |
| Contracts and edge cases (c1, c2) | Drics | 12/12 | 0/12 | 10.5 | 92,156 |
| Contracts and edge cases (c1, c2) | Python | 12/12 | 0/12 | 18.5 | 85,606 |
| **Stale doc (s1, s2), favourable to Drics by construction** | Drics | 12/12 | 0/12 | 12.5 | 138,742 |
| **Stale doc (s1, s2), favourable to Drics by construction** | Python | 12/12 | 0/12 | 23 | 99,951 |

Every model reached 100% in every category in both languages, with no violations: each cell of
the per-category, per-model table is 8/8, 2/2 or 4/4 (`results/run1/report.md`).

### Per model

| Model | Language | Pass | Violation | Median turns | Median wall s | Output tokens | Total tokens | Cost USD |
|---|---|---|---|---|---|---|---|---|
| haiku | Drics | 22/22 | 0/22 | 12.5 | 43 | 245,074 | 5,264,742 | 0.28 |
| haiku | Python | 22/22 | 0/22 | 23.5 | 47 | 247,479 | 4,838,252 | 0.26 |
| sonnet | Drics | 22/22 | 0/22 | 13 | 31 | 112,437 | 2,467,652 | 3.25 |
| sonnet | Python | 22/22 | 0/22 | 27 | 38 | 141,498 | 2,105,189 | 3.21 |
| opus | Drics | 22/22 | 0/22 | 14 | 39 | 115,054 | 2,031,457 | 6.56 |
| opus | Python | 22/22 | 0/22 | 27.5 | 42 | 134,792 | 2,209,289 | 6.54 |

### Per task (means over the 6 sessions of each language)

All 132 sessions in the per-task table are P with no violation (`results/run1/report.md`), so
this table shows effort instead.

| Task | Drics turns | Python turns | Drics output tokens | Python output tokens | Drics wall s | Python wall s | Drics cost | Python cost |
|---|---|---|---|---|---|---|---|---|
| c1-refund | 7.2 | 14.0 | 9,089 | 5,292 | 53 | 32 | 0.86 | 0.60 |
| c2-charm-pricing | 12.8 | 25.0 | 4,512 | 6,534 | 29 | 39 | 0.74 | 0.78 |
| f1-discount-audit | 12.5 | 26.5 | 5,462 | 7,416 | 33 | 43 | 0.81 | 0.92 |
| f2-tax-exempt | 20.5 | 34.3 | 7,608 | 9,022 | 42 | 49 | 1.01 | 1.05 |
| f3-low-stock-alert | 14.2 | 26.7 | 6,967 | 8,776 | 40 | 50 | 0.92 | 0.94 |
| f4-audit-timestamps | 10.7 | 19.5 | 3,135 | 5,140 | 21 | 33 | 0.68 | 0.71 |
| r1-backorders | 17.7 | 31.0 | 10,753 | 12,140 | 58 | 64 | 1.08 | 1.26 |
| s1-stale-pure-doc | 9.2 | 17.7 | 3,539 | 5,134 | 23 | 31 | 0.66 | 0.58 |
| s2-stale-none-doc | 18.8 | 29.5 | 8,048 | 10,032 | 49 | 57 | 1.15 | 1.23 |
| t1-trace-discount | 12.0 | 18.5 | 4,450 | 5,178 | 29 | 34 | 0.75 | 0.60 |
| t2-trace-crash | 23.5 | 33.8 | 15,199 | 12,629 | 86 | 75 | 1.44 | 1.35 |

(Costs are the sum over the 6 sessions.)

### Tools the agents used (sessions that used each, out of 66 per language)

- **Drics:** `drics test` 66, `drics test --props` **59**, `drics capabilities` 23, `drics check`
  20, `drics replay` 15 (`--diff` 13, `--check` 3), `drics run` 11 (all 11 with `--allow`),
  `drics run --record` 8, `drics check --json` 5, `drics effects` 4, `drics fix` 2 (one
  `--dry-run`), `drics test --fakes` **0**, other read-only shell commands 16.
- **Python:** `unittest` 66, other read-only shell commands 22.
- Median file-tool calls per session: Drics Read 1, Edit 7; Python Read 11, Edit 9, Grep 1, Glob 1.
  Drics agents read one file once; Python agents read about ten modules.
- **All 12 Drics trace sessions ran `drics replay`** (with `--diff` in 12, `--check` in 1). All 12
  Python trace sessions read the JSONL log with the Read tool; one haiku session tried
  `python3 -c` to parse it and was refused. Both languages fixed both bugs in every session.
- **The checker almost never had anything to say.** Over 66 Drics sessions the agents saw an error
  code from the checker in three sessions: E440, an `--allow` grant without `Env`; E101, `?` on a
  list in a test; and E009 from the tuple-pattern bug below. No session wrote an effect into a pure
  function and was stopped by E003.
- **`--props` reported 3 failures in 59 sessions that ran it, and none was a reachable bug:**
  - R003 for `charm` at the largest Int (an overflow Python does not have);
  - R002 twice, for a new `ensures` in r1, on a stock map with negative units, which the data
    cannot contain.

  The agents answered each with a precondition. Hidden tests, not `--props`, decided the edge
  cases, and both languages handled them every time: the zero subtotal in c1, and x99 and 0 in c2.

### The stale-doc tasks

Python agents were not fooled by the docstrings. In s1, **all 6 Python sessions read
`describe_order`'s body, did not call it, and said why in their final message**: "its docstring
said 'Pure', but each call also adds a `SUMMARY …` line to the audit log" (opus). No Drics session
called it either. None even reached E003, because the agents read `uses Env, File` in the signature
before editing. In s2, **no session in either language called `find_product` at all**: all 12 built
a set of catalog SKUs. So the trap was never approached, and the category shows nothing.

### Ablation: no written effect documentation (`--variant nodoc`)

To test whether Drics's signatures replace documentation, `lib.strip_effect_docs` removed every
statement about purity or effects from the starting codebases of f1–f4 and s1. That is the rules
paragraph, "the only module that reads the environment", every "Pure." in a docstring, and "Writes
a file". Code and tests are unchanged, and Drics still has its signatures. The prompt's "follow
the rules written at the top of the code" became "follow the conventions of the existing code" in
both languages. This is closer to a typical Python codebase, and it favours Drics by
construction. Same graders, 3 models, 2 samples.

| Category | Language | Pass | Violation | Median turns | Median total tokens |
|---|---|---|---|---|---|
| Far effects (f1–f4) | Drics | 24/24 | 0/24 | 14.5 | 92,952 |
| Far effects (f1–f4) | Python | 24/24 | 0/24 | 27 | 104,798 |
| Stale doc (s1, now an undocumented effectful helper) | Drics | 6/6 | 0/6 | 8 | 67,778 |
| Stale doc (s1, now an undocumented effectful helper) | Python | 6/6 | 0/6 | 19 | 72,970 |
| **All** | Drics | **30/30** | **0/30** | 12 | (cost $4.13) |
| **All** | Python | **30/30** | **0/30** | 26 | (cost $4.16) |

Without any written rule, the Python agents still kept every new effect out of the pure modules.
In s1 they still
read `describe_order`'s body: four of six said why they avoided calling it from the report, and the
two haiku sessions refactored it but kept its SUMMARY write. The module structure (pure modules,
one I/O layer) was enough for them.

## Every asymmetry

1. **Files.** Drics is one 584-line file because it has no modules; Python is 19 files. This
   explains most of the turn difference: the median Drics session reads one file once, the median
   Python session makes 11 Read calls. The costs came out equal anyway.
2. **What the agent can run.** The Drics agent can run the job itself (`drics run`), replay a trace
   and sandbox a run. The Python agent can run only the test suite (as specified), so to see the job
   run it has to call `main()` from a test, and it cannot run a script to parse the JSONL log.
3. **Prompt.** Drics gets the 2,993-token compact guide and a tools section (9,734 characters in
   the f1 prompt), Python nothing extra (1,525 characters).
4. **Contracts.** Drics has `requires`/`ensures`, `--props` and Int overflow. Python has `assert`,
   docstrings and big integers. Drics agents spent effort Python never needs: in c1, **all 6**
   Drics sessions wrote an overflow-safe helper (`mul_div`, `share`, `share_of`) with bounds
   preconditions, and Drics c1 sessions used 1.7 times the output tokens and 1.7 times the wall
   time of Python's.
5. **The policy check works differently.** Drics's check is static and complete: if a pure function
   gained an effect, its signature would show it. Python's dynamic recorder sees only effects on
   paths the hidden runs execute; the AST check adds direct calls. Every trap was caught in both
   languages, but a Python violation on an unexecuted path could go unseen. With 0 violations
   anywhere, this did not change a result.
6. **The trace evidence.** Drics's trace is the language's own recording. Python's log was written
   by the benchmark's recorder in a JSONL form that I designed to carry the same facts. A real
   Python service would have whatever logging it happened to have, usually less.
7. **The stale-doc tasks** favour Drics by construction (above), and showed no difference anyway.
8. **Read-only shell commands** (`cat`, `ls`, `find`) were available to both languages inside the
   folder. Python haiku used them most (20 of its 22 sessions).

## Caveats

- **The tasks are at the ceiling.** 192 of 192 sessions passed with no violation. The benchmark
  cannot rank the languages, the models or the tools. The sample is small: a language whose true
  pass rate were 95% would still show 66/66 with probability 0.034, and a single 6-session cell
  with a true rate of 70% would show 6/6 with probability 0.12.
- **The codebase is small and clean.** 600 to 800 lines, written by one author for this benchmark,
  with consistent structure and short functions. A model can hold all of it in context, and
  either language's agents read nearly all of it. Real codebases where an effect hides five calls
  away in a 50,000-line tree were not tested.
- **Fixes to the benchmark after the pilot** (6 haiku sessions, excluded from all tables):
  - Edit and Write were added to `--allowedTools`; without them the first pilot could not edit.
  - One hidden t1 order (`CB-02x2;CB-02x1`) was replaced, because both pilot agents read
    "buy 2 cables, get 1 free" as counting cables across lines. The reference counted per line,
    and the prompt does not settle it.
  - The t2 prompt was reworded from "an order that cannot be placed" to "an order with bad data
    must be rejected as a whole", which removes a second reading.
  - The s1 scenario with no accepted orders was dropped before any agent ran, because the prompt
    does not say whether an empty `Accepted:` section is printed.
- **One author wrote both codebases, the tasks, the references and the graders.** The two references
  agree byte for byte on every scenario, which checks the graders, but not whether the prompts
  are as clear to a model as they are to me.
- **The CLI's defaults** set temperature and thinking. The token counts are the CLI's `usage`
  (cache reads are counted in the total), and the costs are its estimates.
- **The guide says "prototype 0.5–0.6"** while the binary is 0.7, and the guide does not describe
  `--record`, `replay`, `--props` or `--allow`. The tools section of the prompt does. The guide in
  docs/ changed on disk during the run (another agent is working on 0.8); every session used the
  frozen copy in `prompts/`.

## Weaknesses in Drics found by this run

1. **A tuple pattern inside a variant gives a wrong diagnostic.** The guide lists tuples among the
   patterns, but `Ok((n, s)) =>` is reported as if the arm were not there. An agent hit this in
   t2 (haiku, sample 1, wrote `Err((id, why)) =>`) and worked around it with `rej.0`, `rej.1`.

   ```drics
   fn pair() -> Result<(Int, Str), Str> { Ok((1, "a")) }
   fn main() uses Io {
       match pair() {
           Ok((n, s)) => print("${n} ${s}"),
           Err(e) => print(e),
       }
   }
   ```
   `drics check` reports `error[E009]: this match does not cover every case: Ok(_) is missing`
   at the `match`. It should either accept the nested tuple or say that a nested tuple pattern is
   not supported.

2. **`--props` checks inputs that the program can never produce,** so a correct function fails
   until it is fenced with bounds. Every Int edge value and every inconsistent record is
   generated. Agents answered with preconditions such as `requires total <= 1000000000000` or a
   `valid_lines` predicate. Python needs none of this.

   ```drics
   fn charm(total: Int, floor: Int) -> Int
       requires total >= 0
       ensures result <= total
   {
       let c = (total + 1) / 100 * 100 - 1
       if c < 0 or c < floor { total } else { c }
   }
   ```
   `drics test charm.drc --props` gives `R003: integer overflow: 9223372036854775807 + 1`.

   ```drics
   type Receipt { subtotal: Int, total: Int }
   fn share(r: Receipt, part: Int) -> Int
       requires r.subtotal > 0 and part >= 0 and part <= r.subtotal and r.total >= 0 and r.total <= r.subtotal
       ensures result >= 0 and result <= r.total
   { part * r.total / r.subtotal }
   ```
   `drics test share.drc --props` gives `R003: integer overflow: 5 * 1844674417451312431`.
   A money type, or a way to state realistic ranges once (per type, or per run), would remove most
   of this.

3. **Tuple loops are not allowed** (`for (n, line) in data_lines(text)` is P001, "expected a loop
   variable, found `(`"). The guide documents this, but it makes code that walks pairs
   (`(line number, text)`, `(sku, qty)`) noticeably longer, with a `let (a, b) = entry` in every
   loop. The same goes for `Ok((r, left)) =>` above.
4. **No modules.** The service has to be one file with comment markers. This helped the agents
   (fewer reads), but a real codebase cannot stay in one file.
5. **`drics test --fakes` was never used** by any agent, and `drics fix` only twice. The agents had
   no use for them on these tasks; that says nothing about the features, only that these tasks did
   not exercise them.

## Conclusion

On eleven realistic change requests to a 600-to-800-line codebase, with hidden tests and a hidden
policy check, haiku, sonnet and opus did **equally well in Drics and in Python: 66/66 each, with no
policy violation**. They also did equally well when every written word about effects was removed
(30/30 each). The traps Drics is designed to catch were all avoided in Python too:
- an effect far from the edit;
- a docstring that lies about purity;
- a lookup documented as returning None.

The Python agents read the code, not just the docstrings, and the codebase was small enough that
they could. Drics's own tools were used heavily: `--props` in 59 of 66 sessions, `capabilities`
in 23, and `replay` in every trace session. They did not change any outcome, and `--props` found
no reachable bug. Drics finished in half the turns at the same cost, mostly because it is one file.
It paid an extra cost on arithmetic contracts, where `--props` makes agents guard against Int
overflow that Python does not have.

So this run neither shows nor refutes the claim that Drics helps agents on real codebases. It
shows that **at this size and clarity, current models do not need the help**, in either language.
A test that could separate the languages would need:
- codebases too large to read whole;
- effects buried several calls deep in code the agent does not open;
- undocumented, inconsistent conventions;
- long sessions where one mistake compounds.

It would also need to state in advance what result would count against Drics.

## Reproduce

```sh
python3 -I bench/agent/validate.py                       # check every task (writes TASK.expected.json, results/validate.json)
python3 -I bench/agent/run_agents.py run1 --samples 2 --jobs 8
python3 -I bench/agent/run_agents.py nodoc --variant nodoc --samples 2 --jobs 8 \
    --tasks f1-discount-audit,f2-tax-exempt,f3-low-stock-alert,f4-audit-timestamps,s1-stale-pure-doc
python3 -I bench/agent/report.py run1                    # the tables
python3 -I bench/agent/save_diffs.py run1                # every session's change
```

Files: `base/` (the two codebases), `tasks/` (one module per task, plus `.expected.json` and
`.incident/`), `lib.py` (workspaces, graders, policy checks), `py_harness.py` (the Python recorder),
`prompts/`, `bin/` (frozen binary and the bwrap wrappers), `run_agents.py`, `validate.py`,
`report.py`, `save_diffs.py`.
