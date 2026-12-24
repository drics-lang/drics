# The Drics Book

*A guide to the Drics programming language, for programmers who know Python, JavaScript or Rust.
Written for Drics 0.9.19. Every example in it is checked against the `drics` binary (see
[Checking the book](#checking-the-book)).*

Drics is a language in which a function's signature says everything it can touch, values are
copied instead of shared, and errors are values. The checker catches most mistakes before the
program runs, and tells you how to fix them. This book teaches it step by step. For the precise
rules, see [the Drics Reference](../reference/index.md); for a terse summary aimed at AI models,
see [Drics for models](../guide/drics-for-models.md).

## Contents

1. [Getting started](01-getting-started.md): install, `drics run`, `check`, `test` and `fmt`
2. [Values and types](02-values-and-types.md): numbers, strings, lists, maps, sets, heaps, bytes,
   tuples, `Option` and `Result`
3. [Functions, closures and generics](03-functions.md)
4. [Records, enums and `match`](04-records-enums-match.md)
5. [Errors](05-errors.md): `Result`, `?`, `or_err`, contracts and run-time errors
6. [Effects](06-effects.md): `uses`, effect variables, and why they matter
7. [The sandbox and grants](07-sandbox.md): `--allow`, and what each denial looks like
8. [Testing](08-testing.md): `drics test`, `--props`, fakes, record and replay, `--seed`, `--clock`,
   `--filter`, parallel runs, `--coverage` and doc tests
9. [Modules and packages](09-modules.md): `import`, `pub`, and effect budgets in `drics.toml`
10. [A tour of the standard library](10-standard-library.md): json, csv, base64, hex, path, fs,
    regex, time, random, hash, crypto, url and http
11. [Native builds](11-native-builds.md): `drics build`, `--release`, and what native code refuses
    today
12. [Tools](12-tools.md): `drics fix`, `--json`, typed holes, the LSP server, the MCP server and
    `drics doc`
13. [A complete project](13-project.md): a CSV-to-JSON tool with tests, a budget and grants
14. [Migrating from Python, JavaScript or Rust](14-migrating.md): the differences that trip
    people up

[Appendix: How to read diagnostics](appendix-diagnostics.md), with pointers to the error index,
[docs/reference/diagnostics.md](../reference/diagnostics.md).

## How to read this book

Chapters 1 to 5 are the language. Chapters 6 and 7 are what makes Drics different; read them
even if you skim the rest. Chapters 8 to 12 are the tools around it, chapter 13 puts it all
together, and chapter 14 is a list of traps to keep at hand while you write your first programs.

In the examples, a comment `// output: TEXT` shows what a line prints, and a comment
`// error: E004` (or `// warning: ...`, `// runtime error: ...`) marks the line where Drics reports
that diagnostic. They are ordinary comments; the book's checker reads them. A block that starts
with `$ drics ...` is a terminal session, with what Drics prints.

## Checking the book

[check_book.py](check_book.py) extracts every example and runs it against a `drics` binary:

```sh
DRICS=target/release/drics python3 -I docs/book/check_book.py
```

Each ```drics block is checked with `drics check`, and must produce exactly the diagnostics its
markers name (and none if it has none, in the canonical `drics fmt` layout). Blocks with
`// output:` lines are run and their output compared; blocks with tests are tested. Each terminal
session is run, and its output must match. Python's standard library is all it needs. Run it on
every release, and fix the book where it fails.
