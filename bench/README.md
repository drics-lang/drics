# DricsBench

DricsBench measures how well AI models write code in Drics. A model that has never seen Drics gets
the language README and a task description, writes a solution, and the solution is scored by running
hidden tests with the real `drics` toolchain.

There are **200 tasks** in two tiers. **Tier 1** (132 tasks: 42 easy, 59 medium, 31 hard) asks for one
function each. **Tier 2** (68 tasks, all hard) asks for a small program rather than a function:
several cooperating functions, each with its own signature and tested on its own, or a non-trivial
algorithm, using effects, contracts, recursive enums, maps, function values and `?` together, with
large hidden inputs that rule out slow solutions. Report the two tiers separately.

| Tasks | Tier 1 (easy, medium, hard) | Tier 2 (hard) | Written |
|---|---|---|---|
| 001–040 | 40 (13, 18, 9) | | the pilot; every model tried scores 40/40 or close to it ([RESULTS.md](RESULTS.md)) |
| 041–055 | | 15 | the first tier-2 set, checked against a Python model of each description |
| 056–170 | 70 (23, 29, 18) | 45 | from specs, `xlang/ports/b200/s00_pilot.py` to `s07_systems.py` |
| 171–200 | 22 (6, 12, 4) | 8 | from specs, `xlang/ports/b200/s08_mixed.py` |
| **all** | **132 (42, 59, 31)** | **68** | |

Tasks 056–200 come from one spec per task (`bench/xlang/ports/b200/`, see `lib200.py`):
`build200.py` runs the Python reference (`bench/xlang/reference/NNN-slug.py`) on every example as the
oracle and writes the Drics task and its Python, Rust, TypeScript and Go ports from it, so the five
languages get the same description, examples and expected values (`build200.py 171-200 --check`
validates without writing).

Gate **G0** in [docs/PRODUCTION.md](../docs/PRODUCTION.md) (Section 12)
asks for "a model passes 60% or more of 30 tasks": tasks 001–030 are that set, and they need only
Drics 0.1. Tasks 031–040 need **Drics 0.2**: they use character-level string work (`chars`, `code`,
`from_code`), maps, enums declared by the task, and function values, including one with an effect
variable. The full benchmark in Section 8 is the 200 tasks, compared with Python, Rust, TypeScript
and Go on the same tasks (`bench/xlang/`, `bench/multi/`).

## Layout

| Path | Contents |
|---|---|
| `tasks/NNN-slug.json` | 200 tasks. Tier 1, 132 tasks: 42 easy, 59 medium, 31 hard (001–030: 10, 14, 6; 031–040: 3, 4, 3). Tier 2, 68 tasks, all hard, marked `"tier": 2` (041–055 and 45 of 056–170, 8 of 171–200) |
| `reference/NNN-slug.drc` | A reference solution for every task, which proves the task is solvable (001–030 in v0.1, 031–040 in 0.2, 041–055 in 0.3, 056–200 later; 171–200 on 0.9.25) |
| `xlang/ports/b200/` | The specs of tasks 056–200 and `build200.py`, which builds them in five languages from the Python references in `xlang/reference/` |
| `run.py` | Scores one solution for one task, or prints the prompt for a task |
| `run_all.py` | Scores a folder of solutions against all tasks, or one tier with `--tier N` |
| `run_model.py` | Runs a model on the tasks through the `claude` command-line tool and scores it (`--tier N` for one tier) |

Everything uses only the Python standard library. Run the scripts with `python3 -I`.

## Running

The scripts need a built `drics` binary. They use, in order: the `--drics PATH` flag (`--dric` still works), the `DRICS`
environment variable, or `target/release/drics` in the repository (`cargo build --release`).

```sh
# One task, one solution: prints JSON and exits 0 only if the task passes
python3 -I bench/run.py 014 my-solution.drc
python3 -I bench/run.py 014-parse-setting my-solution.drc --drics target/debug/drics

# All reference solutions (must report 200/200: tier 1 132/132, tier 2 68/68)
python3 -I bench/run_all.py
python3 -I bench/run_all.py --tier 2          # only the 68 tier-2 tasks

# A model's solutions: a folder holding NNN-slug.drc files (a missing file counts as a fail)
python3 -I bench/run_all.py runs/model-x/ --json > runs/model-x.json

# The prompt to give a model for a task
python3 -I bench/run.py --prompt 014
```

`run.py` prints:

```json
{"task": "014-parse-setting", "ok": true, "passed": 7, "failed": 0, "total": 7,
 "check_errors": [], "failures": []}
```

`passed` and `failed` count examples. `check_errors` holds every error from `drics check` and every broken
static rule (below). `failures` lists the examples that did not pass, and `stderr` the toolchain's output.
`--keep` keeps the scratch folder, with the generated test file, for debugging.

## Scoring

A task **passes** only if:

1. every example passes, and
2. `drics check` reports no errors for the solution (warnings are allowed), and
3. the static rules hold:
   - the function exists with the task's parameter types and return type;
   - `must_be_pure`: the function has no `uses` clause;
   - `required_uses`: the function's `uses` clause names exactly those effects, no more and no fewer;
   - `contracts`: the function has each listed clause (`requires`, `ensures`);
   - `forbidden_methods`: the solution never calls these built-in methods (012 forbids `sort` and
     `sort_by`, so the sorting is the model's own).

Tier 2 adds two rules, used only where a task asks for them:

   - `also`: the task names more functions than one, each with its own signature and its own
     `must_be_pure` / `required_uses` / `contracts`. Examples with `"call": NAME` test that function on
     its own. This is how tier 2 checks that the pure core of an effectful program really is pure
     (049, 050): the helper's tests declare no effects, so the checker rejects it if it touches a file.
   - `"fails_with": "R001"`: the example must stop the program with a broken `requires` **of the called
     function itself**. A `requires true`, or a check done with `if` and an error value, fails it. Each
     such example runs alone in its own `drics test` process, as a test that calls the function and
     then `expect false`.

The score is the number of tasks passed: out of 132 for tier 1 (report 001–030 separately too, since
G0 is defined on them) and out of 68 for tier 2. `run_all.py` prints both, and the counts by
difficulty. There is no partial credit for passing some examples.

Purity is checked twice: the static rule catches a `uses` clause, and the checker rejects a pure function
that calls an effectful one, because the generated tests of a pure task declare no effects. The tests of
an effectful task declare exactly `required_uses`, so a solution with an extra effect fails too.

A lowercase name in `required_uses` is an effect variable (037 requires `uses e`). It is checked in the
signature but not declared by the tests. An example may carry its own `"uses"` list: 037 has one that
passes a function reading an environment variable, so the tests prove the solution is effect-polymorphic
rather than pure.

## How the tests are made

For each example, `run.py` appends this to a copy of the solution and runs `drics test` on it:

```
test "dricsbench example 3" uses File {
    expect sum_file("/tmp/dricsbench-x1y2/bad.txt") == Err("line 3: not a number")
}
```

The `uses` clause appears only for effectful tasks. Before the run it creates a scratch folder, writes
the task's `files` into it and replaces `$DIR` in the examples with its path. It sets the task's `env`
variables for the `drics` process. Each example is its own test, so one failure does not hide the others.

## Task format

```json
{
  "id": "014-parse-setting",
  "title": "Parse a key=value setting",
  "difficulty": "easy | medium | hard",
  "description": "What the model is told. Precise about edge cases and exact error texts.",
  "function": {"name": "parse_setting", "params": [{"name": "line", "type": "Str"}],
               "returns": "Result<Setting, Str>"},
  "must_be_pure": true,
  "required_uses": [],
  "contracts": [],
  "types": ["type Setting {\n    key: Str\n    value: Str\n}"],
  "examples": [{"args": ["\"name=drics\""], "expected": "Ok(Setting { key: \"name\", value: \"drics\" })"}],
  "tags": ["parsing", "records", "result"],
  "files": {"name.txt": "contents"},
  "env": {"NAME": "value"}
}
```

Tier-2 tasks add `"tier": 2` and may add:

```json
{
  "also": [{"name": "include_target", "params": [{"name": "line", "type": "Str"}],
            "returns": "Option<Str>", "must_be_pure": true, "required_uses": [], "contracts": []}],
  "examples": [{"call": "include_target", "args": ["\"#include a.txt\""], "expected": "Some(\"a.txt\")"},
               {"args": ["0", "[1]"], "fails_with": "R001"}],
  "shown_files": ["main.txt"]
}
```

`shown_files` limits which of the task's `files` the prompt prints (the rest are hidden test data).
A task without `"tier"` is tier 1, and tier-1 tasks use none of these fields, so they score exactly
as before.

`args` and `expected` are Drics source, so the runner can write `expect name(args) == expected`.
They can be any expression: a function literal (`fn(x: Int) -> Int { x + 1 }`), an enum variant, or a
block that builds a map (`{ let mut m: Map<Str, Int> = Map(); m["a"] = 1; m }`). An example's optional
`uses` replaces the effects its test declares. `types` are the record and enum declarations the
solution must contain; the descriptions repeat them. `files`, `env`, `forbidden_methods` (a list of
method names) and an example's `uses` (a list of effects) are present only where a task needs them.

## Prompting a model

Give the model the language README (`README.md` at the repository root) and the task, and nothing else:
no other Drics code, no reference solutions. `run.py --prompt NNN` prints the standard prompt. It holds
the README, the signature, the description, the first three examples (all of them are tested; the rest
are hidden edge cases) and an instruction to answer with one source file without a `main`. A tier-2
prompt also lists every required signature, shows a `fails_with` example as a call that stops the
program, and prints the shown test files and environment variables, with `$DIR` standing for the
scratch folder. Extract the
code from the reply, save it as `NNN-slug.drc` and score the folder with `run_all.py`.

Record for every run: the model and its version, the date, the README version (or commit), the
temperature, and whether the model could run `drics check` and retry. The G0 number is **one attempt, no
tool feedback** (pass@1). A run with `drics check --json` feedback is a useful second number, because it
measures how well the diagnostics guide a model, which is a design goal.

## What tier 1 covers (001–040)

| Area | Tasks |
|---|---|
| Strings | 002, 003, 005, 007, 008, 013, 020, 031, 033, 034, 035, 040 |
| Lists and algorithms | 001, 004, 012, 016, 018, 021, 026, 029, 030, 032, 039 |
| Parsing with `Result` errors | 011, 014, 017, 019, 023, 024, 025, 028, 034, 038 |
| Records | 014, 015, 022, 027, 028, 039 |
| Contracts (`requires` / `ensures` required) | 006, 010, 029 |
| Effects: must declare exactly `uses File` / `uses Env` | 023, 024, 028 |
| Effects: effect variable (`uses e`) | 037 |
| Effects: must stay pure | all other 36 |
| `Option` | 004, 009, 013, 016 |
| Float | 009 |
| Character-level strings (`chars`, `code`, `from_code`) | 031, 034, 035, 040 |
| Maps | 032, 033, 038, 039, 040 |
| Enums declared by the task | 036, 038 (recursive) |
| Function values (`Fn` parameters) | 037, 039 (pure `Fn`) |

Tasks 001–030 avoid what v0.1 lacked: enums, closures, maps, generics and stdin. Tasks 031–040 use the
first four of those; none uses generics or stdin, which 0.2 still lacks.

## Tier 2 (041–055)

Every tier-2 task is hard. Each needs several cooperating functions or a real algorithm, fixes its
error messages and tie-breaks exactly, and has hidden inputs large enough that an exponential
solution cannot finish (the whole test run of a reference takes under a second).

| Task | What it asks | What makes it hard |
|---|---|---|
| 041-eval-arith | Tokenise, parse and evaluate integer arithmetic (`+ - * / %`, unary minus, parentheses) | Parse fully before evaluating; five exact errors with positions in a fixed priority; `/` and `%` round toward zero |
| 042-json-pretty | Pretty-print a recursive `Json` enum whose objects hold `Member` records | Mutually recursive types; exact indentation, empty `[]`/`{}`; escaping with `\u00xx` for control characters |
| 043-stack-machine | Interpret a 15-instruction stack machine with `Call`/`Ret` | Error priority per instruction (step limit, underflow, jump target, division); exact 100,000-step boundary |
| 044-topo-order | Order jobs by dependencies, smallest name first | Error priority (duplicate, unknown dependency, cycle); the cycle error lists every unplaceable job |
| 045-lru-cache | Simulate an LRU cache over "put"/"get" operations | Recency on both get and put; four ordered parse errors; `requires capacity > 0` tested with R001 |
| 046-cheapest-path | Dijkstra with tie-breaks: cost, then fewest edges, then smallest path | Zero-cost edges, parallel edges, self-loops; `requires` must validate every edge (three R001 tests) |
| 047-count-paths | Count paths to 0 through a step function, modulo 1,000,000,007 | Effect variable (`uses e`); a memo map threaded through returns (no shared state); depth-first error order; unreachable bad states rule out bottom-up |
| 048-diff-lines | An LCS edit script with an exactly specified tie-break | Needs the suffix-LCS table; 70×70 inputs; `>=` versus `>` matters |
| 049-include-files | Expand `#include` lines recursively across files | `uses File` in the shell, a pure `include_target` tested alone; cycle chains and line-numbered errors through `?` |
| 050-load-settings | Load a settings file with `${NAME}` references to earlier keys and the environment | `uses File, Env` plus an effect-polymorphic `expand_vars` tested alone; a closure that captures the settings; a literal `${` needs `\${` |
| 051-allocate | Split an amount by weights with the largest remainder method | `requires` must reject bad inputs (four R001 tests) and `ensures` is required; `total * weight` overflows Int unless decomposed |
| 052-event-scheduler | Discrete event simulation with a handler that may have effects | Effect variable; ties by scheduling order; exact past-event and limit errors; `requires limit > 0` tested |
| 053-regex-match | Whole-text matching for `.`, escapes, classes, `* + ?` | Five exact pattern errors; pathological patterns that rule out backtracking without memoisation |
| 054-type-check | Type-check a small typed lambda calculus and print the type | Right-associative arrow printing; sub-terms checked left to right before a term's own rule; seven exact messages |
| 055-big-rpn | RPN calculator over numbers with hundreds of digits | Own big-integer add, subtract, multiply with signs; canonical output; Int overflow is an error, so Int cannot be used |

| Area | Tier-2 tasks |
|---|---|
| Recursive enums | 041 (parsed AST, if the solution builds one), 042, 043, 053 (if parsed to atoms), 054 |
| Maps with function values | 047, 050 |
| `Result` and `?` across layers, exact messages | 041, 043, 044, 045, 049, 050, 053, 054, 055 |
| Contracts tested with `fails_with` | 045, 046, 051, 052 (and `ensures` required by 051) |
| Effects: `uses File` / `uses File, Env`, with a pure or effect-polymorphic helper tested alone | 049, 050 |
| Effects: effect variable (`uses e`) | 047, 050, 052 |
| Memoisation or a DP table required | 047, 048, 053 |
| Graph algorithms | 044, 046 |

## Tasks 171–200

The last 30 tasks fill areas the first 170 cover thinly. Every one has a Python reference (the
oracle), a Drics reference, and hidden examples with edge cases and inputs large enough to rule out
the slow algorithm the description warns about. No hidden value is above 2^53 - 1, so TypeScript's
`number` is exact on all of them.

| Task | Tier, difficulty | What it asks | Areas |
|---|---|---|---|
| 171-gray-code | 1, easy | The n-bit reflected Gray code | bits without bit operators, `requires` |
| 172-parse-hex-color | 1, easy | Parse `#rgb` / `#rrggbb` | records, ordered errors |
| 173-file-tail | 1, easy | The last n lines of a file | `uses File`, `\r\n` |
| 174-luhn-check | 1, easy | The Luhn checksum | non-ASCII digits are not digits |
| 175-pascal-row | 1, easy | A row of Pascal's triangle | `requires` and `ensures`, overflow of the naive formula |
| 176-weighted-choice | 1, easy | Pick an item with probability by weight | `uses Random`, deterministic tests |
| 177-leb128-decode | 1, medium | Decode a stream of LEB128 numbers | bits, redundant groups, overflow |
| 178-chmod-symbolic | 1, medium | Apply `u+x,go-w` to a mode | bits, a small grammar, `requires` |
| 179-polygon-area | 1, medium | Shoelace area and orientation | Float, a unit enum |
| 180-autocomplete | 1, medium | Top k words by frequency for a prefix | maps, tie-breaks |
| 181-free-slots | 1, medium | Free time between busy slots | intervals |
| 182-find-all-occurrences | 1, medium | Every (overlapping) match of a pattern | KMP; naive is too slow |
| 183-find-on-path | 1, medium | Look a file up along a PATH-like variable | `uses Env, File` |
| 184-fresh-cache-entries | 1, medium | The keys of a cache that are still fresh | `uses Clock`, records |
| 185-base-convert | 1, medium | Convert hundreds of digits between bases | arbitrary size, `requires` |
| 186-unique-prefixes | 1, medium | Shortest unique prefixes | sorting; pairwise is too slow |
| 187-huffman-size | 1, medium | The size of a Huffman encoding | a heap |
| 188-next-greater | 1, medium | Next greater element | a monotonic stack |
| 189-segmented-primes | 1, hard | Primes in a window near 10^10 | a segmented sieve, `requires` |
| 190-fenwick-queries | 1, hard | Point updates and range sums | an enum with payloads, a Fenwick tree |
| 198-bellman-ford | 1, hard | Shortest paths with negative edges | `List<Option<Int>>`, reachable negative cycles only |
| 199-bridges | 1, hard | Bridges of a multigraph | an explicit DFS stack (20,000 deep) |
| 191-canonical-huffman | 2, hard | Canonical codes from lengths, and decoding | maps, Kraft inequality, exact errors |
| 192-lz77 | 2, hard | LZ77 compress and decompress | overlapping copies, `requires` |
| 193-sorted-set-ops | 2, hard | Union, intersection, difference of sorted lists, and a k-way union | **generic** code shared by Int and Str, a heap or rounds |
| 194-build-planner | 2, hard | What `make` would rebuild | `uses File` with a pure `parse_rules` tested alone, cycles |
| 195-checked-min-heap | 2, hard | A heap whose invariant is a contract | `requires` and `ensures` that call `is_min_heap`, R001 tests |
| 196-seeded-maze | 2, hard | A maze from a MINSTD seed | a seeded generator, `requires`, an explicit stack |
| 197-cron-next | 2, hard | The next time a cron schedule fires | calendars, a pure core and `uses Clock` (deterministic: always or never due) |
| 200-symbolic-derivative | 2, hard | Derivative, simplification and printing of expressions | a recursive enum, exact precedence rules |

## Limits of the benchmark

- 200 tasks still give a coarse rate: one task is 0.76 points of tier 1 and 1.5 of tier 2, and the
  001–030 set behind G0 is 3.3 points a task. Report the count, not just a percentage.
- The examples are the only check of behavior. A solution can pass with wrong behavior the examples miss.
- The `requires`/`ensures` rule checks that a clause exists, not that it is the right one. Tier 2's
  `fails_with` examples test that a `requires` rejects the stated bad inputs; nothing yet tests the
  strength of an `ensures`.
- Tasks were written by the same agent that wrote the reference solutions, so they fit the language
  well. The descriptions of 001–030 had one review pass for ambiguity (they now say `None` instead of
  "no value", and no longer claim there is no built-in sort); someone else should still review all 40
  before G0 is decided.
- Tier 2's expected outputs were computed by a separate Python model of each description, which the
  Drics references then had to match, but the descriptions have had no outside review and no model
  has been run on tier 2 yet.
