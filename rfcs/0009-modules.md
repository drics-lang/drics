# RFC 0009: Modules, imports and effect budgets

- **Status:** approved for the prototype by Hardik on December 22, 2026: he said "yes" to implementing it with the recommended answers.
  - Q2: the syntax is `import`, `pub` and `as`.
  - Q3: budgets live in `drics.toml`.
  - Q5: tests are exempt from budgets.
  - Q13: the codes are E600–E615 and W600–W601.
  - Every other question takes the RFC's proposed option and is reported for review.
- **Area:** language, tooling (and the manifest format, which RFC 0003 also uses)
- **Edition:** no. A file with no `import` is a module on its own and keeps its meaning. `import` and
  `pub` become keywords; no `.drc` file in this repository uses either as a name (checked with grep over
  `examples/`, `programs/`, `tests/` and `bench/`). `as` stays an ordinary identifier, special only
  inside an `import` line.

## Summary

One file is one module. Its path follows the directory layout: `import shop.cart` loads
`shop/cart.drc` under the program root. An import binds exactly one name, the last segment of the path
(`cart`), and every use of another module's item is qualified with it: `cart.total(items)`,
`cart.Item`, `cart.Empty`. Items are private unless marked `pub`. Imports cannot form a cycle.

The part that only Drics can offer is the **effect budget**. The manifest, `drics.toml`, can say
which effects each module of the application may use: `"pricing" = []` means that no code in
`pricing.drc` may use any effect, now or after any later edit. The check is static, it has its own error
code (E610), and `drics fix` never widens a budget. It is the same check that RFC 0003 applies to
dependencies (E270), applied to the application's own modules. The rule that a person or an AI agent
reads today in a comment ("the parser, the statistics and the report are pure", loglens line 7; "pricing
is pure", the DricsBench shop) becomes a fact that the checker enforces.

This is the "modules" item of Phase 1 in [PLAN.md](../docs/PLAN.md) (Section 6, "Roadmap", and 4.1: "one file is one
module; `import shop.cart` for imports; `pub` for exports"), which this RFC makes precise without
changing. It also gives "public function" a meaning for the `release` profile (PLAN 4.3), and the module
boundary that RFC 0003 (package capabilities), RFC 0007 (`drics context`) and RFC 0008 (modular
proofs) assume.

## Motivation

1. **Real programs cannot stay in one file.** The DricsBench agent study (bench/agent/RESULTS.md) had to
   write the shop service as one 584-line file, `shop.drc`, divided by `// ===== name =====` comments,
   against 12 Python modules. The three G0 programs are 738, 962 and 1,162 lines, each in one file.
   Phase 1's exit criterion is a 2,000-line program; nobody, and no model, should edit that as one file,
   and an agent that needs one function should not have to load all of it.
2. **The single file helped the agents, for a reason modules must keep.** The median Drics session read
   one file once; the median Python session made 11 Read calls (RESULTS.md, "Every asymmetry", item 1).
   So the design must keep reading cheap: an agent should be able to understand a module from the
   module and the *signatures* of what it imports (`drics context`, RFC 0007 Section 8: signatures are
   about 19% of the tokens of the source), never from the bodies of other files.
3. **"This part is pure" is today a comment.** In the agent study, the rules at the top of both
   codebases said that pricing, discounts, the report and five other sections are pure, and that only
   `append_audit` writes a file. In Python, nothing enforced them; in Drics, the signatures did,
   function by function, but nothing stopped an agent from adding `uses File` to a pricing function and
   to its callers (which is exactly what the machine fix for E003 does). The agents kept the rules, but
   the study's own conclusion is that the checker never had to act. A module budget makes the rule
   checkable in the one place where an agent's "fix" would break it.
4. **Section comments are not boundaries.** In the one-file shop, any function can call any other, so
   "inventory is only touched by checkout" is again a comment. With `pub`, a helper that is not part of a
   module's interface cannot be called from outside it.

## Design

### 1. Files, roots and module paths

[mod.file] A **module** is one `.drc` file. A **program** is an entry file (the file given to `drics run`,
`test`, `check` and the other commands) together with every module it imports, directly or not.

[mod.root] The **root** of a program is the nearest directory, starting at the entry file's directory and
going up, that contains a `drics.toml`. If there is none, the root is the entry file's directory. Module
paths are relative to the root.

[mod.path] The module path of `<root>/a/b/c.drc` is `a.b.c`. Each segment is a module name: a lowercase
ASCII letter followed by lowercase letters, digits and `_`, and not a keyword. A `.drc` file under the root
whose name is not a valid module name (`Cart.drc`, `my-cart.drc`, `type.drc`) cannot be imported, and
importing it is E608, with the rename as the fix. A file and a directory with the same name
(`shop.drc` and `shop/`) may both exist: `import shop` is the file and `import shop.cart` is in the directory.

[mod.entry] The entry file is a module like any other, with the path given by its place under the root
(`loglens.drc` at the root is module `loglens`). Only the entry module may declare `main`. A module that
declares `main` cannot be imported (E609): it is a program, not a library, and importing it would run
nothing but would make `main` an ordinary function in one place and the entry point in another.

### 2. Imports

```drics
import catalog
import shop.cart
import shop.pricing as price
```

[mod.import] `import` lines come first in a file, after any comments and before any declaration (E604, with
a machine fix that moves the line up). Each line imports one module by its full path from the root.
There is no relative import (`..`), no wildcard (`*`) and no list of names.

[mod.import.name] An import binds one name in the importing file: the last segment of the path (`cart`),
or the name after `as` (`price`). Two imports that bind the same name are E605, with the fix "add `as
NAME` to one of them". Importing the same module twice is also E605.

[mod.import.unused] An import that nothing in the file uses is W600, with a machine fix that deletes the
line.

[mod.qualified] Every use of an item from another module is written `m.item`, where `m` is the name
the import bound:

| What | Written | Example |
|---|---|---|
| a function call or value | `m.f(...)`, `m.f` | `price.line_total(l)`, `xs.map(price.line_total)` |
| a type | `m.T` | `fn load() -> List<cart.Item>` |
| a record literal | `m.T { ... }` | `cart.Item { sku: "a1", qty: 2 }` |
| a variant, building | `m.V(...)`, `m.V` | `catalog.Missing(sku)`, `cart.Empty` |
| a variant, in a pattern | `m.V(...)`, `m.V` | `Err(catalog.Missing(sku)) => ...` |

Field access and methods on values are unchanged: `item.qty`, `items.len()`. Items of the file itself
and the built-ins (`print`, `Ok`, `Some`, `List`, ...) are never qualified.

[mod.qualified.full] Writing the full path, `shop.cart.total(x)`, as Python requires after `import
shop.cart`, is E615 ("after `import shop.cart`, the module is called `cart`"), with a machine fix to
`cart.total(x)`. This is the mistake that a model trained mostly on Python is most likely to make, so
the compiler teaches the rule instead of reporting an unknown name.

[mod.shadow] An import name is a name in the file's scope, like a function. A parameter, variable, `let`
pattern binding, function, type or enum of the same file with that name is E606 ("`cart` is the
imported module `shop.cart`, and also a parameter of fn `checkout`"), with the fix "rename the
parameter, or import the module `as` another name". So `cart.total` always has exactly one reading,
which a reader can tell from the top of the file. (Go lets a local hide a package; Drics does not,
because then `cart.total(x)` would mean a method call in one function and a module call in the next.)

[mod.resolve] A qualified name `m.x` is resolved in the module that `m` names: `x` must be a function,
type, enum or variant declared there (E601, "module `shop.cart` has no `totl`", with a "did you mean"
among its public items), and it must be `pub` (E602, below). A module's imports are not re-exported:
if `cart` imports `pricing`, a file that imports `cart` cannot write `cart.pricing.x`, and must import
`pricing` itself.

### 3. Public and private: `pub`

```drics
pub type Item { sku: Str, qty: Int }      // the type and its fields
pub enum Error { Missing(Str), Bad(Int) } // the enum and its variants
pub fn total(items: List<Item>) -> Int { sum_qty(items) }
fn sum_qty(items: List<Item>) -> Int { ... } // private: only this file can call it
```

[mod.pub] `pub` may precede `fn`, `type` and `enum` at the top level. Every other top-level item is
private to its file. A `pub` type exports its fields; a `pub` enum exports its variants. `pub` on a
`test` is E614, with a machine fix that removes it. `main` cannot be `pub` (E614), since it cannot be
imported (E609). Tests are never visible outside their module, and they can call the module's private
functions.

[mod.pub.private-use] Using a private item of another module is E602 ("fn `round_half_up` is private
to module `pricing`"). The fix is `likely`, not `machine`: "make it public: `pub fn round_half_up` in
pricing.drc, line 31", because it changes another module's interface.

[mod.pub.leak] A public item's interface may mention only public items of its own module, items of
imported modules (which are public by E602), and built-ins. That covers a `pub fn`'s parameter and
return types, the types in its `uses` function types, and its `requires` and `ensures`; a `pub type`'s
field types; and a `pub enum`'s payload types. Anything else is E607 ("`pub fn percentile` has a
`requires` that calls the private fn `is_sorted`"), with the `likely` fix "make `is_sorted` public".
Contracts are included because a caller must be able to read the promises it relies on, and
`--prove` must be able to use them (Section 7).

**Why `pub` and not an export list.** PLAN 4.1 already chose `pub`, and this RFC keeps it, for three
reasons. It is visible where the item is declared, so a reader of `fn sum_qty` knows at once that no
other file calls it (local reasoning). An export list at the top of the file must be kept in step with
the declarations by hand, and a model that adds a function forgets it, or adds the name twice; that is a
class of mistake `pub` cannot have. And it is what Rust, Gleam, Swift (`public`), Kotlin and C#
(`public`) use, so models have seen it far more often than Elm- or Haskell-style export lists. Go's
"uppercase is exported" cannot work in Drics, where types and variants are always uppercase and
functions lowercase. Python's `_name` convention is not enforced, so it is a comment again.

**Not in this RFC:** opaque types (a `pub` type whose fields are private, as in Gleam's `pub opaque type`),
and package-internal modules (Go's `internal/`). Both are open questions.

### 4. Why this syntax: comparison

| | Go | Rust | Python | Gleam | **Drics** |
|---|---|---|---|---|---|
| Unit | a directory (package) | a file, declared with `mod` | a file | a file | **a file** |
| Import | `import "x.com/shop/cart"` | `mod cart;` and `use crate::shop::cart::{total, Item};` | `import shop.cart`, `from shop.cart import total` | `import shop/cart`, `import shop/cart.{type Item, total}` | **`import shop.cart`** |
| Use | `cart.Total()` | `total()` or `cart::total()` | `shop.cart.total()` or `total()` | `cart.total()` or `total()` | **`cart.total()` only** |
| Export | Uppercase name | `pub`, `pub(crate)`, re-exports | none (`_name` convention) | `pub`, `pub opaque` | **`pub`** |
| Cycles | forbidden | allowed in a crate | allowed, fail at import time | forbidden | **forbidden** |
| Forms of import | 1 (plus aliases, dot and blank imports) | many (`mod`, `use`, `self`, `super`, `crate`, globs, re-exports) | 4 | 2 | **1 (plus `as`)** |

The proposal takes the **spelling of Python** (`import a.b`, with dots, as PLAN 4.1 writes it and as
Java and Kotlin do), the **meaning of Go and Gleam** (the import binds the last segment, and uses are
qualified), **`pub` from Rust and Gleam**, and **Go's and Gleam's ban on cycles**. Each choice is the one a
model has seen most often in that role, and none of them has a second form. Rust's split between `mod`
(which declares a file) and `use` (which names it) is the part of Rust's module system that people and
models get wrong most often, and Drics needs neither: the file is the declaration.

**Why qualified only.** With one form, every name in a file is either declared in that file, a built-in,
or written `m.x`, where `m` is on an `import` line at the top. A reader, a model or `drics context` can
tell where any name comes from without looking at another file. Unqualified import lists (`from x import
y`, Gleam's `.{y}`) save a few characters per use but create a second way to write the same call, lists
that drift out of date (W600 would fire for half of them), and name collisions between modules. The cost
is longer patterns over another module's enum (`catalog.Missing(s)`); open question 1 asks whether
variants deserve an exception.

### 5. Names inside a module, and enum variants

[mod.scope] Each module has its own namespace. Two modules may each declare a private `fn helper`, a
`type Line` or a variant `Missing`, and they do not clash. Within one module, the existing rules hold
unchanged: [enum.variant.global] becomes "variant names are global **in their module**". E011 still
reports a duplicate within one module, and a variant named like a built-in.

[mod.builtins] Built-in functions and types stay global and need no import. Standard-library modules
proposed by other RFCs (`http`, `sql` and `ui` in RFC 0003) are imported like any module, `import http`.
A module of the program, or a dependency, whose first path segment is the name of a standard-library
module is E613, so that `import http` has one meaning.

### 6. No cycles

[mod.cycle] The import graph must be acyclic. A cycle, including a module that imports itself, is E603,
reported once at the `import` line that closes it, with the whole chain:

```
error[E603]: these modules import each other: report → stats → report
  --> stats.drc:3:1
   |
 3 | import report
   | ^^^^^^^^^^^^^
   = note: report.drc line 2 imports stats
   = fix: move what both need (here `type Report`) into a new module, such as `model`, and import it from both
```

The fix names the items that make up the cycle: those that the module closing the cycle uses from the
other one. Functions within one module can call each other in any order, recursively and mutually, as today.

**Why forbid cycles.** Drics has no global variables and no module initialization, so a cycle would not
cause Python's half-initialized module problem. The reasons are others: (1) modules can be checked one at
a time in dependency order, each against the finished interfaces of its imports, which is what makes
checking incremental and, later, parallel; (2) an effect budget, a proof cache entry and a `drics
context` print each depend only on a module and the modules below it; (3) a layering such as
`model ← parse ← stats ← report ← main` is visible in the import lines, which is the architecture an agent
must not break. Go and Gleam show that real code lives with the rule; the price is an occasional third
module for shared types, and E603's fix says which.

### 7. Effects across module boundaries

#### 7.1 The public signatures are the module's effect contract

[mod.effects.contract] A call to `m.f` is checked against `m.f`'s **declared** signature: its parameter
and return types, its `uses`, and its contracts. The checker never looks at the body of a function in
another module. This is already how Drics checks calls (signatures are always written; RFC 0001),
so modules add no new effect rule: they make the existing one the module boundary. Effect variables
cross it unchanged:

```drics
// stats.drc
pub fn count_by(requests: List<model.Request>, key: Fn(model.Request) -> Str uses e) -> Map<Str, Int> uses e
```

`stats.count_by(rs, fn(r) { r.path })` is pure, and with a key that uses `Io` it uses `Io`, exactly as it
does today in one file.

So the interface of a module is the list of its `pub` signatures, with their `uses`, `requires` and
`ensures`, and its `pub` types. That is what `drics context m.drc` prints (RFC 0007 Section 8), and,
because no other file can depend on more, it is everything an agent needs to load about an import.

[mod.effects.fix] The E003 machine fix ("add the effect, transitively up the chain") stays `machine`
within one module. Where the chain crosses into another module, the edit would change a `pub`
signature, which is that module's contract, so those edits are `likely`, and `drics fix` applies them only
with `--likely`. Where the chain would add an effect that a module's budget does not allow (7.3), there is
no edit at all: the diagnostic is E610 instead, and its fix is `manual`.

#### 7.2 `drics capabilities`, per module

`drics capabilities` (RFC 0007; `src/sandbox.rs`) prints what `main` and each test need. With modules, it
also prints a table with one row per module: the effects its functions declare, the budget that applies
to it and where that comes from, and the public functions that use each effect.

```
$ drics capabilities shop.drc
main needs: Io, File
module    budget                         declares   by
shop      Io, File   (package default)   Io, File   main
catalog   File       (drics.toml:7)      File       pub load
pricing   pure       (drics.toml:6)      pure
```

A module whose functions only pass on their callers' effects through effect variables (like `stats`
above) is shown as `pure (passes on e: count_by)`. With `--json`, each module is an object with
`path`, `file`, `budget`, `budget_source` (`"drics.toml:6"`, `"package"` or `null`), `declares`, and
`functions` (each with `name`, `pub` and `uses`). This is the per-module form of `drics audit` from RFC
0003, and the data a CI job can compare between two commits to show an effect change in review
(open question 6).

#### 7.3 Effect budgets

The manifest may give a module, or a group of modules, an **effect budget**: the effects its code may
use.

```toml
# drics.toml
[package]
name = "shop"
version = "0.1.0"
effects = ["Io", "File"]     # the most any module of this package may use

[modules]
"pricing" = []               # pure
"catalog" = ["File"]
"report.*" = []              # every module under report/
```

[mod.budget.which] The budget of module `m` is:

1. the value of the most specific entry in `[modules]` that matches `m`: an exact path (`"catalog"`) beats a
   prefix pattern (`"report.*"`, which matches every module whose path starts with `report.`, at any
   depth), and a longer prefix beats a shorter one; `"*"` matches every module;
2. if no entry matches, the package's `effects`;
3. if there is no `drics.toml`, or it has no `effects`, there is no budget, and nothing changes from today.

A budget may not be wider than the package's `effects` (E611). Most-specific-wins, and not the
intersection of every match, is proposed so that the common policy can be written: `"*" = []` with one or
two exceptions for the edges (open question 4).

[mod.budget.rule] **E610.** Every effect label written or inferred anywhere in module `m` must be in
the budget `B(m)`. That is: the `uses` of every function in `m`, the effects in every function type in
`m`'s signatures, record fields and enum payloads, and the effects of every function literal in `m`. Effect
*variables* (`uses e`) are allowed in any budget, including a pure one.

```
error[E610]: module `pricing` may not use effects (drics.toml, line 6), but fn `quote` uses `File`
  --> pricing.drc:24:44
   |
24 | pub fn quote(path: Str, sku: Str) -> Int uses File {
   |                                            ^^^^^^^^
   = note: `File` is used by: quote → catalog.load (line 26) → read_file
   = fix: keep the file access out of `pricing`: read the file in a module that may use `File`
          (here `catalog` or `shop`) and pass the value in. Changing the budget is a change to
          drics.toml, which the owner of the package reviews.
```

The fix is `manual`. No tool edits `drics.toml`: neither `drics fix`, nor the E003 fix, nor an MCP tool
(RFC 0007). A budget is policy, and a policy that the code under it can change is not one.

**Why this rule is the right one.**

- *It is enough to check signatures and literals.* By the existing rule E003, a function performs no
  effect that its `uses` does not declare, and a function literal none that its type does not show. So
  if no label outside `B(m)` is written or inferred in `m`, no code of `m` can perform an effect outside
  `B(m)`. In terms of CORE_CALCULUS.md, it is Theorem 6 (a term typed with effects `ε` performs only
  operations in `ε`) with `ε ⊆ B(m)` for every function of `m`, the same instance that RFC 0003 uses for a
  package grant `G(p)` and RFC 0007 for a sandbox grant.
- *Effect variables are the caller's authority.* `count_by(rs, key)` in a pure `stats` runs `key`, and if
  `key` prints, the printing is done by code the caller wrote, with an effect the caller declared. `stats`
  itself still cannot print, read or connect. This is what makes a pure module useful: `map`, `filter`,
  `count_by` and `top_n` belong in pure modules. (Forbidding effect variables in pure modules is an
  alternative, below.)
- *Returning an effectful function counts.* `pub fn clock_reader() -> Fn() -> Int uses Clock` in
  `pricing` is E610, because the label `Clock` is written in `pricing`, and the code that would read the
  clock is in `pricing`.
- *Types carry no authority.* `pricing` may use `catalog.Item` and may import an effectful module for
  its types or its pure functions; only calling `catalog.load` needs `File`.
- *Tests are exempt* from module budgets, because they never run in production and often need to read
  a fixture file (loglens's "the sample log" uses `File`). Their effects are what `drics test --allow`
  limits (open question 5).

**How it connects to RFC 0003.** RFC 0003 A4 limits each *dependency* by the grant the application gives
it (E270), checked on the dependency's exported functions. This RFC adds two things at the other end:
the package's own `effects` (which RFC 0003's example already has under `[package]`) is the ceiling of
every module in the package (E611), and a module budget limits one module of the application itself
(E610). One function in the checker, "the code in scope S may use only effects A", serves all three;
the scopes are a module, the whole package, and a dependency. The table form is the same: an effect list
that may later be narrowed by host or path (open question 7).

**Why in the manifest, not in the module.** The obvious alternative is a header in the file, such as
`module uses Clock`. It is closer to the code, but it can be changed by whoever changes the code, in the
same edit, and an agent that runs into E610 has a one-word way out. A budget is a decision about the
architecture, made by the owner, so it lives next to the other decisions of the same kind: the package's
effects and its dependencies' grants (RFC 0003) and, for scripts, the sandbox policy (RFC 0007). A
repository can protect `drics.toml` with code owners, and a change to it is one line in one file, which a
reviewer cannot miss. The module still says what it does, function by function, in its signatures; the
manifest says what it may do. `drics context` and `drics capabilities` print the budget with the module,
so an agent sees it without opening the manifest.

#### 7.4 What a run may do is unchanged

Budgets are a static check. They do not change what `--allow` grants, and `--allow` still limits the
whole program (E440). In the interpreter, an effectful built-in call already knows the function it is
called from, so the journal (Section 8.6) can record which module made it.

### 8. The tools across modules

#### 8.1 `drics check`

Modules are loaded from the entry file, then checked in dependency order (the import graph has no cycles,
so the order exists; ties are broken by module path, so the order and therefore the output are
deterministic). Each module is checked against the interfaces of its imports. Diagnostics carry their
file, as the JSON `file` field already does; in human output, the file name is the one under the root
(`report/text.drc:12:5`).

An error in an imported module does not hide errors in the importing one: if the imported module
parsed, its interface is used as written, even if its bodies have type errors. If it did not parse, the
importing module is checked without it, and no error is reported for its names (E601 and E602 are
suppressed for that module), so one mistake is reported once. `drics check` exits non-zero if any module
has an error.

#### 8.2 `drics run`, `drics test`

`run` needs `main` in the entry module (R000 as today if it is missing). `test` runs the tests of every
module of the program, in the order of 8.1. Test names are shown with their module, except those of the
entry module, so a one-file program's output is unchanged: `stats: "percentiles use the nearest rank" ...
ok`. `drics test stats.drc` makes `stats` the entry, and runs only the tests of `stats` and the modules it
imports.

#### 8.3 `drics check --prove` (RFC 0008)

The verifier is already modular: a call is replaced by the callee's contracts (RFC 0008, Section C). A
call to `m.f` uses `m.f`'s `requires` and `ensures`, which are part of the interface and may only mention
public items (E607), so the proof of a function never depends on another module's private code. Contract
functions (RFC 0008, B4) from another module may be unfolded only when they are `pub`. The proof cache key
(the function's source and its callees' contracts) is unchanged; with modules, a change to a private
function of `stats` does not invalidate proofs in `report`. `--only` accepts `m.f`.

PLAN 4.3 says that the `release` profile keeps the `requires` of public functions, "since callers in other
packages are untrusted". This RFC makes "public" precise as `pub`; whether a `pub` function that only the
package's own modules can reach should keep its check is open question 8.

#### 8.4 `drics test --props` (RFC 0007)

Property tests are generated for every pure function with contracts in every module, private ones
included: a private function is still part of the program under test. Generators build values of
records from other modules from their public fields. Results are named `m.f`, and `--only` accepts
`m.f`.

#### 8.5 `drics fmt` and `drics fix`

`fmt` works one file at a time and needs no imports resolved. It puts the `import` lines first, one per
line, sorted by module path, followed by one blank line, and writes `pub` first in a declaration. It
does not remove an unused import (that is W600's fix, which needs the checker). `drics fmt dir` already
formats a directory.

`drics fix app.drc` fixes the whole program. Fixes already carry a `file` per edit (RFC 0007, Section
3), so an edit can be in any module. The transaction is over the program: apply, check the whole program
again, keep the result only if the number of errors went down and no new code appeared. New `machine`
fixes: W600 (delete the import), E604 (move the import up), E614 (remove `pub`), E615 (drop the leading
segments). `likely`: E600, E601 (did you mean), E602, E607 (add `pub`), E003 across a module boundary
(7.1). `manual`: E603, E606, E610, E611.

#### 8.6 The journal (`--record`, `replay`, `--fakes`)

A trace records calls of effectful built-ins, which modules do not change. Each event gets an optional
field `"module"`, the module whose code made the call; the trace version stays 1, since readers ignore
fields they do not know. The "called from" chain in R016 and similar messages names functions as `m.f`,
except those of the entry module, so the existing traces and expected outputs stay valid.

#### 8.7 Typed holes (`?name`, `_`)

E031's list of names in scope includes the public functions of every imported module, written `m.f`
with their types, ranked like the file's own functions; private functions of other modules are never
listed. The suggestions may call them, under the same rule as today: every argument is in scope and
every effect is allowed at the hole. So a hole in a pure module never suggests `catalog.load(path)`.

#### 8.8 `drics context` (RFC 0007)

`drics context m.drc` prints `m`'s interface (Section 7.1) and its budget. `--deps` adds the interfaces of
every module it imports, transitively. That is the one command an agent needs before editing `m`.

### 9. The manifest, `drics.toml` (minimal)

The prototype reads only what modules need. The rest is reserved for RFC 0003 and later.

```toml
[package]
name = "loglens"          # a module name (lowercase); required
version = "0.1.0"         # semantic version; required
effects = ["Io", "File", "Env"]   # optional; without it, no budgets apply

[modules]                 # optional: effect budgets (Section 7.3)
"*" = []
"loglens" = ["Io", "File", "Env"]

[dependencies]            # RFC 0003 A4; parsed and reported as "not yet supported" by the prototype
# stripe = { version = "2.1", effects = ["Net"], net = ["api.stripe.com:443"] }
```

- An unknown table or key, an unknown effect, a malformed version or a `[modules]` key that is not a
  module path or pattern is E612, with a "did you mean". An entry in `[modules]` that matches no module
  of the program is W601 (a stale policy).
- **Dependencies, briefly, for later.** A dependency `d` is imported by its name, `import d.x`, and its
  modules are paths under its own root; `import d` alone loads `d`'s `lib.drc`. A dependency whose name
  is also a top-level module or directory of the package is E613. A dependency's own `[modules]` budgets
  are checked when it is built, and its whole code is limited by its grant (RFC 0003, E270).
- **Out of scope:** the registry, publishing, signing, lock files and version resolution. They are part
  of the trusted base (AGENTS.md), and Hardik decides them later. Nothing in this RFC needs them: the
  prototype supports only modules under the root.

The prototype parses this subset of TOML by hand (tables, quoted keys, strings, string lists and, for
`[dependencies]`, inline tables), as `src/json.rs` does for JSON, so the crate keeps no dependencies.

### 10. New error codes

The ranges in use (grep over `rfcs/`, `src/`, `tests/`, `docs/` and the README): E001–E032, E099,
E101–E106, E199, E200–E229 (RFC 0002), E230–E299 (RFC 0003), E300–E339 (RFC 0004), E340–E369 (RFC 0005),
E400–E439 (RFC 0006), E440–E499 (RFC 0007), E500–E549 (RFC 0008); W001–W008, W500–W519; R000–R018,
R500–R509. **No code from E550 or W520 up is used anywhere.** This RFC takes **E600–E649** and
**W600–W619**; the unused codes are reserved for modules and the manifest. It adds no run-time code: every
module error is found before anything runs.

| Code | Message | Fix (applicability) |
|---|---|---|
| E600 | cannot find module `{path}`: there is no file `{file}` under `{root}` | did you mean `{closest}`? (likely) |
| E601 | module `{path}` has no `{name}` | did you mean `{closest}`?, among its public items (likely) |
| E602 | {kind} `{name}` is private to module `{path}` | make it public: `pub {kind} {name}` in `{file}`, line {n} (likely) |
| E603 | these modules import each other: {chain} | move `{items}` into a new module that both import (manual) |
| E604 | `import` must come before the first declaration | move the line to the top (machine) |
| E605 | two imports bind the name `{name}` (or: module `{path}` is imported twice) | add `as {other}` to one of them, or delete the repeat (likely) |
| E606 | `{name}` is the imported module `{path}`, and also a {what} in this file | rename the {what}, or `import {path} as {other}` (manual) |
| E607 | `pub {kind} {name}` mentions the private {kind2} `{other}` in its {place} | make `{other}` public (likely) |
| E608 | `{file}` is not a valid module name: names are lowercase letters, digits and `_`, and not a keyword | rename it to `{suggestion}.drc` (manual) |
| E609 | module `{path}` declares `main`, so it is a program and cannot be imported | move the code you need into a module without `main` (manual) |
| E610 | module `{path}` may {only use {budget} / not use effects} ({source}), but {what} uses `{effect}` | the chain to the use; move the use to a module that may have it; budgets change only in drics.toml (manual) |
| E611 | the budget of `{pattern}` allows `{effect}`, which the package's `effects` does not | remove it from the budget, or add it to `[package] effects` (manual) |
| E612 | drics.toml: {unknown key / unknown effect / bad version / bad module pattern} `{text}` | did you mean `{closest}`? (manual) |
| E613 | `{name}` is both a {local module / directory} and a {standard-library module / dependency} | rename the local module (manual) |
| E614 | `pub` cannot be used on {a test / `main`} | remove `pub` (machine) |
| E615 | after `import {path}`, the module is called `{last}` | write `{last}.{name}` (machine) |
| W600 | the import of `{path}` is not used | delete the line (machine) |
| W601 | drics.toml gives a budget to `{pattern}`, which matches no module | remove the entry, or fix the path (manual) |

E011 is unchanged in wording; its scope becomes one module. Each code gets a README entry, a Reference
paragraph and a test when it is built (AGENTS.md).

### 11. An example: three modules

```
shop/
  drics.toml
  shop.drc        // the entry module: main
  catalog.drc     // reads the price list
  pricing.drc     // pure
  data/prices.txt
```

```toml
# shop/drics.toml
[package]
name = "shop"
version = "0.1.0"
effects = ["Io", "File"]

[modules]
"pricing" = []
"catalog" = ["File"]
```

```drics
// pricing.drc: money arithmetic. drics.toml keeps this module pure.

pub type Line {
    sku: Str
    qty: Int
    unit_cents: Int
}

pub fn line_total(l: Line) -> Int
    requires l.qty >= 0 and l.unit_cents >= 0
    ensures result >= 0
{
    l.qty * l.unit_cents
}

pub fn order_total(lines: List<Line>) -> Int {
    with_tax(lines.map(fn(l) { line_total(l) }).sum())
}

// Private: tax in basis points, rounded half up.
fn with_tax(cents: Int) -> Int {
    cents + (cents * 825 + 5000) / 10000
}

test "tax rounds half up" {
    expect with_tax(100) == 108
}
```

```drics
// catalog.drc: the price list, read from a file.
import pricing

pub enum CatalogError {
    Unreadable(Str),
    BadRow(Int),
    Missing(Str),
}

pub fn load(path: Str) -> Result<Map<Str, Int>, CatalogError> uses File {
    let text = match read_file(path) {
        Ok(t) => t,
        Err(why) => return Err(Unreadable(why)),
    }
    parse(text)
}

fn parse(text: Str) -> Result<Map<Str, Int>, CatalogError> {
    let mut prices: Map<Str, Int> = Map()
    let mut n = 0
    for row in text.lines() {
        n = n + 1
        let parts = row.split(",")
        if parts.len() != 2 { return Err(BadRow(n)) }
        match parts[1].parse_int() {
            Ok(cents) => prices[parts[0]] = cents,
            Err(_) => return Err(BadRow(n)),
        }
    }
    Ok(prices)
}

pub fn line(prices: Map<Str, Int>, sku: Str, qty: Int) -> Result<pricing.Line, CatalogError> {
    match prices.get(sku) {
        Some(cents) => Ok(pricing.Line { sku: sku, qty: qty, unit_cents: cents }),
        None => Err(Missing(sku)),
    }
}
```

```drics
// shop.drc: the entry module.
import catalog
import pricing

fn main() uses Io, File {
    match catalog.load("data/prices.txt") {
        Ok(prices) => match catalog.line(prices, "apple", 3) {
            Ok(l) => print("total: ${pricing.order_total([l])}"),
            Err(catalog.Missing(sku)) => print("unknown product ${sku}"),
            Err(_) => print("bad price list"),
        },
        Err(catalog.Unreadable(why)) => print("cannot read the price list: ${why}"),
        Err(_) => print("bad price list"),
    }
}
```

Inside `catalog`, its own variants are written bare (`BadRow(n)`); in `shop`, they are qualified
(`catalog.Missing(sku)`). `pricing` can be imported by `catalog` and `shop` without a cycle, and the
graph is `pricing ← catalog ← shop`, with `pricing` also directly under `shop`.

Incorrect code, and what the checker says:

```drics
// in shop.drc
print(pricing.with_tax(100))        // E602: fn `with_tax` is private to module `pricing`
print(shop.pricing.line_total(l))   // E615 if written in a file that imports `shop.pricing`
let catalog = 3                     // E606: `catalog` is the imported module `catalog`, and also a variable

// in pricing.drc
import catalog                      // E603: these modules import each other: pricing → catalog → pricing
pub fn quote(path: Str) -> Int uses File { ... }   // E610: module `pricing` may not use effects (drics.toml, line 7)
```

### 12. Effects of this change

No function can do anything it cannot do today: imports add no effect, and a module adds no authority.
Budgets only remove possibilities. The core calculus needs no new typing rule, because a program with
modules elaborates to one program of today's language (Section 14, step 4), and the budget check is the
existing judgement `ε ⊆ E` applied per module.

## Checklist (all required before acceptance)

- [x] **Principles:** visible over implicit (every foreign name is qualified, every export marked, every
  budget in one file); one way (one import form, one export form, one place for budgets); local reasoning
  (a module and its imports' signatures are enough to check it, and E606 gives every name one reading);
  the compiler teaches (E615 for the Python habit, E603's fix names the items to move, E610 names the
  chain).
- [ ] **Reference:** a new chapter `docs/reference/modules.md` from the bracketed paragraphs above
  ([mod.file] to [mod.budget.rule]); changes to [lex.keyword] (`import` and `pub` become keywords,
  [lex.keyword.not-reserved] loses them), [enum.variant.global] (per module), and the `tooling.md`
  sections on `check`, `test`, `capabilities`, `fix`, `fmt` and the journal. The diagnostics table in the
  README gains E600–E615, W600 and W601.
- [ ] **Proof:** no new typing rule. CORE_CALCULUS.md gains (1) a paragraph that a program with
  modules elaborates, by renaming each top-level name `x` of module `m` to `m.x`, into a single program,
  and that the elaboration preserves typing (privacy and cycles are checked before it and do not affect
  typing); (2) Corollary 6.1: if every function and literal of `m` is typed with labels in `B(m)` (effect
  variables aside), then every operation performed by a redex whose code comes from `m` is in `B(m)`
  or comes from a function value received through an effect variable. Stating it needs operations to
  carry the module of the code that performs them; the Lean plan is to add that tag to the operational
  semantics and prove the corollary from Theorem 6 by induction on the typing derivation.
- [ ] **AI:** (1) DricsBench tier 1 and 2 are single-file and must not change. (2) The agent study
  (bench/agent) re-run with the shop split into the same 12 modules as the Python version, with
  budgets `"*" = []` and exceptions for config, audit and main, on the same 11 tasks: compare the median
  turns and tokens against the one-file run (13 turns), and check that the trap solutions now fail with
  E610. (3) A new task set "multi-module": add a feature that crosses three modules, move a function
  between modules, and break a cycle. Expected: turns rise toward Python's, but stay lower because
  `drics context --deps` replaces reading bodies.
- [x] **Compatibility:** every existing program is one module and keeps its meaning and output, test
  names and traces included. `import` and `pub` as identifiers break, and none is used in this
  repository. `programs/` is migrated by hand (Section 14, step 9), and `drics fix` needs no migration rule.
- [ ] **Cost:** loading reads each file once and resolves in time linear in the number of qualified
  names. Checking costs the same as today for the same code, since the prototype checks the merged
  program. Target: the split loglens checks within 10% of the one-file time. No run-time cost: names are
  resolved before running.
- [x] **Security:** `pub` is not a security boundary (all source can be read; privacy only stops calls),
  and it is not claimed as one. The effect budget is a static policy whose soundness rests on Theorem 6,
  as RFC 0003's grants do; until Theorem 6 is proved in Lean, it is a strong check, not a proof, and the
  OS sandbox of RFC 0007 remains the defense in depth for untrusted code. The budget cannot be widened by
  any tool, only by editing `drics.toml`. Effect variables let a pure module run caller-provided code;
  that code has only the caller's authority, by construction.

## Implementation plan (prototype)

Each step is small enough for one change, keeps every existing test passing, and adds its own tests.

1. **Source map** (`src/diag.rs`). Give every loaded file a base offset in one global offset space, as
   rustc does: file `k` starts after the end of file `k-1`. `Diag.at` stays a `usize`; a new
   `SourceMap` turns an offset into a file, line and column. `render_human` and `render_json` take the
   map. The lexer already takes a `base` offset, so files lex unchanged. One file gives base 0, so all
   output is byte-identical.
2. **Syntax** (`lexer.rs`, `parser.rs`, `ast.rs`). Keywords `import` and `pub`; `as` contextual. In the
   AST: `Program.imports: Vec<Import { path: Vec<String>, alias: Option<String>, at }>` and `is_pub` on
   `FnDecl`, `TypeDecl` and `EnumDecl`. Parse dotted names in types (`cart.Item`, `List<cart.Item>`), in
   record literals (`cart.Item { ... }`) and in patterns (`catalog.Missing(s)`). In expressions,
   `cart.total(x)` keeps parsing as today (a method call on `cart`) and is rewritten in step 4. Parse-level
   codes: E604, E614. `fmt.rs` prints imports and `pub`, and sorts the imports.
3. **Loader** (new `src/modules.rs`). Find the root (walk up for `drics.toml`). Starting at the entry file,
   map each import path to a file, read and parse it once (a diamond loads a module once), and do a
   depth-first walk with a stack, reporting a cycle with its chain (E603). Also E600, E608, E609, E613.
   The result is a `ModuleGraph`: modules in dependency order, each with its path, file, AST and
   import table.
4. **Resolver and elaboration** (`src/modules.rs`). Per module: build its table of public items; resolve
   every qualified name (E601, E602, E605, E606, E615, W600); check interfaces (E607). Then build one
   merged `Program` in which every top-level name of a module other than the entry is renamed to
   `path.name` (a name with a dot, which no user identifier can be, so nothing can clash) and every
   reference rewritten. A table maps internal names back to what the user wrote, for messages, test
   names and the journal's "called from"; values print as today (a variant prints as `Missing("kiwi")`,
   never with its module).
5. **Check and run.** `lib.rs` gets `frontend_program(entry: &Path)`, which runs steps 3 and 4 and then
   the existing `check` (types, then names and effects) on the merged program. The existing
   `frontend(src)` stays for one file. Because privacy and cycles are settled in step 4, checking the
   merged program gives exactly the per-module result of Section 8.1; checking each module separately
   against interfaces, for incremental checking, is a later optimization with the same answers. E011 is
   applied per module before merging.
6. **Manifest and budgets** (new `src/manifest.rs`; `src/sandbox.rs`). The TOML subset of Section 9,
   with E612 and W601. In `sandbox.rs`, which already computes each function's effects for `drics
   capabilities`, add the budget check (E610, E611) and the per-module table. In `fix.rs`, turn E003's
   edits into `likely` across modules and drop them where a budget forbids the effect.
7. **Commands** (`main.rs`). Every command that takes a file takes it as the entry of a program. `test`
   names tests with their module; `--props` and `--prove` accept `--only m.f`; `capabilities` prints
   the per-module table; `fix` runs over the program; the journal adds `"module"`; E031 lists imported
   public functions.
8. **Documentation**, after Hardik accepts the RFC (other agents own those files now): the Reference
   chapter `modules.md`, README sections and diagnostics, the models' guide
   (`docs/guide/drics-for-models.md`, one short section with the three-module example) and `llms.txt`.
9. **Migration of `programs/`.** First loglens, which already has section comments that are its modules:

   | Module | Lines from loglens.drc | Contents | Budget |
   |---|---|---|---|
   | `model.drc` | 10–143 | `Method`, `StatusClass`, `ParseError`, `Request`, `BadLine`, `Parsed`, `PathCount`, `Report`, the small conversions | pure |
   | `parse.drc` | 145–282 | `digits` … `parse_log`, `route`, and their tests | pure |
   | `stats.drc` | 284–404 | `top_n`, `count_by`, `percentile`, `analyse`, and their tests | pure |
   | `report.drc` | 406–484 | `pad_left` … `render`, and their tests | pure |
   | `loglens.drc` | 486–503 and the end-to-end tests | `log_path`, `main` | `Io, File, Env` |

   with `programs/loglens/drics.toml` holding `"*" = []` and `"loglens" = ["Io", "File", "Env"]`. The entry
   keeps its name, so `drics run programs/loglens/loglens.drc` and the README commands do not change,
   and the output and the 18 tests (now in five modules) must be the same. The test helpers
   (`good_line`, `line_with`, `error_of`) go to the module whose tests use them, private. Then `rules`
   and `todo` the same way. Each split is its own change, checked by running the program on its sample
   input before and after and comparing the output byte for byte.

**Tests** (a new `tests/modules.rs`, with small program directories under `tests/modules/`):

- *Working programs:* the three-module shop above runs and prints the expected total; a diamond
  (`a` and `b` both import `c`) loads `c` once; two modules with the same private function name, and
  with the same variant name, do not clash; a qualified variant in a nested pattern; a record literal and
  a field access across modules; a generic `pub fn` with a bound, called from another module; an effect
  variable passed through a pure-budget module; `as`; a file and a directory with the same name.
- *Each new code:* one failing program per code, E600–E615, W600 and W601, asserting the code, the file,
  the line and the fix's applicability. E603 with a cycle of three, and with a self-import. E610 for a
  `uses`, for a function type in a return type, for a record field and for a function literal; no
  E610 for a test that uses `File` in a pure module.
- *Tools:* `drics test` names tests by module and runs the entry's unprefixed; `capabilities --json` on
  the shop; `fmt` sorts imports and is idempotent; `fix` deletes an unused import and moves a misplaced
  one; `fix` does not add an effect past a budget, and leaves E610; `fix` across a module boundary only
  with `--likely`; `--props --only pricing.line_total`; `--prove` uses another module's `ensures`; a
  recorded trace has `"module"` and replays; E031 suggests `stats.permille(...)` and not a private one.
- *Compatibility:* every existing test, example and DricsBench reference passes with unchanged output;
  the one-file and the split loglens give identical output and the same tests.

`tests/.test-count` grows with every test added.

## Alternatives

- **Unqualified imports as well** (`import shop.cart.{total, Item}`, Gleam's second form, Python's `from`).
  Shorter code, and patterns over imported enums get shorter. Rejected for now: two forms for one thing,
  import lists to maintain, and names whose origin is not visible at the use. Kept as open question 1,
  for variants only.
- **Rust's `mod` plus `use`.** Explicit about which files exist, but two concepts, and the one that
  people and models confuse most. The directory already says which files exist.
- **Go's directory as the package.** Several files share one namespace, so a name may be declared in any
  file of the directory, which breaks local reasoning, and the unit of privacy is a directory rather than
  the file one is reading.
- **Export lists** (`export total, Item` at the top). See Section 3: they drift, and models forget them.
- **Allowing cycles inside a package** (Rust, Python) by checking each strongly connected group of
  modules together. Fewer forced refactors, but budgets, the proof cache and `drics context` would
  depend on a group rather than a module, and layers stop being visible. Go and Gleam show the ban works.
- **Budgets in the module header** (`module uses Clock` as the first line). Visible in the file, but the
  code under the policy could change the policy in the same edit. Rejected for Section 7.3's reasons;
  the budget is printed with the module by `drics context` instead.
- **Intersection of every matching budget** instead of most-specific-wins. Safer against a mistaken
  exact entry, but then `"*" = []` with an exception cannot be written, and the common policy ("pure
  except the edges") needs one entry per pure module. Open question 4.
- **Forbidding effect variables in pure-budget modules.** Then a pure module could hold no `map`-like
  helper with a callback, which is where pure code is most useful, and it would not add safety, because
  the callback's effects are the caller's (Section 7.3).
- **Inferring budgets** (no manifest; `drics capabilities` just reports). That is what the prototype
  already gives for whole programs. It shows the state but does not stop it from changing, which is the
  point.
- **Do nothing.** Programs stay in one file, Phase 1's 2,000-line exit criterion becomes a 2,000-line file,
  and RFCs 0003, 0007 and 0008, which all assume module boundaries, have none.

## Open questions

These need Hardik's decision. The ones marked (trusted base) are public syntax, error codes or effect
rules under AGENTS.md.

1. **(trusted base) Variants unqualified?** Should a module be able to import an enum's variants for use
   without the qualifier, for example `import catalog.{CatalogError}` bringing `Missing` and `BadRow`
   into scope? Proposed: no, qualified only, revisit after the loglens and rules migrations show how
   heavy the qualified patterns are.
2. **(trusted base) Syntax and keywords.** `import a.b` with dots, `as` for aliases, and `pub`, which
   makes `import` and `pub` keywords. Proposed as written.
3. **(trusted base) Where budgets live.** In `drics.toml` (proposed) or in a module header.
4. **Which budget applies.** Most specific entry wins (proposed), or the intersection of every match.
5. **(trusted base) Tests and budgets.** Tests exempt from module budgets (proposed), or held to them,
   with a separate `[test]` budget?
6. **Reviewing budget changes.** Should the toolchain show changes to module effects between two commits,
   like E271 for dependency upgrades (for example `drics capabilities --diff <rev>`), or is that a CI
   script over `--json`?
7. **Narrowed budgets.** Should a module budget accept the narrowed forms of `--allow` and RFC 0003
   (`"audit" = ["File:audit/"]`), which would make the agent study's rule ("only `append_audit` writes, and
   only under `audit/`") fully checkable? Statically for literal paths (as E442); at run time it needs
   the interpreter to check each built-in call against the budget of the module whose code makes it, which
   step 7's `"module"` tagging makes possible. Proposed: later, as a follow-up in E616–E649.
8. **`release` profile.** Does "public" in PLAN 4.3 mean every `pub` function, or only those reachable
   from another package? The second keeps fewer checks, but needs a notion of package-exported modules
   (question 9).
9. **Package-internal modules and opaque types.** Should modules under a directory such as `internal/`
   be importable only within the package (Go), and should a type be able to export its name without its
   fields (`pub opaque type`, Gleam)? Neither is needed by the prototype or `programs/`.
10. **The root without a manifest.** The entry file's directory (proposed), the current directory, or
    always require `drics.toml` once a program has an import? With the proposal, `drics test
    sub/x.drc` in a project without a manifest treats `sub/` as the root, and `x`'s imports of `sub.y`
    fail with E600; the fix can suggest adding a `drics.toml`.
11. **`main` in an imported module.** E609 (proposed), or allow it and ignore `main` when the module is
    not the entry, as Python's `if __name__ == "__main__"` does?
12. **Standard-library names.** E613 reserves the names of standard-library modules at the top level of a
    package. Should the standard library instead live under a prefix (`import std.http`), as RFC 0003
    would then need to change?
13. **Error codes.** E600–E615 and W600–W601 as listed, with E616–E649 and W602–W619 reserved for
    follow-ups of this RFC.
