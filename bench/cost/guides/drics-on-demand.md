# Drics for models: on-demand details (prototype 0.8.1)

Not sent with every task. This is what `drics-short-v2.md` leaves out of the full guide
(`bench/multi/drics-for-models-0.8.1.md`), for a model or tool that asks for more (for example, after a
diagnostic it does not understand). The bench/cost runs showed that three removed details belong back in
the short guide, and they are marked below: the test syntax (`expect`; v1 lacked it and sonnet wrote
`assert` in 32 of 55 answers) and `test "t" uses File { }` (haiku 023, v2), plus the `xs.sort()` example
of W007 (sonnet 027, v2, a wrong answer).

## Tools

`drics check f.drc --json`: errors have a `fix`, certain ones an `edit` that `drics fix f.drc` applies.
`drics fmt f.drc`: the one layout. A hole, `?name` or `_`, makes E031 report its type, the allowed
effects and the names that fit. `drics capabilities f.drc` lists the effects it needs; `run`/`test
--allow Io,File:./data` grants only those. `run --record t.json` logs every effect; `replay f.drc t.json
--check` reruns offline; `test --fakes t.json` fakes tests' effects with it. `test --props` tries
contracts on generated inputs (`--props=extreme` adds the largest Ints); `check --prove` proves them (z3).

## Contracts

`result` exists only in `ensures`; contracts are pure. A broken `requires` stops the program with R001,
a broken `ensures` with R002. In a test, `?` on `Err`/`None` fails the test.

## Numbers and operators

Int `/` and `%` round toward zero. Int overflow stops the program. `f.to_int()` rounds toward zero.
No chained comparisons (`a < b < c`).

## Functions and effects

A test that calls an effectful function declares it: `test "reads" uses File { ... }` (**belongs in the
short guide**). A parameter typed `Fn(Int) -> Int` takes only pure functions. A function literal's effects are
inferred; the enclosing function still declares them. Literals capture copies and cannot assign them.

```drics
// pure when `f` is pure: apply_all(xs, fn(x) { x * 2 })
fn apply_all(xs: List<Int>, f: Fn(Int) -> Int uses e) -> List<Int> uses e { xs.map(f) }

fn padded(xs: List<Int>) -> List<Int> uses Env {
    apply_all(xs, fn(x) { x + env_var("PAD").unwrap_or("").len() })
}
```

## Patterns, types, strings

- `for (a, b) in pairs` binds names and `_` only. Variant names are global: two enums cannot share one.
- Generic records: `type Pair<A, B> { a: A, b: B }`. `Key` (map keys) is Int, Str or Bool; bounds join with `+`.
- Record shorthand `P { name, age }`. No `..spread`.
- `{` is a plain character in a string; `\$` is a literal `$`.
- `parse_int` accepts an optional sign, ASCII digits and surrounding spaces; overflow is an `Err`.
- The type of `[]`, `Map()` or `None` is inferred from later use; annotate it only when E102 asks.

## Warnings worth knowing

W007: a pure method used as a statement (its result is lost), for example `xs.sort()` or
`xs.sort_by(f)` alone on a line: write `xs = xs.sort()` (**belongs in the short guide**). W008: a copy changed and never written
back. L004: a string literal inside `${}`; bind it to a name first. L007: `!` used for `not`.
