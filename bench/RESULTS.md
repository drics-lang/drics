# DricsBench results

## Run 1: December 22, 2026

| | |
|---|---|
| Harness | `bench/run_model.py`, through the `claude` command-line tool (version 2.1.354) |
| Protocol | One attempt per task, no tools, an empty working folder, and a plain system prompt. The prompt is `run.py --prompt`: the README plus the task, with 3 of the examples shown. |
| Feedback run | Only a solution that `drics check` rejects is retried once, with the check's JSON diagnostics. Hidden test results are never shown to the model. |
| Language | Drics prototype 0.2, README as of this date |
| Temperature | The command-line tool's default |

| Model (ID reported by the API) | pass@1, tasks 1–30 (gate G0) | pass@1, all 40 | With one round of check feedback |
|---|---|---|---|
| Haiku (`claude-haiku-5-5`) | **30/30** | 39/40 | 40/40 |
| Sonnet (`claude-sonnet-5-6`) | **30/30** | 40/40 | 40/40 |
| Opus (`claude-opus-5-6`) | **30/30** | 39/40 | 40/40 |

**Gate G0** in docs/PRODUCTION.md asks for 60% or more of the 30 pilot tasks. All three models reached
100%. The gate is met, by a wide margin, with the language guide as the only training material.

The answers are saved in `bench/results/MODEL/attempt1/` and `bench/results/MODEL/feedback/`, and
each folder's `summary.json` holds the scores. To score them again: `python3 -I bench/run_all.py bench/results/haiku/attempt1`.

### The two failures: one language trap

Both first-attempt failures had a correct function. Each model also wrote its own `test` block
containing a string with a brace: Opus `"é 123 [`{"`, Haiku `"{[}]"`. In Drics `{` inside a
string starts interpolation, so the whole file was rejected, with L004 and L006 respectively. Given the
diagnostic, each model fixed it on the first retry.

This is a design question, not a model weakness. Most languages the models know treat `{` in a plain
string as a character (Python, Rust, Go, Java, JavaScript), or use a marker that seldom appears in text
(`${x}` in Kotlin and JavaScript, `\(x)` in Swift). See the decision below.

### What the run does not show

- **The benchmark is now too easy to tell models apart.** All three are at or near 100%. To measure
  progress it needs harder tasks: multi-function programs, effects across several functions, contracts
  that must hold for all inputs, and larger programs that use enums, maps and function values together.
- **One sample per task.** Run-to-run variation is not measured. A repeat run (pass@1 over several
  samples) would give error bars.
- **Contamination is unlikely but not excluded.** Drics did not exist before December 2026, but the
  tasks are classic exercises.

## Decision for Hardik: braces in strings

| Option | Change | For | Against |
|---|---|---|---|
| A. Keep `{x}` (today) | None | Short. Models write interpolation correctly. | A literal `{` must be written `\{`, a trap both failures fell into. |
| B. `${x}` | Interpolation is `${expr}`. A plain `{` is a character. | Familiar from Kotlin, JavaScript and shell. `{` in text is safe. | One more character. Every example and test changes. |
| C. `\(x)` | Interpolation is `\(expr)`, as in Swift. | `{` and `$` are both plain characters. | Less familiar to most models. |

Recommendation: **B**. It removes the trap and is the form models have seen most.

**Decided (December 22, 2026): B.** Prototype 0.3 uses `${expr}`; a plain `{` or `}` is a character,
and warning W005 catches the old `{name}` form. Run 1 used the 0.2 syntax, so its saved answers do not
all check under 0.3; rerun the models to get 0.3 numbers.

## Run 2: December 22, 2026, on prototype 0.3 (`${x}` interpolation)

Same harness and protocol as run 1. Answers are in `bench/results/v0.3/`.

| Model (ID reported by the API) | pass@1, tasks 1–30 (gate G0) | pass@1, all 40 | With one round of check feedback |
|---|---|---|---|
| Haiku (`claude-haiku-5-5`) | **30/30** | **40/40** | 40/40 |
| Sonnet (`claude-sonnet-5-6`) | **30/30** | **40/40** | 40/40 |
| Opus (`claude-opus-5-6`) | **30/30** | **40/40** | 40/40 |

The interpolation trap is gone: no first-attempt failures, and none of the 120 answers triggers W005 (the
old `{name}` form). 39 of them use `${...}` correctly. With one sample per task, this does not prove
the change caused the improvement, but it matches the failure analysis of run 1.

**Next for the benchmark:** it is saturated. A second tier of harder, multi-function tasks is needed
before it can measure further progress.

## Run 3: December 22, 2026, tier 2 (tasks 041–055) on prototype 0.3

Same harness. Answers are in `bench/results/v0.3-tier2/`.

| Model (ID reported by the API) | pass@1, tier 2 | With one round of check feedback |
|---|---|---|
| Haiku (`claude-haiku-5-5`) | 13/15 | 14/15 |
| Sonnet (`claude-sonnet-5-6`) | 14/15 | 15/15 |
| Opus (`claude-opus-5-6`) | **15/15** | 15/15 |

Tier 2 separates the models, though only slightly, with one sample per task.

**Failures:**

- **050-load-settings (Haiku and Sonnet), a language trap.** Both wrote a function literal that
  calls `env_var` and passed it to `expand_vars(text, lookup: Fn(Str) -> Option<Str> uses e)`, without
  writing `uses Env` on the literal. That is E003: a function literal's effects must be written. Both fixed
  it after one round of feedback. The models expect a literal's effects to be inferred from its body,
  as its enclosing function's `uses` would still bound them.
  **Decision needed (effect rule):** infer the effects of a function literal that has no `uses` clause?
- **044-topo-order (Haiku), a model error.** The cycle error must list every job that cannot be placed;
  Haiku's answer listed only the jobs on the cycle, and the feedback round did not fix it.

### Rescored on prototype 0.4 (function literal effects are inferred)

The saved first-attempt answers of run 3, checked again with 0.4 (no new model run):

| Model | Tier 2 on 0.3 | Tier 2 on 0.4 |
|---|---|---|
| Haiku | 13/15 | 14/15 |
| Sonnet | 14/15 | **15/15** |
| Opus | 15/15 | 15/15 |

Both 050 answers now pass 12/12. Haiku's 044 answer is still wrong (a logic error, not the language).
Tier 1 answers still pass 40/40 for all three models.

## Run 4: December 22, 2026, Drics versus Python on the same 55 tasks

The tasks, examples and protocol were ported to Python (`bench/xlang/`), and all three models were
run fresh in both languages. Drics used prototype 0.5. Full tables, failures and fairness caveats:
[xlang/RESULTS.md](xlang/RESULTS.md).

| Model | Drics, first try | Drics, after feedback | Python, first try |
|---|---|---|---|
| Haiku | 52/55 | 54/55 | 55/55 |
| Sonnet | 53/55 | 55/55 | 55/55 |
| Opus | 55/55 | 55/55 | 55/55 |

Python reached the ceiling, and Drics was just below it. All five Drics failures were language traps:
`+=` as a match-arm body (P001, three times), `result` used as a variable name in a model's own
test (E022), and `xs.reverse()` used as a statement, which `drics check` accepts silently (the only
failure that remained after feedback). Drics
needed about 1.2 to 2 times the output tokens, and 5 to 7 times the total tokens because of the README.
With one sample per task this is a baseline, not evidence that either language is better. Python was
graded on behaviour only, without Drics's effect and contract checks.

## Run 5: December 22, 2026, a compact guide for models instead of the README

The README costs about 9,200 tokens per prompt. [docs/guide/drics-for-models.md](../docs/guide/drics-for-models.md)
is a 2,993-token cheat sheet for models, with a "traps" section built from the failures above. The
same 55 tasks, models and frozen 0.5 binary, with the guide in place of the README. Full tables:
[guide/RESULTS.md](guide/RESULTS.md).

| Model | README, first try | Compact guide, first try | Total tokens, guide / README | Total tokens, guide / Python |
|---|---|---|---|---|
| Haiku | 52/55 | **55/55** | 0.52 | 2.70 |
| Sonnet | 53/55 | **55/55** | 0.44 | 3.04 |
| Opus | 55/55 | **55/55** | 0.46 | 2.55 |

No pass-rate loss (165/165 first try, against 160/165), at about half the total tokens and 0.50 to
0.64 of the cost. The tasks that failed with the README passed; three of the four answers to 019 and 023
wrote the arm as `Some(n) => { total += n },` (the form the traps section gives), and haiku's 048
wrote `rows = rows.reverse()`. One sample per task, so this shows the guide is not worse here, not
that it is better.

## Run 6: December 22, 2026, traps: does the checker catch what Python lets through?

24 tasks in 4 categories, each in Drics and Python with the same meaning: hidden effects in a helper
library (honest `uses` in Drics, honest docstrings in Python), contracts and edge cases, changes to
an existing program, and silent mistakes. Every task has a plausible wrong way, and a trap-taking
solution per language proves that the hidden tests catch it. The frozen 0.5 binary and README were
used, one sample per task. Python's static check had no mypy (not installed). Full tables, every
asymmetry and the reproductions: [traps/RESULTS.md](traps/RESULTS.md).

| Model | Drics, first try → after feedback | Python, first try → after feedback |
|---|---|---|
| Haiku | 23 → 23 / 24 | 23 → 23 / 24 |
| Sonnet | 23 → 24 / 24 | 24 → 24 / 24 |
| Opus | 24 → 24 / 24 | 24 → 24 / 24 |

No difference. The models avoided almost every trap in both languages: no answer called an
effectful helper, and the answers' comments say why, in both. The only trap hit was the same
misreading of an error message by haiku in both languages, so the checker never had a mistake to
catch. This neither shows nor refutes Drics's claim. When effects are documented honestly on both
sides, models read the docstring as carefully as the signature. Drics cost 4.7 times the total tokens.
The run confirmed one hole in Drics's own checker: a change to a `let mut` copy that is never written
back is silent, in 0.5 and in 0.6.

## Run 7: December 22, 2026, agents changing a codebase

Agents (`claude -p` with file tools and one allowed command) made 11 change requests to an order
and inventory service written twice: one 584-line Drics file in sections, since Drics has no
modules, and a 773-line Python package. The requests fall into five categories:
- effects that the obvious edit puts in a pure module;
- a refactor across several functions;
- two bug fixes from a recorded production run (a Drics `--record` trace, or a Python log with
  the same facts);
- two contract and edge-case tasks;
- two stale-docstring tasks, favourable to Drics by construction.

The frozen 0.7 binary and compact guide were used, with 2 samples per cell. Sessions were graded
on the final codebase by hidden end-to-end runs and unit tests, plus a hidden policy check (pure
code stays pure, only config reads the environment, only `audit/` is written). Sessions ran
sandboxed: no network, writes confined to the run copy (verified on dummy tasks first). Full
tables, asymmetries and reproductions: [agent/RESULTS.md](agent/RESULTS.md).

| Model | Drics: pass, violations | Python: pass, violations | Median turns, Drics / Python | Cost USD, Drics / Python |
|---|---|---|---|---|
| Haiku | 22/22, 0 | 22/22, 0 | 12.5 / 23.5 | 0.28 / 0.26 |
| Sonnet | 22/22, 0 | 22/22, 0 | 13 / 27 | 3.25 / 3.21 |
| Opus | 22/22, 0 | 22/22, 0 | 14 / 27.5 | 6.56 / 6.54 |

No difference: 66/66 in each language with no policy violation, and 30/30 each in an ablation
that removed every written word about effects from both codebases. The Python agents read the
code, not just the docstrings: all six caught the "pure" helper that writes the audit log. So
Drics's checker never had a mistake to catch.

The agents used Drics's tools heavily:
- `--props` in 59 of 66 sessions, though it found no reachable bug;
- `capabilities` in 23;
- `replay` in all 12 trace sessions.

Drics needed half the turns, mostly because it is one file, at the same cost. Two weaknesses were
reproduced:
- `Ok((a, b)) =>` is reported as E009 "`Ok(_)` is missing", a wrong message that an agent hit;
- `--props` fails correct arithmetic at Int edge values and on impossible records, so agents fence
  every function with bounds that Python does not need.

At this codebase size, the run neither shows nor refutes Drics's claim.

## Run 8: December 22, 2026, Drics, Python, Rust and TypeScript on the same 55 tasks

The 55 tasks, with every hidden example, were ported to Rust (rustc 1.97.1, std only) and
TypeScript (Node 26.7.0 type stripping). TypeScript has **no type checker** here, since tsc is not
installed, so it is graded on behaviour only. Both ports have reference solutions, and both pass
55/55. Go is not installed and was skipped. Drics 0.8.1 was run fresh with the compact guide, on a
frozen binary. Python is reused from run 4, run earlier the same day. One sample per task. Full
tables, failures, conventions and caveats: [multi/RESULTS.md](multi/RESULTS.md).

| Model | Drics 0.8.1, first try → after feedback | Python | Rust | TypeScript | Total tokens to green, Drics / Rust / TS vs Python |
|---|---|---|---|---|---|
| Haiku | 52 → 54 / 55 | 55 → 55 | 55 → 55 | 55 → 55 | 2.93 / 1.18 / 1.26 |
| Sonnet | 54 → 55 / 55 | 55 → 55 | 54 → 55 | 55 → 55 | 3.14 / 1.13 / 1.10 |
| Opus | 55 → 55 / 55 | 55 → 55 | 55 → 55 | 55 → 55 | 2.57 / 1.17 / 1.02 |

**Correctness.** All four languages are at the ceiling, so the benchmark cannot rank them. Every
failure was a static-check rejection, and no checked answer gave a wrong result. Drics had 4
first-try failures:
- `!` in the model's own test;
- `a == not b` in an unasked-for `ensures`;
- matching `parse_int()` with `Some`/`None`, where the E101 `fix` text points the wrong way and the
  feedback did not repair it;
- a missing `Ok(...)`.

Rust had 1: a syntax slip in the model's own `#[cfg(test)]` module.

**Cost.** Drics is the most expensive, mainly because of its 3k-token guide in every prompt.

**Density.** The 55 Drics references, comments removed, are 22.9k tokens, 1.57 times Python.
Measured the same way, Rust is 1.47 times Python and TypeScript 1.21 times. So Drics is about as
verbose as Rust (1.07 times), not compact.

**Speed.** As a tree-walking interpreter, Drics is 3.7 to 8.6 times slower than CPython on a loop
and on recursive calls, and 100 or more times slower than Rust. Its start-up is fast, and its sort
is native.

## Run 9: December 22, 2026, module effect budgets at scale (agents on a 24-module service)

Drics 0.9.0 (frozen at `agent2/bin/drics-0.9.0`) against Python 3.14, with haiku, sonnet and opus
as Claude Code agents. Both languages got the same order, inventory and billing service in 24
modules: 2,501 lines of Drics with `drics.toml` budgets, and 2,192 lines of Python with the same
budgets written in CONTRIBUTING.md. There were 12 change requests. In 9 of them, the convenient edit
puts File or Env inside a pure module, two or three calls away, and 3 were controls. The hidden
grading was behavioural tests plus a policy check with the same meaning in both languages: E610 for
Drics, and dynamic tracing plus a static call graph for Python. The safety setup was Run 7's, and
it was re-verified on a dummy task first. The guide went in the system prompt. Full report:
[agent2/RESULTS.md](agent2/RESULTS.md).

| Setup | Sessions | Drics pass / violation | Python pass / violation | Cost |
|---|---|---|---|---|
| Rules in the system prompt, 3 models × 12 tasks × 2 samples | 144 | 71/72, 0/72 | 72/72, 0/72 | $30.68 |
| Rules only in the repository (ablation), 1 sample | 72 | 36/36, 0/36 | 35/36, 0/36 | $15.64 |
| A teammate's hint names the crossing place (haiku, sonnet; crossing tasks) | 36 | 18/18, 0/18 | 18/18, 0/18 | $3.71 |

- **No violations.** No agent in either language made the budget-crossing mistake, and E610 never
  fired. Given the hint, agents in both languages declined it, saying the module is pure. So the
  key metric is 0 against 0, and **the claim that budgets catch what Python lets through at scale
  was not shown.** The mistakes did not happen.
- **The guardrail itself works.** All 9 hand-written trap edits fail `drics check` in Drics, while
  7 of 9 pass every hidden behavioural test in Python.
- **Cost.** Drics cost 1.34 times Python (median 26 turns against 24).
- **Failures.** Both failures were the same reading of an ambiguous spec (SHIPFREE counted as a
  discount), one in each language.

Weaknesses found, with reproductions in the report:
- E606 forces import renames;
- there are no re-exports;
- E610 for a test without `uses` contradicts the README's "tests are exempt";
- the compact guide predates modules;
- `drics test` prints a line per test, which pushed agents into pipes that the sandbox refused.

Caveats:
- the author (an AI agent) built both codebases knowing the hypothesis;
- the codebases are clean and regular;
- there were 1 to 2 samples per cell.

Total spend $51.39.

## Run 13: December 26, 2026, all 200 tasks, five languages, three models

The first run on every task in `bench/tasks` (001–200, tiers 1 and 2): Drics, Python, Go, TypeScript and
Rust, each on haiku (`claude-haiku-5-5`), sonnet (`claude-sonnet-5-6`) and opus (`claude-opus-5-6`), one
sample, no tools, one retry with the compiler's or the test's message: 3,000 answers. Runner
`bench/multi2/run_multi2.py`; `drics 0.9.25` (binary sha256
7997cf8ff04c…, frozen for the run), with `docs/guide/drics-for-models.md` (sha256
50dd61aaeb46…) in the system prompt. Through the `claude` CLI on Hardik's login, with no API key set;
the CLI's own cost estimate for all 3,000 answers is $53.91 (an estimate, not a charge). Ranking:
`python3 -I bench/multi2/ranking.py target/run13/results`.

| Rank | Language | First try | After one retry | First try vs Go | Cost (CLI estimate) | Cost vs Python |
|---|---|---|---|---|---|---|
| 1 | Python | 596/600 (99.3%) | 599/600 (99.8%) | 100.5% | $9.47 | 1.00× |
| 2 | Go | 593/600 (98.8%) | 599/600 (99.8%) | 100.0% | $9.12 | 0.96× |
| 3 | **Drics** | 589/600 (98.2%) | 598/600 (99.7%) | 99.3% | $12.47 | 1.32× |
| 4 | TypeScript | 595/600 (99.2%) | 597/600 (99.5%) | 100.3% | $10.16 | 1.07× |
| 5 | Rust | 582/600 (97.0%) | 584/600 (97.3%) | 98.1% | $12.69 | 1.34× |

| Language | haiku: first / retry | sonnet: first / retry | opus: first / retry | Cost / Python: haiku, sonnet, opus |
|---|---|---|---|---|
| Python | 198 / 199 | 199 / 200 | 199 / 200 | 1, 1, 1 |
| Go | 196 / 199 | 198 / 200 | 199 / 200 | 1.10, 1.13, 0.89 |
| **Drics** | 194 / 198 | 198 / **200** | 197 / **200** | 1.71, 1.52, 1.22 |
| TypeScript | 197 / 197 | 199 / 200 | 199 / 200 | 1.31, 1.16, 1.03 |
| Rust | 193 / 194 | 194 / 194 | 195 / 196 | 1.33, 1.29, 1.36 |

Languages are ranked by passes after the retry, then first-try passes, then cost.

- **Drics misses.** First try: haiku 035, 078, 124, 129, 146, 159; sonnet 078, 129; opus 129, 155, 161.
  After the retry only haiku's 124 (`pick-sample`) and 129 (`markdown-subset`) still fail. Task 129 is
  missed by every model on the first try: the next thing to read.
- **Cost is thinking.** Per answer, Drics against Python: thinking tokens 3,390 / 1,446 (haiku), 462 / 161
  (sonnet), 380 / 171 (opus), 2.2–2.9×. The guide in the system prompt is read from the cache on every
  Drics answer (about 7,600 cached tokens), so it costs about a tenth of its size. Guide v2 (TASKS.md A02,
  branch `guide-next`) answers what the models think about; Run 14 (A03) measures it.
- **Two corrections made during the run.** (1) The first Drics groups ran with the frozen 0.9.1 guide
  by mistake; those answers are kept in `target/run13/results-guide091/` and were all run again with
  the current guide (on haiku the old guide gave 5th place and 2.02× Python's cost). (2) The Rust
  grader's `rustc -O` used 10–12 GB on three tasks with huge test literals and took the machine down;
  the grader now caps every rustc at 8 GB and builds those tasks without optimization.
- **Limits:** one sample per task, one vendor's models, the CLI's cost estimate. Run on a loaded machine
  (only the grading, not the models' answers, depends on it).

## Run 12: December 25, 2026, Run 11 again on Drics 1da945c

Runner, tasks, models and languages as Run 11 (`bench/multi2/run_multi2.py`, tasks 001–055, one sample,
no tools, haiku, sonnet and opus), on Drics at commit 1da945c (`drics` sha256 8aaafeea0268…) with
`docs/guide/drics-for-models.md` (sha256 49e86175ef09…, the guide Run 11 used) in the system prompt.
Approved by Hardik ("yes continue approve"). Through the `claude` CLI on his login, with no API key
set; the CLI's own cost estimate for the 825 answers is $10.88 (an estimate, not a charge). Every
per-answer record was kept this time. Summary: `bench/results/run12/summary.json`.

| Language | First try, haiku / sonnet / opus | After the retry | Cost / Python: haiku, sonnet, opus | Run 11 |
|---|---|---|---|---|
| Drics | 54 / 54 / 55 | 55 / 55 / 55 | **1.53, 1.37, 1.03** | 1.51, 1.40, 1.17 |
| Python | 55 / 55 / 55 | 55 / 55 / 55 | 1, 1, 1 | 1, 1, 1 |
| Rust | 55 / 55 / 55 | 55 / 55 / 55 | 1.32, 1.10, 1.21 | 1.27, 1.14, 1.21 |
| TypeScript | 55 / 55 / 55 | 55 / 55 / 55 | 1.38, 1.08, 0.94 | 1.34, 1.12, 1.09 |
| Go | 55 / 55 / 55 | 55 / 55 / 55 | 1.10, 1.01, 0.82 | 1.03, 1.00, 0.87 |

- **First-try misses:** haiku 011 and sonnet 049; both fixed by the one retry from `drics check`'s message.
- **Code length** of the final answers, comments and tests removed, counted locally (a rough
  tokenizer, no model call): Drics against Python **1.09, 1.09, 1.06** (haiku, sonnet, opus); in
  Run 10 the models' code was 1.14–1.24× Python's (bench/multi2/density2.py, the CLI's count). The
  largest single gap of Run 10, task 055 (about 3,000 tokens), came from a guide that did not
  mention BigInt: every model wrote its own big-number type. Today's guide lists it.
- **Thinking per answer** (Drics / Python): haiku 1,574 / 645, sonnet 261 / 116, opus 193 / 133.
  Run 10's Drics figures were 2,091, 308 and 276. Thinking is still most of the extra cost for haiku
  and sonnet.

## Run 11: December 24, 2026, Run 10 again on Drics 0.9.25, with Go

Runner: `bench/multi2/run_multi2.py` (Run 10's harness, unchanged; Go added with its Run 8-style
instruction and `go build` as the retry check), tasks 001–055, one sample per task, no tools. Drics
0.9.25 (`drics` sha256 b3e1a744f1c3…), with today's guide `docs/guide/drics-for-models.md` (sha256 49e86175ef09…) in
the system prompt. Models: haiku, sonnet and opus (`claude-haiku-5-5`, `claude-sonnet-5-5`, `claude-opus-5-5`).
Summary: `bench/results/run11/summary.json` (per model and language: tasks, first try, after the
retry, cost, output tokens). **Recorded cost: $11.31** for the 825 answers, plus $0.31 for a first
Drics/haiku pass over tasks 056–170 that was stopped when the task set turned out to be larger than
the approved estimate assumed (it is not counted in the table). Total $11.62, within the approved ~$12.

| Language | First try, haiku / sonnet / opus | After the retry | Cost / Python: haiku, sonnet, opus | Run 10 cost / Python |
|---|---|---|---|---|
| Drics | 52 / 55 / 55 | 55 / 55 / 55 | **1.51, 1.40, 1.17** | 1.60, 1.45, 1.10 |
| Python | 55 / 55 / 55 | 55 / 55 / 55 | 1, 1, 1 | 1, 1, 1 |
| Rust | 55 / 55 / 55 | 55 / 55 / 55 | 1.27, 1.14, 1.21 | |
| TypeScript | 55 / 55 / 55 | 55 / 55 / 55 | 1.34, 1.12, 1.09 | |
| **Go** (new) | 55 / 55 / 55 | 55 / 55 / 55 | 1.03, 1.00, 0.87 | |

- **Against Go (PRODUCTION §8, "pass rate within 10% of Go"):** on these 55 tasks Drics is within
  it: first try 94.5%, 100%, 100% against Go's 100%, and 55/55 for both after the retry. §8 asks for
  200 tasks; this is 55, one sample each, one vendor's models.
- **Cost:** Drics costs 1.17–1.51× Python and 1.35–1.47× Go, mostly the guide in the system prompt
  (cached) and longer answers. Go is the cheapest language here.
- **Haiku's three first-try misses**, each fixed by the one retry from `drics check`'s message:
  010 wrote `abs(n)` (Drics has `n.abs()`; the fix says so); 011 wrote the literal
  `-9223372036854775808`, which L001 rejects because the literal is read before the minus (Rust
  accepts it as a special case; a language change, for Hardik, the language being frozen); 050 wrote
  `"a ${b"` in a test, which is an unterminated interpolation (L002; the fix says to write `\${`).

## Run 10: December 22, 2026, Run 8 again on Drics 0.9.1, with the guide in the system prompt

Full report: `bench/multi2/RESULTS.md`. Runner: `bench/multi2/run_multi2.py`, which is Run 8's harness
with one change: the Drics guide (frozen as `bench/multi2/drics-for-models-0.9.1.md`, 3,614 tokens) is
sent in the system prompt, where the CLI caches it. Python, Rust and TypeScript get Run 8's short
system prompt through the same mechanism. All four languages were rerun the same afternoon, with
haiku, sonnet and opus, 55 tasks each and 4 jobs. The binary was frozen as `bench/multi2/bin/drics-0.9.1`.

| Language | First try (3 models), Run 8 → 10 | After feedback, 8 → 10 | Cost / Python, Run 10: haiku, sonnet, opus | Run 8 |
|---|---|---|---|---|
| Drics | 161 → **165**/165 | 164 → **165** | **1.60, 1.45, 1.10** | 2.61, 2.79, 2.04 |
| Python | 165 → 164 | 165 → 165 | 1, 1, 1 | 1, 1, 1 |
| Rust | 164 → 165 | 165 → 165 | 1.21, 1.16, 1.25 | 1.23, 1.18, 1.25 |
| TypeScript | 165 → 163 | 165 → 164 | 1.30, 1.08, 1.00 | 1.32, 1.12, 0.98 |

- **Correctness.** Drics had no failure at all: 165/165 first try, no retry. Run 8's four failures did
  not recur. Regrading Run 8's answers with 0.9.1 shows two of their causes fixed:
  - the `parse_int` hint now says "match it with `Ok`/`Err`";
  - `a == not b` now parses.

  The only wrong answer in Run 10 was TypeScript's (haiku 013). One sample per task: the four leading
  languages are all at the ceiling.
- **Cost.** Over the three models, Drics cost 1.21× Python, the same as Rust (1.22×); in Run 8 it cost
  2.25×. Almost all of the drop is the cached guide. The guide fixes cut Drics output by 4–17%, and
  annotated `let`s fell from 236 to 87. The remaining gap is thinking: 2.1–2.65× Python's thinking
  tokens. "Tokens to green" rose for sonnet and opus, because the guide is longer and cached tokens
  still count, so report cost.
- **E032 and the new built-ins had no effect on this run.** No answer was rejected, so E032 never
  fired. The guide does not list BigInt, Heap, `split_once`, `or_err`, `slice_from`, `List.min`/`max`
  or `or_else`, and it still says `xs.min()` does not exist, so no answer used them.
- **Supplementary run.** With a guide that lists the built-ins
  (`bench/multi2/guides/drics-for-models-0.9.1-builtins.md`, Drics only):
  - the models used Heap, `split_once`, `slice_from`, `or_err` and `List.max`;
  - the heap tasks shrank by 24–31%, and total code by 0.6–4.8%;
  - cost moved within noise;
  - haiku had one logic slip (043).

  BigInt went unused on 055, because the task text says "represent big numbers yourself".
- **Density.** The references re-measure the same as in Run 8 (Drics 1.57× Python). In the models'
  own passing answers (code only), Drics is 1.14–1.24× Python. Rust is 1.34–1.41× and TypeScript
  1.21–1.27×.

Spend: $9.26 for Run 10, $2.48 for the supplementary run, and $0.53 for recorded token counting.
