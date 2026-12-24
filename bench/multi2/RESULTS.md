# DricsBench in four languages, Run 10: Drics 0.9.1 against Python, Rust and TypeScript

## Run 10: December 22, 2026

This is Run 8 (`bench/multi/RESULTS.md`) run again on the same 55 tasks (tier 1: 001–040, tier 2:
041–055), with the same three models and the same graders. Two things changed: Drics 0.9.1 replaces
0.8.1, and the Drics guide moved into the system prompt. All four languages were rerun the same
afternoon, so no number is reused from an earlier run.

| | |
|---|---|
| Harness | `bench/multi2/run_multi2.py`. It imports `bench/multi/run_multi.py` (the Rust and TypeScript graders and prompts) and `bench/guide/run_guide.py` (`ask`, `solve`, the record format). Both are used unchanged. The only change is where the Drics guide goes. `claude` CLI 2.1.355, 4 parallel jobs per model and language. |
| Models (IDs reported by the API) | haiku = `claude-haiku-5-5`, sonnet = `claude-sonnet-5-6`, opus = `claude-opus-5-6` (the same IDs as Run 8) |
| Drics | 0.9.1. `target/release/drics` was copied to `bench/multi2/bin/drics-0.9.1` (sha256 `7e653c1f…`) before the run. All 55 Drics references pass with that copy (`bench/run_all.py`). |
| Drics guide | `docs/guide/drics-for-models.md` as it stood when the run started ("prototype 0.9", 8,196 characters, **3,614 tokens**; 0.8.1's was 6,969 characters and 3,076 tokens). It is frozen in `bench/multi2/drics-for-models-0.9.1.md` (sha256 `f81eebf2…`), and every record holds the hash. `bench/guide/check_guide.py` passes on it with the frozen binary. |
| Python, Rust, TypeScript | Python 3.14.7, rustc 1.97.1 (edition 2021, `-O`), Node.js 26.7.0 (type stripping, no type check). The graders, prompts and toolchains are Run 8's. |
| Protocol | As in Run 8. One prompt per task, with no tools and an empty folder. The model gets one retry, and only when the static check rejects its answer; hidden test results are never shown. One sample per task, at the CLI's default temperature and thinking. |
| Run times | 16:16–16:29 UTC. The models ran in parallel, and each model ran its languages in turn: Drics, Python, Rust, TypeScript. There were no CLI errors and no CLI retries. |
| Raw data | `target/multi2/results/LANG/MODEL/{attempt1,feedback,records}/`. `python3 -I bench/multi2/report.py` prints the tables below and writes `target/multi2/report.json`. |

### The prompts: the same mechanism for every language

Every call, first answer and retry alike, sends a system prompt with `claude --system-prompt`, as in
Run 8. Only the content differs by language. `python3 -I bench/multi2/run_multi2.py --print-prompts 019`
prints all eight prompts for a task; the output for task 019 is in `target/multi2/prompts-019.txt`.

| Language | System prompt | User message |
|---|---|---|
| Drics | `You are an expert programmer. You are writing code in Drics, a new programming language described in the user's message. Answer with the code only, in one fenced code block.`, then a blank line, then `<drics-guide>`, the guide, `</drics-guide>` (8,399 characters) | Run 8's message, with the guide block replaced by one sentence: `You are writing code in Drics, a new programming language. Its guide is in the system prompt. Use only features it describes.` Then the task, signature, examples and closing lines, unchanged. |
| Python | `You are an expert programmer. You are writing code in Python 3. Answer with the code only, in one fenced code block.` (116 characters) | Run 8's (run 4's), unchanged |
| Rust | `You are an expert programmer. You are writing code in Rust. Answer with the code only, in one fenced code block.` (112 characters) | Run 8's, unchanged |
| TypeScript | `You are an expert programmer. You are writing code in TypeScript. Answer with the code only, in one fenced code block.` (118 characters) | Run 8's, unchanged |

So Python, Rust and TypeScript get exactly what they got in Run 8, through the same mechanism. The
only difference between the languages is the guide's content.

The Drics system prompt is bench/cost's variant C3 unchanged, so it still says "described in the
user's message". The user message then says "Its guide is in the system prompt". No answer showed
any confusion over this.

### Main table: Run 8 against Run 10

"First try" is pass@1. "After feedback" allows the one retry. "Cost / Python" is the CLI's cost of
all calls, divided by Python's in the same run. "Tokens to green / Python" is Run 8's metric: every
token (input, cache write, cache read and output) spent until the first passing answer, summed over
the tasks. A task that never passed adds every token spent on it.

| Model | Language | First try, Run 8 → 10 | After feedback, 8 → 10 | Cost (USD), 8 → 10 | Cost / Python, 8 → 10 | Tokens to green / Python, 8 → 10 |
|---|---|---|---|---|---|---|
| haiku | Drics (0.8.1 → 0.9.1) | 52 → **55** | 54 → **55** | 0.1386 → 0.0880 | 2.61 → **1.60** | 2.93 → 2.73 |
| haiku | Python | 55 → 54 | 55 → 55 | 0.0531 → 0.0550 | 1 | 1 |
| haiku | Rust | 55 → 55 | 55 → 55 | 0.0653 → 0.0663 | 1.23 → 1.21 | 1.18 → 1.15 |
| haiku | TypeScript | 55 → 54 | 55 → 54 | 0.0702 → 0.0713 | 1.32 → 1.30 | 1.26 → 1.23 |
| sonnet | Drics (0.8.1 → 0.9.1) | 54 → **55** | 55 → 55 | 1.5153 → 0.8036 | 2.79 → **1.45** | 3.14 → 3.29 |
| sonnet | Python | 55 → 55 | 55 → 55 | 0.5429 → 0.5558 | 1 | 1 |
| sonnet | Rust | 54 → 55 | 55 → 55 | 0.6390 → 0.6447 | 1.18 → 1.16 | 1.13 → 1.11 |
| sonnet | TypeScript | 55 → 55 | 55 → 55 | 0.6077 → 0.5990 | 1.12 → 1.08 | 1.10 → 1.08 |
| opus | Drics (0.8.1 → 0.9.1) | 55 → 55 | 55 → 55 | 2.9861 → 1.6152 | 2.04 → **1.10** | 2.57 → 2.82 |
| opus | Python | 55 → 55 | 55 → 55 | 1.4650 → 1.4643 | 1 | 1 |
| opus | Rust | 55 → 55 | 55 → 55 | 1.8256 → 1.8274 | 1.25 → 1.25 | 1.17 → 1.17 |
| opus | TypeScript | 55 → 54 | 55 → 55 | 1.4399 → 1.4716 | 0.98 → 1.00 | 1.02 → 1.04 |

Every count is out of 55. Run 8's numbers are recomputed from its records by `bench/multi2/report.py`,
and they agree with `bench/multi/RESULTS.md`.

All three models together, 165 answers per language:

| Language | First try, Run 8 → 10 | After feedback, 8 → 10 | Retried in Run 10 | Wrong output on hidden tests, Run 10 | Cost (USD), Run 10 | Cost / Python, Run 10 |
|---|---|---|---|---|---|---|
| Drics | 161 → **165** | 164 → **165** | 0 | 0 | 2.5067 | **1.21** |
| Python | 165 → 164 | 165 → 165 | 1 | 0 | 2.0751 | 1.00 |
| Rust | 164 → 165 | 165 → 165 | 0 | 0 | 2.5385 | 1.22 |
| TypeScript | 165 → 163 | 165 → 164 | 1 | 1 | 2.1419 | 1.03 |

Over the three models, Drics cost 4.64 dollars in Run 8 and 2.51 in Run 10, a drop of 46%. Python's
cost hardly moved: 2.06 dollars in Run 8 and 2.08 in Run 10.

### The full figures for Run 10

| Model | Language | First try | After feedback | Retried | Median output tokens, 1st answer | Median thinking, 1st answer | Median prompt tokens | Tokens to green | Cache write | Cache read | Output, all calls | Cost (USD) | Cost / Python |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | Drics 0.9.1 | 55/55 | 55/55 | 0 | 1,297 | 884 | 4,723 | 414,461 | 62,777 | 204,883 | 146,691 | 0.0880 | 1.60 |
| haiku | Python | 54/55 | 55/55 | 1 | 710 | 246 | 1,098 | 151,998 | 68,195 | 1,079 | 82,612 | 0.0550 | 1.00 |
| haiku | Rust | 55/55 | 55/55 | 0 | 1,001 | 348 | 1,132 | 175,259 | 69,061 | 1,105 | 104,983 | 0.0663 | 1.21 |
| haiku | TypeScript | 54/55 | 54/55 | 0 | 1,249 | 595 | 1,174 | 186,962 (1 never green) | 71,672 | 1,241 | 113,939 | 0.0713 | 1.30 |
| sonnet | Drics 0.9.1 | 55/55 | 55/55 | 0 | 520 | 163 | 4,703 | 314,136 | 77,452 | 189,108 | 47,466 | 0.8036 | 1.45 |
| sonnet | Python | 55/55 | 55/55 | 0 | 301 | 0 | 1,076 | 95,556 | 66,476 | 0 | 28,970 | 0.5558 | 1.00 |
| sonnet | Rust | 55/55 | 55/55 | 0 | 500 | 0 | 1,109 | 105,897 | 68,901 | 0 | 36,886 | 0.6447 | 1.16 |
| sonnet | TypeScript | 55/55 | 55/55 | 0 | 279 | 0 | 1,153 | 103,038 | 71,758 | 0 | 31,170 | 0.5990 | 1.08 |
| opus | Drics 0.9.1 | 55/55 | 55/55 | 0 | 513 | 0 | 4,698 | 318,708 | 66,053 | 200,232 | 52,313 | 1.6152 | 1.10 |
| opus | Python | 55/55 | 55/55 | 0 | 603 | 0 | 1,073 | 113,089 | 66,311 | 0 | 46,668 | 1.4643 | 1.00 |
| opus | Rust | 55/55 | 55/55 | 0 | 885 | 0 | 1,107 | 132,735 | 68,791 | 0 | 63,834 | 1.8274 | 1.25 |
| opus | TypeScript | 54/55 | 55/55 | 1 | 489 | 0 | 1,151 | 117,587 | 73,197 | 0 | 44,278 | 1.4716 | 1.00 |

Uncached input was 2 tokens per call in every run. By tier, every cell was 15/15 on tier 2, first
try and after feedback. All the misses were on tier 1.

**Prices.** `bench/multi2/report.py` fits the CLI's `cost_usd` of every Run 10 call (220 or 221 per
model) to the four usage fields by least squares. The fit is exact (largest residual below 1e-16 USD).
Per million tokens (input / cache write / cache read / output, thinking included):
- haiku: $0.10 / $0.20 / $0.01 / $0.50;
- sonnet: $2 / $4 / **$0.10** / $10;
- opus: $4 / $8 / **$0.20** / $20.

These are bench/agent2's prices. The cache-read prices are half of those in bench/cost Part A, which
were fitted from a single cache read. Run 8 had almost no cache reads, so its costs are the same under
either price list.

**Where the money goes (Run 10, fitted prices).**

| Model | Language | Cache write | Cache read | Output | of which thinking | Total |
|---|---|---|---|---|---|---|
| haiku | Drics | $0.0126 | $0.0020 | $0.0733 | $0.0575 | $0.0880 |
| haiku | Python | $0.0136 | $0.0000 | $0.0413 | $0.0217 | $0.0550 |
| sonnet | Drics | $0.3098 | $0.0189 | $0.4747 | $0.1698 | $0.8036 |
| sonnet | Python | $0.2659 | $0 | $0.2897 | $0.0665 | $0.5558 |
| opus | Drics | $0.5284 | $0.0400 | $1.0463 | $0.3041 | $1.6152 |
| opus | Python | $0.5305 | $0 | $0.9334 | $0.1438 | $1.4643 |

With the guide cached, Drics's prompt now costs about what Python's does: within $0.001 for haiku and
$0.04 for opus, and $0.06 more for sonnet. **What is left of the gap is output, and mostly thinking.**
- haiku: the gap is $0.033, of which thinking is $0.036; the visible answer is slightly shorter.
- sonnet: the gap is $0.248; output accounts for $0.185 of it (thinking $0.103, visible answer $0.082).
- opus: the gap is $0.151; thinking is $0.160, and the visible answer is $0.047 *shorter* than Python's.

**"Tokens to green" got worse for sonnet and opus even though cost halved.** A cached guide still
counts as tokens: 3,614 per call, now read from the cache at a tenth of the price. The 0.9 guide is 538
tokens longer than 0.8.1's, so this metric rose. As bench/cost found, it does not show the caching
saving. **Use cost.**

### Failures

**Drics 0.9.1: none.** 165/165 first try. No Drics answer was retried, and none gave a wrong result.

The other languages' misses in Run 10:

| Model | Language | Task | First try | After feedback | Cause |
|---|---|---|---|---|---|
| haiku | Python | 015-withdraw | `SyntaxError line 32` | pass | A stray Markdown fence line was left at the end of its `__main__` test block. |
| haiku | TypeScript | 013-most-common-word | wrong output on 1 of 6 hidden examples | not retried (the check passed) | `most_common_word("a b b a")` returned `"b"`, not `"a"`: the tie-break was wrong. **The only wrong answer in Run 10.** |
| opus | TypeScript | 006-clamp | Node fails to load the file: `node:assert` has no export named `assert` | pass | It wrote `import { assert } from "node:assert"`. |

**What happened to Run 8's four Drics failures.** No Run 10 answer repeated them, and none was
retried. As a check that needs no model, Run 8's Drics answers were also regraded with the 0.9.1
binary (`bench/run_all.py`):

| Run 8 answer | 0.8.1 | 0.9.1 |
|---|---|---|
| haiku 019, `match s.parse_int() { Some(v) => …, None => … }` | E101 "expected `Result<Int, Str>`, found `Option<_>`"; fix: "handle `None` … or use `.unwrap_or(default)`" (the wrong way) | E101 "this value is a `Result<Int, Str>`, not an `Option`, so it is never `Some` or `None`"; fix: "match it with `Ok(x) =>` and `Err(e) =>`, or … `.ok()`". **The hint now points the right way.** It still fails, correctly. |
| sonnet 004, `ensures result.is_some() == not xs.is_empty()` | P001 "expected an expression, found `not`" | **Accepted, and passes all hidden tests**: `a == not b` now parses. |
| haiku 035, `expect !is_balanced(...)` in its own test | L007 "Drics uses `not`, not `!`"; fix "replace `!x` with `not x`" | The same message and fix. |
| haiku 025, a missing `Ok(...)` | E101, fix "wrap it: `Ok(x)`" | The same. |

Regraded with 0.9.1, Run 8's first answers score 52/55 (haiku), 55/55 (sonnet) and 55/55 (opus). Its
final answers score 54, 55 and 55. So 0.9.1 rejects none of the 330 Run 8 answers that 0.8.1 accepted.
That includes **E032**: none of them throws a result away.

### What changed, and why

Run 10 changed five things at once, and one sample per task cannot cleanly separate their effects.
This is what the data can and cannot attribute.

1. **The guide in the system prompt: almost all of the cost drop.** Drics's cache writes fell from
   236k–249k tokens per model to 63k–77k, and 189k–205k tokens per model were read back from the
   cache instead. Cache writes cost 2× input and cache reads 0.1×. This alone is the drop in prompt
   cost: for sonnet, from $0.96 to $0.33. bench/cost C3 measured the same effect on 0.8.1, where sonnet
   went to 1.40× and haiku to 1.84×. Run 10 gives 1.45× and 1.60×, and adds opus: **1.10×**, against
   bench/cost's estimate of ≤ 1.18×.
2. **The guide fixes: fewer type annotations, and somewhat less output.** Annotated `let` bindings in
   the final Drics answers fell from 76/77/83 (haiku/sonnet/opus, Run 8) to 28/3/56. 9 answers
   used `.map_err(...)?` (1 in Run 8) and 14 used `.ok_or(...)` (11). Output tokens over all calls fell:
   - haiku from 177k to 147k (−17%);
   - sonnet from 55k to 47k (−14%);
   - opus from 54.8k to 52.3k (−4%).

   Haiku's median thinking on a first answer fell from 1,248 to 884 tokens. Python's output in the
   same runs moved by −0.1% to +4.7%, so this is not a general drift in the models. Caching does not change output,
   so this part comes from the guide's content or from 0.9.1. With one sample, a change of 5–15% is
   only suggestive.
3. **The Run 8 bug fixes: real, but not exercised here.** The `parse_int` hint and `a == not b`
   are fixed (see the regrade above). No Run 10 answer hit them: no model matched `parse_int` with
   `Some`, and no `== not` was rejected. The guide now states `parse_int`'s return type, which may be
   why. The `!` message is unchanged, as shown above.
4. **E032: no effect on this run.** No Run 10 answer was rejected, so E032 never fired. Nor would it
   have rejected any Run 8 answer. Its value is protective: it turns into a retry the W007 trap that
   gave the one wrong answer of bench/cost's short-guide run (sonnet 027). Nothing in Run 10 tested
   that.
5. **The new built-ins: not measured by Run 10, because the guide does not mention them.** The frozen
   guide's built-ins table still lists 0.8.1's methods under "Methods (no others exist)", and its first
   line says "Nothing unlisted exists". So `BigInt`, `big`, `parse_big`, `Heap`, `split_once`,
   `slice_from`, `List.min`/`max`, `Result.or_err` and `Option.or_else` appear in **0** Run 10 answers.
   The guide also gives two facts that are wrong for 0.9.1:
   - trap 6 lists `xs.min()` as "Not in Drics (fold with `min`)";
   - trap 2 calls a thrown-away result "only warning W007", which 0.9.1 made error E032.

   A supplementary run below measures the built-ins with a guide that lists them.

### Supplementary: a guide that lists the 0.9.1 built-ins (Drics only)

`bench/multi2/guides/drics-for-models-0.9.1-builtins.md` is the frozen guide with only its built-ins
section changed, plus trap 6's `xs.min()` entry removed. `diff` against `drics-for-models-0.9.1.md`
shows the change:
- `Heap()` and `big(n)` are added to the functions;
- `parse_big`, `split_once(sep)` and `slice_from(a)` are added for Str, and `slice_from(a)`, `min` and
  `max` for List;
- a BigInt row and a Heap row are added;
- `r.or_err(e)` and `o.or_else(fn() { .. })` are added for Option and Result;
- one line says that lists, tuples and records of `Ord` parts are `Ord`.

The variant is 3,821 tokens, 207 more than the 0.9.1 guide. `check_guide.py` passes on it, and a test
file using every added built-in passes with the frozen binary. Same protocol, same day
(16:26–16:30 UTC, overlapping the last TypeScript runs), all three models. Output: `target/multi2/results-builtins/drics/MODEL/`.

| Model | Guide | First try | After feedback | Median output tokens, 1st answer | Output, all calls (thinking) | Cost (USD) | Cost / Python (Run 10) |
|---|---|---|---|---|---|---|---|
| haiku | 0.9.1 guide (Run 10) | 55/55 | 55/55 | 1,297 | 146,691 (115,007) | 0.0880 | 1.60 |
| haiku | + built-ins | 54/55 | 54/55 | 1,330 | 162,128 (129,807) | 0.0989 | 1.80 |
| sonnet | 0.9.1 guide (Run 10) | 55/55 | 55/55 | 520 | 47,466 (16,981) | 0.8036 | 1.45 |
| sonnet | + built-ins | 55/55 | 55/55 | 531 | 46,940 (17,483) | 0.7719 | 1.39 |
| opus | 0.9.1 guide (Run 10) | 55/55 | 55/55 | 513 | 52,313 (15,206) | 1.6152 | 1.10 |
| opus | + built-ins | 55/55 | 55/55 | 527 | 50,308 (13,592) | 1.6090 | 1.10 |

- **Once listed, most of the built-ins are used.** Final answers using each one, out of 165
  (exact-name search):
  - `Heap()`: 8 (haiku 046; sonnet 044, 045, 046, 052; opus 044, 046, 052);
  - `split_once`: 8 (014 and 028 by all three models, 050 by sonnet and opus);
  - `slice_from`: 17;
  - `or_err`: 6;
  - `big(...)` / `BigInt`: 2, both in **009-average** (sonnet and opus sum in BigInt to avoid overflow);
  - `List.max()`: 2 (004, by sonnet and opus);
  - `parse_big`, `List.min()`, `Option.or_else` and `Heap.peek`: 0.
- **No model used BigInt in 055-big-rpn, because the task forbids it.** Its text says "Represent big
  numbers yourself (for example a sign and a list of digits); do not try to fit them in Int". Every model
  followed that. So the largest saving bench/cost predicted (up to 1,477 tokens on the reference,
  1.1k–1.4k per model) cannot appear on DricsBench unless task 055 is reworded. The Python, Rust and
  TypeScript ports carry the same sentence, and Python and TypeScript still use their native integers.
  *Erratum (December 23, 2026, from `bench/cost/ANALYSIS.md`): only the Drics and Rust texts carry the
  sentence; the Python and TypeScript ports do not, which is why their models used native integers.*
- **The one miss is not a built-in error.** Haiku's 043-stack-machine gave a wrong result on 3 of 12
  hidden examples, the three looping programs, so the check passed and no retry ran. That answer uses
  none of the added built-ins. It is a logic slip, of the kind that one sample per task turns up now and then.
- **Cost moved within noise**: −4% for sonnet, 0% for opus, and +12% for haiku. Haiku's increase is
  thinking: 130k tokens against 115k.
- **Code size (code only, as in the density section below):**

| Model | Tasks (passed in both) | Run 10 | + built-ins | Change | Heap tasks 044, 046, 052 | `split_once` tasks 014, 028, 050 | 055 |
|---|---|---|---|---|---|---|---|
| haiku | 54 | 22,088 | 21,612 | −476 (−2.2%) | 2,027 → 1,489 | 1,856 → 1,922 | 1,948 → 1,995 |
| sonnet | 55 | 22,390 | 21,319 | −1,071 (−4.8%) | 2,105 → 1,446 | 1,916 → 1,752 | 1,909 → 2,062 |
| opus | 55 | 22,906 | 22,779 | −127 (−0.6%) | 2,298 → 1,748 | 1,934 → 1,846 | 1,895 → 1,956 |

  The heap tasks shrink by 24–31% for every model, and the other changes are within the run-to-run
  spread of a single answer. Script: `bench/multi2/builtins_tokens.py`; data:
  `target/multi2/density/builtins_tokens.json`.

### Token density

Script: `bench/multi2/density2.py`; data: `target/multi2/density/density2.json`. The method is
bench/multi/density.py's: each text is sent to `claude -p --model haiku` after the fixed line
"Source file:", the prompt tokens of 3 samples are read and the median is taken, and the median of 5
measurements of the fixed line alone (628 tokens) is subtracted. The 3 samples of a text differed by
at most 4 tokens.

**Part 1, the references** (full-line comments removed, density.py's main figure). They are the same
files as in Run 8: `bench/reference/` has not changed since. So this is a re-measurement, and it
reproduces Run 8 within 15 tokens per language.

| Language | Tier 1 | Tier 2 | All 55 | / Python | Without 055, / Python | Median per-task ratio | Longer than Python | Run 8 figure |
|---|---|---|---|---|---|---|---|---|
| Drics | 8,745 | 14,090 | **22,835** | **1.57** | 1.47 | 1.61 | 50 of 55 | 22,850 (1.57) |
| Python | 5,945 | 8,605 | 14,550 | 1.00 | 1.00 | | | 14,540 |
| Rust | 8,131 | 13,177 | 21,308 | 1.46 | 1.38 | 1.43 | 53 | 21,317 (1.47) |
| TypeScript | 6,686 | 10,962 | 17,648 | 1.21 | 1.21 | 1.18 | 43 | 17,644 (1.21) |

The references use no 0.9 feature, so 0.9.1 cannot change these numbers. They measure the style of
the references more than the language (see bench/cost Part B).

**Part 2, the models' own passing answers in Run 10.** These are the final answers of the tasks each
model passed in all four languages: 54 for haiku (its TypeScript 013 failed) and 55 for sonnet and
opus. They are measured as code only, as in bench/cost Part B: comments, docstrings and the model's
own tests removed. Drics `test` blocks, Python `__main__` blocks and `def test_` functions, Rust
`#[cfg(test)]` and `#[test]` items, and TypeScript's `if (import.meta.main)` block are taken out. Each
answer is measured on its own, and the table gives the sums. All 656 stripped files still check,
compile or load in their language (`drics check`, `rustc --emit=metadata`, `node`, `ast.parse`). The
files are in `target/multi2/density/code/MODEL/LANG/`.

| Model | Drics | Python | Rust | TypeScript | Drics / Python | Rust / Python | TypeScript / Python | Drics / Python without 055 |
|---|---|---|---|---|---|---|---|---|
| haiku (54 tasks) | 23,043 | 20,210 | 27,052 | 25,647 | **1.14** | 1.34 | 1.27 | 1.08 |
| sonnet (55) | 22,390 | 18,108 | 25,507 | 21,935 | **1.24** | 1.41 | 1.21 | 1.17 |
| opus (55) | 22,906 | 19,689 | 26,856 | 24,447 | **1.16** | 1.36 | 1.24 | 1.09 |

- **In the models' own code, Drics is about as compact as TypeScript and denser than Rust.** It is
  1.14–1.24× Python, against 1.34–1.41× for Rust and 1.21–1.27× for TypeScript. Drics is shorter than
  Rust for every model, and shorter than TypeScript for haiku and opus.
- Per task, the median Drics/Python ratio is 1.13 (haiku), 1.22 (sonnet) and 1.21 (opus). The Drics
  answer is longer than the Python one on 36, 48 and 44 tasks.
- **055 is still the largest single gap**: 1,895–1,948 tokens in Drics and 1,898–2,088 in Rust, against
  454–735 in Python and 374–561 in TypeScript. Without it, Drics is 1.08–1.17× Python.
- Against bench/cost Part B (Run 8's answers, Drics against Python only, measured as joined corpora),
  the Drics/Python ratio is lower: 1.14, 1.24 and 1.16, against 1.23, 1.31 and 1.19. The Drics code
  shrank by about 1.1k (haiku and opus) and 1.6k (sonnet) tokens, while Python's changed by
  −0.5k to +0.7k. This fits the drop in annotated `let`s, though the task sets and the measuring
  differ slightly: Part B used 54/55/55 tasks passed in Drics and Python.
- In Python, the models' answers are 1.24–1.39 times the size of the references. In Drics they are
  0.98–1.01 times. The references' 1.57× says more about how terse the Python references are than
  about Drics.

The token counting cost $0.53 in CLI charges (2,938 recorded calls: $0.45 for density2.py and $0.08
for builtins_tokens.py). A first density run was stopped and restarted after a fix to the TypeScript
test stripper. Its calls were not recorded, and none of its counts were used.

### Caveats

- **One sample per task, 55 tasks, one vendor's models, one day.** One task is 1.8 points. Drics,
  Python and Rust all sit at 164–165 of 165, so this benchmark cannot rank them on correctness. Drics's
  165/165 against Run 8's 161/165 is 4 answers. That is consistent with the fixes, but it is also
  within the noise of a single sample. The three non-Drics misses in Run 10 (Python 015, TypeScript 013
  and 006) are of the same size, and none of them happened in Run 8.
- **Five changes at once.** The system-prompt move, the guide's rewrite, the bug fixes, E032 and the
  new binary were all changed together. Cost can be attributed: the cache split shows it directly.
  Pass rates cannot.
- **The guide does not match 0.9.1.** It omits every new built-in, says `xs.min()` does not exist,
  and calls E032 a warning (W007). So Run 10 measures 0.9.1 *as the guide describes it*. The
  supplementary run is one sample with a guide written for this report, not the project's guide.
- **Drics gets a guide; the others get none.** This is as in Run 8. The guide is 3,614 tokens. Cached,
  its prompt cost is now close to zero. But it still makes up most of "tokens to green", and it may
  shape the models' thinking.
- **TypeScript has no type checker here** (as in Run 8). Node strips types without checking them.
- **The task wording came from Drics**, and some tasks are easier in other languages (Run 8's caveats
  apply unchanged): 055 has native big integers in Python and TypeScript, and regular expressions are
  allowed outside Drics.
- **Cache behaviour is the CLI's.** The CLI caches a stable system prompt across calls for an hour;
  the first calls of each run write it. A different client, or runs spread over more than an hour, would
  pay more cache writes. Within a run, the four parallel jobs each wrote the guide once or more at the
  start: 63k–77k cache-write tokens per Drics run, against Python's 66k–68k for its task prompts.

### Conclusion

- **Correctness: Drics 0.9.1 is now at the ceiling with the others.** It scored 165/165 first try and
  165/165 after feedback, with no retry needed. Python scored 164 and 165, Rust 165 and 165, and
  TypeScript 163 and 164. Run 8's four Drics failures did not recur. The two checker bugs behind them
  are fixed, as a regrade of Run 8's answers shows. One sample cannot show that Drics is now *more*
  correct than the others. It no longer shows Drics behind them.
- **Cost: the gap to Python is now 1.10–1.60×, down from 2.04–2.79×.** By model: opus 1.10× (Rust
  1.25×), sonnet 1.45× (Rust 1.16×), haiku 1.60× (Rust 1.21×). Over all three models, Drics costs 1.21×
  Python, the same as Rust (1.22×). Almost all of the drop comes from sending the guide in the system
  prompt, which the CLI caches. The guide fixes cut output by 4–17%.
- **What remains is thinking.** With the guide cached, Drics's prompt costs about what Python's does.
  The rest of the gap is output, and mostly thinking:
  - haiku thinks 2.65× as much as in Python (115k against 43k tokens over all calls);
  - sonnet 2.55× as much (17.0k against 6.7k);
  - opus 2.11× as much (15.2k against 7.2k).

  Opus's visible Drics answers are shorter than its Python answers. None of the 0.9 changes reached
  this thinking gap, apart from haiku's drop from Run 8.
- **The 0.9.1 built-ins are not in the guide, so models do not use them.** When they are listed,
  the models use them where they fit. `Heap` cut the three priority-queue tasks by 24–31%. Total code
  fell by 0.6–4.8%, and cost moved within noise. **BigInt cannot help on DricsBench as it stands,**
  because task 055 tells the model to write its own big numbers. The guide should list the built-ins,
  and correct trap 2 (E032) and trap 6 (`xs.min()`). Task 055 should be reworded to allow BigInt.
  Both are changes for the coordinator; this report did not make them.
- **Density: Drics is not verbose in the models' hands.** On the same tasks, the models' Drics code is
  1.14–1.24× their Python. That is about TypeScript's ratio and below Rust's (1.34–1.41×). The 1.57×
  of the references is mostly the references' style.

### Files

- `bench/multi2/run_multi2.py`: the runner (`--print-prompts TASK` prints the prompts).
- `bench/multi2/report.py`: the tables above, the price fit and the Run 8 comparison; writes `target/multi2/report.json`.
- `bench/multi2/density2.py`: the density of the references and the models' answers.
- `bench/multi2/builtins_tokens.py`: the code-only tokens, Run 10 against the built-ins variant.
- `bench/multi2/bin/drics-0.9.1`, `bench/multi2/drics-for-models-0.9.1.md`: the frozen binary and guide.
- `bench/multi2/guides/drics-for-models-0.9.1-builtins.md`: the supplementary guide.
- `target/multi2/`: results, logs, the density data and the stripped code (`density/code/MODEL/LANG/`).

### Reproducing

```sh
cp target/release/drics bench/multi2/bin/drics-0.9.1                    # done once, before the run
cp docs/guide/drics-for-models.md bench/multi2/drics-for-models-0.9.1.md
export DRICS=$PWD/bench/multi2/bin/drics-0.9.1
python3 -I bench/run_all.py --drics $DRICS                               # Drics references: 55/55
python3 -I bench/guide/check_guide.py bench/multi2/drics-for-models-0.9.1.md
for M in haiku sonnet opus; do for L in drics python rust ts; do
    python3 -I bench/multi2/run_multi2.py $L $M --jobs 4; done; done
python3 -I bench/multi2/report.py
python3 -I bench/multi2/density2.py --jobs 8
for M in haiku sonnet opus; do python3 -I bench/multi2/run_multi2.py drics $M --jobs 4 \
    --out target/multi2/results-builtins --guide bench/multi2/guides/drics-for-models-0.9.1-builtins.md; done
python3 -I bench/multi2/builtins_tokens.py --jobs 8
```

`run_multi2.py` skips the tasks that already have a record, so an interrupted run can be resumed.

### Spend

Run 10 cost $9.26 in CLI charges: Drics $2.51, Python $2.08, Rust $2.54 and TypeScript $2.14. That
is well under the $40 limit, so all three models ran all four languages. The supplementary built-ins
run cost $2.48, the pilot (2 tasks per language, haiku) $0.004, and the recorded token counting $0.53.
**The recorded total is $12.27.** Three things are not included: the stopped first density run, and
the guide measurement (`bench/cost/measure_text.py`, 14 haiku calls), both of whose costs were not
recorded.
