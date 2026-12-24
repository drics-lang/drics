# Appendix: How to read diagnostics

Every message Drics prints about your code has the same shape, and every one has a stable code.
The full list of codes, with each one's meaning and fix, is the error index:
[docs/reference/diagnostics.md](../reference/diagnostics.md).

## The parts of a diagnostic

<!-- book: as=report.drc -->
```drics
fn average(xs: List<Int>) -> Int
    requires xs.len() > 0
{
    xs.sum() / xs.len()
}

fn main() uses Io {
    let none: List<Int> = []
    print(average(none)) // runtime error: R001
}
```

```console
$ drics run report.drc
error[R001]: contract broken: `average` requires `xs.len() > 0`
 --> report.drc:9:11
  |
9 |     print(average(none)) // runtime error: R001
  |           ^
  = note: the caller broke this precondition
  = note: called with xs = []
```

Reading from the top:

1. **Severity and code**: `error[R001]`. The code never changes meaning between releases, so you
   can search for it, and tools can match on it.
2. **Message**: what went wrong, in one line.
3. **Place**: `report.drc:9:11` is the file, line and column (both from 1, columns in characters).
4. **The source line**, with `^` under the column.
5. **Notes** (`= note:`): context, such as the values a contract saw, the call path to an effect,
   or what is in scope.
6. **Fix** (`= fix:`): what to do, in words, when Drics knows. Many fixes also come with an exact
   edit that `drics fix` applies (chapter 12).

## What the first letter means

| Letter | Found by | When |
|---|---|---|
| `L` | the lexer: characters and tokens, such as `&&` (L007) | before anything runs |
| `P` | the parser: syntax, such as `loop` (P009) | before anything runs |
| `E` | the checker: names, types, effects, modules, grants | before anything runs |
| `W` | the checker: warnings, such as an unused import (W600) | the program still runs |
| `R` | the run itself: contracts, overflow, bounds, denied grants | while it runs |

An L, P or E error means nothing ran. Fix it, and run again. An `R` error means a bug showed up
at run time; the notes usually show the values involved.

When the lexer or the parser finds a problem, the checker does not run yet, so fixing a syntax
error can reveal more errors behind it. `drics fix` handles that for you, round by round.

## Exit statuses

| Status | Means |
|---|---|
| 0 | success (warnings allowed) |
| 1 | an error in the program, a refused grant, a run-time error, `main` returned `Err`, or a test failed |
| 2 | a usage error, such as a misspelled grant (E444) or a file that cannot be read |
| `n` | the program called `exit(n)` |

## Getting more help on a code

- The error index, [docs/reference/diagnostics.md](../reference/diagnostics.md), has one row per
  code: its severity, message, fix, and the paragraph of the Reference that defines it.
- `drics check FILE --json` gives every diagnostic as data, with its `fix` and `edit`.
- An AI agent connected through `drics mcp` can call the `explain` tool with a code.

## The codes you will meet first

| Code | Means | Chapter |
|---|---|---|
| E001, E014, E015 | unknown variable, function or method (with "did you mean") | 2 |
| E003 | a function needs an effect it does not declare | 6 |
| E004 | changing a variable that is not `mut`, or one a closure captured | 2, 3 |
| E009 | a `match` that misses a case | 4 |
| E022 | a variable named `result` | 5 |
| E025 | an effectful function where a pure one is expected | 6 |
| E031 | a typed hole | 12 |
| E032 | a pure method's result thrown away | 14 |
| E101 | a type mismatch, such as `Int` and `Float` | 2 |
| E102 | a type that cannot be inferred, such as an empty `Map()` | 2 |
| E105 | a type without a needed bound, such as sorting enums | 3 |
| E440, E442, E702 | the program needs more than `--allow` grants (E702: a program that no `Proc:` grant names) | 7 |
| E610 | an effect outside a module's budget | 9 |
| E651 | `drics build` does not support something yet | 11 |
| W006 | an empty list with no type | 2 |
| W008 | a change to a copy that is then lost | 4 |
| R001, R002 | a broken `requires` or `ensures` | 5 |
| R003, R004, R005, R013 | overflow, division by zero, index, missing key | 2, 5 |
| R008 | a failed `expect` in a test | 8 |
| R015 | the sandbox refused a path, key, host or program at run time | 7 |
| R709, R710 | `proc.run`: output over its limit, or a command that cannot be passed as given | 10 |
| R711 | `http.serve` or `tcp.listen` on an address that is not loopback, which no `Net.listen:` grant names | 7 |
| R016 | a replay diverged from its trace | 8 |
