# DricsBench across languages: Drics versus Python

## Run 1: December 22, 2026

The same 55 tasks, the same three models and the same protocol, in Drics and in Python. This gives
DricsBench's Drics scores a baseline. Before this run they had nothing to compare against.

| | |
|---|---|
| Harness | `bench/xlang/run_lang.py`, using the `claude` command-line tool (2.1.354), 4 parallel jobs. It works like `bench/run_model.py`. |
| Models (IDs reported by the API) | haiku = `claude-haiku-5-5`, sonnet = `claude-sonnet-5-6`, opus = `claude-opus-5-6` |
| Drics | Prototype 0.5 binary (a copy of `target/release/drics` taken before the run). The README is frozen in `results/drics-readme/README.md` (sha256 `24304e8f…`). This is a fresh run, not a rescore of saved answers. |
| Python | Python 3.14.7, standard library only |
| Protocol | One prompt per task, no tools, an empty working folder, a plain system prompt, the CLI's default temperature and thinking. If the static check rejects the answer, one retry is allowed with the check's output. The hidden test results are never shown to the model. One sample per task. |
| CLI errors | None. No retries or rate limits occurred (no `cli_errors.jsonl` was written). |
| Raw data | `results/LANG/MODEL/{attempt1,feedback,records}/`. Each record holds the scores, the errors and the token usage of every call. `results/summary.json` holds the aggregates, and `python3 -I bench/xlang/report.py` prints the tables below. |

### Results

"First try" is pass@1. "After feedback" allows one retry, and only when the static check rejected the
first answer. Token counts come from the CLI's JSON `usage`. Output tokens include thinking tokens.
"To pass" counts the tokens of every call up to the first passing answer. The median is over the
tasks that passed.

| Model | Language | Tier | First try | After feedback | Median output tokens, first answer | Median output tokens to pass | Median total tokens to pass |
|---|---|---|---|---|---|---|---|
| haiku | Drics | 1 | 39/40 | 40/40 | 1,291 | 1,291 | 11,587 |
| haiku | Python | 1 | 40/40 | 40/40 | 550 | 550 | 1,580 |
| haiku | Drics | 2 | 13/15 | 14/15 | 5,191 | 5,774 | 17,596 |
| haiku | Python | 2 | 15/15 | 15/15 | 2,821 | 2,821 | 4,825 |
| sonnet | Drics | 1 | 38/40 | 40/40 | 527 | 527 | 10,747 |
| sonnet | Python | 1 | 40/40 | 40/40 | 183 | 183 | 1,228 |
| sonnet | Drics | 2 | 15/15 | 15/15 | 2,199 | 2,199 | 13,351 |
| sonnet | Python | 2 | 15/15 | 15/15 | 1,031 | 1,031 | 2,683 |
| opus | Drics | 1 | 40/40 | 40/40 | 433 | 433 | 10,662 |
| opus | Python | 1 | 40/40 | 40/40 | 478 | 478 | 1,508 |
| opus | Drics | 2 | 15/15 | 15/15 | 2,288 | 2,288 | 13,406 |
| opus | Python | 2 | 15/15 | 15/15 | 1,615 | 1,615 | 3,236 |
| **all three** | **Drics** | 1+2 | **160/165** | **164/165** | | | |
| **all three** | **Python** | 1+2 | **165/165** | **165/165** | | | |

Totals over all 55 tasks, counting every call:

| Model | Language | Output tokens | Thinking, median per first answer | Total tokens | Median prompt tokens | Cost (USD, CLI estimate) |
|---|---|---|---|---|---|---|
| haiku | Drics | 161,591 | 1,113 | 758,960 | 10,301 | 0.20 |
| haiku | Python | 79,065 | 271 | 146,806 | 1,097 | 0.05 |
| sonnet | Drics | 56,030 | 255 | 651,251 | 10,282 | 2.94 |
| sonnet | Python | 27,682 | 0 | 94,268 | 1,076 | 0.54 |
| opus | Drics | 58,096 | 0 | 631,391 | 10,278 | 5.75 |
| opus | Python | 46,727 | 0 | 113,093 | 1,072 | 1.47 |

The answers are about the same size in both languages. The median first answer is 1,067 characters
in Drics and 1,165 in Python for haiku, 981 and 585 for sonnet, and 1,229 and 1,351 for opus. Most of
the extra output tokens in Drics are thinking: haiku and sonnet think longer before writing Drics.
Drics answers also include their own tests more often: 159 of the 165 Drics answers contain `test`
blocks, while 120 of the 165 Python answers contain a `__main__` section.

### Failures

**Python: none.** All 165 first answers passed, so the Python feedback round never ran.

**Drics: 5 first-try failures, all caused by language traps. In four, a diagnostic pointed to
the fix. In the fifth, `drics check` reported nothing.**

| Model | Task | First try | After feedback | Cause |
|---|---|---|---|---|
| haiku | 023-sum-file | P001 `expected a pattern, found +=` | pass | `Ok(n) => total += n,`. Drics accepts `x = e` as a match-arm body but not `x += e`, and the message does not say so. |
| sonnet | 019-column-total | same P001 | pass | same |
| sonnet | 023-sum-file | same P001 | pass | same |
| haiku | 052-event-scheduler | E022 `result` is reserved | pass | The solution was correct, but the model's own `test` block wrote `let result = simulate(...)`. Drics type-checks the model's tests, so its own test sank the answer. |
| haiku | 048-diff-lines | wrong output on 3 of 11 examples | not retried (it checks clean) | `rows.reverse()` used as a statement. In Drics `reverse()` returns a new list, so the call did nothing and the LCS table stayed upside down. `drics check` says `ok`. In Python, `list.reverse()` reverses in place, and the model carried that habit over. |

Haiku 048 is the only answer that failed after feedback. The language caused it: an unused result
of a pure method. The model's algorithm was correct.

### What this means for Drics (improvements)

1. **Allow compound assignment in a match-arm body,** or at least give a specific message. `x += v`
   is accepted as a statement and `x = v` is accepted as an arm body, but `Ok(n) => total += n` gives
   P001 "expected a pattern". That caused 3 of the 5 failures, across two models.
2. **Warn when the result of a pure method is unused** (`xs.reverse()`, `xs.sort()`, `s.trim()` as
   a statement). A mutable list makes `xs.reverse()` look like an in-place call. This warning would
   have caught the only answer that stayed wrong.
3. **`result` as a variable name** (E022) caught a model in its own test code. Options: allow `result`
   outside `ensures` and make the meaning depend on context, or add a quick fix to E022 that renames
   the variable. Either way, the diagnostic already led to a fix on the retry.
4. **The README costs about 9,200 input tokens per task** (10.3k prompt tokens against 1.1k for
   Python). That makes Drics runs 5 to 7 times more expensive in total tokens on these tasks, and in
   dollars 3.7 to 5.4 times more expensive (the CLI's estimate, which counts cache pricing). A
   shorter "guide for models", or prompt caching across tasks, would cut this. The cost is per prompt,
   not per task solved.

### Fairness: how the Python port works and whom it favours

**How it was ported.** Each task keeps its title, its description (reworded only where it names
Drics constructs), its signatures and **every hidden example**. `ports/p*.py` holds the hand-written
signatures and descriptions. `build_pytasks.py` translates the examples' Drics literals mechanically.
Function literals and loop-built inputs were translated by hand (59 examples). Every translation is
checked by the Python reference solutions (`reference/`, **55/55**), because the expected outputs
are the Drics ones, and every check runs Python with `-I`. The check caught one hand-translation slip
(a DEL character in 042), which was then fixed. Type mapping: `Int` → `int`, `Str` → `str`,
`List<T>` → `list[T]`, `Map<K, V>` → `dict[K, V]`, `Option<T>` → `T | None`,
`Fn(A) -> R uses e` → `Callable[[A], R]`. `Result<T, Str>` becomes "return T, or raise
`ValueError(message)`", and the test checks the exception type and the exact message. A broken
`requires` (R001) becomes an `AssertionError`. Records become `@dataclass`, unit-only enums
(036) become `enum.Enum`, and enums with data become one dataclass per variant plus a union alias.
Drics's `Edge.from` is renamed `from_`, because `from` is a Python keyword.

**Grading mirrors `bench/run.py`.** A task passes only if every example passes and there are no
check errors. The Python "check" covers four things: the file compiles; importing it raises
nothing; every required function exists with the right number of required parameters (extra
parameters with defaults are allowed); and no forbidden call is used. Model code runs only in a
subprocess with `python3 -I`, in a fresh temporary folder that holds the task's files and environment
variables. The subprocess has a 60 s timeout (as in run.py), a 512 MB thread stack and a recursion
limit of 10,000, which matches Drics's call-depth limit quoted in 047.

**Drics-only checks that Python is spared.** All of these favour Python:

- **Effect declarations.** 48 functions must be pure (no `uses`, and the checker rejects a call to
  anything effectful). 9 functions must declare exactly `uses File`, `uses Env`, `uses File, Env`
  or the effect variable `uses e` (023, 024, 028, 037, 047, 049, 050 ×2, 052). Python grades only
  behaviour. A Python solution that reads a file inside a "pure" helper would still pass. The Python
  prompts state the same rules in prose ("must not do any I/O").
- **Contracts.** 7 functions must have `requires`/`ensures` clauses (006, 010, 029, 045, 046, 051,
  052). Python asks for `assert` statements in the prompt but does not check that they exist.
  Where Drics tests a precondition with `fails_with: R001` (045, 046, 051, 052), Python checks that
  an `AssertionError` is raised. It accepts one from anywhere in the call, while Drics demands the
  function's own `requires`. (All 21 Python answers to the 7 contract tasks did use `assert`.)
- **Exact types.** Drics checks every parameter and return type, both in run.py's signature rule
  and through the type checker. Python checks only the parameter count, and the results by `==`.
- **The model's own tests.** Drics type-checks the model's `test` blocks, so a mistake there fails
  the task (haiku 052). Python only compiles the `__main__` section and never runs it.
- **The feedback round.** Drics feedback is `drics check --json`, which includes type errors.
  Python feedback is compile and import errors only (there is no type checker in the standard
  library). This would favour Drics, but no Python answer needed a retry, so it did not matter here.

**Task content that favours Python.**

- **055-big-rpn** asks Drics for hand-written big-integer arithmetic, because Drics `Int` stops on
  overflow. Python's `int` is arbitrary precision, so the task is trivial there. All three Python
  answers used `int`.
- **051-allocate**'s hard part in Drics is avoiding overflow in `total * weight`. Python has no
  overflow, so that hint was dropped from the Python prompt.
- The tasks are classic exercises, and Python has huge training coverage. Drics did not exist
  before December 2026.

**Where the port was strict on Python instead.** 012 forbids `sorted`, `.sort` and `heapq` (Drics
forbids `sort` and `sort_by`). 053 forbids `re` and `fnmatch`, since Drics has no regex library.
Tasks that rely on Drics rounding toward zero (038, 041, 043) tell Python that `//` and `%` differ.
That is the same information the Drics prompt gives with "like Drics's `/`".

**The prompts are the same size and detail, except for the guide.** The task part of the prompts is
the same length: 89,453 characters over the 55 Drics prompts (README excluded) and 89,998 for Python,
with medians of 1,264 and 1,286. Both show the same three examples and the same files and environment
variables, using the same templates. **The asymmetry is that Drics gets its 22,860-character README
as a language guide, while Python gets no guide, since the models already know it.** So Drics is
measured with a guide it needs, and Python on prior knowledge.

### Conclusion

- On these 55 tasks, with one sample each, **Python reached the ceiling (165/165 first try) and Drics
  was just below it (160/165 first try, 164/165 after one round of diagnostics).** The models write
  Drics, a language first seen in the prompt, almost as reliably as Python. They do not write it more
  reliably. The 5-answer gap is too small to measure precisely, and both languages are at or near
  100%. **This benchmark cannot show that Drics makes models more correct than Python. It does not
  show that.**
- **Cost:** Drics needed 1.2 to 2.0 times as many output tokens on these tasks (haiku and sonnet
  2.0x, opus 1.2x by totals). It needed 5 to 7 times the total tokens (a per-task median of 6 to 8
  times), mainly because of the README.
- **Every Drics failure was a language trap that a better parser or a lint would remove**
  (`+=` in a match arm, an unused `reverse()` result, `result` as a name). This is the actionable
  result: it shows where the language differs from the habits models bring from Python.
- **What this does not show:** whether Drics's effect and contract checks catch bugs that Python
  would miss. The Python answers were graded only on behaviour, and the hidden tests did not include
  an "effect leak" a Python answer could fail. A benchmark for that claim needs tasks where the bug
  *is* an undeclared effect or a broken contract, plus repeated samples (pass@k with error bars) and
  harder tasks, since both languages are near the ceiling.
- **Small sample:** 55 tasks, 1 sample per task per model, one day, models from one vendor, and tasks
  written by the same agent that wrote the Drics references. A single task is 1.8 points. Treat
  every difference here as anecdotal until it is repeated.

TypeScript was not added. Node 26 is installed and can run `.ts` files directly, but a third port
would need its own 55 descriptions, example translations and reference solutions. That is about as
much work as the Python port, not "little extra".

### Reproducing

```sh
python3 -I bench/xlang/build_pytasks.py                    # pytasks/ from bench/tasks + ports/
python3 -I bench/xlang/py_run_all.py                       # Python references: must be 55/55
DRICS=/path/to/drics python3 -I bench/run_all.py           # Drics references: 55/55
DRICS=/path/to/drics python3 -I bench/xlang/run_lang.py drics sonnet --jobs 4
python3 -I bench/xlang/run_lang.py python sonnet --jobs 4
python3 -I bench/xlang/report.py                           # the tables above
```

`run_lang.py` skips tasks that already have a record, so a run that CLI errors interrupt can be
resumed. Retries with backoff (20 s doubling, up to 7 attempts) are logged to `cli_errors.jsonl`.
