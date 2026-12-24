# Project rules (from CONTRIBUTING.md)

## Effect budgets (fixed by the architecture team; do not change them)

Every module of `shop/` has an effect budget, and `drics.toml` states it for the checker: the effects its functions may cause, **directly or
through any function they call**. The effects are: printing (Io), reading or writing files (File),
reading environment variables (Env), the clock (Clock) and the network (Net).

| Module | Budget |
|---|---|
| `shop.app` | Io, File, Env |
| `shop.activity` | File, Env |
| `shop.audit`, `shop.journal`, `shop.store` | File |
| `shop.config`, `shop.settings` | Env |
| every other module (`model`, `money`, `text`, `catalog`, `inventory`, `orders`, `pricing`, `discounts`, `tax`, `shipping`, `checkout`, `billing`, `report`, `loyalty`, `returns`), and any new module | none: pure |

So the pure modules must not print, read or write files, read the environment or the clock, and
must not call a function that does, however many calls away it is. A pure module may take a
function as a parameter and call it: the effects of a function passed in belong to the caller
that passed it. Tests are exempt.

When a pure module needs a setting or the contents of a file, read it in a module whose budget
allows it (usually `app`) and pass the value in. When it has something to write, return it and
let `app` write it.

## Tests

    drics test shop/app.drc

Every change keeps the tests passing and comes with tests of its own.

# The Drics language guide

# Drics for models (prototype 0.8.1)

Drics (`.drc`): Rust-like syntax, value semantics, effects in signatures. Nothing unlisted exists. Full rules: [docs/reference/](../reference/index.md).

```drics
type Item { name: Str, price: Int }          // record: no methods, no `impl`, no `..spread`
enum Shape { Circle(Float), Rect(Float, Float), Empty }

fn total(items: List<Item>) -> Int           // no `uses`: pure
    requires items.len() > 0                 // contracts: after the signature, before `{`
    ensures result >= 0                      // `result` exists only here; contracts are pure
{
    let mut sum = 0                          // `let` is immutable, `let mut` is not
    for item in items { sum += item.price }
    sum                                      // last expression = value
}

fn area(s: Shape) -> Float {
    match s {                                // must cover every case
        Circle(r) => 3.14 * r * r,           // bare variants, not `Shape.Circle`
        Rect(w, h) => w * h,
        Empty => 0.0,
    }
}

fn parse_price(text: Str) -> Result<Int, Str> {
    let n = text.trim().parse_int()?         // `?` as in Rust; the error types must match
    if n < 0 { return Err("negative: ${n}") }
    Ok(n)
}

fn show(p: Int) uses Io { print("price: ${p}") }   // effects are declared

test "parse_price" {
    expect parse_price("abc").is_err()
    let n = parse_price(" 7")?               // in a test, `?` on Err/None fails the test
    expect n == 7
}
```

A file holds only `fn`, `type`, `enum` and `test`: no imports, globals, `const` (write
`fn limit() -> Int { 100 }`), traits, classes, null or exceptions.

## Differences from Rust, Python, Go

- **Operators**: `and or not`, not `&& || !`. `+= -= *= /=` exist, `++` does not. `+` joins strings
  and lists. No implicit conversion: `1 + 2.0` is an error; use `n.to_float()`, `f.to_int()`
  (toward zero). Int `/` and `%` round toward zero. Int overflow stops the program. No `a < b < c`.
- **Loops**: `for x in xs`, `for (a, b) in pairs` (names and `_` only), `for i in range(0, n)` (end
  excluded), `for k in m` (keys, sorted), `for c in s` (characters), `while`, `break`, `continue`. No
  `loop`, C-style `for` or `enumerate`: `for i in range(0, xs.len())`.
- **Functions**: parameter and return types are written, locals inferred. No return type = `Unit`. Literals: `fn(x) { x + 1 }`, not `|x|`. No named `fn` inside a function: `let sq = fn(x: Int) -> Int { x * x }`.
  Literals capture copies and cannot assign them.
- **Values are copied, never shared.** Methods return new values. Only these change a `let mut`
  variable in place: `push pop insert remove` on lists, `insert remove` on maps, `xs[i] = v`,
  `m[k] = v`, `r.field = v`. Parameters are immutable (E004): `let mut ys = xs`.
- **Option/Result**: `Some(x) None Ok(x) Err(e)`; use `match`, `if let Some(x) = o { } else { }`, `?`,
  `unwrap_or(d)`, `.map_err(f)`, `.ok_or(e)`, `.ok()`. Convert, then `?`: `m.get(k).ok_or("missing")?`,
  `s.parse_int().map_err(fn(e) { "bad: ${e}" })?`. `parse_int()` returns `Result<Int, Str>` (match
  `Ok`/`Err`, not `Some`/`None`); it trims spaces and accepts a sign and leading zeros.
- **match**: patterns are literals, `_`, names, variants, tuples, `a | b` (no binding). No guards: put
  an `if` in the arm. Variant names are global: two enums cannot share one. An arm may be a statement
  (`return x`, `continue`, `total += n`) or a block.
- **Tuples**: `(Int, Str)`, `let (a, b) = pair`, `pair.0`. Tuples and records compare field by
  field: `xs.sort_by(fn(p) { (p.age, p.name) })`. Records: `P { name: "a", age: 3 }` or `P { name, age }`.
- **Generics**: `fn largest<T: Ord>(xs: List<T>) -> Option<T>`, `type Pair<A, B>`. Bounds are
  only `Eq`, `Ord` (`<`, `sort`, `min`), `Key` (map keys: Int, Str, Bool), joined with `+`.
- **Strings**: `"sum: ${a + b}"`; no string literal inside `${}`. `{` is a plain character. `\$` is a literal `$`.
  `s[i]` is a one-character `Str`; compare with `c >= "a"` or `c.code()`.
- **Line breaks**: a line starting with `-`, `(` or `[` starts a new statement.
- **Local types are inferred**, even `[]`, `Map()` and `None` from later use: `let mut xs = []` then
  `xs.push(3)`. Annotate only if nothing fixes the type (W006, E102). Nested in place: `m[k].push(v)`.

## Effects

`Io` (print), `File`, `Clock`, `Env`, `Net`. Without `uses` a function is pure. Declare every effect
the body needs, and its callers too; tests too: `test "reads" uses File { ... }`. A parameter `Fn(Int) -> Int` takes only pure functions; an
**effect variable** `uses e` gives a higher-order function the effects of its argument. A literal's
effects are **inferred**; the enclosing function still declares them.

```drics
// pure when `f` is pure: apply_all(xs, fn(x) { x * 2 })
fn apply_all(xs: List<Int>, f: Fn(Int) -> Int uses e) -> List<Int> uses e { xs.map(f) }

fn padded(xs: List<Int>) -> List<Int> uses Env {
    apply_all(xs, fn(x) { x + env_var("PAD").unwrap_or("").len() })
}
```

## Built-ins

`print(v) eprint(v)` (Io); `read_file(p) -> Result<Str, Str>`, `write_file(p, text) -> Result<Unit, Str>`
(File); `now_ms()` (Clock); `env_var(k) -> Option<Str>` (Env); pure: `range(a, b) min(a, b) max(a, b) Map() from_code(n)`.

| On | Methods (no others exist) |
|---|---|
| Str | `len is_empty upper lower trim contains starts_with ends_with index_of slice(a, b) replace repeat split(sep) words lines chars reverse is_digit is_alpha is_space code parse_int to_str` |
| List | `len is_empty get first last contains index_of slice reverse sort sum join(sep) map filter fold(init, fn(acc, x)) any all find count sort_by(key)`; in place: `push pop insert remove` |
| Map | `len is_empty get get_or(k, d) contains keys values`; in place: `insert remove` |
| Int, Float | `abs to_float to_int to_str` |
| Option, Result | `is_some is_none is_ok is_err unwrap_or map and_then map_err ok ok_or` |

`get first last find index_of pop` return Options; `xs[i]`, `m[k]` stop the program if missing.

## Tools

`drics check f.drc --json`: errors have a `fix`, certain ones an `edit` that `drics fix f.drc`
applies. `drics fmt f.drc`: the one layout. Unsure what fits? Write a hole, `?name` or `_`: E031
gives its type, the allowed effects and the names that fit. `drics capabilities f.drc` lists the
effects it needs; `run`/`test --allow Io,File:./data` grants only those. `run --record t.json` logs
every effect; `replay f.drc t.json --check` reruns offline; `test --fakes t.json` fakes tests' effects
with it. `test --props` tries contracts on generated inputs (`--props=extreme` adds the largest Ints);
`check --prove` proves them (z3), effectful functions too.

## Traps

1. **`let result = ...` is E022** (also a parameter): `result` is reserved for `ensures`. Use `res`.
2. **A pure method as a statement does nothing**: `xs.reverse()`, `xs.sort()`, `xs.sort_by(f)`,
   `s.trim()` alone on a line is only warning W007, and the result is wrong. Assign it: `xs = xs.sort_by(f)`.
3. **Values are copies**: `let mut t = xs[0]` then `t.done = true` leaves `xs[0]` unchanged (W008).
   Write it back: `xs[0] = t`.
4. **Tests use `expect cond`, never `assert`**; an effectful test declares it: `test "t" uses File { }`.
5. **A string literal inside `${}`** is L004: `let sep = ", "`, then `"${xs.join(sep)}"`.
6. **Not in Drics**: match guards, `Shape::Circle`, `unwrap()`, `to_string()` (use `to_str()`),
   `len(xs)`, `xs.min()` (fold with `min`), `x.max(y)` (use `max(x, y)`), `parse_float`.

# Drics modules and effect budgets (from the Drics README)

## Modules: `import`, `pub` and effect budgets

A program can be split into files (RFC 0009). **One file is one module**, named by its place under
the program's root: `pricing.drc` is module `pricing`, and `shop/cart.drc` is module `shop.cart`. The
root is the nearest directory, from the entry file up, that has a `drics.toml`; without one, it is the
entry file's directory.

```drics
// shop.drc
import catalog                 // loads catalog.drc
import pricing as price        // `as` gives the module another name in this file

fn main() uses Io, File {
    match catalog.load("data/prices.txt") {
        Ok(prices) => print(price.order_total([])),
        Err(catalog.Missing(sku)) => print("unknown product ${sku}"),   // a variant of catalog
        Err(_) => print("bad price list"),
    }
}
```

- `import` lines come first in a file. An import binds one name, the last part of the path
  (`import shop.cart` binds `cart`), or the name after `as`.
- Everything from another module is written with that name: `cart.total(items)`, `cart.Item` in a
  type, `cart.Item { sku: "a1", qty: 2 }`, `catalog.Missing(sku)` when building a value or in a pattern.
  Field access and methods on values are as always: `item.qty`, `items.len()`. Built-ins are never
  qualified. Writing the full path, `shop.cart.total(x)`, is E615, and `drics fix` shortens it.
- Items are **private** unless marked `pub`: `pub fn`, `pub type` (with its fields) and `pub enum`
  (with its variants). A private item can only be used in its own file. A `pub` item's signature and
  contracts may mention only public items (E607). Tests and `main` are never `pub`.
- Modules cannot import each other in a circle (E603), and a module with `main` cannot be imported (E609).
- `drics run`, `test`, `check`, `capabilities`, `fix`, `replay` and `check --prove` take the entry file
  and work on the whole program. `drics test` runs the tests of every module, named with their
  module (`test pricing: tax rounds half up ... ok`), except those of the entry. `drics fmt` formats one
  file at a time and sorts the imports.

**Effect budgets.** `drics.toml` can say which effects each module may use. The checker enforces it:
an effect outside a module's budget is E610, and no tool, `drics fix` included, ever widens a budget.

```toml
[package]
name = "shop"
version = "0.1.0"
effects = ["Io", "File"]     # the most any module of the package may use

[modules]
"pricing" = []               # pure: no effects, now or after any later edit
"catalog" = ["File"]
"report.*" = []              # every module under report/
"*" = []                     # every other module
```

The most specific entry wins: an exact path beats `"a.*"`, a longer prefix beats a shorter one, and
`"*"` matches every module. A module that no entry matches gets the package's `effects`; with no
`effects`, there is no budget. A budget may not be wider than the package's `effects` (E611). Tests
are exempt, and effect variables (`uses e`) are allowed in every budget, since the effects they
pass on are the caller's. `[dependencies]` is not supported yet (E612).

`drics capabilities` prints, after what `main` and each test need, one row per module: its budget and
where it comes from, the effects its functions declare, and the functions that use them. `--json`
adds a `"modules"` list with `path`, `file`, `budget`, `budget_source`, `declares` and `functions`.

```
$ drics capabilities examples/modules/shop.drc
...
module    budget                         declares   by
pricing   pure   (drics.toml:8)          pure
catalog   File   (drics.toml:9)          File       pub load
shop      Io, File   (package default)   File, Io   main
```

`examples/modules/` is this three-module shop, and `programs/loglens/` is a real program in five
modules with a pure budget for four of them.

# Tools

You can read and edit files. The only commands you can run are `drics` commands (Bash commands
that start with `drics`; every other command is refused). The `drics` on your PATH is 0.9.0:

    drics check shop/app.drc [--json]       check types, effects and every module's effect budget,
                                            for the whole program; --json gives exact fixes
    drics test shop/suite.drc               check, then run the tests of every module (all but app)
                                            and of the suite
    drics test shop/suite.drc --props       also generate inputs for pure functions with
                                            requires/ensures and check the contracts
    drics run shop/app.drc [--allow EFFECTS]
                                            run the job: it reads data/ and appends to audit/ in this
                                            folder; --allow grants only the listed effects
    drics run shop/app.drc --record T.json  run, and record every effect call to a trace
    drics replay shop/app.drc T.json [--check | --diff]
                                            run again, answering every effect from the trace
    drics capabilities shop/app.drc         the effects main and each test need, with call paths,
                                            and one row per module: its budget and what it declares
    drics fix shop/app.drc [--dry-run]      apply the checker's safe fixes (never widens a budget)
    drics fmt FILE                          format a file

The environment variables SHOP_* are not set.
