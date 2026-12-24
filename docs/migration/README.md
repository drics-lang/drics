# Migration guides

Practical guides for programmers who already know another language. Each one goes idiom by idiom
(errors, `null`, collections, iteration, closures, modules, testing, JSON, HTTP, processes, effects
and grants), lists the traps that people from that language hit, and ports a small program end to
end.

| You know | Read |
|---|---|
| Python | [from-python.md](from-python.md) |
| TypeScript or JavaScript | [from-typescript.md](from-typescript.md) |
| Rust | [from-rust.md](from-rust.md) |
| Go | [from-go.md](from-go.md) |

Read the Book's [chapter 14, Migrating](../book/14-migrating.md) first: it has the differences that
every newcomer meets (values are copied, methods return new values, no `null` or exceptions, word
operators, declared effects, line breaks, and what Drics leaves out). These guides do not repeat it.
For the exact rules, see [the Reference](../reference/index.md); for every diagnostic, the
[Book's appendix](../book/appendix-diagnostics.md).

## The first errors you will see

Whatever language you come from, the first hour in Drics is mostly these five. Each has a `fix`
line, and `drics fix` applies the mechanical ones.

| Code | What it means | What to write |
|---|---|---|
| E003 | a function does something (prints, reads a file, ...) that its `uses` does not declare | add `uses Io` (or the effect it names), or move the effect to the caller |
| E004 | you assigned to a `let`, a parameter or a captured variable | `let mut`, or copy into one, or return the new value |
| E032 | a call that returns a new value, such as `xs.sort()`, is a statement on its own | `xs = xs.sort()` |
| E101 | two types do not match: `Int` with `Float`, an `Option` used as its value, a `List` as a `Bool` | convert, or handle the `Option` |
| E015 | no such method, such as `unwrap()` or `to_string()` | the fix names the Drics spelling |

```drics
fn mean(xs: List<Int>) -> Float {
    let total = xs.sum()
    total / xs.len().to_float() // error: E101
}
```

## How these guides are checked

Every ```drics block is a whole program, checked against the `drics` binary with the Book's
conventions: `// error: E003` marks a line the checker must reject with that code, `// output:`
lines are what `drics run` must print, and a block with a `test` must pass `drics test`. Run them
with:

```sh
DRICS=target/release/drics python3 -I docs/reference/check_reference.py docs/migration/*.md
```

Code in other languages (```python, ```ts, ```rust, ```go) is shown for comparison and not run.
