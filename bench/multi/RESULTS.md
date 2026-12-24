# DricsBench in four languages: Drics, Python, Rust and TypeScript

## Run 8: December 22, 2026

The same 55 DricsBench tasks (tier 1: 001–040, tier 2: 041–055), the same three models and the same
protocol in four languages. Drics 0.8.1 with the compact guide is a fresh run. Python is the model
run from bench/xlang (run 4), reused unchanged. Rust and TypeScript are new ports, made the way the
Python port was made. Go is not installed on this machine, so it was skipped.

| | |
|---|---|
| Harness | `bench/multi/run_multi.py`. It imports `bench/guide/run_guide.py` and uses its `ask`, its `solve` and its record format unchanged. The only additions are the Rust and TypeScript graders and prompts. `claude` CLI 2.1.355, 4 parallel jobs per model and language. |
| Models (IDs reported by the API) | haiku = `claude-haiku-5-5`, sonnet = `claude-sonnet-5-6`, opus = `claude-opus-5-6` (the same IDs as runs 4 and 5) |
| Drics | Prototype 0.8.1. `target/release/drics` was copied to `bench/multi/bin/drics-0.8.1` (sha256 `26783a13…`) before the run, and all 55 Drics references pass with that copy. |
| Drics guide | `docs/guide/drics-for-models.md` as it stood when the run started (the "prototype 0.8.1" version, 6,969 characters). It is frozen in `bench/multi/drics-for-models-0.8.1.md` (sha256 `36045108…`), and every record holds the hash. `bench/guide/check_guide.py` passes on it with the frozen binary. |
| Python | **Reused**: bench/xlang run 4. The records are timestamped December 22, 2026, 10:19–10:24 UTC. That run used Python 3.14.7, CLI 2.1.354 and the same model IDs. It was not rerun. |
| Rust | rustc 1.97.1, edition 2021, standard library only, no crates. Each answer is compiled with `-O`. |
| TypeScript | Node.js 26.7.0, which runs `.ts` files directly by stripping the types (a hello-world `.ts` ran). **Node's type stripping does not type-check, and tsc is not installed, so TypeScript is graded on behaviour only, with no type-check feedback.** |
| Protocol | As in bench/xlang and bench/guide. Each task gets one prompt, with no tools, an empty folder and a plain system prompt. The model gets one retry, and only when the static check rejects its answer. The feedback is `drics check --json` for Drics, rustc's errors for Rust, and the error Node prints when it loads the file for TypeScript, each with the signature rules. Hidden test results are never shown. One sample per task, at the CLI's default temperature and thinking. |
| Run times | Drics 12:52–12:56 UTC; Rust and TypeScript 13:04–13:12 UTC. No CLI errors or retries occurred (no `cli_errors.jsonl` was written). |
| Raw data | `target/multi/results/LANG/MODEL/{attempt1,feedback,records}/`. `python3 -I bench/multi/report.py` prints the tables below and writes `target/multi/results/summary.json`. |

### Main table

"First try" is pass@1. "After feedback" allows the one retry. "Total tokens to green" adds up, over
the tasks, every token (input, cache and output, all calls) spent until the first passing answer.
A task that never passed adds every token spent on it. "Median output tokens" is over the first
answers and includes thinking. Cost is the CLI's estimate, summed over all calls.

| Model | Language | Tier | First try | After feedback | Median output tokens, first answer | Total tokens to green | Cost (USD) |
|---|---|---|---|---|---|---|---|
| haiku | Drics 0.8.1 | 1 | 37/40 | 39/40 | 1,241 | 252,705 (1 never green) | 0.07 |
| haiku | Python | 1 | 40/40 | 40/40 | 550 | 71,199 | 0.02 |
| haiku | Rust | 1 | 40/40 | 40/40 | 760 | 84,155 | 0.03 |
| haiku | TypeScript | 1 | 40/40 | 40/40 | 905 | 91,560 | 0.03 |
| haiku | Drics 0.8.1 | 2 | 15/15 | 15/15 | 5,895 | 177,783 | 0.07 |
| haiku | Python | 2 | 15/15 | 15/15 | 2,821 | 75,607 | 0.03 |
| haiku | Rust | 2 | 15/15 | 15/15 | 3,737 | 88,567 | 0.04 |
| haiku | TypeScript | 2 | 15/15 | 15/15 | 3,463 | 92,684 | 0.04 |
| sonnet | Drics 0.8.1 | 1 | 39/40 | 40/40 | 469 | 192,073 | 0.91 |
| sonnet | Python | 1 | 40/40 | 40/40 | 183 | 51,967 | 0.27 |
| sonnet | Rust | 1 | 39/40 | 40/40 | 279 | 58,470 | 0.32 |
| sonnet | TypeScript | 1 | 40/40 | 40/40 | 190 | 55,390 | 0.29 |
| sonnet | Drics 0.8.1 | 2 | 15/15 | 15/15 | 2,195 | 104,075 | 0.61 |
| sonnet | Python | 2 | 15/15 | 15/15 | 1,031 | 42,301 | 0.27 |
| sonnet | Rust | 2 | 15/15 | 15/15 | 1,442 | 47,793 | 0.32 |
| sonnet | TypeScript | 2 | 15/15 | 15/15 | 1,172 | 48,542 | 0.32 |
| opus | Drics 0.8.1 | 1 | 40/40 | 40/40 | 423 | 185,445 | 1.73 |
| opus | Python | 1 | 40/40 | 40/40 | 478 | 62,681 | 0.76 |
| opus | Rust | 1 | 40/40 | 40/40 | 723 | 73,074 | 0.96 |
| opus | TypeScript | 1 | 40/40 | 40/40 | 294 | 61,402 | 0.70 |
| opus | Drics 0.8.1 | 2 | 15/15 | 15/15 | 2,203 | 105,733 | 1.25 |
| opus | Python | 2 | 15/15 | 15/15 | 1,615 | 50,412 | 0.70 |
| opus | Rust | 2 | 15/15 | 15/15 | 2,012 | 59,543 | 0.87 |
| opus | TypeScript | 2 | 15/15 | 15/15 | 1,680 | 53,627 | 0.74 |

All three models together, 165 answers per language:

| Language | First try | After feedback | Retried | Wrong output on hidden tests |
|---|---|---|---|---|
| Drics 0.8.1 | 161/165 | 164/165 | 4 | 0 |
| Python | 165/165 | 165/165 | 0 | 0 |
| Rust | 164/165 | 165/165 | 1 | 0 |
| TypeScript | 165/165 | 165/165 | 0 | 0 |

Every failure in every language was a static-check rejection. No answer that passed the check
gave a wrong result on the hidden tests.

Totals over all 55 tasks:

| Model | Language | Output tokens, all calls | Total tokens, all calls | Median prompt tokens | Median total tokens to pass | Cost (USD) | Total tokens to green / Python | Cost / Python |
|---|---|---|---|---|---|---|---|---|
| haiku | Drics 0.8.1 | 177,251 | 430,488 | 4,179 | 5,939 | 0.14 | 2.93 | 2.61 |
| haiku | Python | 79,065 | 146,806 | 1,097 | 1,849 | 0.05 | 1 | 1 |
| haiku | Rust | 102,486 | 172,722 | 1,131 | 2,366 | 0.07 | 1.18 | 1.23 |
| haiku | TypeScript | 111,181 | 184,244 | 1,175 | 2,377 | 0.07 | 1.26 | 1.32 |
| sonnet | Drics 0.8.1 | 55,161 | 296,148 | 4,157 | 4,941 | 1.52 | 3.14 | 2.79 |
| sonnet | Python | 27,682 | 94,268 | 1,076 | 1,329 | 0.54 | 1 | 1 |
| sonnet | Rust | 35,691 | 106,263 | 1,109 | 1,514 | 0.64 | 1.13 | 1.18 |
| sonnet | TypeScript | 32,024 | 103,932 | 1,154 | 1,411 | 0.61 | 1.10 | 1.12 |
| opus | Drics 0.8.1 | 54,758 | 291,178 | 4,153 | 4,773 | 2.99 | 2.57 | 2.04 |
| opus | Python | 46,727 | 113,093 | 1,072 | 1,658 | 1.47 | 1 | 1 |
| opus | Rust | 63,756 | 132,617 | 1,106 | 1,933 | 1.83 | 1.17 | 1.25 |
| opus | TypeScript | 43,341 | 115,029 | 1,150 | 1,576 | 1.44 | 1.02 | 0.98 |

For every task, "total tokens to green" equals all tokens spent, because no task failed both tries
except haiku's Drics 019 (counted in full).

The median prompt is about 4.2k tokens for Drics, against 1.1k for the other three. The difference
is the guide, about 3,000 tokens per task, since each task is a separate CLI call and the guide is not cached
across tasks. The task text is the same size in every language: the 55 prompts without the guide total
89,998 characters for Python (median 1,286), 93,335 for Rust (median 1,306) and 104,657 for TypeScript
(median 1,475). TypeScript's examples are longer, because of the `kind`-tagged objects. In the
first answers, the median thinking tokens were:

| Model | Drics | Rust | TypeScript |
|---|---|---|---|
| haiku | 1,248 | 325 | 528 |
| sonnet | 236 | 0 | 0 |
| opus | 0 | 0 | 0 |

So haiku and sonnet still think longer before writing Drics.

Median length of the first answers, in characters, and how many of the 55 answers included tests of the
model's own:

| Model | Drics | Python | Rust | TypeScript |
|---|---|---|---|---|
| haiku | 986 (49 with `test`) | 1,165 (53 with `__main__`) | 1,566 (53 with `#[cfg(test)]`) | 1,523 (53 with `import.meta.main`) |
| sonnet | 898 (47) | 585 (13) | 774 (7) | 597 (0) |
| opus | 1,205 (55) | 1,351 (54) | 1,774 (55) | 1,132 (22) |

### Token density of the reference solutions

This compares equal work: the same 55 tasks solved once per language, by the reference solutions.
The Drics references are `bench/reference/`, and the Python ones `bench/xlang/reference/`. The
Rust and TypeScript references were written for this run (`bench/multi/reference/{rs,ts}/`). The
real tokenizer was used through the method of `bench/guide/count_tokens.py`: each text is sent as
a prompt to `claude -p --model haiku`, and the input and cache tokens are read. One correction was
needed. The CLI reads a prompt that starts with `/` as a slash command, and 8 Drics references
start with a `//` comment. The first measurement counted Drics 051 at 56 tokens and Drics 012 at
−221. So every text is now sent after a fixed line, "Source file:", and the count for that line
alone is subtracted. Every text was measured 3 times and the median is used. The 3 samples of a
text differ by at most 4 tokens. Script: `bench/multi/density.py`; data: `target/multi/density/density.json`.

Tokens of the 55 references with full-line comments removed, which is the main figure. The
references differ in how much they comment. "As written" counts the files unchanged.

| Language | Tier 1 total (median) | Tier 2 total (median) | All 55 | / Python | Median per task | Characters | Characters per token | All 55 as written | All but 055, / Python |
|---|---|---|---|---|---|---|---|---|---|
| Drics 0.8.1 | 8,751 (194) | 14,099 (828) | **22,850** | **1.57** | 227 | 55,064 | 2.41 | 23,667 | 1.47 |
| Python | 5,935 (127) | 8,605 (423) | **14,540** | 1.00 | 162 | 35,110 | 2.41 | 14,565 | 1.00 |
| Rust | 8,142 (173) | 13,175 (801) | **21,317** | **1.47** | 253 | 49,637 | 2.33 | 21,483 | 1.38 |
| TypeScript | 6,681 (134) | 10,963 (656) | **17,644** | **1.21** | 192 | 40,036 | 2.27 | 17,743 | 1.21 |

Some per-task figures:
- Drics needs more tokens than Python on 50 of the 55 tasks (per-task median ratio 1.60), and more
  than Rust on 37 (per-task median ratio 1.12).
- The task that differs most is 055-big-rpn: 1,862 tokens in Drics and 1,674 in Rust, where each
  writes its own big integers, against 272 in Python and 341 in TypeScript, which have native ones.
  The last column leaves it out.
- The Drics references also carry contract clauses (`requires`/`ensures`) and type annotations that
  the tasks require. Python has neither, and the Rust and TypeScript references use plain `assert`
  calls.

The references were written by different hands: Drics by the agent that wrote the tasks, Python for
bench/xlang, and Rust and TypeScript by agents for this run. Each was told to write natural,
idiomatic code, but their style is not controlled. Treat differences of 10% or less as style.

### Run-time speed

There are three small CPU-bound programs in each language (`bench/multi/speed/`):
- `loop_sum`: a `while` loop that adds `(i % 7) * i` for i below 3,000,000;
- `fib`: a naive recursive `fib(27)`;
- `sort`: building 200,000 pseudo-random Ints with an LCG, then sorting them with the built-in sort.

`hello` measures process start-up alone. Each figure is the median wall time of 5 runs, process
start included. All four languages printed the same output.
- Rust was compiled once with `rustc -O`, and the compile time is not counted.
- TypeScript ran with `node FILE.ts`, which includes stripping the types.
- Drics ran with `drics run FILE.drc`, which includes the check.

The machine was otherwise idle (load average 0.5). Script: `bench/multi/speed/run_speed.py`; data:
`target/multi/speed/speed.json`.

**Drics is a tree-walking interpreter prototype, so it was expected to be the slowest, and it is
the slowest on two of the three programs.**

| Program | Drics 0.8.1 | Python 3.14.7 | Rust 1.97.1 (-O) | TypeScript (Node 26.7.0) | Drics / Python | Drics / Node | Drics / Rust |
|---|---|---|---|---|---|---|---|
| hello (start-up) | 0.001 s | 0.015 s | 0.001 s | 0.053 s | | | |
| loop_sum | 0.679 s | 0.185 s | 0.005 s | 0.064 s | 3.7x | 10.6x | 126x |
| fib(27) | 0.215 s | 0.025 s | 0.001 s | 0.054 s | 8.6x | 4.0x | 154x |
| sort 200k | 0.099 s | 0.071 s | 0.007 s | 0.124 s | 1.4x | 0.8x | 15x |

How to read this:
- **These programs are too short for Rust and Node.** Their times are close to their start-up times
  (Node needs 53 ms to print "hello"), so the ratios against Rust and Node are lower bounds on the
  interpreter gap, not measurements of it. Without start-up, Node's `fib(27)` takes under 1 ms,
  against 214 ms for Drics.
- **Against Python, which also interprets**, Drics was 3.7 times slower on the loop and 8.6 times
  slower on calls. Without start-up, the call figures are 214 ms against 11 ms, about 20 times.
- **`sort` is mostly Drics's built-in sort, which is native code.** Drics loses there only through
  the 200,000-iteration loop that builds the list. It beats Node only because of Node's start-up.
- Drics starts in about 1 ms, faster than Python and Node.

### Failures

**Drics 0.8.1: 4 first-try failures, 3 fixed by feedback, 1 not.**

| Model | Task | First try | After feedback | Cause |
|---|---|---|---|---|
| haiku | 019-column-total | E101 ×2, "expected `Result<Int, Str>`, found `Option<_>`" | still E101 | It matched `body.parse_int()` with `Some(v) =>` / `None =>`, but `parse_int` returns `Result<Int, Str>`. The diagnostic points at the two arms. Its `fix` says "handle `None` with `match` or `if let`, or use `.unwrap_or(default)`", which points the wrong way: the arms should be `Ok`/`Err`. The model resent the same code. The guide lists `parse_int` without its return type; only the `?` example implies it. |
| haiku | 025-eval-rpn | E101, "expected `Result<Int, Str>`, found `Int`" | pass | The last expression was `stack.first().unwrap_or(0)`, not wrapped in `Ok(...)`. This is a model slip, caught by the checker. |
| haiku | 035-balanced-brackets | L007, "Drics uses `not`, not `!`" | pass | The function was correct, but the model's own `test` block wrote `expect !is_balanced(...)`. As in run 4 (`let result`), Drics checks the model's own tests, so its own test sank the answer. |
| sonnet | 004-largest | P001, "expected an expression, found `not`" | pass | It added an unasked-for `ensures result.is_some() == not xs.is_empty()`. `a == not b` does not parse; it needs `a == (not b)`. Python rejects `a == not b` too; Rust and TypeScript would write `!b`. |

**Rust: 1 first-try failure, fixed by feedback.** Sonnet's 003-is-palindrome had a correct function,
but a stray `== false || true);` in its own `#[cfg(test)]` module gave rustc "unexpected closing
delimiter". rustc parses a `cfg(test)` module even when it is not compiled, so this is the same kind
of failure as Drics's own-test failures, at the level of syntax only.

**TypeScript: none.** **Python (run 4): none.**

Compared with run 5, the same guide method on Drics 0.5, which scored 165/165 first try, this run
scored 161/165. None of the four failures repeats a failure from runs 4 or 5, and three are new kinds:
- `!` in a test;
- `== not` in a contract;
- `parse_int`'s return type.

With one sample per task, this is within noise. It still gives the guide two concrete additions:
`parse_int` returns `Result<Int, Str>`, and `not` needs parentheses after `==`.

### How the ports work

**Like the Python port.** Each task keeps:
- its title, and its description reworded only where the Python text named Python constructs;
- its signatures, in the language's natural form;
- **every hidden example**, with the Drics expected outputs.

`ports/{rs,ts}{1,2}.py` hold the hand-written signatures, the descriptions and the hand-written
examples. `build_tasks.py` translates every other example from its Drics source, guided by the
task's Drics types, and writes `rstasks/` and `tstasks/`. It reuses the Drics-literal parser of
`bench/xlang/build_pytasks.py`. The hand-written examples are function literals and loop-built
inputs, in 032, 037, 039, 042, 044–048 and 050–055, plus a few empty vectors. The drafts were made
by `target/multi/make_drafts.py` from the Python ports, then edited by hand. Every translation is
checked by the reference solutions: Rust **55/55** and TypeScript **55/55** under the graders
(`check_refs.py`), and Drics 55/55 with the frozen binary. Their expected outputs are the Drics
ones, so a reference that passes shows that the hand-written inputs mean the same as the Drics ones.

**Rust conventions.**
- Types: `Int` → `i64`, `Float` → `f64`, `Str` → `String` (a parameter is `&str`), `List<T>` →
  `Vec<T>` (a parameter is `&[T]`), `Map` → `HashMap`, and `Option` stays `Option`.
- Errors: `Result<T, Str>` → `Result<T, String>`.
- Records and enums: records become structs and enums become enums. Each is given with its
  declaration, including `#[derive(Debug, Clone, PartialEq)]`, because the tests compare with `==`.
  A field whose type is the enum itself is a `Box`.
- Parameters: records and data enums are passed by reference, and unit enums by value (`Copy`).
- Function parameters: `impl Fn(..) -> ..`.
- Contracts: a broken `requires` (R001) becomes "the call must panic", and the task asks for `assert!`.

The grader works in four steps:
1. It compiles the answer on its own (`rustc --crate-type lib --emit=metadata`, warnings allowed).
   Its errors are the feedback.
2. It compiles the answer together with a generated `main` (`rustc --edition 2021 -O`, timeout
   120 s). If only this step fails, the signatures are wrong. The feedback is then the required
   signatures plus rustc's error headlines, without the test code.
3. It runs every example inside `catch_unwind`, on a thread with a 512 MB stack. The test run has a
   60 s timeout.
4. It runs each answer in a new folder under `target/multi/tmp/`, which holds the task's files and
   environment variables.

012 forbids the slice `sort*` methods, `BinaryHeap`, `BTreeMap` and `BTreeSet`.

**TypeScript conventions.**
- Types: `Int` and `Float` → `number`, `Str` → `string`, `Bool` → `boolean`, `List<T>` → `T[]`,
  `Map` → `Map`, and `Option<T>` → `T | null`.
- Errors: `Result<T, Str>` → return `T`, or `throw new Error(message)`. This is the same choice the
  Python port made with `ValueError`. It is the most common style in TypeScript code, and it keeps
  signatures unchanged.
- Records are exported interfaces, and the tests use plain objects. Unit-only enums are string
  literal unions (`"Red" | "Green"`). Data enums are `kind`-tagged discriminated unions, using the
  field names of the Python port's dataclasses.
- Contracts: a broken `requires` becomes an `AssertionError` from `node:assert`.

The grader works in four steps:
1. It loads the file as `node` would. The feedback is the error Node prints, such as a syntax error,
   `enum` (which cannot be stripped), or an exception at load time.
2. It checks that each required function is exported and takes no more parameters than the
   signature.
3. It runs the examples in a worker thread with a 512 MB stack, with a 60 s timeout. Results are
   compared structurally: arrays and Maps item by item, objects by their own keys, primitives with
   `===`, so `null` is not the same as `undefined`.
4. A "throws" example passes on any `Error` other than an `AssertionError` whose message is exactly
   the expected text.

012 forbids `.sort` and `.toSorted`, and 053 forbids `RegExp`, as Python forbade `re`.

**The prompts** follow pygrade.py's templates line for line, with the language's name. Each shows
the same three examples, files and environment variables. The closing lines differ by language:
- Rust: "Do not include a `main` function. You may include tests in a `#[cfg(test)]` module."
- TypeScript: "It is run by Node.js 26, which strips the types without type-checking, so use only
  erasable TypeScript syntax (no `enum`, `namespace` or parameter properties)… You may include tests
  under `if (import.meta.main)`."

### Drics-only checks the other languages are spared

All of these favour Python, Rust and TypeScript:

- **Effects.** In Drics, 48 functions must be pure, and 9 must declare exactly `uses File`,
  `uses Env`, `uses File, Env` or `uses e`. The checker enforces this. Python, Rust and TypeScript
  state the same rules in prose and grade behaviour only.
- **Contracts.** 7 functions must have `requires`/`ensures` clauses. The other languages are asked
  for `assert` / `assert!` but nothing checks that one exists. Where Drics tests R001 from the
  function's own `requires` (045, 046, 051, 052):
  - Rust accepts **any** panic, including an index-out-of-bounds or overflow panic.
  - TypeScript and Python accept any `AssertionError`.
  - 051's `ensures` is not checked at all outside Drics.
- **Types.** Drics checks every parameter and return type. Rust checks them too, by compiling the
  tests, which is as strict as Drics. **TypeScript checks nothing**: a wrong annotation passes if the
  behaviour is right. Python checks only the parameter count.
- **The model's own tests.** Drics type-checks the model's `test` blocks (haiku 035 failed there).
  Rust only parses `#[cfg(test)]` (sonnet 003 failed there). Python only compiles `__main__`, and
  TypeScript only parses the `import.meta.main` block. None of them runs those tests.
- **Integer overflow.** Drics stops the program on Int overflow. Rust built with `-O` wraps silently,
  and TypeScript's `number` silently loses precision above 2^53. Python has no overflow. No hidden
  test overflowed in any answer, so this did not change a score.

### Caveats and asymmetries

- **Drics gets a guide; the others get none.** Drics is shown its 3,000-token compact guide with every
  task. Python, Rust and TypeScript rely on years of training data, and Drics did not exist before
  December 2026. The comparison measures "a new language with a cheat sheet" against "languages the
  models know well". The guide is also most of Drics's extra cost (about 2.5 to 3.1 times the total
  tokens of Python, against 1.0 to 1.3 times for Rust and TypeScript).
- **TypeScript has no type checker here.** Node strips the types without checking them, and tsc is not
  installed. So TypeScript was graded on behaviour only, and its feedback round could only report load
  errors. No TypeScript answer needed feedback, so the missing type-check feedback did not affect this run.
- **The task wording came from Drics.** The tasks were written in and for Drics, by the agent that
  wrote the Drics references, and were then ported. They fit Drics's standard library: for example,
  `words()`, `lines()` and `parse_int` match the task rules exactly. Some tasks are also easier
  elsewhere:
  - **055-big-rpn:** Python's `int` and TypeScript's `BigInt` make it trivial. Rust has no big integers
    in std, so it is as hard as in Drics.
  - **011:** Rust's `str::parse::<i64>` matches the integer syntax exactly.
  - **Regular expressions:** TypeScript and Python may use them for the integer and word rules of 011,
    019, 023–025, 028, 033 and 040, which Drics cannot.
  - **Hints that Python did not get:** the TypeScript ports of 023 and 028 name `readFileSync`, and
    024 names `process.env`.
- **The ports were reworded by agents** (one per language and tier), from the Python port and the
  Drics text. They had no outside review.
- **Python was not rerun.** Its numbers are from run 4, about 2.5 hours earlier on the same day,
  with CLI 2.1.354 instead of 2.1.355. The model IDs are the same.
- **This is a small sample:** 55 tasks, one sample per task per model, one vendor's models, and one
  day. One task is 1.8 points. The three best languages sit at the ceiling (164 to 165 of 165), so
  this benchmark cannot rank them. The 4-answer gap between Drics and the others is a handful of
  answers, within noise for a single sample.
- **The speed programs are tiny.** Wall time includes process start-up, which dominates for Rust and Node.

### Conclusion

- **Correctness: all four languages are at or near the ceiling.** First try, the counts were
  Python 165/165, TypeScript 165/165, Rust 164/165 and Drics 0.8.1 161/165. After one round of
  feedback, they were 165, 165, 165 and 164. Every failure was a static-check rejection. No answer
  that passed its checks gave a wrong result. This benchmark does not show Drics making models more
  correct than Rust, TypeScript or Python, and it does not show the opposite with any confidence.
  The Drics failures were:
  - two in code the model added unasked (its own test with `!`, and a contract with `== not`);
  - one API slip (`parse_int` returns a `Result`), which the diagnostic's `fix` did not help with;
  - one forgotten `Ok(...)`.
- **Cost: Drics is the most expensive of the four.** It took 2.6 to 3.1 times Python's total tokens
  to green, and 2.0 to 2.8 times its cost. Rust took 1.13 to 1.18 times and TypeScript 1.02 to 1.26
  times. The difference is mostly the guide in every prompt (4.2k against 1.1k prompt tokens), plus
  longer thinking by haiku and sonnet. In output tokens alone, opus was 1.17 times Python in Drics,
  1.36 in Rust and 0.93 in TypeScript.
- **Density: Drics is not compact.** For the same 55 solved tasks, the Drics references are
  22.9k tokens. That is 1.57 times Python, 1.07 times Rust and 1.30 times TypeScript, and about
  Rust's size. Explicit types, contracts and the lack of a library for common tasks (regular
  expressions, big integers) make up much of the difference. The reference style is not controlled
  across languages, so treat this as a rough measure.
- **Speed:** Drics is an interpreter prototype and is as slow as one: about 4 to 9 times Python on a
  loop and on calls, and 100 or more times Rust. Its start-up is fast, and its built-in sort is native.
- **What this run does not show:** whether Drics's effect and contract checks prevent bugs that the
  other languages let through. None of the 660 answers made an effect or contract mistake that a
  checker would have had to catch. bench/traps and bench/agent found the same.

### Reproducing

```sh
cp target/release/drics bench/multi/bin/drics-0.8.1                     # done once, before the run
python3 -I bench/multi/build_tasks.py                                    # rstasks/ and tstasks/ from bench/tasks + ports/
python3 -I bench/multi/check_refs.py rust                                # Rust references: 55/55
python3 -I bench/multi/check_refs.py ts                                  # TypeScript references: 55/55
DRICS=$PWD/bench/multi/bin/drics-0.8.1 python3 -I bench/run_all.py       # Drics references: 55/55
DRICS=$PWD/bench/multi/bin/drics-0.8.1 python3 -I bench/multi/run_multi.py drics sonnet --jobs 4 \
    --guide bench/multi/drics-for-models-0.8.1.md
python3 -I bench/multi/run_multi.py rust sonnet --jobs 4
python3 -I bench/multi/run_multi.py ts sonnet --jobs 4
python3 -I bench/multi/report.py                                         # the tables above
python3 -I bench/multi/density.py                                        # token density
python3 -I bench/multi/speed/run_speed.py                                # speed
python3 -I bench/multi/grade_rs.py --prompt 014                          # a Rust prompt
```

`run_multi.py` skips the tasks that already have a record, so an interrupted run can be resumed.
