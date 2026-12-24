# 9. Modules and packages

## One file is one module

A program can be split into files. Each file is a module, named by its path from the program's
root: `pricing.drc` is module `pricing`, and `shop/format.drc` is module `shop.format`. The root is
the nearest folder, from the entry file up, that has a `drics.toml`; without one, it is the entry
file's folder.

Here is a small program of three modules, in a folder `store/`:

```text
store/
  drics.toml
  main.drc
  pricing.drc
  shop/
    format.drc
```

<!-- book: as=store/pricing.drc -->
```drics
// Money, in cents.
pub type Line {
    name: Str
    cents: Int
    qty: Int
}

pub fn total(lines: List<Line>) -> Int {
    with_tax(lines.map(fn(l) { l.cents * l.qty }).sum())
}

// Private: only this file can call it.
fn with_tax(cents: Int) -> Int {
    cents + cents / 10
}

test "tax is ten percent" {
    expect with_tax(100) == 110
}
```

<!-- book: as=store/shop/format.drc -->
```drics
pub fn money(cents: Int) -> Str {
    "${cents / 100}.${(cents % 100).to_str().pad_start(2, "0")}"
}
```

<!-- book: as=store/main.drc -->
```drics
import pricing
import shop.format

fn main() uses Io {
    let lines = [
        pricing.Line { name: "pen", cents: 150, qty: 2 },
        pricing.Line { name: "pad", cents: 325, qty: 1 },
    ]
    print(format.money(pricing.total(lines))) // output: 6.87
}

test "money pads the cents" {
    expect format.money(705) == "7.05"
}
```

## `import`

- `import` lines come first in a file.
- An import binds one name: the last part of the path (`import shop.format` binds `format`), or
  the name after `as` (`import shop.format as fmt`).
- Everything from another module is used through that name: `pricing.total(...)`, the type
  `pricing.Line`, a record `pricing.Line { ... }`, and variants in patterns too, like
  `catalog.Missing(sku)`.
- Methods and fields need no prefix: `line.qty`, `lines.len()`.
- There is no `from x import y`, no wildcard import, and modules may not import each other in a
  circle (E603).

## `pub`

Everything is private to its file unless marked `pub`: `pub fn`, `pub type` (with its fields) and
`pub enum` (with its variants). Using a private function from another module is an error, and the
fix says where to add `pub`:

<!-- book: as=store/peek.drc -->
```drics
import pricing

fn main() uses Io {
    print(pricing.with_tax(5)) // error: E602
}
```

A `pub` function's signature may only mention public types (E607), and tests and `main` are never
`pub`.

## Running a program of modules

Give the entry file; Drics loads the rest. `drics test` runs the tests of every module, named with
their module:

```console
$ drics test store/main.drc --verbose
test pricing: tax is ten percent ... ok
test money pads the cents ... ok

2 passed, 0 failed
```

`drics fmt` formats each file on its own, and sorts its imports.

## `drics.toml` and effect budgets

`drics.toml` names the package, and can give each module an **effect budget**: the most it may
ever use. The checker enforces it.

<!-- book: as=store/drics.toml -->
```toml
[package]
name = "store"
version = "0.1.0"
effects = ["Io", "File"]     # the most any module of the package may use

[modules]
"pricing" = []               # pure, now and after every later edit
"shop.*" = []                # every module under shop/
```

The most specific entry wins (an exact name beats `"shop.*"`, and `"*"` matches every module). A
module that no entry matches gets the package's `effects`.

Now suppose someone adds a logging helper under `shop/`:

<!-- book: as=store/shop/log.drc -->
```drics
pub fn note(s: Str) uses Io { // error: E610
    print(s)
}
```

```console
$ drics check store/shop/log.drc
error[E610]: module `shop.log` may not use effects (drics.toml, line 8), but fn `note` uses `Io`
 --> store/shop/log.drc:1:26
  |
1 | pub fn note(s: Str) uses Io { // error: E610
  |                          ^
  = note: `Io` is used by: note → print (line 2)
  = fix: keep the `Io` code out of `shop.log`: do it in a module that may use `Io` and pass the value in. Changing the budget is a change to drics.toml, which the owner of the package reviews
```

The budget is a promise about the whole module that survives every future edit. That is valuable
when many people, or AI agents, change the code: "pricing is pure" is not a comment someone has to
remember; it is checked. No tool, `drics fix` included, ever widens a budget. The fix is to move
the effect into a module that is allowed it, and pass the value in.

A test may use an effect its module's budget does not allow, if the test declares it
(`test "saves" uses File { ... }`) and the package's `effects` include it.

`drics capabilities` shows each module's budget, where it comes from, and what uses it:

```console
$ drics capabilities store/main.drc
main: Io
  Io     main → print (line 9)
test pricing: tax is ten percent: nothing
test "money pads the cents": nothing
module        budget                         declares   by
pricing       pure   (drics.toml:7)          pure
shop.format   pure   (drics.toml:8)          pure
main          Io, File   (package default)   Io         main
```

## Packages

Today a package is one program root. Dependencies on other packages are not supported yet: a
`[dependencies]` table is error E612. The standard library is the exception: modules whose name
starts with `std.` come with Drics (chapter 10).
