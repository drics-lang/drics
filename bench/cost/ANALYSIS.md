# Why Drics answers cost more output than Python in Run 10, and what would cut it

December 23, 2026. Analysis only: no model calls, nothing outside `bench/cost/` changed. Data: DricsBench
Run 10 (`bench/multi2/RESULTS.md`), records in `target/multi2/results/LANG/MODEL/records/`, answers
in `.../attempt1/`, the supplementary "+built-ins" run in `target/multi2/results-builtins/`, and
prices from `target/multi2/report.json`. This builds on `bench/cost/RESULTS.md` (Run 8), which fixed
the prompt side (the guide in the cached system prompt).

Scripts (all in `bench/cost/run10/`, Python standard library only, no network):
- `gap.py`: per-model and per-task gap, thinking and visible output, tokens and dollars;
- `builtins_delta.py`: Run 10 against the +built-ins guide run, per task;
- `idioms.py`: counts workaround idioms in the 165 Drics answers;
- `estimate.py`: the savings model of section 7;
- `check_draft.sh`: checks every block of `bench/cost/guide-draft.md` and runs the recipes.

## 1. Summary

- **Your numbers are right.** The gap is 88,220 output tokens over 3 models × 55 tasks, and the top
  12 tasks hold 64% of it (gap.py reproduces every figure you gave, for example 055 +9,035 at 2.18×).
- **The whole gap is thinking.** Thinking gap +89,884 tokens. Visible answers are 1,664 tokens
  *shorter* in Drics in total: shorter for haiku (−7.5k) and opus (−2.4k), longer only for sonnet
  (+8.2k, about a third of it test blocks that sonnet writes for Drics and mostly not for Python).
- **In dollars the picture is different from tokens.** Haiku makes 73% of the token gap but 10% of
  the dollar gap. The output gap is $0.330 a run: opus $0.113, sonnet $0.185, haiku $0.032. Ranked
  by dollars, the top five tasks are 055, 046, 041, 052, 044 (57%), and they include 052 and 041,
  where opus pays most.
- **Main causes, from reading 45 answer pairs** (the 15 costliest tasks × 3 models, in section 3):
  (a) hand-written library features, in 26 answers: big numbers, a heap, a set, ASCII-word splitting,
  an ordered map. (b) Features that existed in 0.9.1 but weren't in its guide, in 20 answers:
  `split_once`, `or_err`, list ordering, short-circuit `and`. (c) Awkward idioms: 45
  `pop().unwrap_or(dummy)` calls, 79 annotated empty locals, 14 backward index loops. (d) Rules that
  were unclear, in 15 answers: `{` in strings, L004, unary minus, state through recursion.
  (e) Comments: none. Drics answers carry fewer comment characters than Python's.
- **Much of it is already fixed.** 0.9.12 has every missing method above except ASCII predicates, a
  list fill and an ordered map, and std.regex landed in 0.9.13. The current guide lists them. Two
  measured facts set the size of the gain. Listing the 0.9.1 built-ins cut sonnet's and opus's output
  on the three heap tasks by 34–35%. But the total moved by only −$0.038 a run, which is within
  one-sample noise (about ±$0.025 a run).
- **What the guide still does not say** costs thinking on every task that touches it:
  - `and`/`or` short-circuit;
  - `"{"` is a plain string;
  - unary minus is fine;
  - how to fill a list or loop backwards;
  - how to leave a loop on `None`;
  - how to thread a memo.

  It also contradicts itself twice: "no imports", and `parse_float` listed under "Not in Drics".
  The guide draft fixes all of these and adds a short **Recipes** block that is checked.
- **The single largest item is the benchmark, not Drics.** Task 055 tells only Drics and Rust to
  write their own big numbers. The Python and TypeScript task texts do not carry that sentence, and
  Python and TS use native integers. Rewording it for Drics saves about $0.039 a run (12% of the
  output gap).
- **Realistic total:** about $0.09–0.15 a run, 25–45% of the $0.33 output gap. That is Drics from
  1.21× to roughly 1.14–1.17× Python. The parts:
  - the 055 rewording: $0.04;
  - what the current guide already lists: about $0.03, measured −$0.038;
  - the guide draft: about $0.06 before its own cache cost of $0.014–0.043;
  - the language proposals: $0.01–0.03.

  The rest looks like the price of an unfamiliar language: sonnet thinks on 44 of 55 Drics tasks
  but on only 21 of 55 Python tasks.

## 2. The numbers

### Per model (all calls, Run 10)

| Model | Drics output | Python output | Gap | Drics thinking | Python thinking | Thinking gap | Visible gap | Drics/Python | Output $ gap | of which thinking |
|---|---|---|---|---|---|---|---|---|---|---|
| haiku | 146,691 | 82,612 | 64,079 | 115,007 | 43,470 | 71,537 | −7,458 | 1.78 | $0.0320 | $0.0358 |
| sonnet | 47,466 | 28,970 | 18,496 | 16,981 | 6,650 | 10,331 | +8,165 | 1.64 | $0.1850 | $0.1033 |
| opus | 52,313 | 46,668 | 5,645 | 15,206 | 7,190 | 8,016 | −2,371 | 1.12 | $0.1129 | $0.1603 |
| **all** | 246,470 | 158,250 | **88,220** | 147,194 | 57,310 | **89,884** | **−1,664** | 1.56 | **$0.3299** | $0.2994 |

Prices per million output tokens are $0.5, $10 and $20 for haiku, sonnet and opus (report.json, exact fit).
The whole cost gap is $2.5067 − $2.0751 = $0.4316. The other $0.10 is cache writes and reads.

By tier, tier 2 (15 tasks) holds 65% of the token gap (haiku 40.3k, sonnet 10.8k, opus 7.0k). Opus
is *cheaper* in Drics on tier 1 (−1,351 tokens).

Answers with no thinking at all:

| Model | Drics | Python |
|---|---|---|
| haiku | 2/55 | 11/55 |
| sonnet | 11/55 | 34/55 |
| opus | 32/55 | 37/55 |

Whether the model thinks at all is a large part of sonnet's gap.

**Noise.** Run 10 and the +built-ins run differ only in the built-ins section, and only on tasks
that could use the new methods. Their per-task difference still has a standard deviation of about
1,900 tokens for haiku on tier 2 (30% of a tier-2 answer), and 230–250 for sonnet and opus (12%).
So single haiku task figures are mostly noise, and only sums are reliable. Summed over 55 tasks, one
run's output cost varies by roughly ±$0.025.

### Per task, ranked by dollar gap (sum of 3 models)

Full table: `python3 -I bench/cost/run10/gap.py` (it also prints the token ranking you gave).

| # | Task | Token gap | Drics/Py | Thinking gap | Visible gap | $ gap | Share of $ gap | Cumulative |
|---|---|---|---|---|---|---|---|---|
| 1 | 055-big-rpn | 9,035 | 2.18 | 5,509 | 3,526 | $0.0540 | 16.4% | 16% |
| 2 | 046-cheapest-path | 6,651 | 2.49 | 5,158 | 1,493 | $0.0398 | 12.1% | 28% |
| 3 | 041-eval-arith | 4,817 | 1.49 | 3,797 | 1,020 | $0.0373 | 11.3% | 40% |
| 4 | 052-event-scheduler | 3,037 | 1.85 | 3,288 | −251 | $0.0296 | 9.0% | 49% |
| 5 | 044-topo-order | 4,372 | 2.40 | 4,276 | 96 | $0.0261 | 7.9% | 57% |
| 6 | 053-regex-match | 8,192 | 1.62 | 7,535 | 657 | $0.0243 | 7.4% | 64% |
| 7 | 050-load-settings | 4,138 | 1.63 | 4,641 | −503 | $0.0213 | 6.5% | 70% |
| 8 | 043-stack-machine | 4,075 | 1.64 | 4,525 | −450 | $0.0170 | 5.2% | 76% |
| 9 | 040-top-words | 3,505 | 3.89 | 2,947 | 558 | $0.0163 | 4.9% | 81% |
| 10 | 028-load-config | 1,778 | 1.42 | 1,210 | 568 | $0.0151 | 4.6% | 85% |
| 11 | 048-diff-lines | 4,051 | 2.78 | 3,782 | 269 | $0.0133 | 4.0% | 89% |
| 12 | 031-caesar-shift | 1,505 | 2.34 | 1,090 | 415 | $0.0115 | 3.5% | 93% |
| 13 | 047-count-paths | 1,286 | 1.35 | 1,533 | −247 | $0.0112 | 3.4% | 96% |
| 14 | 045-lru-cache | 4,047 | 1.83 | 4,447 | −400 | $0.0108 | 3.3% | 99% |
| 15 | 035-balanced-brackets | 1,530 | 2.52 | 1,375 | 155 | $0.0106 | 3.2% | 103% |

The shares pass 100% because 15 tasks are cheaper in Drics in dollars. The largest of those are 054-type-check
(−$0.022), 023-sum-file (−$0.016) and 038-eval-let (−$0.015).

The token ranking puts four further tasks in its top 15: 049-include-files, 051-allocate,
026-count-islands and 025-eval-rpn. Their gaps come from haiku, and in dollars they are 1–3% each.
049 is cheaper in Drics in dollars.

Per model, as thinking/visible tokens:

| Task | haiku | sonnet | opus |
|---|---|---|---|
| 055 | 4,933/649 | 306/1,484 | 270/1,393 |
| 046 | 3,501/491 | 845/697 | 812/305 |
| 041 | 2,504/−94 | 493/712 | 800/402 |
| 052 | 1,811/−551 | 437/219 | 1,040/81 |

## 3. Where the extra comes from: the 15 costliest tasks, Drics answers next to Python

Method: I read all 45 Drics answers of the 15 tasks above, next to the Python answers. `idioms.py`
then counted the recurring patterns over all 165 Drics answers.

The thinking text was not saved, so "likely extra deliberation" is inferred from the code. Three
kinds of code point to it: a workaround for a feature the model did not know about, a guard against
a rule the guide leaves open, and an algorithm written by hand that Python takes from its library.

**Cause counts.** An *answer* is one task × model. The first count is over the 45 answers read. The
second is the pattern count over all 165 answers, where a regex can find it.

| Cause | Kind | Answers (of 45) | Occurrences (of 165 answers) | Tasks | Fixed in 0.9.12/0.9.13? | In the current guide? |
|---|---|---|---|---|---|---|
| Big numbers written by hand (sign + digit list, add/sub/mul, compare) | a | 3 | — | 055 ×3 | BigInt since 0.9.1, but **the task forbids it** | yes (BigInt row) |
| Priority queue written by hand: a binary heap, an O(n²) minimum scan, or a re-sorted ready list | a | 8 | 5 sift/heap lines in 2 answers | 046 ×3, 052 ×2, 044 ×3 | Heap, 0.9.1 | yes |
| Set emulated with `Map<_, Bool>` | a | 5 | 20 in 9 answers | 044, 046, 032, 026 | Set, 0.9.10 | yes |
| ASCII words / name characters by code ranges (no regex, `is_alpha` is Unicode) | a | 8 | 11 answers | 040 ×3, 050 ×3, 041, 055 | std.regex, 0.9.13; no ASCII predicate | regex yes; the ASCII catch no |
| Ordered map / LRU designed by hand (Python: `OrderedDict`, all 3) | a | 3 | — | 045 ×3 | no | — |
| List filled by a loop of pushes (`zeros(k)` helpers) | a | 8 | 10 in 9 answers | 046, 048, 053, 055 | no method; `range(0, n).map(fn(_) { 0 })` works | no |
| `str.maketrans`-style table written by hand | a | 1 | — | 031 | no | — |
| `split_once` written as `index_of` + `slice(a, s.len())` | b | 7 | 14 index_of / 19 slice-to-len | 028 ×3, 050 ×3, 014, 019, 024 | split_once, slice_from: 0.9.1 | yes |
| Error rewrapped with `match … Err(_) => return Err(..)` instead of `or_err`/`map_err` + `?` | b/c | 7 | 23 in 16 answers | 028 ×3, 019 ×3, 050, 045 | or_err, 0.9.1 | yes (or_err in table; the draft adds an example) |
| List comparison written by hand (`lex_less`) | b | 1 | 4 compare helpers | 046 haiku | lists are Ord since 0.9.1 | yes |
| Index guarded with a nested `if` instead of `and` (short-circuit unknown) | b/d | 8 | 15 in 9 answers, strict pattern | 053 ×2, 055 ×3, 046, 048, 052 | always worked | **no** (the reference only) |
| `pop().unwrap_or(dummy)` after a length check | c | 9 | **45 in 11 answers** | 043 ×3, 041 ×3, 055 ×2, 035 | `ok_or(..)?` always worked | **no example** |
| Empty locals annotated (`let mut xs: List<Int> = []`) | c | 22 | **79 in 37 answers** | 046, 053, 055, 028, 044 | inference since 0.9 | yes (the draft adds Set/Heap) |
| Backward index loop (`while i > 0 { i -= 1 …}`, `n - 1 - k`) | c | 7 | 15 in 8 answers | 055 ×3, 048 ×2, 053 | `range(0, n).reverse()` works | **no** |
| Manual counter in `for` (`i += 1`) | b | 2 | 5 | 050, 055 | enumerate, 0.9.10 | yes, but the Loops line says "no `enumerate`" |
| Tuple fields `.0`/`.1` for a returned position | c | 3 | 23 in 9 answers | 053 ×3 | Python does the same with tuple unpacking | — |
| Constant as a zero-argument function | c | 4 | 5 | 047, 055, 043 | — (by design) | yes |
| Negation written `0 - x`, mostly in sort keys | d | 4 | 8 in 8 answers | 040 ×2, 041, 051 | `-x` always worked | **no** |
| `"{"` / `"}"` avoided: undocumented `"\{"` escapes, or char codes 123/125 | d | **3 of 3** | 12 | 035 ×3 | `"{"` always worked | **ambiguous** ("`{` is a plain character") |
| String constant bound to dodge L004 (`let sep = ", "`) | d | 5 | 16 in 10 answers | 044 ×2, 031 ×2, 040, 041, 042 ×6 | **no** (L004 is the rule) | yes (trap 5) |
| State threaded through recursion (memo returned in a tuple) or replaced by an explicit stack | d | 3 | — | 047 ×3 | by design (value semantics) | **no** |
| Snapshot copy before a closure (`let earlier = settings`) | d | 1 | 1 | 050 | by design | yes ("capture copies") |
| Comments and explanations | e | — | 59 comment lines in 38 answers | — | — | Drics answers have *fewer* comment characters than Python's (1.8–2.0k against 2.5–9.4k per model) |
| Test blocks (the prompt allows them) | f | — | 269 blocks | — | — | sonnet writes 13.3k characters of Drics tests against 3.5k of Python `__main__`; haiku and opus write fewer for Drics than for Python |
| "Use only features it describes" + "Nothing unlisted exists" | f | — | — | all | — | prompt and guide |

**Evidence (short quotes, Run 10, `target/multi2/results/drics/MODEL/attempt1/`):**

- (a) Big numbers, 055 opus: `fn limb_base() -> Int { 1000000 }` … `parts.push("0".repeat(6 - s.len()) + s)`.
  This is 175 lines. Python opus's answer is 66 lines on `decimal.Context(prec=MAX_PREC)`. The
  Python task text does not ask it to write its own big numbers.
- (a) Heap, 046 sonnet: `let mut heap = [(0, 0, goal)]` … `while i * 2 + 1 < heap.len() { let mut child = i * 2 + 1`.
  052 opus: `// Binary min-heap of (time, sequence number, name).` Python: `heapq.heappop(queue)`.
  046 opus writes `fn closest(dist, hops, done)`, a linear scan, so Dijkstra in O(n²).
- (a) Set, 044 haiku: `seen.insert(job.name, true)`, `placed.insert(name, true)`, then
  `ready.sort().first().unwrap_or("")` on every round.
- (a) ASCII words, 040, all three models: `(n >= 65 and n <= 90) or (n >= 97 and n <= 122)`. Python:
  `re.findall(r"[A-Za-z]+", text)`. The task's "café is the word caf" rules out `is_alpha`.
- (a) List fill, 048 haiku: `fn zeros(k: Int) -> List<Int> { let mut z = [] for _ in range(0, k) { z.push(0) } z }`.
  It then builds each row backwards and reverses it, `cur = cur.reverse()`, instead of assigning
  `t[i][j]`. Python: `[[0] * (m + 1) for _ in range(n + 1)]`.
- (b) split_once, 028 opus: `let at = line.index_of("=").ok_or(..)?` … `line.slice(at + 1, line.len()).trim()`.
  050 sonnet: `match row.index_of("=") { Some(p) => p, None => return Err(..) }`.
- (b) Rewrap, 028 opus: `match text.parse_int() { Ok(p) => {…}, Err(_) => Err("line ${line_no}: invalid port") }`
  and `match read_file(path) { Ok(text) => …, Err(_) => Err("cannot read file") }`.
- (b) List order, 046 haiku: `fn lex_less(a: List<Int>, b: List<Int>) -> Bool`.
- (b/d) Short-circuit, 053 sonnet: `if j < n { if p[j] == "^" {` and `if i < n { if is_quant(p[i]) {`.
  052 opus: `if child + 1 < size { if heap[child + 1] < heap[child] { child += 1 } }`. 055 haiku:
  `while n > 0 { if xs[n - 1] == 0 { n -= 1 } else { break } }`. Even opus, which elsewhere writes
  `while n > 0 and mag[n - 1] == 0`, does not trust it in every place.
- (c) Dummy unwraps, 043 opus: `let b = stack.pop().unwrap_or(0)` five times; 041 opus:
  `let top = ops.pop().unwrap_or("(")`. Each needs a length check before it, and a choice of a
  harmless dummy.
- (d) Braces, 035: opus avoids brace literals and writes `// Codes: ( 40  ) 41  [ 91  ] 93  { 123  } 125`
  and `match code { 40 => 41, 91 => 93, 123 => 125, _ => 0 }`. Haiku and sonnet write `c == "\{"`
  and `stack.push("\}")`, an escape the guide never mentions. Python: `if ch in "([{":`.
- (d) L004, 044 sonnet and haiku: `let sep = ", "` then `Err("cannot order: ${stuck.join(sep)}")`.
  040 sonnet even binds `let sep = " "` for `text + sep`, which L004 does not cover.
- (d) State through recursion, 047: haiku and sonnet write
  `fn visit(k, step, memo: Map<Int, Int>) -> Result<(Int, Map<Int, Int>), Str>`. Opus writes four
  parallel stacks, with the comment `// Depth-first evaluation with an explicit stack, so the memo
  table stays local.` Python: a dict and recursion.
- (f) The prompt and guide say "Use only features it describes" and "Nothing unlisted exists"
  (`Methods (no others exist)`). Every helper the table does not list gets rebuilt, for example
  `fn is_ascii_letter`, `fn zeros` and `fn lex_less`, and every method gets checked against the list.

**How the causes map to the gap** (judgement, from the reading):

- **Hand-written algorithms (a)** dominate the five costliest tasks: 055, 046, 052, 044 and 040.
  These are where Python's answer is a library call, so the Drics answer needs real design work,
  which is thinking.
- **Unknown or unstated features and rules (b, d)** spread over all tasks. Each costs a little
  checking, which is probably why sonnet starts thinking on twice as many Drics tasks as Python
  tasks.
- **Awkward idioms (c)** cost visible tokens and a little thinking each.
- **Comments (e)** do not explain the gap.

## 4. What 0.9.12/0.9.13 and the current guide already fix

The current guide is `docs/guide/drics-for-models.md`, final for 0.9.13 (md5 `a9cd65ef…`, still
titled "prototype 0.9.1").

| Fixed in the toolchain | Since | In the current guide? |
|---|---|---|
| BigInt, `big`, `parse_big` | 0.9.1 | yes. It **cannot help on 055** while the task forbids it (section 6) |
| Heap | 0.9.1 | yes. The `(priority, seq, item)` pattern is not shown (the draft adds it) |
| Set, `unique` | 0.9.10 | yes. `Set()` is missing from the list of pure functions (the draft adds it) |
| `split_once`, `slice_from`, `or_err`, `or_else`, `List.min/max`, lists are `Ord` | 0.9.1 | yes. `or_err` has no example (the draft adds one) |
| `enumerate`, `take`, `drop`, `pad_start`, `strip_prefix`, `parse_float`, `entries`, `group_by` | 0.9.10 | yes. But the Loops line still says "No `loop`, C-style `for` or **`enumerate`**", and trap 6 still lists **`parse_float`** as "Not in Drics". Both contradict the table |
| std.json / csv / fs / path | 0.9.11–0.9.12 | yes. But the file rule still says "A file holds only `fn`, `type`, `enum` and `test`: **no imports**" |
| std.regex | 0.9.13 | yes. It doesn't say these are module functions, not methods (the coordinator hit E015 with no fix on `re.find_all(text)`) |
| Short-circuit `and`/`or`, `"{"` as a plain string, unary `-x`, `t[i][j] = v`, `range(..).reverse()`, `match … None => break` | always | **no** (`and` is only in the reference; `{` is "a plain character", which models read as unsafe in a string) |
| A list filled with a value, ASCII predicates, an ordered map, `while let`, string literals in `${}` | not in the toolchain | — |

**What the fix is worth, measured.** The +built-ins run listed 0.9.1's additions; the current guide
lists those and more:

| | haiku | sonnet | opus |
|---|---|---|---|
| Heap tasks 044, 046, 052 | +420 tokens (noise) | −1,053 tokens (−34% of the gap on them) | −1,063 tokens (−35%) |
| Whole run, output | +$0.0077 | −$0.0053 | −$0.0401 |

The whole-run total is −$0.038, within noise.

## 5. Proposals, ranked by expected saving per unit of risk

Savings come from `estimate.py`: affected tasks × per-model positive gap × an assumed fraction.
The fractions are anchored on the one measurement above (listing a feature recovered about a third
of the sonnet/opus gap on the tasks that use it). "lo" counts haiku as 0, "hi" counts haiku fully,
and "mid" is between. Dollars are per three-model run at Run 10 prices. Only items above about
$0.05 can be seen in a single run.

| Rank | Id | Proposal | Kind | Risk | Saving, tokens lo / mid / hi | Saving, $ (mid) |
|---|---|---|---|---|---|---|
| 1 | T1 | Reword 055 for Drics: allow BigInt (section 6) | bench | none for Drics; it changes a benchmark task | 2.6k / 4.7k / 6.8k | **$0.039** |
| 2 | G4 | Guide rule fixes: short-circuit, `"{"`, unary minus, `t[i][j]`, the import/enumerate/parse_float contradictions, `regex.f(re, s)` | guide | very low: a few lines, every claim checked | 1.3k / 2.7k / 4.0k | $0.020 |
| 3 | G1 | Recipes: Heap of tuples, count + `sort_by` + `take`, stack `pop().ok_or()?`, BigInt | guide | low: one checked block | 1.9k / 3.4k / 4.9k | $0.028 |
| 4 | G2 | Recipes: numbered `key = value` parsing with `enumerate`/`split_once`/`map_err`/`or_err`, strings by `join` | guide | low | 0.8k / 1.5k / 2.2k | $0.010 |
| 5 | G3 | Recipes: DP table (fill by `map`, `t[i][j] = v`, `reverse()`), memo through recursion | guide | low | 0.5k / 1.8k / 3.0k | $0.008 |
| — | G0 | (done) built-ins listed in the current guide | guide | — | 2.3k / 4.0k / 5.7k | $0.033 (measured −$0.038 for the 0.9.1 subset) |
| 6 | L5 | E015 fix when a std module has a function of that name taking the receiver first: "call `regex.find_all(re, text)`" | diagnostic text (Hardik: messages are trusted base) | very low | not in Run 10: regex did not exist yet. It turns a likely failed check into a one-step fix, and a retry costs a whole answer (about 1–3k output tokens) | — |
| 7 | L3 | ASCII predicates, e.g. `std.text.is_ascii_alpha` / `is_ascii_alnum` (module, per the prelude rule) | library | low | 1.0k / 1.7k / 2.4k | $0.014 |
| 8 | L1 | Allow string literals inside `${…}` (retire L004) | language: lexer and syntax | medium (string lexing, the formatter, error codes) | 0.8k / 1.5k / 2.3k | $0.012 |
| 9 | L2 | `while let Some(x) = e { }` | language: syntax | medium | 0.6k / 1.1k / 1.6k | $0.010 |
| 10 | L4 | A list filled with a value (`List.filled(n, v)` or `[v].repeat(n)`) | library | low | 0.4k / 1.0k / 1.6k | $0.007 |
| — | L6 | Method syntax for std functions (`re.find_all(s)`) | language: name resolution | high (changes what a method call means; std names would shadow) | as L5, plus no retry and no deliberation; too early to weigh without data | — |

**Guide cost.** The draft adds about 800 tokens. Each 100 cached guide tokens cost about
$0.002–0.005 a run (55 cache reads per model, plus 0–3 writes), so the draft costs about
$0.014–0.043. G1–G4 together are worth about $0.066 (mid), so their net is about +$0.02 to +$0.05.
That is positive, but below what one run can show. Confirm with three runs of DricsBench: about
$2.5 each, Drics only.

**Details of the language and library proposals.** None is implemented; each needs Hardik's
approval.

- **L1, string literals inside `${}`.**
  - Evidence: 16 bound string constants in 10 Run 10 answers (044 ×2, 042 ×6, 049 ×4, 031, 040,
    041), plus trap 5 itself.
  - The coordinator hit L004 three times today in ordinary test programs, for example
    `print("${dates("from 2026-12")}")` and `"${"a\rb".len()}"`.
  - Proposal: inside `${ … }` the lexer reads a full expression, nested string literals included,
    as Python 3.12 f-strings and JS template literals do. L004 then retires; its code is kept and
    never reused.
  - The token saving is small. The real saving is a trap that every model has to keep in mind on
    every interpolation, and a check-and-retry when it forgets.
- **L2, `while let`.**
  - Evidence: 45 `pop().unwrap_or(dummy)` calls in 11 answers, each after a length check, plus
    `while ops.len() > 0 { let top = ops.pop().unwrap_or("(")`.
  - The guide recipe `let x = match o { Some(v) => v, None => break }` already covers most of this,
    so do the recipe first and the syntax only if answers still show the pattern.
- **L3, ASCII predicates.**
  - Evidence: 11 answers hand-code `n >= 65 and n <= 90` ranges (040 ×3, 050 ×3, 041, 055, 031).
  - Regex now covers word splitting, but a single-character test still needs one of those ranges.
  - Put them in a std module (`std.text`?), not the prelude, by the December 23 rule.
- **L4, a list filled with a value.**
  - Evidence: 10 fill loops in 9 answers, and a `zeros()` helper.
  - `range(0, n).map(fn(_) { v })` works today, so the recipe may be enough.
- **L5 / L6, method syntax for std functions.** Coordinator finding: `re.find_all(text)` gives
  E015 with no fix.
  - L5 adds a fix to E015: when the receiver's type is a std module's opaque or record type and
    that module has a function of that name whose first parameter is that type, the fix reads
    "call `regex.find_all(re, …)`". It can carry an `edit`.
  - L5 is a message change only, so cheap. Do it before L6.
  - L6 (UFCS for std) would remove the trap entirely. But it makes method lookup depend on imports,
    and it needs an RFC.

## 6. Benchmark fairness

1. **055 is not the same task across languages.**
   - The Drics text says "Represent big numbers yourself (for example a sign and a list of digits);
     do not try to fit them in Int". The Rust port says the same, adding that Rust's standard
     library has no big integers.
   - The Python port (`bench/xlang/pytasks/055-big-rpn.json`) and the TypeScript port
     (`bench/multi/tstasks/055-big-rpn.json`) do **not** carry that sentence, and both languages
     used native integers or `Decimal`.
   - `bench/multi2/RESULTS.md` says "The Python, Rust and TypeScript ports carry the same sentence".
     That is wrong for Python and TypeScript, and should be corrected.
   - Drics has had BigInt since 0.9.1, so the Drics text should drop the sentence, as the Python one
     does, and keep the 200-digit hidden tests. That puts 055 on equal terms, and it is the largest
     single item here: about $0.04 a run.
   - Rust keeps its sentence, because Rust has no big integers.
2. **053 (regex matcher) is fair.** Every language implements the matcher, and no Python answer
   imported `re`. But 040 (top words) is solved with `re.findall` in Python, and that becomes fair
   for Drics only from 0.9.13 on (std.regex).
3. **The Drics user message says "Use only features it describes"**, and the guide says "Nothing
   unlisted exists". These lines prevented Run 8's invented methods, but they push models to check
   every call against the list, and to rebuild anything they cannot find.
   - A cheap test: one run with the guide draft and the sentence left out of the user message.
     Compare thinking and pass rate.
   - Don't change it without that run.
4. **Tests are optional for every language**, but sonnet writes almost 4× as much test text for
   Drics as for Python. It is worth about 3k tokens a run, roughly $0.03.
   - The guide's opening example ends in a `test` block, and two traps are about tests, which may
     prime it.
   - Leave the guide's example as it is: it fixed Run 8's `assert` failures. Count tests separately
     when comparing visible output.
5. **One sample per task.** See the noise figures in section 2: rank proposals by sums, never by one
   task.
6. **Python's thinking baseline is not zero-cost either.** For example, haiku's 055 Python answer
   spends effort working around CPython's 4,300-digit `int`↔`str` limit. So 055's gap partly
   measures that Python trap too.

## 7. Files

- `bench/cost/ANALYSIS.md`: this report.
- `bench/cost/guide-draft.md`: the proposed guide (full text) and, after a marked line, its diff
  summary.
- `bench/cost/run10/gap.py`, `builtins_delta.py`, `idioms.py` and `estimate.py`: the numbers above.
- `bench/cost/run10/check_draft.sh`, and the probe files in `probes/`: `recipes_tests.part`,
  `recipes_test.drc` (generated), `inline_forms.drc` and `p1`–`p4.drc`. The probes check the claims
  the draft makes.
  - Result: `sh bench/cost/run10/check_draft.sh target/release/drics` passes all 5 guide blocks, the
    recipes with tests, and the inline forms on 0.9.13.
  - On `target/drics-0.9.12`, the guide blocks and the recipes pass. `inline_forms.drc` imports
    std.regex, so it needs 0.9.13.
