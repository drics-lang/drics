# Why Drics costs 2.6–3.1× Python's tokens, and what cuts it

December 22, 2026. Step 3 of `docs/PLAN-0.9.md`. Data: Run 8 (`bench/multi/RESULTS.md`), Python from
bench/xlang run 4, and new guide runs on the frozen 0.8.1 binary (`bench/multi/bin/drics-0.8.1`).
Everything here is bench-only: no change to `src/`, `docs/` or other bench folders.

## Summary

- **The token gap is mostly the guide, but the dollar gap is mostly the way the guide is sent.** The
  `claude` CLI writes every prompt to its 1-hour cache at **2× the input price**, and in Run 8 it never
  read the cache back (1 of 169 Drics calls read anything). So Run 8 paid a premium on 3,076 guide
  tokens in every call. The guide is a stable prefix of the user message already, but the CLI only
  reuses a cached *system prompt*. Moving the guide into the system prompt, with nothing else changed,
  cut Drics's cost **from 2.73× to 1.40× Python for sonnet, and from 2.48× to 1.84× for haiku**, with
  no loss of pass rate (55/55 and 55/55 after feedback).
- **Once the guide is cached, a shorter guide saves little and costs correctness.** A 1,680-token guide
  saved 5% for haiku and nothing for sonnet against the cached full guide. It dropped 1–2 first-try
  passes, including one wrong answer. It does not meet the "pass rate at least the same" bar.
- **What is left after caching is output: thinking and the visible answer.** With the cached guide,
  sonnet's prompt cost is $0.28 against Python's $0.27. Its remaining gap ($0.22) is extra thinking
  ($0.11) and a longer visible answer ($0.09). Haiku's remaining gap is almost all thinking: 3× Python's.
- **Drics code is not 1.57× Python in the models' own answers.** Without comments and tests, the
  answers are **1.19–1.31×** Python's, a gap of only 3.8k–5.6k tokens per model across 55 tasks. The
  1.57× figure is partly the style of the references: four of them rewritten with 0.8.1 features
  shrink by 615 tokens (−43%). Every language or library change measured here together would cut at most
  2.8k–3.7k output tokens per model. That is ≈ $0.04 for sonnet and ≈ $0.0015 for haiku, set against
  Run 8's gaps of $0.97 and $0.09.

Top 5, in order of how close they bring Drics to Python's cost (details at the end):
1. **Send the guide as the system prompt**, so it is cached: measured −49% (sonnet) and −26% (haiku) cost.
2. **Fix three things in the guide**: local types are inferred, use the `?` idioms, and spell out the
   test and W007 traps. This is free, saves about 600 output tokens per model, and keeps the guide whole.
3. **`BigInt` in the standard library**: the largest single code item, 24–30% of the answers' code gap.
4. **A heap (priority queue), plus `Ord` for `List`**: up to 460 tokens on the references.
5. **`split_once` and `Result.or_err`**: small library additions, about 220 tokens on the references.

## Part A: where the tokens and dollars go (Run 8, no model calls)

Script: `bench/cost/breakdown.py` (output `target/cost/breakdown.json`).

**Prices.** These were recovered by an exact least-squares fit of the CLI's `cost_usd` against the
usage fields of 662 Run 8 calls. The largest residual was below 1e-16 USD, so they are the CLI's own
prices:

| Model | Input | Cache write (1 h) | Cache read | Output (incl. thinking) |
|---|---|---|---|---|
| haiku (`claude-haiku-5-5`) | $0.10/M | $0.20/M (2×) | $0.01/M (0.1×) | $0.50/M |
| sonnet (`claude-sonnet-5-6`) | $2/M | $4/M | $0.20/M | $10/M |
| opus (`claude-opus-5-6`) | $4/M | $8/M | $0.40/M | $20/M |

The cache-read price comes from the one Run 8 call that read the cache (haiku 001), and from the
system-prompt probe, `target/cost/cache_probe.py`. The guide is **3,076 tokens** on all three models
(`bench/cost/measure_text.py`, density.py's method).

**Tokens, all calls.** The prompt is split into the guide (3,076 per Drics call) and everything else,
which is the task text plus the CLI's own wrapper of about 600 tokens. The output is split into
thinking and the visible answer. Retry calls are included in the columns and also shown on their own.

| Model | Language | Calls | Prompt: guide | Prompt: task + CLI | Cache write | Cache read | Thinking | Visible answer | Retry calls (tokens) | Total | / Python |
|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | Drics | 58 | 178,408 | 74,829 | 249,486 | 3,635 | 141,128 | 36,123 | 3 (18,920) | 430,488 | 2.93 |
| haiku | Python | 55 | 0 | 67,741 | 67,631 | 0 | 41,783 | 37,282 | 0 | 146,806 | 1.00 |
| haiku | Rust | 55 | 0 | 70,236 | 70,126 | 0 | 49,898 | 52,588 | 0 | 172,722 | 1.18 |
| haiku | TypeScript | 55 | 0 | 73,063 | 72,953 | 0 | 60,655 | 50,526 | 0 | 184,244 | 1.26 |
| sonnet | Drics | 56 | 172,256 | 68,731 | 240,875 | 0 | 23,265 | 31,896 | 1 (4,649) | 296,148 | 3.14 |
| sonnet | Python | 55 | 0 | 66,586 | 66,476 | 0 | 5,521 | 22,161 | 0 | 94,268 | 1.00 |
| sonnet | Rust | 56 | 0 | 70,572 | 70,460 | 0 | 6,281 | 29,410 | 1 (2,103) | 106,263 | 1.13 |
| sonnet | TypeScript | 55 | 0 | 71,908 | 71,798 | 0 | 8,199 | 23,825 | 0 | 103,932 | 1.10 |
| opus | Drics | 55 | 169,180 | 67,240 | 236,310 | 0 | 17,364 | 37,394 | 0 | 291,178 | 2.57 |
| opus | Python | 55 | 0 | 66,366 | 66,256 | 0 | 6,826 | 39,901 | 0 | 113,093 | 1.00 |
| opus | Rust | 55 | 0 | 68,861 | 68,751 | 0 | 5,650 | 58,106 | 0 | 132,617 | 1.17 |
| opus | TypeScript | 55 | 0 | 71,688 | 71,578 | 0 | 8,211 | 35,130 | 0 | 115,029 | 1.02 |

Plain input tokens are 110–116 per run, so every prompt was written to the cache, and almost
none was read.

**The Drics − Python gap, by source:**

| Model | Token gap | Guide | Task prompt + CLI | Thinking | Visible answer | (of which retry calls) |
|---|---|---|---|---|---|---|
| haiku | 283,682 | 178,408 (63%) | 7,088 (2%) | 99,345 (35%) | −1,159 (0%) | 18,920 (7%) |
| sonnet | 201,880 | 172,256 (85%) | 2,145 (1%) | 17,744 (9%) | 9,735 (5%) | 4,649 (2%) |
| opus | 178,085 | 169,180 (95%) | 874 (0%) | 10,538 (6%) | −2,507 (−1%) | 0 |

| Model | Dollar gap (as charged) | Guide (written at 2×) | Task prompt + CLI | Thinking | Visible answer |
|---|---|---|---|---|---|
| haiku | $0.0855 | $0.0350 (41%) | $0.0014 (2%) | $0.0497 (58%) | −$0.0006 (−1%) |
| sonnet | $0.9724 | $0.6890 (71%) | $0.0086 (1%) | $0.1774 (18%) | $0.0974 (10%) |
| opus | $1.5211 | $1.3534 (89%) | $0.0070 (0%) | $0.2108 (14%) | −$0.0501 (−3%) |

**Cost three ways.** "As charged" is the CLI's figure. "No caching" prices every prompt token at the
plain input price, so it is *cheaper* than as charged, because the CLI's cache writes cost 2×.
"Guide cached" is an estimate: the guide is written once at 2× and then read at 0.1×, and the rest is
as charged.

| Model | Language | As charged | / Python | No caching | / Python | Guide cached (estimate) | / Python as charged |
|---|---|---|---|---|---|---|---|
| haiku | Drics | $0.1386 | 2.61 | $0.1139 | 2.46 | $0.1059 | 1.99 |
| haiku | Python | $0.0531 | 1.00 | $0.0463 | 1.00 | | |
| haiku | Rust | $0.0653 | 1.23 | $0.0583 | 1.26 | | |
| haiku | TypeScript | $0.0702 | 1.32 | $0.0629 | 1.36 | | |
| sonnet | Drics | $1.5153 | 2.79 | $1.0336 | 2.52 | $0.8725 | 1.61 |
| sonnet | Python | $0.5429 | 1.00 | $0.4100 | 1.00 | | |
| sonnet | Rust | $0.6390 | 1.18 | $0.4981 | 1.21 | | |
| sonnet | TypeScript | $0.6077 | 1.12 | $0.4641 | 1.13 | | |
| opus | Drics | $2.9861 | 2.04 | $2.0408 | 1.70 | $1.7237 | 1.18 |
| opus | Python | $1.4650 | 1.00 | $1.2000 | 1.00 | | |
| opus | Rust | $1.8256 | 1.25 | $1.5506 | 1.29 | | |
| opus | TypeScript | $1.4399 | 0.98 | $1.1536 | 0.96 | | |

The real runs in Part C did better than this estimate (haiku 1.84 measured against 1.99, sonnet 1.40
against 1.61), because the CLI's own system prompt is cached too. Opus was not rerun, so ≤ 1.18×
for opus is an estimate.

**Answer to "guide or language?"** In tokens, the gap is mostly the guide (63–95%). In dollars, the
guide is 41–89%. The rest is output: for haiku, mostly thinking (58% of its dollar gap), and for
sonnet, thinking plus a longer visible answer. The guide part can be fixed by caching. The output
part can only be reached through the language and the guide's content, and Part B shows that the
code itself is a small share of it.

## Part B: why the code is longer

Scripts: `bench/cost/segments.py`, `bench/cost/task_tokens.py` and `bench/cost/rewrites.py`. Outputs
are in `target/cost/{segments,task_tokens,rewrites}.json`. Rewrites by hand are in
`target/cost/rewrites/FIX/`, and mechanical ones in `target/cost/rewrites/mech/`.

**How tokens were measured.** All counts use bench/multi/density.py's method: the text goes after the
fixed line "Source file:" (the fix for a prompt that starts with `//`). Each text is the median of 3
samples through haiku, minus the median of 5 baseline measurements. A corpus (55 files joined by blank
lines) is measured as one text. Its sum agrees with the per-task sums within 40 tokens (24,110 against
24,146 for haiku). Corpus-level noise is about ±5 tokens: rewrites that changed no file read −2 to +3.
One exception is opus `nested_mut`, which read 20 for a 1-file change.

### The answers are not 1.57× Python

The answers are the passing final answers of Run 8: 54 tasks for haiku, because 019 never passed,
and 55 for sonnet and opus. "Code" means comments, docstrings and the model's own tests removed.

| Corpus | Drics as written | Python as written | Drics code | Python code | Code ratio | Drics own tests | Python own tests (`__main__`) |
|---|---|---|---|---|---|---|---|
| references | 23,687 | 14,582 | 22,863 | 14,546 | **1.57** | none | none |
| haiku answers | 33,188 | 36,192 | 24,110 | 19,524 | **1.23** | 8,974 (48 files) | 15,332 (52 files) |
| sonnet answers | 31,285 | 21,735 | 24,035 | 18,397 | **1.31** | 6,514 (47 files) | 1,165 (13 files) |
| opus answers | 37,011 | 39,572 | 23,987 | 20,193 | **1.19** | 12,102 (55 files) | 15,428 (54 files) |

- As written, haiku's and opus's Drics answers are *shorter* than their Python answers, because the
  Python answers carry docstrings and longer `__main__` tests. Only sonnet writes much more Drics: it
  adds tests to 47 Drics answers but only 13 Python ones.
- The models' own tests are worth more tokens than any code fix: 6.5k–12.1k per model.

### Where the code gap is

The Drics − Python code gap is 4,586 tokens (haiku), 5,638 (sonnet) and 3,794 (opus). By task (all
tables are in `target/cost/task_tokens.json`):
- **055-big-rpn alone is 1,336, 1,419 and 1,093 tokens: 24–30% of the gap.** Each Drics answer writes
  its own big integers.
- The next largest are 053 (275–644), 041 (267–428), 046 (296–490), 040 (181–342) and 050 (137–255).

Segments of the Drics answers' code, each measured on its own (count of lines or items):

| Segment | haiku | sonnet | opus | references | Python counterpart |
|---|---|---|---|---|---|
| `match` on `Some`/`None`/`Ok`/`Err` (header + arm lines) | 971 (69) | 870 (69) | 864 (66) | 1,450 (105) | (none to cut out) |
| annotations on `let` | 588 (70) | 631 (74) | 652 (81) | 317 (37) | Python answers annotate too |
| contracts (`requires`/`ensures`) | 215 (13) | 260 (15) | 221 (13) | 289 (21) | `assert` lines: 464, 348, 417 (refs 165) |
| counter upkeep (`i = i + 1`, `i += 1`) | 141 (27) | 184 (36) | 182 (35) | 389 (54) | |
| `uses` clauses | 51 | 54 | 46 | 56 | |
| lambda annotations | 13 | 0 | 13 | 110 | |

- **Contracts and `uses` are not causes.** The Python answers spend *more* tokens on `assert`
  lines than the Drics answers spend on contracts, and `uses` costs about 50 tokens per model.
- Most of the Option/Result `match` lines are real branching. The `?` rewrite below removes only
  63–120 tokens of them.
- The other big counts: `let` about 400 times per model, `let mut` 157–180 times, and `Ok(...)` tails
  45–49 times.

The Python answers use library features that Drics lacks. For each feature: how many Python answers
use it, and the Drics − Python gap on those tasks. This is an upper bound on what a Drics equivalent
could save.

| Python feature | haiku | sonnet | opus |
|---|---|---|---|
| `re` | 7 tasks, 1,316 | 9 tasks, 2,559 (1,419 of it 055) | 9 tasks, 2,233 (1,093 of it 055) |
| `heapq` (044, 046, 052) | 318 | 803 | 633 |
| `str.partition` / `split(s, 1)` (014, 028, 050) | 260 | 481 | 288 |
| `enumerate` | 10 tasks, 2,170 | 12 tasks, 3,078 | 12 tasks, 2,191 |
| `set()` | 4 tasks, 587 | 3 tasks, 334 | 3 tasks, 450 |
| `zip` (021) | 124 | 97 | 64 |

### Candidate fixes, ranked by tokens saved on DricsBench

"Saved" is tokens(before) − tokens(after). Mechanical rewrites were applied to all four corpora.
Rewrites by hand were applied to the affected references only; for those, the answer column gives the
task-level upper bound from the table above. "Kind" says who must approve: **public syntax** and
**typing rules** need Hardik's approval (AGENTS.md); a library addition needs approval of its effect
label (pure) and name. A guide change needs no language change.

| Rank | Fix | Kind | References (files) | Answers: haiku / sonnet / opus | Rough implementation cost |
|---|---|---|---|---|---|
| 1 | `BigInt` type: `+ - *`, compare, `parse_big`, `to_str`, `big(n)` | library (new built-in type) | **1,477** (055: 1,862 → 385) | ≤ 1,336 / 1,419 / 1,093 (055's gap) | 1–2 days: arbitrary-precision type, operators, parse and print, tests; or a vetted crate |
| 2 | Drop annotations on locals: 0.8.1 already infers `[]`, `Map()` and `None` from later use (E102 only when nothing constrains it). The guide's "empty collections need a type" makes models annotate | **guide** | 279 (16) | **517 / 555 / 571** (33–35 files) | none: one guide line, then a pass-rate check |
| 3 | Heap (priority queue) `Heap<T: Ord>` with `push`, `pop`, `is_empty`, plus `Ord` for `List` (needed for 046's tuple keys) | library + typing rule | **460** (044: 86; 046: 374) | ≤ 318 / 803 / 633 | heap ~0.5 day; `List: Ord` is a typing rule (CORE_CALCULUS), ~0.5 day plus approval |
| 4 | `var x = ..` for `let mut x = ..` | public syntax | 339 (48) | **310 / 358 / 344** (43–49) | parser + fmt + docs ~0.5 day; two spellings unless `let mut` is retired |
| 5 | `?` idioms: `.ok_or(msg)?` and `.map_err(fn(_) { msg })?` in place of a 4-line `match` | **guide** (0.8.1 has them) | 194 (5) | 64 / 63 / 103 | none |
| 5b | same, plus `Result.or_err(msg)` (no lambda) | library | 233 (5) | 89 / 80 / 120 | ~1 hour |
| 6 | `s.split_once(sep) -> Option<(Str, Str)>` | library | 182 (014, 028, 050) | ≤ 260 / 481 / 288 | ~1 hour |
| 7 | `Ord` for `List` alone (lexicographic) | typing rule | 148 (046) | | see 3 |
| 8 | Regex (`find_all`, `matches`) | library (large) | 108 (040 only; 053 forbids regex, and `parse_int` already fits 011/019/023–025/028) | ≤ ~1,140–1,316 excluding 055 | days, plus a dependency decision (already planned after 0.9) |
| 9 | `fill(n, v)` for `range`/`push` loops | library | 66 (3) | 72 / 22 / 1 | ~1 hour |
| 10 | `xs.max()` / `xs.min()` on `List<T: Ord>` | library | 61 (004) | the guide's trap list says to use fold | ~1 hour |
| 11 | `x in xs` | public syntax | 28 (5) | 50 / 35 / 21 | small, but new syntax |
| 12 | `xs[-1]` | semantics change | 43 (6) | 36 / 19 / 7 | small, but it changes indexing |
| 13 | `s.slice_from(a)` for `s.slice(a, s.len())` | library | 4 (2) | 40 / 28 / 28 (9–10 files) | ~1 hour |
| 14 | `m[k].push(v)` (already works in 0.8.1; the references copy, push and write back) | guide | 41 (2) | ~0 / 0 / ~20 | none |
| 15 | `Option.or_else(f)` | library | 13 (050) | | ~1 hour |
| — | `enumerate()` | library | +13 | **−18 / −12 / −21 (longer)** | not worth it: the tasks number lines from 1, so `let n = i + 1` replaces the counter |
| — | `+=`, untyped lambdas | guide | 159, 85 | ~0 (models already do it) | references only |
| — | Reference style: four references rewritten with 0.8.1 features (013, 020, 026, 027), all hidden tests pass | references | **615** (1,435 → 820) | | the 1.57× figure partly measures the references, not the language |

The hand-written rewrites use features that do not exist yet, so they do not check with 0.8.1. They
are estimates of size, not working code. The guide-only rewrites (rows 2, 5, 14, and `infer_empty`
on the 16 affected references) do check with 0.8.1. The 16 `infer_empty` references and the 5 `?`
references also pass their hidden tests.

**How much all of this is worth.** The measured answer savings of rows 1–6 add up to 2,830 (haiku), 3,696
(sonnet) and 3,049 (opus) output tokens over 55 tasks, counting rows 1, 3 and 6 at their upper bounds.
At output prices that is about $0.0014 for haiku, $0.037 for sonnet and $0.061 for opus. The corresponding Run 8
gaps were $0.97, $0.09 and $1.52. Shorter code may also shorten thinking, but these data cannot show
that.

## Part C: guide experiments (haiku and sonnet, 55 tasks each)

Runner: `bench/cost/run_cost.py`. It imports `bench/guide/run_guide.py`'s `ask`, `solve` and record
format unchanged, like bench/multi. The binary is `bench/multi/bin/drics-0.8.1`, with CLI 2.1.355 and
4 jobs per run. Report: `bench/cost/report.py`, which writes `target/cost/experiments.json`. Raw data
is in `target/cost/results/VARIANT/drics/MODEL/`.

**Where the guide sits.** In Run 8 the guide is already a stable prefix: the user message is one fixed
sentence, then the guide, then the task. Even so, the CLI never read it from the cache. Probes
(`target/cost/cache_probe.py`) showed three things:
- a guide first in the user message, as one block or as its own content block, is written to the
  cache on every call and never read;
- the same guide inside `--system-prompt` is read from the cache on the next call: 3,156 tokens read;
- the CLI writes the 1-hour cache (`ephemeral_1h_input_tokens`), which costs 2× input.

The variants:
- **C1**: the Run 8 prompt unchanged, rerun the same day as the others, to control for noise.
- **C3**: the full 0.8.1 guide appended to the system prompt. The user message says "Its guide is in
  the system prompt."
- **C2**: shorter guides in the system prompt, under `bench/cost/guides/`:
  - `drics-short.md` (v1, 1,640 tokens);
  - `drics-short-v2.md` (v2, 1,680 tokens), which is v1 plus one line of test syntax.

  What the short guides leave out is in `drics-on-demand.md`.

| Model | Run | First try | After feedback | Retries | Total tokens | Cache write | Cache read | Output (thinking) | Median thinking, 1st answer | Answers with own tests | Cost (CLI) | Cost / Python |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | Run 8 | 52/55 | 54/55 | 3 | 430,488 | 249,486 | 3,635 | 177,251 (141,128) | 1,248 | 49 | $0.1386 | 2.61 |
| haiku | C1: full guide, user message | 55/55 | 55/55 | 0 | 405,608 | 237,630 | 0 | 167,868 (134,330) | 1,304 | 49 | $0.1315 | 2.48 |
| haiku | **C3: full guide, system prompt** | 54/55 | **55/55** | 1 | 405,388 | 80,123 | 164,736 | 160,417 (124,569) | 1,098 | 51 | **$0.0979** | **1.84** |
| haiku | C2: short v1, system prompt | 55/55 | 55/55 | 0 | 300,776 | 62,722 | 96,313 | 141,631 (115,572) | 1,284 | 0 | $0.0843 | 1.59 |
| haiku | C2: short v2, system prompt | 53/55 | 55/55 | 2 | 322,507 | 74,513 | 93,916 | 153,964 (117,685) | 1,010 | 52 | $0.0928 | 1.75 |
| haiku | Python (run 4) | 55/55 | 55/55 | 0 | 146,806 | 67,631 | 0 | 79,065 (41,783) | 271 | 53 | $0.0531 | 1.00 |
| sonnet | Run 8 | 54/55 | 55/55 | 1 | 296,148 | 240,875 | 0 | 55,161 (23,265) | 236 | 47 | $1.5153 | 2.79 |
| sonnet | C1: full guide, user message | 55/55 | 55/55 | 0 | 290,042 | 236,475 | 0 | 53,457 (21,756) | 244 | 50 | $1.4807 | 2.73 |
| sonnet | **C3: full guide, system prompt** | **55/55** | **55/55** | 0 | 285,003 | 65,788 | 171,072 | 48,033 (16,926) | 166 | 46 | **$0.7608** | **1.40** |
| sonnet | C2: short v1, system prompt | **23/55** | 55/55 | 32 | 366,517 | 157,785 | 145,656 | 62,902 (20,594) | 213 | 3 | $1.2751 | 2.35 |
| sonnet | C2: short v2, system prompt | 54/55 | **54/55** | 0 | 208,677 | 69,598 | 90,372 | 48,597 (17,694) | 135 | 49 | $0.7736 | 1.42 |
| sonnet | Python (run 4) | 55/55 | 55/55 | 0 | 94,268 | 66,476 | 0 | 27,682 (5,521) | 0 | 13 | $0.5429 | 1.00 |

Cost split. "Output" is the output tokens times the output price; "prompt" is the CLI's cost minus that:

| Model | Run | Prompt $ | Output $ | of which thinking | of which visible | Gap to Python $ |
|---|---|---|---|---|---|---|
| haiku | C1 | 0.0475 | 0.0839 | 0.0672 | 0.0168 | +0.0784 |
| haiku | C3 | 0.0177 | 0.0802 | 0.0623 | 0.0179 | +0.0448 |
| haiku | C2 v2 | 0.0159 | 0.0770 | 0.0588 | 0.0181 | +0.0398 |
| haiku | Python | 0.0135 | 0.0395 | 0.0209 | 0.0186 | 0 |
| sonnet | C1 | 0.9461 | 0.5346 | 0.2176 | 0.3170 | +0.9377 |
| sonnet | C3 | 0.2805 | 0.4803 | 0.1693 | 0.3111 | +0.2179 |
| sonnet | C2 v2 | 0.2876 | 0.4860 | 0.1769 | 0.3090 | +0.2307 |
| sonnet | Python | 0.2661 | 0.2768 | 0.0552 | 0.2216 | 0 |

What the runs show:
- **C3 (the guide in the system prompt) is the clear winner.** Cost fell by 49% for sonnet and 26% for
  haiku against C1, the same-day rerun. Both models reached 55/55 after feedback, and sonnet 55/55 first
  try. Haiku's one first-try miss (055, `to_str(x)` written as a function) was fixed by feedback.
  Total *tokens* hardly moved (405k against 406k), because cache reads still count as tokens. **"Total
  tokens to green", the metric of Runs 5 and 8, does not see this saving. Report cost, or cache reads
  separately.**
- **With caching, sonnet's prompt costs about what Python's does** ($0.28 against $0.27). The
  remaining $0.22 is output: $0.11 of extra thinking and $0.09 of extra visible answer. Sonnet adds
  `test` blocks to 46 Drics answers, against 13 Python ones.
- **For haiku, the remaining gap is thinking**: 125k tokens against Python's 42k, which is $0.04 of
  its $0.045 gap. Neither the guide's placement nor its length changed this much: 116k–135k in
  every Drics run.
- **The short guides fail the bar.**
  - v1 left out the test syntax. Sonnet then wrote `assert` in its own tests and failed 32 of 55 on the
    first try (E001, unknown variable `assert`). Feedback fixed all 32, but the retries made it cost
    more than C3. Haiku wrote no tests at all with v1 (0 of 55), which made its visible answer 27%
    shorter, the cheapest Drics run measured ($0.0843).
  - v2 added the test syntax back:
    - haiku 53/55 first try (011: an Int literal too large in its own test; 023: a test missing
      `uses File`) and 55/55 after feedback;
    - sonnet 54/55, with **one wrong answer on the hidden tests**, 027. It wrote `sorted.sort_by(..)`
      as a statement, which is the W007 trap. It is only a warning, so the check passed and no retry
      ran. The full guide's trap list names `xs.sort()`; the short one names only `xs.reverse()`.
  - Against the cached full guide, v2 saved 5% for haiku and *cost* 2% more for sonnet. Once the
    guide is cached, its length is worth little.
- **One sample per task.** A difference of one or two answers is noise. Still, the short guide's
  three failures each trace to a detail it removed, and these are now marked in `drics-on-demand.md`.

The six bench/cost runs cost $4.70 in CLI charges. The token-counting calls (about 1,450 haiku calls)
are not included, because `count_tokens` does not record their cost.

## Recommendation: the top 5

Ranked by how much each brings Drics toward Python's cost. Each item notes its kind and who decides.

1. **Send the guide as the system prompt (a stable, cached prefix).** Measured: sonnet from 2.73× to
   **1.40×** Python's cost, haiku from 2.48× to **1.84×**, with the same pass rate (55/55 after
   feedback). The estimate for opus is ≤ 1.18×. This is a protocol and docs change, not a language
   change: Run 9 of bench/multi should send the Drics guide with `--system-prompt`, and agent setups
   should put the guide in the system prompt or project instructions. One fairness note: Python gets
   no guide, so a cached guide is the lowest fair cost a new language can have. Also report cost and
   cache reads, not only "total tokens to green".
2. **Keep the full guide, and change three of its lines** (a guide change; the coordinator decides,
   and I did not edit `docs/guide/drics-for-models.md`):
   - replace "Empty collections need a type" with "the type of `[]`, `Map()` and `None` is inferred
     from later use; annotate only when E102 asks". 0.8.1 already infers it, and this saves 517–571
     answer tokens per model;
   - show `x.ok_or(msg)?` and `r.map_err(fn(_) { msg })?` as the way to turn a `match` into one line
     (63–103 tokens), and say that `m[k].push(v)` and `xs[i].f = v` work in place;
   - add the facts the runs exposed: `parse_int` accepts a sign, spaces and leading zeros; W007 with
     `xs.sort()`/`sort_by` alone on a line; tests use `expect`, never `assert`; `test "t" uses File`.

   A shorter guide is **not** recommended: once the guide is cached it saves ≤ 5%, and both short
   versions lost first-try passes.
3. **`BigInt` in the standard library** (a library addition; its name and its effect label, pure,
   need Hardik's approval). It saves 1,477 tokens on the 055 reference, and up to 1.1–1.4k in each
   model's answer, which is 24–30% of the answers' code gap. It is also the one task where Drics and
   Rust are far from Python and TypeScript. Cost: 1–2 days.
4. **A heap (priority queue) and `Ord` for `List`** (a library addition, plus a typing rule that needs
   approval). It saves 460 tokens on 044 and 046, and up to 318–803 per model on the three heap tasks.
   Cost: about 1 day.
5. **`split_once` and `Result.or_err`** (small library additions). They save 182 + 39 tokens on the
   references, and up to 260–481 per model on the `partition` tasks. Cost: a few hours.

Not recommended on this evidence:
- `enumerate`: it makes the answers longer;
- `var` for `let mut`: it saves 310–358 tokens per model, but it is public syntax worth about $0.003
  per run for sonnet, and adds a second spelling;
- regex: about 108 tokens on the references, a large implementation, and already planned after 0.9;
- `x in xs`, `xs[-1]` and `slice_from`: each saves 50 tokens or fewer per model.

Even all of the language items together leave the main remaining cost, the extra thinking and the
models' own tests, untouched. Here is what Drics would look like at best. With step 1 alone, Drics sits
at 1.4–1.8× Python. Steps 2–5 remove a few thousand output tokens, roughly another 1–5% of cost.
What remains is haiku's thinking (3× Python's), which no change measured here moved.

## Files

- `bench/cost/breakdown.py`: Part A (no model calls).
- `bench/cost/measure_text.py`: the token count of a text, by density.py's method.
- `bench/cost/segments.py`: corpus and segment token counts.
- `bench/cost/task_tokens.py`: the per-task code-only tokens of the answers.
- `bench/cost/rewrites.py`: the mechanical and hand rewrites, re-measured.
- `bench/cost/run_cost.py`: the guide-placement runner (`user` or `system`).
- `bench/cost/report.py`: the Part C table.
- `bench/cost/guides/`: `drics-short.md` (v1), `drics-short-v2.md`, `drics-on-demand.md`.
- `target/cost/`: every output, the probes and the rewritten `.drc` files.

## Reproducing

```sh
python3 -I bench/cost/breakdown.py
python3 -I bench/cost/measure_text.py --model haiku bench/multi/drics-for-models-0.8.1.md
python3 -I bench/cost/segments.py --jobs 8
python3 -I bench/cost/task_tokens.py --jobs 8
python3 -I bench/cost/rewrites.py --jobs 8
export DRICS=$PWD/bench/multi/bin/drics-0.8.1
python3 -I bench/cost/run_cost.py user   sonnet --jobs 4      # C1
python3 -I bench/cost/run_cost.py system sonnet --jobs 4      # C3
python3 -I bench/cost/run_cost.py system sonnet --guide bench/cost/guides/drics-short-v2.md --jobs 4
python3 -I bench/cost/report.py
```
