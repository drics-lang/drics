# DricsBench with a compact guide for models

## Run 1: December 22, 2026

In bench/xlang (run 4), Drics cost 5 to 7 times Python's total tokens, almost all from sending the
README to the model with every task. This run replaces the README with
[docs/guide/drics-for-models.md](../../docs/guide/drics-for-models.md), a cheat sheet written for
models, and changes nothing else.

| | |
|---|---|
| Harness | `bench/guide/run_guide.py`, a copy of `bench/xlang/run_lang.py` with a `--guide PATH` option. `claude` CLI 2.1.354, 4 parallel jobs per model, the three models run at the same time. |
| Models (IDs reported by the API) | haiku = `claude-haiku-5-5`, sonnet = `claude-sonnet-5-6`, opus = `claude-opus-5-6` |
| Drics | The same frozen prototype 0.5 binary as bench/xlang, passed in `DRICS` (not `target/`, which is being rebuilt for 0.6) |
| Guide | `docs/guide/drics-for-models.md`, sha256 `715c954c…`, frozen per model in `results/round1/drics/MODEL/guide-prompt/README.md`. Every record holds the sha256. |
| Prompt | The bench/xlang Drics prompt, with the guide in place of the README. In the template, "Its complete reference is the README below" became "Its guide is below", and the `<drics-readme>` tags became `<drics-guide>`. The task text, the examples, the system prompt and the feedback round are unchanged. |
| Protocol | As in bench/xlang: one prompt per task, no tools, an empty folder, one retry only if `drics check` rejects the answer, hidden test results never shown, one sample per task. |
| CLI errors | None (no `cli_errors.jsonl` was written). |
| Raw data | `results/round1/drics/MODEL/{attempt1,feedback,records}/`. `python3 -I bench/guide/report.py` prints the tables below and writes `results/summary.json`. |

### Token size of the guide

Measured with the real tokenizer: the text is sent as the prompt to
`claude -p --model haiku --tools "" --strict-mcp-config --no-session-persistence --output-format json --system-prompt "Reply with OK."`,
and input plus cache tokens are counted, minus the same measurement for the prompt `x` (625 tokens).
Script: `bench/guide/count_tokens.py`; output: `results/tokens.jsonl`.

| Text | Characters | Tokens |
|---|---|---|
| README frozen for bench/xlang (0.5) | 22,861 | 9,193 (9,192 in an earlier measurement) |
| README.md today (0.6) | 27,842 | 11,101 |
| **docs/guide/drics-for-models.md** | **6,701** | **2,993** |

The guide is a third of the README it replaces (0.33 of the 0.5 README's tokens).

### Results

"First try" is pass@1; "after feedback" allows one retry when the static check rejects the answer.
Medians are over all 55 tasks (bench/xlang/RESULTS.md splits them by tier instead; its "all" values
are the ones shown here).

| Model | Prompt | Tier 1 first / after feedback | Tier 2 first / after feedback | All 55, first / after feedback | Median output tokens, first answer | Median total tokens to pass |
|---|---|---|---|---|---|---|
| haiku | Drics, README | 39/40 / 40/40 | 13/15 / 14/15 | 52/55 / 54/55 | 1,564 | 11,912 |
| haiku | **Drics, compact guide** | **40/40** / 40/40 | **15/15** / 15/15 | **55/55** / 55/55 | 1,529 | **5,793** |
| haiku | Python, no guide | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 780 | 1,849 |
| sonnet | Drics, README | 38/40 / 40/40 | 15/15 / 15/15 | 53/55 / 55/55 | 623 | 10,917 |
| sonnet | **Drics, compact guide** | **40/40** / 40/40 | 15/15 / 15/15 | **55/55** / 55/55 | 654 | **4,837** |
| sonnet | Python, no guide | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 268 | 1,329 |
| opus | Drics, README | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 580 | 10,868 |
| opus | **Drics, compact guide** | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 590 | **4,707** |
| opus | Python, no guide | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 608 | 1,658 |
| **all three** | **Drics, README** | | | **160/165** / 164/165 | | |
| **all three** | **Drics, compact guide** | | | **165/165** / 165/165 | | |
| **all three** | **Python** | | | **165/165** / 165/165 | | |

Totals over all 55 tasks, counting every call:

| Model | Prompt | Output tokens | Total tokens | Median prompt tokens | Cost (USD, CLI estimate) |
|---|---|---|---|---|---|
| haiku | Drics, README | 161,591 | 758,960 | 10,301 | 0.20 |
| haiku | **Drics, compact guide** | 162,639 | **395,979** | 4,097 | **0.13** |
| haiku | Python, no guide | 79,065 | 146,806 | 1,097 | 0.05 |
| sonnet | Drics, README | 56,030 | 651,251 | 10,282 | 2.94 |
| sonnet | **Drics, compact guide** | 54,425 | **286,555** | 4,075 | **1.47** |
| sonnet | Python, no guide | 27,682 | 94,268 | 1,076 | 0.54 |
| opus | Drics, README | 58,096 | 631,391 | 10,278 | 5.75 |
| opus | **Drics, compact guide** | 56,112 | **288,187** | 4,074 | **2.98** |
| opus | Python, no guide | 46,727 | 113,093 | 1,072 | 1.47 |

| Ratio (total tokens) | haiku | sonnet | opus |
|---|---|---|---|
| Compact guide / README | 0.52 | 0.44 | 0.46 |
| README / Python | 5.17 | 6.91 | 5.58 |
| **Compact guide / Python** | **2.70** | **3.04** | **2.55** |
| Cost, compact guide / README | 0.64 | 0.50 | 0.52 |
| Cost, compact guide / Python | 2.40 | 2.71 | 2.03 |

### What changed

- **Pass rate: no drop.** Every first answer passed (165/165, against 160/165 with the README), so
  the feedback round never ran. The four tasks that failed first with the README (019 and 023 with
  `+=` as a match arm, 048 with `rows.reverse()` as a statement, 052 with `let result`) all passed.
  The guide's traps section names exactly those patterns: 5 answers (among them three of
  the four to 019 and 023) wrote the arm as `Some(n) => { total += n },`, haiku's 048 wrote `rows = rows.reverse()`, and no answer contains
  `let result`. With one sample per task this is consistent with the traps section helping, but a
  5-answer difference on one sample is not proof that the guide is better than the README; it shows
  that it is not worse on this benchmark.
- **Tokens: about half.** The prompt fell from about 10.3k to 4.1k tokens (guide 3.0k plus the
  task). Total tokens fell to 0.44–0.52 of the README run, and cost to 0.50–0.64. Against Python, the
  total-token gap went from 5–7x to 2.5–3x.
- **Output is unchanged.** Output tokens and thinking are about the same as with the README (haiku's
  median thinking per first answer 1,146 against 1,113; sonnet 270 against 255; opus 0 and 0).
  Median answer length: 978, 921 and 1,173 characters (haiku, sonnet, opus), against 1,067, 981 and
  1,229. The remaining gap to Python is now mostly output (1.2x for opus, 2x for haiku and sonnet,
  mainly thinking) and the guide itself. 152 of the 165 answers include their own `test` blocks
  (159 with the README).

### Second round

The task said to fix the guide and rerun the failures if the first-try pass rate dropped below the
README run's (39+13, 38+15, 40+15). It did not drop (40+15 for all three), so there was no second
round. The guide used is the one measured above, unchanged.

### Limits

- One sample per task, one day, models from one vendor, 55 tasks near the ceiling in both languages.
  Both Drics prompts reach 160–165/165; differences of a few answers are within noise.
- The guide was written after reading the README run's failures, so its traps section is fitted to
  these tasks. A fair test of the guide on new mistakes needs new tasks (bench/traps is one).
- The guide covers prototype 0.5. Where 0.6 relaxes a rule (`+=` as a match arm), it gives the form
  that works in both. Features only in 0.6 (`--allow`, `drics fix`, W007) are not in the guide.
- Caching behaved the same in both Drics runs: each task is a separate CLI call, and in each run all 165
  first calls wrote the prompt to the cache ("cache creation" tokens), while only 1 of 165 read
  anything from it. Reusing a cached guide across tasks could cut its cost further; this run does not measure
  that.

### Reproducing

```sh
DRICS=/path/to/drics-0.5 python3 -I bench/guide/check_guide.py        # every snippet in the guide checks
python3 -I bench/guide/count_tokens.py docs/guide/drics-for-models.md  # token count
DRICS=/path/to/drics-0.5 python3 -I bench/guide/run_guide.py drics haiku --jobs 4 --out bench/guide/results/round1
python3 -I bench/guide/report.py
```

`check_guide.py` runs `drics check` (and `drics test`, where there are tests) on every ```` ```drics ````
block of the guide and on `bench/guide/trap_forms.drc`, which holds the forms the guide's prose tells
models to write. All pass on the frozen 0.5 binary with no warnings.
