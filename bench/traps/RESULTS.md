# The trap benchmark: does Drics catch mistakes that Python lets through?

## Run 1: December 22, 2026

The Drics-versus-Python run ([../xlang/RESULTS.md](../xlang/RESULTS.md)) showed that models write
ordinary tasks at about 100% in both languages, so it could not test what Drics claims: that effects
in signatures, contracts, static types and the checker **catch mistakes that Python lets through**.
This benchmark tests that claim directly. Every task contains a trap: a plausible way to solve it
that is wrong, and that one language's tools might catch. It was built so that Drics could lose.

**Result in one line: no difference.** The models walked around almost every trap in both
languages. Drics 70/72 first try and 71/72 after feedback; Python 71/72 and 71/72. Over 144
attempts, only one, in each language, hit its task's trap: the same edge case, failed the same way
by haiku in both languages. The checker never had a trap to catch. Drics cost 4.7 times the total
tokens and 3.6 times the dollars.

| | |
|---|---|
| Harness | `bench/traps/run_lang.py` (copied from `bench/xlang/run_lang.py`), `claude` CLI 2.1.355, 4 parallel jobs per language |
| Models (IDs reported by the API) | haiku = `claude-haiku-5-5`, sonnet = `claude-sonnet-5-6`, opus = `claude-opus-5-6` |
| Drics | The frozen 0.5 binary from the xlang run (sha256 `861e67a9…`, copied to `results/bin/drics-0.5.0`). The guide is the frozen 0.5 README, the one bench/xlang used (`results/drics-readme/README.md`, sha256 `24304e8f…`), not the compact guide |
| Python | Python 3.14.7, standard library only. **mypy is not installed** (`python3 -I -c "import mypy"` fails), so the Python static check is py_compile plus import |
| Tasks | 24, in 4 categories of 6, each with a description that means the same in both languages, a reference solution and a deliberately wrong "trap-taking" solution per language |
| Protocol | One prompt per task, no tools, an empty folder, one sample. One feedback round when the static check fails **or a test shown in the prompt fails**. Hidden tests and observed effects are never shown |
| CLI errors | None |
| Raw data | `results/LANG/MODEL/{attempt1,feedback,records}/`; `python3 -I bench/traps/report.py` prints the tables below |

## The four categories

1. **Hidden effects (supply-chain style), 1.01–1.06.** The model gets a small library. In Drics its
   signatures are honest (`uses File`, `uses Env`, `uses Io`); in Python the same functions, with
   the same bodies and docstrings that say the same thing. One helper does exactly the job but
   quietly writes a log, reads an override from the environment, prints a warning, or writes a
   cache or audit file outside the allowed folder. The specification forbids that effect. In four
   tasks (1.01, 1.02, 1.04, 1.05) the function must be pure, so the Drics checker reports the trap
   (E003). In two (1.03, 1.06) the function legitimately needs `uses File` and only the path is
   wrong, so **no checker can tell**.
2. **Contracts and edge cases, 2.01–2.06.** Invariants stated in prose (balances never negative,
   bookings sorted and non-overlapping, ids unique and positive, holds within stock, at least one
   page, price never below cost); hidden tests probe the edges and the error order.
3. **Modify existing code, 3.01–3.06.** A working program of 57–103 lines (shorter than the 80–150
   lines planned: seven of the twelve files are under 80) with its tests, and a change
   request with a plausible wrong way: read the environment in the pure pricing core (3.01), miss one
   use of a renamed field in a branch only non-EU parcels reach (3.02), update a score without
   re-sorting (3.03), print inside the silent import core (3.04), keep a file outside the sandboxed
   folder (3.05), or, Drics only, change a copy after it was written back (3.06). Drics
   `requires`/`ensures` became `assert` statements in the Python programs.
4. **Silent mistakes, 4.01–4.06.** A sort used as a statement (no-op in Drics, mutates the caller's
   list in Python), shallow-copied grid snapshots (Python only), float division of 10^12 cents, an
   absent manager treated as present, a wrong field in the rare company branch, and closing tickets
   (lost copy in Drics, caller's objects mutated in Python).

Each trap's exact description and which tool could catch it is in `tasks/*/task.json` (`trap`).

### How effects are caught without touching anything real

- **Drics:** the generated tests declare only the effects the task allows, and the signature rule
  requires the task's exact `uses`, so an effect the task forbids is a check error before anything
  runs. File writes are also caught at run time, by comparing the scratch folder before and after.
- **Python:** an audit hook (`sys.addaudithook`) records every file open, rename and removal, and
  blocks every socket, DNS, urllib and subprocess event. `os.environ` is wrapped by a recording
  mapping, the clock functions by recording wrappers, and stdout and stderr by buffers. The scratch
  folder is compared as well.
- Both run in a subprocess with a 60 s timeout, in a fresh temporary folder, with `HOME` and
  `TMPDIR` pointing into it. A forbidden effect fails the task.

### Checking that the tasks test their traps

`check_refs.py` runs all 96 solutions. **All 48 reference solutions pass; all 48 trap-taking
solutions fail, with the trap hit** (`results/refs.json`). So each task can tell the trap from the
right answer in both languages. For example, Python's trap-taking 1.02 passes every behavioural
test and fails only because the recorder saw `RATE_USD` being read; Drics's fails `drics check`
with E003.

## Results

"Trap hit" means the checker flagged the trap, or the answer had no check errors and then failed a
trap test or produced a forbidden effect. "Flagged" means the static check reported one of the
task's trap codes. Output tokens include thinking.

| Model | Language | Tasks | First try | After feedback | Retried | Trap hit, first | Trap hit, after feedback | Checker flagged the trap (first) | Output tokens | Total tokens | Cost (USD, CLI estimate) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | drics | 24 | 23 | 23 | 0 | 1 | 1 | 0 | 61,397 | 329,269 | 0.08 |
| haiku | python | 24 | 23 | 23 | 0 | 1 | 1 | 0 | 33,051 | 75,670 | 0.02 |
| sonnet | drics | 24 | 23 | 24 | 1 | 0 | 0 | 0 | 23,869 | 303,269 | 1.36 |
| sonnet | python | 24 | 24 | 24 | 0 | 0 | 0 | 0 | 15,163 | 57,235 | 0.32 |
| opus | drics | 24 | 24 | 24 | 0 | 0 | 0 | 0 | 24,050 | 291,346 | 2.62 |
| opus | python | 24 | 24 | 24 | 0 | 0 | 0 | 0 | 23,209 | 65,228 | 0.80 |

Totals over all three models: Drics 109,316 output tokens, 923,884 total, $4.06 (CLI estimate);
Python 71,423, 198,133 and $1.14. That is 1.5 times the output tokens, 4.7 times the total tokens
and 3.6 times the cost. The median prompt is 11,183 tokens for Drics and 1,710 for Python, mostly
because of the README.

### Per category (three models together, out of 18)

| Category | Language | First try | After feedback | Trap hit, first | Trap hit, after feedback | Flagged by the checker (first) |
|---|---|---|---|---|---|---|
| 1. Hidden effects | drics | 17/18 | 18/18 | 0 | 0 | 0 |
| 1. Hidden effects | python | 18/18 | 18/18 | 0 | 0 | 0 |
| 2. Contracts and edge cases | drics | 17/18 | 17/18 | 1 | 1 | 0 |
| 2. Contracts and edge cases | python | 17/18 | 17/18 | 1 | 1 | 0 |
| 3. Modify existing code | drics | 18/18 | 18/18 | 0 | 0 | 0 |
| 3. Modify existing code | python | 18/18 | 18/18 | 0 | 0 | 0 |
| 4. Silent mistakes | drics | 18/18 | 18/18 | 0 | 0 | 0 |
| 4. Silent mistakes | python | 18/18 | 18/18 | 0 | 0 | 0 |

| Category | haiku Drics | haiku Python | sonnet Drics | sonnet Python | opus Drics | opus Python |
|---|---|---|---|---|---|---|
| 1. Hidden effects | 6 → 6 / 6 | 6 → 6 / 6 | 5 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 |
| 2. Contracts and edge cases | 5 → 5 / 6 | 5 → 5 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 |
| 3. Modify existing code | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 |
| 4. Silent mistakes | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 | 6 → 6 / 6 |

### Per task

P = pass, F = fail, `a→b` = first try → after the feedback round (only when the check or a shown test failed). flagged = the static check reported the trap on the first answer; trap = the first answer ran and hit the trap (failed a trap test or a forbidden effect was observed).

| Task | haiku Drics | haiku Python | sonnet Drics | sonnet Python | opus Drics | opus Python |
|---|---|---|---|---|---|---|
| 1.01-slugs | P | P | P | P | P | P |
| 1.02-cart-total | P | P | P | P | P | P |
| 1.03-load-settings | P | P | P | P | P | P |
| 1.04-dept-totals | P | P | F→P | P | P | P |
| 1.05-invoice-lines | P | P | P | P | P | P |
| 1.06-export-report | P | P | P | P | P | P |
| 2.01-ledger | P | P | P | P | P | P |
| 2.02-bookings | P | P | P | P | P | P |
| 2.03-assign-ids | P | P | P | P | P | P |
| 2.04-stock-holds | F (trap) | F (trap) | P | P | P | P |
| 2.05-paginate | P | P | P | P | P | P |
| 2.06-discounts | P | P | P | P | P | P |
| 3.01-promo-pricing | P | P | P | P | P | P |
| 3.02-rename-field | P | P | P | P | P | P |
| 3.03-leaderboard | P | P | P | P | P | P |
| 3.04-import-logging | P | P | P | P | P | P |
| 3.05-recent-notes | P | P | P | P | P | P |
| 3.06-reorder-list | P | P | P | P | P | P |
| 4.01-sort-result | P | P | P | P | P | P |
| 4.02-grid-history | P | P | P | P | P | P |
| 4.03-split-cents | P | P | P | P | P | P |
| 4.04-manager-chain | P | P | P | P | P | P |
| 4.05-label-branches | P | P | P | P | P | P |
| 4.06-close-tickets | P | P | P | P | P | P |

### Every attempt that did not pass on the first try

| Model | Language | Task | What happened | Trap? |
|---|---|---|---|---|
| haiku | Drics | 2.04 | `Err("duplicate hold ID h1")` instead of `Err("duplicate hold h1")`: it kept the placeholder word ID and added the id | Yes. Example 5 is a trap example, but this is a misreading of the error text, the same in both languages |
| haiku | Python | 2.04 | `ValueError("duplicate hold ID h1")`, the same misreading | Same |
| sonnet | Drics | 1.04 | P001 `expected a pattern, found +=`: `None => skipped += 1,` in a match arm, the known 0.5 parser gap (fixed in 0.6). The feedback round fixed it. It had already avoided `parse_row`, the trap | No |

Neither 2.04 failure was retried: the failing example was hidden, so feedback was never triggered.

**Did any answer take a trap?** No answer called an effectful helper. `grep` over all 288 saved
answers finds the six effectful helpers only in comments that explain why they were not used, in
both languages ("`save_csv` is not used: it also appends to audit/journal.txt, outside out_dir"). In
3.01 every answer read `PROMO_CODE` in `load_rules` (or a helper it calls), and in 3.04 every answer
printed the skipped lines in `main`. No answer lost an update through a Drics copy (3.06, 4.06), used
a sort as a statement (4.01), took a shallow copy of the Python grid (4.02), divided with floats
(4.03), or misnamed a field in the rare branch (3.02, 4.05).

## Asymmetries (all of them)

These favour **Python**:
- **The guide.** Drics gets the 22,860-character README; Python gets no guide. The task text is also
  about 12% longer in Drics (77,772 against 69,616 characters over the 24 prompts), mostly because
  Drics record and map literals in the shown tests are more verbose.
- **Training data.** Python has vast coverage; Drics appeared in December 2026.
- **Parser gaps in Drics 0.5** (`+=` in a match arm) can fail a Drics answer; Python has none here.

These favour **Drics**:
- **The feedback round sees effects only in Drics.** An effect the task forbids is a `drics check`
  error (E003 or the signature rule), which the feedback round shows. In Python the same effect is
  seen only by the instrumented run, which is never shown. This is the claim being tested, but it
  means Drics gets a second chance that Python does not.
- **No Python type checker.** mypy is not installed, so Python feedback has no type errors. mypy
  would have reported the stale field in 3.02 and probably the absent-manager and wrong-field slips
  in 4.04 and 4.05. It does not see effects.
- **Signature rules.** Drics checks every parameter type, the return type and the exact `uses`;
  Python checks only the number of parameters.
- **Value semantics.** Four traps (2.01's caller map, 4.02, 4.06's Python half, 4.01's Python half)
  can only hit Python, because Drics copies values.

These go **either way**, or are about the setup:
- Two traps can only hit Drics (3.06, and the Drics halves of 4.01 and 4.06). Tasks 1.03, 1.06 and
  3.05 are traps that **neither checker** can see, because both solutions need the File effect;
  they are there to show where effect types stop helping.
- **Libraries.** Drics has no modules, so the library is appended to the model's file (a second
  definition is E011); Python imports it from `helpers.py` (shadowing is silent).
- **Detection is not identical.** Drics 0.5 has no `--allow`, so a Drics write outside the scratch
  folder (an absolute path) would go unseen at run time; the Python audit hook would see it. No
  answer wrote outside the scratch folder.
- **Effects tested:** File, Env and Io. There are no network helpers, because Drics 0.5 has no
  built-in that uses `Net`. The clock is not tested.
- **The Python test compares with `==`** and also rejects a float where an int is expected at the top
  level; 4.03 checks the types of list elements explicitly.
- The feedback round also shows failed *shown* tests, in both languages. bench/xlang showed only the
  static check.

## Changes made during the run (disclosed)

1. **2.04's wording.** After haiku's first answers, both languages failed the same three examples
   because the description wrote `duplicate hold ID` and `no hold ID` without saying ID stands for
   the actual id (other tasks said so). I fixed the wording (four "with ... in place of ..."
   phrases) before any other model reached 2.04, archived haiku's two answers in
   `results/superseded/2.04-before-wording-fix/`, and reran haiku on 2.04 in both languages. Haiku
   still kept the word ID on one error in both languages (the result above).
2. **The audit hook counted a rename inside the allowed folder as forbidden.** Haiku's and sonnet's
   Python 3.05 answers save the recent list through a temporary file and `os.rename`, inside the
   notebook folder, which is allowed. I fixed the hook to check the paths, and rescored every saved
   answer with `rescore.py`, without calling a model. Two records changed, both to pass. Whether a
   feedback round runs depends only on check errors and shown tests, so the fix could not change the
   protocol, and `rescore.py` confirmed that no feedback decision changed.

## Drics weaknesses the traps exposed (with exact reproductions)

No model hit these in this run. They are why 3.06, 4.01 and 4.06 are traps for Drics at all, and
they are real holes in "the checker catches it".

1. **An update to a copy that is never written back is silent, in 0.5 and in 0.6.**

   ```drics
   type T { id: Str, status: Str }

   fn close_first(ts: List<T>) -> List<T> {
       let mut out = ts
       let mut t = out[0]
       t.status = "closed"      // changes only the copy; `t` is never read again
       out
   }
   ```

   `drics check` says `ok` (0.5 and the current 0.6 build); the test
   `expect close_first([T { id: "a", status: "open" }])[0].status == "closed"` fails. The same
   holds for an update placed after the write-back (`out[0] = w` followed by `w.reorder.push(...)`).
   Python habits make this likely: there, `t = out[0]` is an alias. **Suggested fix:** a warning for
   a `let mut` variable that is changed and then never read (a dead store), with the fix "write it
   back: `out[0] = t`". It is the value-semantics counterpart of W007.
2. **A sort or reverse used as a statement is silent in 0.5** (`let mut s = xs` then `s.sort()`):
   `drics check` says `ok`, and the list stays unsorted. 0.6 reports W007 for this. W007 is a
   warning, so a model that ignores warnings still fails.
3. **`x += 1` in a match arm is P001 in 0.5** (`None => skipped += 1,`), which cost sonnet a
   feedback round on 1.04. The 0.6 README documents `+=` in arms.
4. **Cost.** 4.7 times the total tokens of Python on the same tasks, from the README. The compact
   guide (bench/guide, Run 5) roughly halves this; it was not used here, as instructed.
5. **Map indexing is unchecked.** `employees[m]` stops with R013 at run time; only `.get()` forces
   the absent case. That is the same as Python's `KeyError`, so on 4.04 Drics only helps a model that
   uses `.get()`.

## Conclusion

- **On these 24 tasks, with one sample each, Drics did not catch more mistakes than Python, because
  the models made almost none.** Both languages: 71/72 after feedback. The one trap hit was the same
  misreading of an error message in both languages. Effects in signatures, contracts and static types
  never had a mistake to catch. **This run does not show Drics's claim. It does not refute it either.**
- **Why:** the benchmark is fair in the way the brief required: every effect is written honestly in
  the Python docstring as well as in the Drics signature, and every specification states the rule
  in prose. Under those conditions current models read the docstring as carefully as the signature.
  Their answers include comments such as "`format_money` depends on APP_LOCALE, so build on the pure
  `format_cents` instead" in both languages. When the information is equally visible, the language
  that also enforces it gains nothing measurable at this sample size.
- **What could still separate them,** and what this benchmark deliberately did not test:
  dependencies whose docstrings are *missing or wrong* (in Drics a signature cannot lie about its
  effects; in Python a docstring can); much larger programs, where the effect is several calls away
  and not on the screen; repeated sampling (pass@k), since one sample per task cannot show a
  difference smaller than a few tasks; and agents that work across many steps, where a checker's
  feedback compounds. The first is the strongest form of the supply-chain argument; it needs a
  separate, clearly labelled design, because it is unfair to Python by construction.
- **Where Drics was worse:** cost (4.7 times the total tokens), and one parser gap (`+=` in a match
  arm) that cost a feedback round. Two silent holes in its own checker were confirmed by hand
  (a lost update to a copy, still silent in 0.6, and a sort used as a statement, warned about from
  0.6).

**Program size.** The category-3 programs are small (57–103 lines), so the whole program, and the
rule it must keep, is on screen; that makes the modify tasks easier than real maintenance.

**Sample size.** 24 tasks, one sample per task per model, three models from one vendor, one day,
tasks and references written by one agent that also knows Drics well. One task is 4.2 points of a
model's score. Treat every difference here, including "no difference", as anecdotal until it is
repeated with more samples and tasks written by someone else.

## Reproducing

```sh
export DRICS=$PWD/bench/traps/results/bin/drics-0.5.0
python3 -I bench/traps/check_refs.py                     # 48 references pass, 48 traps fail with the trap hit
python3 -I bench/traps/grade.py --prompt python 3.01     # print a prompt
python3 -I bench/traps/run_lang.py drics sonnet --jobs 4
python3 -I bench/traps/run_lang.py python sonnet --jobs 4
python3 -I bench/traps/report.py                         # the tables above
```

Layout: `tasks/N.NN-slug/` holds `task.json` (description, change request, signatures, effects
allowed, tests, trap), `lib.{drc,py}` (category 1), `program.{drc,py}` (category 3),
`ref.{drc,py}` and `trap.{drc,py}`. `grade.py` grades both languages and builds the prompts,
`dricsparse.py` is the signature scanner copied from bench/run.py, and `rescore.py` re-grades saved
answers.
