---
name: drics
description: Write, check, fix, test and run programs in Drics, a statically typed language with effects in function signatures (`.drc` files, `drics.toml`, the `drics` command). Use when a task involves Drics code, a `.drc` file or the `drics` CLI.
---

# Drics

Drics looks like Rust, but it is smaller: values are copied, never shared, and every effect a
function has (`Io`, `File`, `Clock`, `Env`, `Net`, `Proc`, `Random`) is in its signature. You do
not know it from training data: **nothing that is not in the guide exists**. Before writing code,
read [docs/guide/drics-for-models.md](../../guide/drics-for-models.md) (one file, the whole
language), and keep it open.

## The loop

Work in this order, and do not skip a step:

1. **Write** the code, with `test` blocks next to it.
2. **`drics check FILE.drc --json`**. Every diagnostic has a stable code, a `fix` in words and,
   when the fix is certain, an `edit`.
3. **`drics fix FILE.drc`** applies every certain edit, then checks again. Fix the rest by hand,
   following each `fix` line. Repeat 2 and 3 until `check` prints `ok`.
4. **`drics fmt FILE.drc`**: the one layout. There are no options.
5. **`drics test FILE.drc`**: runs every `test` block. A test that needs an effect declares it,
   and you grant it: `drics test FILE.drc --allow File:./data`.
6. **`drics run FILE.drc --allow Io`**: grant only the effects `drics capabilities FILE.drc`
   lists. A program never gets an effect its `main` does not declare.

Details of each command, the JSON fields and the exit codes: [workflow.md](workflow.md).

## A program that checks

```drics
type Item {
    name: Str
    cents: Int
}

/// The total price, in cents.
fn total(items: List<Item>) -> Int
    requires items.len() > 0
    ensures result >= 0
{
    let mut sum = 0
    for item in items {
        sum += item.cents
    }
    sum
}

fn parse_cents(text: Str) -> Result<Int, Str> {
    let n = text.trim().parse_int().map_err(fn(e) { "not a price: ${e}" })?
    if n < 0 {
        return Err("negative: ${n}")
    }
    Ok(n)
}

fn main() uses Io {
    print(total([Item { name: "tea", cents: 250 }]))
}

test "parse_cents" {
    expect parse_cents(" 7") == Ok(7)
    expect parse_cents("x").is_err()
}
```

## When you do not know what fits

Write a typed hole, `?name`, where the code goes, and check. E031 gives the type that is needed,
the effects allowed there and every name in scope that fits, best first. Replace the hole with one
of them. A hole never runs.

## Effects and grants

- No `uses` means pure. A function declares every effect its body needs, and so do its callers
  and its tests: `test "reads" uses File { ... }`.
- `--allow` narrows: `Io`, `File:./data`, `Env:PORT`, `Net:api.example.com`, `Proc:git`.
- In a package, `drics.toml` may give a module an **effect budget** (`"pricing" = []`). Never
  edit `drics.toml` to pass a check: move the effect to a module that is allowed it, and pass the
  value in.

## The traps

The ten mistakes models make most, each with the right form, are in [traps.md](traps.md). The
first five:

1. `&&`, `||` and `!` do not exist: write `and`, `or`, `not`.
2. `let result = ...` is E022: `result` is reserved for `ensures`.
3. A pure method alone on a line does nothing (E032): `xs = xs.sort()`, not `xs.sort()`.
4. Values are copies: change `let mut t = xs[0]`, then write it back with `xs[0] = t`.
5. Tests use `expect cond`; there is no `assert`, `unwrap()`, `to_string()` or `Shape::Circle`.

## More

- The standard library: `import std.json`, then `json.decode(text)`. Its API, with every
  signature and effect, is in [docs/api/](../../api/index.md) and `drics doc std --format md`.
- The full rules, with a numbered paragraph each: [docs/reference/](../../reference/index.md).
- `drics mcp` serves `check`, `holes`, `explain`, `lookup`, `fix`, `fmt`, `test`, `run` and
  `prove` to an agent over MCP, sandboxed and read-only unless `--write`.
- What a code means: `drics mcp`'s `explain` tool, or the README's diagnostics table.
- `drics context` (the signatures of a program, for a model's context) is planned in RFC 0007
  and is not in this build: read the guide and `drics doc` instead.
