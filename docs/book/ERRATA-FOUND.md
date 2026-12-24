# Errata found while writing the Drics Book

*For the coordinator. Found on December 23, 2026, against `target/release/drics` 0.9.18. The book
follows the binary in every case below. Nothing here was edited outside docs/book/.*

## Disagreements between the sources and the binary

1. **docs/reference/tests.md, [test.try]**: says "`?` directly in a test is error E007". The binary
   accepts it, and an `Err` or `None` fails the test with R014 ("in a test, `?` on Err or None fails
   the test"). README ("Tests" paragraph) and docs/guide/drics-for-models.md agree with the binary.
   The paragraph needs revising (and the R014 row of diagnostics.md says its chapter is not revised).

2. **README.md, "Strings" paragraph (Built-ins section)**: "`${...}` interpolates an expression,
   which cannot itself contain a string literal". Since 0.9.15 it can (lexical.md
   [lex.str.interp.nested], L004 retired); `"${xs.join(", ")}"` checks and runs.

3. **README.md, same paragraph**: the escapes are listed as `\n`, `\r`, `\t`, `\"`, `\\` and `\$`.
   lexical.md [lex.str.escape] also has `\{` and `\}`, the binary accepts them, and W005's fix
   suggests `\{`.

4. **`drics --help`, `drics build`**: "--emit-c writes the C instead (OUT.c)". With `-o fibc
   --emit-c` the binary writes the C to `fibc`, not `fibc.c`; only without `-o` does it add `.c`
   (`fib.drc` gives `fib.c`). README's "write app.c instead" example is right for its command.
   Either the help text or the behaviour should change.

5. **SECURITY.md, "Supported versions"**: "Latest 0.9.x patch (0.9.14 today)". The binary is 0.9.18.

6. **docs/guide/drics-for-models.md**: the title says "prototype 0.9.15". Its content still matches
   0.9.18 for everything the book checked.

## Gaps (not contradictions)

7. **Native builds refuse `env_var` and `now_ms`** (E651, "the built-in function `env_var`"). README's
   native section lists the prelude functions that do build (`args`, `exit`, `read_line`,
   `read_stdin`, `cwd`, `env_vars`) and says "file and network built-ins" are refused, but never
   names `env_var` or `now_ms`. The book names them.

8. **Native builds refuse generic records and enums** (E651, "the record type `Pair`"). `drics --help`
   says build supports "records, enums ... generic functions", which a reader can take to include
   generic types; E651's own note says "records and enums without type parameters". README says the
   same as the note. Consider "records and enums (not generic ones)" in the help text.

9. **`read_file` errors are raw OS text** (`Err("notes.txt: No such file or directory (os error
   2)")`), while `std.fs` errors end in fixed words (`not found`, README). A program that matches
   on the text behaves differently per platform. Not documented either way.

10. **E015 offers no "did you mean" for `.lenght()`** (expected `.len()`), so `drics fix` leaves it.
    README says the rename is offered "when exactly one name is closest". Probably a distance
    threshold, which is not stated anywhere. The book avoids this example.

11. **`drics capabilities` lists the std modules a program imports** (`std.csv`, `std.fs`, ... with
    budget `none`) in its module table. README's sample output has none because its example imports
    no std module. Not wrong, but noisy for users; worth a sentence in README, or leaving std rows
    out.

## Status in 0.9.19

1. Fixed: docs/reference/tests.md [test.try] now says `?` in a test fails it with R014.
2, 3. Fixed in README's Strings paragraph.
4. The help text now says "--emit-c writes the C instead: to OUT with -o, else to FILE.c"
   (pending Hardik's approval: help text).
5. Fixed: SECURITY.md says 0.9.19. 6. Fixed: the guide's title says 0.9.19.
7, 8. README's native section now names `env_var`, `now_ms` and generic records and enums.
9. Not changed; a proposal is in docs/APPROVALS.md (pending, 0.9.19).
10. E015 now offers `.len()` for `.lenght()`, `.length()`, `.size()` and near misspellings, with a
    `rename` edit, within the same distance as every "did you mean" (`diag::closest`: about a third
    of the name's length). Pending Hardik's approval (a message change).
11. README's modules section now says that each imported std module gets a row, with budget `none`.
