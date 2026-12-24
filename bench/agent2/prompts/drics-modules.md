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

