# Starter issues: texts ready to post

Phase 0, item 8 (docs/community/README.md). Each section below is one GitHub issue: the heading is
its title, the first line its labels, the rest its body. They are posted from this file, so the
repository keeps the text. Every one is small, real and checkable, and none touches the trusted base
(AGENTS.md): a change there is a maintainer's decision, and these issues say so where it matters.

All of them start the same way: read CONTRIBUTING.md (sign your commits with `git commit -s`; say if
an AI tool helped), then comment on the issue to say you are taking it.

---

## Speed suite: add a program for an area it does not cover

Labels: `good first issue`, `benchmarks`

The speed suite (`bench/perf/progs/`) has 20 programs in Drics, Python, Rust, Go, JavaScript and
Swift. It has no program for: a JSON-like parser with nested values, a hash-heavy string workload
(anagram groups), or a matrix multiply. Pick one, write it in all six languages with identical output,
and add it to `PROGRAMS` in `bench/perf/run_perf.py`.

Done when: `python3 bench/perf/run_perf.py` runs it in every language and every output matches.

## DricsBench: port the tasks to Java (or Kotlin)

Labels: `help wanted`, `benchmarks`

DricsBench (`bench/tasks/`, 200 tasks) compares the code models write in Drics, Python, Rust,
TypeScript and Go. Each task has a Python reference. Port the references of tasks 001–055 to Java (or
Kotlin), with a runner in `bench/xlang/` like the existing ones, so a later run can compare it.

Done when: every ported reference passes its task's tests with the runner.

## Docs: a worked example for `std.cli` and `std.proc`

Labels: `good first issue`, `documentation`

`docs/api/std.cli.md` and `docs/api/std.proc.md` list functions but show little of a whole program.
Write a short example for each (a CLI that parses flags; a program that runs a command and reads its
output), as a doc comment in `src/std/` so `drics doc` puts it in the page, and check that it runs.

Done when: `python3 docs/api/check_api.py` passes and the example runs as shown.

## Docs: read a chapter of the book as someone new to effects

Labels: `good first issue`, `documentation`

The book (`docs/book/`) teaches Drics in 14 chapters. Chapter 6 (effects) and chapter 7 (sandbox)
introduce ideas most languages do not have. Read one as a newcomer and open a pull request that fixes
whatever stopped you: an unclear sentence, a missing step, an example that needs one more line.

Done when: `python3 docs/book/check_book.py` passes.

## Editors: a TextMate grammar for Drics

Labels: `help wanted`, `editors`

Drics has a language server (`drics lsp`) but no syntax-highlighting grammar. Write a TextMate grammar
(`.tmLanguage.json`) for `.drc` files that covers keywords, strings with `${...}` interpolation,
comments, numbers, types and effect names (`uses Io`). It would live in a new `editors/` folder.

Done when: every file in `examples/` highlights without mistakes in VS Code.

## Diagnostics: an error message that confused you

Labels: `good first issue`, `diagnostics`

Every Drics error has a code and, where possible, a `fix`. If one confused you, open an issue with the
program, the message and what you expected. A better wording is welcome, but messages are part of the
public interface, so the maintainer decides the final text.

Done when: the issue has a program that shows the message, and a proposed text.

## `drics fmt`: a program it formats in a surprising way

Labels: `good first issue`, `tooling`

Find a program that `drics fmt` formats in a way you did not expect (long expressions, comments,
chains of methods), reduce it to the smallest example, and open an issue with the input, the output and
what you expected.

Done when: the issue has a reduced example. A fix with a test in `tests/` is a bonus.

## Native builds: a program `drics build` refuses

Labels: `good first issue`, `native`

`drics build` compiles Drics to C. If a program that `drics run` accepts is refused by `drics build`,
or behaves differently, reduce it to the smallest example and open an issue with both outputs.

Done when: the issue has a reduced example and both outputs.

## Examples: a small, real program

Labels: `good first issue`, `examples`

Add a complete small program to `drics-lang/examples`: a CLI tool, a log filter, a step of a
static-site build. It needs a `drics.toml`, tests (`drics test`) and a README that says what it shows.

Done when: `drics test` passes in the project's folder.

## Windows: run the test suite and report what fails

Labels: `help wanted`, `windows`

CI runs on Windows, but on one machine type. Run `cargo test` and
`cargo run -- test examples/shop.drc` on your Windows machine (say which Windows and which C
compiler, if any) and report what fails, with the output.

Done when: the issue lists the failures, or says that everything passed.

## macOS: run the test suite and report what fails

Labels: `help wanted`, `macos`

The same on a Mac: Apple silicon or Intel (say which), with the Xcode command-line tools. Native builds
use the system C compiler, so `tests/native_regress.rs` is the most interesting part.

Done when: the issue lists the failures, or says that everything passed.

## Speed: a Drics program that is much slower than its Python twin

Labels: `good first issue`, `performance`

Write the same small program in Drics and Python, run `drics run` (and `drics build`), and if Drics is
much slower, open an issue with both programs and the times. A loop over `s[i]` was quadratic in native
code until 0.9.26: this is how such problems are found.

Done when: the issue has both programs, the times, and the machine.

## Interpreter: count instructions by kind (RFC 0014, stage 1)

Labels: `help wanted`, `performance`

RFC 0014 plans a faster interpreter, and every stage starts from a profile. Add an opt-in counter of
executed instructions by kind and by function to the VM (`src/interp/vm.rs`), printed at exit when an
environment variable is set, with zero cost when it is not (check with the speed suite).

Done when: the counts print for `bench/perf/progs/fib.drc`, and the suite's times do not change when it
is off.

## Reference: an example for a paragraph that has only text

Labels: `good first issue`, `documentation`

The language reference (`docs/reference/`) has 610 paragraphs, each with an id like
`[fn.recursion.limit]`. Some explain a rule with no example. Add one that shows it, in the format the
others use, and check it.

Done when: `python3 docs/reference/check_reference.py` passes with your example counted.

## Tests: a property the fuzzer does not check yet

Labels: `help wanted`, `testing`

`tests/vm_fuzz.rs` generates programs and checks that the VM, the tree-walker and native code agree.
Find a feature it never generates (for example `Set` operations), add it
to the generator, and run 2,000 seeds.

Done when: `DRICS_FUZZ_SEEDS=2000 cargo test --release --test vm_fuzz` passes with the new feature in
the programs.
