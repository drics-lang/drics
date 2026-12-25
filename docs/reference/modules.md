# 13. Modules

*The Drics Reference, 0.9.3: new for 0.9.0 (RFC 0009, "Modules, imports and effect budgets"),
revised for 0.9.1 (the narrower E606 with the edit `rename-import`, and tests that must declare an
effect their module's budget does not allow, E610 with the edit `add-uses`) and 0.9.2 (a module's
function shadows a built-in function). Ground truth: `src/modules.rs` (the loader, cycles, the
resolver that merges the modules into one program, privacy, E606, budgets and the per-module view of
`drics capabilities`), `src/manifest.rs` (`drics.toml`), `src/parser.rs` (`import`, `pub`, E604,
E614), `src/fix.rs` (`fix_program`), `src/diag.rs` (`edit_json`), `src/journal.rs` and
`src/interp.rs` (`calling_module`), `src/main.rs` (`print_module_table`, `module_json`) and
`src/fmt.rs`; tests in `tests/modules.rs`. Checked against `target/release/drics` (the build that
says 0.9.3). Where the code differs from the RFC, this chapter documents the code; the differences
are listed in [index.md](index.md).*

A program can be split into files. One file is one module; `import` names a module by its path from
the program's root, items are private unless marked `pub`, and `drics.toml` can give each module an
**effect budget** that the checker enforces. The commands of [tooling.md](tooling.md) take the entry
file and work on the whole program.

<!-- ref: as=shop.drc nocheck -->
```drics
// shop.drc, the entry module
import catalog          // loads catalog.drc
import pricing as price // `as` gives the module another name in this file

fn main() uses Io, File {
    match catalog.load("data/prices.txt") {
        Ok(prices) => print(price.order_total([])),
        Err(catalog.Missing(sku)) => print("unknown product ${sku}"),
        Err(_) => print("bad price list"),
    }
}
```

with these two modules beside it:

<!-- ref: as=catalog.drc -->
```drics
pub enum Problem {
    Missing(Str),
    Unreadable(Str),
}

pub fn load(path: Str) -> Result<Map<Str, Int>, Problem> uses File {
    match read_file(path) {
        Ok(text) => Ok(Map()),
        Err(e) => Err(Unreadable(e)),
    }
}
```

<!-- ref: as=pricing.drc -->
```drics
pub fn order_total(prices: List<Int>) -> Int {
    prices.fold(0, fn(a: Int, b: Int) -> Int { a + b })
}
```

```console
$ drics run shop.drc
bad price list
```

## 13.1 Programs, files and roots

[mod.file]
A **module** is one `.drc` file. A **program** is the entry file (the file given to `drics run`,
`test`, `check`, `capabilities`, `fix` or `replay`) together with every module it imports, directly
or not. Each module is read and parsed once, however many modules import it.

[mod.single]
A file with no `import` line whose directory and the directories above it have no `drics.toml` is a
program of one file, loaded and checked exactly as before 0.9.0: its diagnostics, offsets and output
are unchanged, and a name such as `util.twice(2)` is an ordinary expression (E001 for an unknown
`util`), not a module name. A file with an `import` (even a misplaced one, E604), or under a
`drics.toml`, is a program of modules, even when it is the only file: it then gets a row in the
module table of `drics capabilities` ([mod.capabilities]) and the `"module"` field in a trace
([mod.trace]).

[mod.root]
The **root** of a program is the nearest directory, starting at the entry file's directory and going
up, that contains a `drics.toml`. If there is none, the root is the entry file's directory. Module
paths are relative to the root, and diagnostics show a module's file as the root joined with its path
under it (`lib.drc`, `examples/modules/pricing.drc`); with no `drics.toml`, E600 adds the note "with
no drics.toml, the root is the entry file's directory; a drics.toml in a directory above makes that
the root".

[mod.path]
The module path of `ROOT/a/b/c.drc` is `a.b.c`. A **module name** is a lowercase ASCII letter
followed by lowercase ASCII letters, digits and `_`, and not a keyword ([lex.keyword]). A file and a
directory with the same name may both exist: `import util` is `util.drc`, and `import util.text` is
`util/text.drc`.

[mod.entry]
The entry file is a module like any other, with the path given by its place under the root
(`app/cli/main.drc` under the root is `app.cli.main`); unlike an imported module, its file name need
not be a module name. Only the entry may declare `main`: an import of a module that declares `main`
is E609, "module `tool` declares `main`, so it is a program and cannot be imported", at the `import`,
with the note "`fn main` is at tool.drc line 5" and the fix "move the code you need into a module
without `main`, and import that module from both". `drics run` on a module without `main` is R000, as
for one file.

[mod.order]
The modules are loaded depth first from the entry, each module's imports in the order of their paths,
and kept in **dependency order**: each module after every module it imports, the entry last. So for
an entry that imports `a` and `b`, which both import `c`, the order is `c`, `a`, `b`, then the entry.
This order is the order of the merged program, so of the tests ([mod.test]), the module table of
`drics capabilities` and the diagnostics of the checker.

## 13.2 Imports

[mod.import]
An import is `import a.b.c` or `import a.b.c as name`, written on one line (a `.` or `as` on the next
line ends the import). Imports come first in a file, after any comments: an `import` after a `fn`,
`type`, `enum` or `test` is E604, "`import` must come before the first declaration", with the fix
"move `import a` to the top of the file". It is reported by the parser, so it stops the parsing of
that file. When the import is alone on its line, E604 carries the edit `move-import`, which moves the
line after the last import above it, or to the line of the first declaration. There is no relative
import, no wildcard and no list of names; `from pricing import line_total` is P001 with the fix
"Drics has no `from ... import ...`: write `import pricing`, and use `pricing.name`". `as` is not a
keyword; it has this meaning only in an `import` line.

[mod.import.name]
An import binds one name in the importing file: the last segment of the path (`import shop.cart`
binds `cart`), or the name after `as`. Two imports that bind one name are E605, "two imports bind the
name `cart`: `shop.cart` and `cart`", with the fix "add `as NAME` to one of them, as in `import cart
as cart_cart`" (the first segment of the second path, `_`, and the name). Importing one module twice
is E605, "module `cart` is imported twice", with the fix "delete the repeated line". Neither has an
edit.

[mod.import.missing]
An import of a path with no file `a/b/c.drc` under the root is E600, "cannot find module `catalogue`:
there is no file `catalogue.drc` under `ROOT`", at the `import`, with no edit. When the path minus its
last segment is a module, the import names an item, and E600 has the note "an import names a module,
never an item of one" and the fix "write `import pricing`, and use `pricing.line_total`". Otherwise
the fix is "did you mean `import catalog`?" when one module under the root is close, or a note lists
the modules under the root (up to 8). The modules under the root are the `.drc` files up to five
directories deep whose path segments are module names, skipping directories whose name starts with
`.` and those named `target`.

[mod.import.bad-name]
An import whose path has a segment that is not a module name ([mod.path]), such as `import Cart`, is
E608, "`Cart.drc` is not a valid module name: names are lowercase letters, digits and `_`, and not a
keyword", with the fix "rename it to `cart.drc`, and import it as `cart`". The suggested name is the
segment in lowercase with every other character `_`, with `_` added after a keyword and `m_` before a
name that does not start with a letter. E608 has no edit.

[mod.import.unused]
An import that nothing in the file uses is warning W600, "the import of `b` is not used", with the
fix "delete the line" and, when the import is alone on its line, the edit `remove-import`, which
deletes the line. A use is any qualified name with the import's name ([mod.qualified]), including one
the resolver reports as an error (E601, E602, E615). A hole's suggestion is not a use, but since 0.9.4
W600 has no edit while a suggestion of a hole in the same file needs the import, and its fix is
"delete the line, unless you fill the hole `?x` with `st.permille(n)`, which needs it" (errata E56).

## 13.3 Names from other modules

[mod.qualified]
Every use of an item of another module is written `m.item`, where `m` is the name its import bound:
a call or a function value `m.f(...)`, `m.f`; a type `m.T`, also as a type argument
(`List<cart.Item>`); a record literal `m.T { ... }`; a variant `m.V(...)` or `m.V`, when building a
value and in a pattern (`Err(catalog.Missing(sku)) => ...`). Field access and methods on values are
unchanged (`item.qty`, `items.len()`), and the file's own items and the built-ins are never
qualified. A variant of another module written without its module, as `Missing(sku)`, is an unknown
function (E014) or variant (E024), as in one file.

[mod.qualified.full]
After `import shop.cart`, writing the full path, `shop.cart.total(x)`, in an expression, a type or a
record literal, is E615, "after `import shop.cart`, the module is called `cart`", with the note "an
import binds one name, the last part of the path or the name after `as`: write `cart.total`", the fix
"write `cart.total`", and the edit `module-name`, which replaces `shop.cart` with `cart`.

[mod.qualified.unimported]
In a program of modules ([mod.single]), `m.x` where `m` names no import but is a module (a module
under the root, or the module's own path) is E616. For another module, the message is "`util` is not
an imported module", with the fix "add `import util` at the top of the file" and, when `util.drc`
exists under the root, the edit `add-import`, which inserts the line `import util` after the last
import, or at the start of the line of the first declaration. For the module's own path, as in
`util.add(n, n)` inside `util.drc`, it is "`util` is this module: write `add` without the module
name", with the fix "write `add`" and the edit `own-module-name`, which deletes `util.`.

[mod.resolve]
A qualified name `m.x` is resolved in the module that `m` names: in an expression, `x` must be a
function or a variant of it; in a type, a record or an enum; in a record literal, a record; in a
pattern, a variant. Otherwise it is E601, "module `cart` has no `totl`", with the fix "did you mean
`cart.total`?" among the module's public items of that kind, or a note listing them, or "module
`cart` has no public items of this kind". A module's imports are not re-exported: if `cart` imports
`pricing`, `cart.pricing.rate()` in another file is E601, "module `cart` has no `pricing`", with the
note "a module's imports are not re-exported: to use `pricing`, import it in this file". None of
these has an edit.

[mod.shadow]
An import name is a name in its whole file. A function or type of the file with that name is always
E606, "`cart` is the imported module `cart`, and also a function in this file" (or "a type"). Since
0.9.1, a parameter, variable, loop variable or pattern variable with the name of an import is allowed,
and inside its scope the name means the local; only a use of it with `.` (a method call or field
access on it, such as `codes.len()`), where `codes.x` could mean either, is E606: "`codes` is the
imported module `shop.codes`, and also a parameter of fn `count` in this file", reported at the
local's declaration, with the note "`codes.…` is used where both are visible, so it could mean
either; inside its scope `codes` is the parameter". Every E606 has the note "an import name has one
meaning in its whole file, so `m.x` always reads the same" and the fix "rename the parameter, or
`import shop.codes as codes_mod`". When the import has no `as` and the name `codes_mod` appears
nowhere in the file, E606 carries the edit `rename-import`, which adds ` as codes_mod` to the import
and renames each use of the import as a module in the file; a `codes.x` inside the local's scope
means the local and is left alone. (In 0.9.0, any local with an import's name was E606, with no
edit.)

<!-- ref: as=shop/codes.drc -->
```drics
pub fn all() -> List<Str> {
    ["a1", "b2"]
}
```

```drics
import shop.codes

fn first(codes: List<Str>) -> Str {
    codes[0]
}

fn count(codes: List<Str>) -> Int { // error: E606
    codes.len()
}

fn main() uses Io {
    print(first(codes.all()))
}
```

In `first`, `codes` is never used with `.`, so it is allowed; in `count`, `codes.len` could mean
either.

[mod.scope]
Each module has its own namespace. Two modules may each declare a private `fn helper`, a `type Line`
or a variant `Missing`, and they do not clash. Within one module the rules of one file hold: a name
defined twice is E011 ([fn.decl.unique], [types.record.redefine]), and variant names are global in
their module ([enum.variant.global]). Records and enums of different modules are different types,
even with the same name and fields ([types.record.nominal]).

[mod.builtins]
Built-in functions, types and effects are global and need no import. A function of a module shadows
a built-in function of the same name in that module only, as in one file ([fn.decl.unique]): in
`util.drc`, `pub fn big(n: Int) -> Int` makes `big(n)` there the module's function, while another
module's `big(5)` is still the built-in, and `util.big(1)` the module's. A module function named like
a constructor of a built-in type (`Ok`, `Err`, `Some`, `Map`, `Heap`), or a type named like a
built-in type, is still E011. The names `http`, `sql` and `ui` are reserved for standard-library
modules (RFC 0003): an import whose first segment is one of them is E613, "`http` is both a local
module and a standard-library module", with the fix "rename the local module, such as `my_http`, so
`import http` has one meaning", when a file or directory of that name is under the root, and
otherwise "`http` is a standard-library module, which this prototype does not have yet", with the
note "the names http, sql and ui are reserved for the standard library (RFC 0003)".

[mod.show]
The checker sees one merged program, in which an item `x` of a module `m` other than the entry is
named `m.x` (RFC 0009, Section 14, step 4). A diagnostic about a file writes names as that file
writes them: its own items bare, an item of an import with the import's name (`price.line_total`
after `import pricing as price`), as in "`stats.permille` takes 1 argument(s), but 2 were given".
Call paths, in the notes of E440, E610 and R016 and in `drics capabilities`, name a function of a
module other than the entry by its module path, whatever the import's name, with lines counted in
the function's own file: `main → shop.cart.port (line 4) → env_var (line 2)`. A record or variant of
another module prints without its module: `Missing("kiwi")`, `Item { sku: "a1", qty: 2 }`
([builtins.show]).

## 13.4 Public and private: `pub`

[mod.pub]
`pub` may precede `fn`, `type` and `enum` at the top level; any other word after `pub` is P001,
"expected `fn`, `type` or `enum` after `pub`, found `let`". Every other item is private to its file.
A `pub` type exports all its fields, and a `pub` enum all its variants. `pub` on a test or on `main` is
E614, "`pub` cannot be used on a test" or "`pub` cannot be used on `main`", reported by the parser
(so it stops the parsing of that file), with the note "a test is never visible outside its module, and
`main` cannot be imported", the fix "remove `pub`" and the edit `remove-pub`, which deletes `pub` and
the spaces after it. A module's tests may call its private functions.

[mod.pub.private-use]
Using a private item of another module is E602, "fn `with_tax` is private to module `pricing`" (or
"type `T`", "enum `E`", "variant `V`"), at the use, with the fix "make it public: `pub fn with_tax`
in pricing.drc, line 5" (for a variant, `pub enum` and the enum's name and line). It has no edit,
since the change is to another module's interface.

[mod.pub.leak]
A `pub` item's interface may mention only public items of its own module, items of imported modules
and built-ins. That covers a `pub fn`'s parameter and return types and its `requires` and `ensures`
(the functions they call or name, the variants and the record literals in them), a `pub type`'s field
types and a `pub enum`'s payload types. A private record or enum of the module there is E607, "`pub
fn sample` mentions the private type `Sample` in its return type" (the place is "parameter `p`",
"return type", "`requires`", "`ensures`", "field `f`" or "variant `V`"), with the note "code that
imports `stats` must be able to name everything in the interface of `sample`" and the fix "make
`Sample` public: `pub type Sample`". Each private item is reported once per `pub fn`. E607 has no
edit.

## 13.5 No cycles

[mod.cycle]
The import graph must be acyclic. A cycle, including a module that imports itself, is E603, "these
modules import each other: report → stats → model → report", reported once, at the `import` line
that closes it, with a note for each other import of the ring ("report.drc line 1 imports stats") and
the fix "move what both need (here `Report`) into a new module, such as `model`, and import it from
both", which names the items that the module closing the cycle uses from the module it imports ("what
both need" when there are none). E603 has no edit. Functions within one module may still call each
other in any order, recursively and mutually.

## 13.6 Checking a program of modules

[mod.check]
The program is checked in three steps, and a step runs only if the ones before it found no error:
(1) loading: every module is read and parsed, and the imports are followed (P- and L-codes, E600,
E603, E604, E608, E609, E613, E614 and the E612 of `drics.toml`); (2) resolving: every qualified name
and privacy (E601, E602, E605, E606, E607, E615, E616 and W600); (3) the checker of one file, on the
merged program ([mod.show]), with W008 when it finds no error, and then the budgets
(E610, E611, W601, [mod.budget.rule]). So a module that does not parse is reported alone, and a resolution error hides
the type errors of every module; independent errors of one step are all reported, each with its own
file. `drics check` exits with 1 if any module has an error.

[mod.effects.contract]
A call `m.f(...)` is checked against `m.f`'s declared signature, as every call is
([types.fn.call], [effects.missing]): its parameter and return types, its `uses` and its contracts. Modules add no
effect rule; effect variables and type parameters cross module boundaries unchanged, so
`stats.count_by(rs, key)` with a pure `key` is pure, and with a `key` that uses `Io` it uses `Io`.
`--prove` uses `m.f`'s `requires` and `ensures` at a call ([fn.contract.prove]), which may mention
only public items ([mod.pub.leak]).

[mod.effects.fix]
E003 keeps its edit `add-uses` ([effects.missing]) inside one module. When the edit would change the
signature of a `pub` function of a module other than the entry, it is a **likely** edit: the
diagnostic gains the note "the edit changes a `pub` signature of module `lib`, so `drics fix` makes it
only with `--likely`", its JSON edit has `"applicability":"likely"` ([mod.fix]), and `drics fix`
applies it only with `--likely`. The edit belongs to the nearest function or test declared above it,
so since 0.9.4 an E003 in a test written after a `pub fn` is the test's, with a machine edit that adds
`uses` to the test (errata E53). When the module has a budget that does not allow the effect, the E003 becomes E610 instead
([mod.budget.calls]).

## 13.7 `drics.toml` and effect budgets

[mod.manifest]
`drics.toml` is read only as far as modules need it: `#` comments, `[table]` lines and `key = value`
lines, where a key is a bare word (letters, digits, `_`, `-`) or a quoted string and a value is a
string, a list of strings (which may span lines) or, under `[dependencies]`, an inline table on one
line (`{ key = value, ... }`). The
tables are `[package]`, with `name` (required, a module name), `version` (required, a semantic
version `1.2.3`, with an optional `-pre` or `+build` part) and `effects` (optional, a list of effect
labels); `[modules]`, whose keys are module patterns ([mod.budget.which]) and whose values are lists
of effect labels; and, since 0.9.25, `[dependencies]` and `[grants]` ([mod.dep], [mod.grant]).
Every problem of the first two tables is E612, with
the message "drics.toml: ..." and its place in the manifest: an unknown table or key (with "did you
mean", or a note listing what the prototype reads), a missing `[package]`, `name` or `version`, a bad
package name, version or module pattern, an unknown effect (with "did you mean"), a key given twice,
a key outside a table, a value of the wrong kind, text after a value, and a manifest that cannot be
read (until 0.9.25 also "dependencies are not supported yet (`stripe`)"). An E612 stops the program before it is resolved
([mod.check]). No tool edits `drics.toml`, except the edit of E281, which adds a grant of nothing
([mod.grant]), and since 0.9.25 `drics add` and `drics remove` ([mod.add], [mod.remove]), which
never widen a grant.

```toml
[package]
name = "shop"
version = "0.1.0"
effects = ["Io", "File"]     # the most any module of the package may use

[modules]
"pricing" = []               # pure
"catalog" = ["File"]
"report.*" = []              # every module under report/
"*" = []                     # every other module
```

[mod.budget.which]
The **budget** of module `m` is the list of the most specific `[modules]` entry that matches `m`'s
path: an exact path (`"catalog"`) matches only that module, a pattern `"a.*"` every module whose path
starts with `a.` (at any depth, but not `a` itself), and `"*"` every module. An exact path beats every
pattern, and a longer pattern beats a shorter one. If no entry matches, the budget is the package's
`effects`; with no `effects` either (or no `drics.toml`), the module has no budget, and nothing is
checked. The entry module has a budget like any other. Since 0.9.12, a standard module (`std.fs`)
has no budget from `drics.toml`: no entry matches it, not even `"*"`, because its effects are the
toolchain's (RFC 0011, 3.2: `std.fs` uses `File`, the others nothing). The program's module that
calls it answers to its own budget, so with `"*" = []` only a module allowed `File` can call
`fs.list`.

[mod.budget.ceiling]
When the package has `effects`, a `[modules]` entry that allows an effect not in it is E611, "the
budget of `main` allows `Net`, which the package's `effects` does not", at the entry, with the fix
"remove `Net` from the budget, or add it to `[package] effects`".

[mod.budget.rule]
Every effect label written in a module with a budget, outside its tests, must be in the budget:
the `uses` of every function, the labels in every function type in its parameter and return types,
in the types of its `let` statements, in record fields and enum payloads, and the `uses`, parameter
and return types of every function literal. Otherwise it is E610, at the label, "module `pricing` may
not use effects (drics.toml, line 8), but fn `quote` uses `File`" ("may only use `File` (drics.toml,
line 9)" for a non-empty budget, and "(the package's `effects`, drics.toml line 4)" for the package's
default); the thing named is "fn `f`", "the parameter `p` of fn `f`", "the return type of fn `f`",
"a function literal in fn `f`", "a `let` in fn `f`", "the field `run` of type `Hook`" or "the variant
`V` of enum `E`". For a function, the note gives the call path to the effect, "`File` is used by: quote
→ read_file (line 30)". The fix is "keep the `File` code out of `pricing`: do it in a module that may
use `File` (here `catalog` or `shop`) and pass the value in. Changing the budget is a change to
drics.toml, which the owner of the package reviews", and there is no edit: no tool widens a budget.
Effect variables (`uses e`) are allowed in every budget, since the effects they pass on are the
caller's. Budgets are a static check: they change nothing at run time, and `--allow` still limits the
whole program ([effects.sandbox]).

[mod.budget.calls]
A call that needs an effect the function does not declare is E003 ([effects.missing]). In a module
whose budget does not allow that effect, when the E003 has an edit, the diagnostic is E610 instead,
"module `pricing` may not use effects (drics.toml, line 7), but fn `size` calls `read_file`, which
uses effect `File`", with the fix of [mod.budget.rule] and no edit. So `drics fix`, which follows E003
up the chain of callers ([tool.fix.helps]), stops at a budget and never adds an effect past it.

[mod.budget.tests]
Tests are exempt from budgets, but since 0.9.1 only for the effects they declare: a test that declares
an effect, `test "save" uses File { ... }`, may use it whatever its module's budget, within the
package's `effects`: since 0.9.4, a declared effect that the package's `effects` does not have is E617,
"test "save" uses `File`, which the package's `effects` does not allow (drics.toml, line 4)", with the
fix "remove `File` from the test's `uses`, or add it to `[package] effects` in drics.toml" and no edit
(errata E52). A test that
uses an effect without declaring it is E003 ([test.uses]) when its module's budget allows the effect
or the module has none, and otherwise E610, "module `store` may not use effects (drics.toml, line 7),
but test "save" calls `write_file`, which uses effect `File`", with the fix "add `uses File` to the
test: tests may use effects their module may not, but must declare them" and the edit `add-uses`,
which `drics fix` applies, when the package's `effects` allow the effect. Otherwise (since 0.9.4) the
fix is "add `File` to `[package] effects` in drics.toml, then `uses File` to the test: a test may use
only effects the package allows. Changing drics.toml is a change the owner of the package reviews",
with no edit. (In 0.9.0 every test was exempt, declared or not.) A test is named here as
the checker names it, with its module ([mod.test]).

[mod.budget.stale]
A `[modules]` entry that matches no module under the root (the files of [mod.import.missing], and the
modules of the program) is warning W601, "drics.toml gives a budget to `pricing`, which matches no
module", at the entry, with the fix "remove the entry, or fix the module path".

## 13.8 The tools across modules

[mod.tools]
`drics check`, `run`, `test`, `capabilities`, `fix`, `replay` and `check --prove` take the entry file
and work on the whole program; their output and exit statuses are those of [tooling.md](tooling.md),
with each diagnostic in its own file ([mod.root]) and `FILE: ok` naming the entry. `drics fmt` works
on files one at a time and never resolves imports ([mod.fmt]). `--likely` is taken only by
`drics fix` ([mod.fix]); with another command it is a usage error ("`drics run` does not take
--likely").

[mod.test]
`drics test` runs the tests of every module of the program, in the order of [mod.order], each named
with its module path and `: `, except the tests of the entry: `test pricing: tax rounds half up ...
ok`. Since 0.9.4 diagnostics and `drics capabilities` name it the same way, `test pricing: tax
rounds half up: nothing` (errata E53); before, they quoted it, `test "pricing: tax rounds half up"`. `drics test lib.drc`
makes `lib` the entry, so it runs the tests of `lib` and of the modules it imports, and `lib`'s tests
are named without a module. A program of one file ([mod.single]) names its tests as before.

[mod.capabilities]
For a program of modules, `drics capabilities` prints, after the roots of [tool.capabilities], a table
with a header row `module`, `budget`, `declares`, `by` and one row per module in the
order of [mod.order]: the module path; the budget (`pure` for an empty one, or the effects, followed by
`(drics.toml:LINE)` or `(package default)`), or `none`; the effects its functions declare in `uses`,
sorted, or `pure`, followed by `(passes on e: count_by)` for functions that declare an effect
variable; and the functions whose `uses` declare one of those effects, a public one as `pub load`.
Tests are not counted. The columns are padded to their widest cell plus three spaces.

```
module    budget                         declares   by
pricing   pure   (drics.toml:8)          pure
catalog   File   (drics.toml:9)          File       pub load
shop      Io, File   (package default)   File, Io   main
```

With `--json`, the object of [tool.capabilities.json] gains, after `tests`, a key `modules`: a list
of `{"path","file","budget","budget_source","declares","functions"}`, where `budget` is the list of
effects or `null`, `budget_source` is `"drics.toml:LINE"`, `"package"` or `null`, `declares` is the
sorted list of declared effects (effect variables aside), and `functions` lists every function, in the
order written, as `{"name","pub","uses"}`.

[mod.fix]
`drics fix` on a program of modules fixes every module's file, never `drics.toml`: it works in rounds
as [tool.fix.rounds] says, checking the whole program again after each, and keeps a round only if it
helps the whole program ([tool.fix.helps]). A fix is taken only if all of its edits are in modules'
files. In the JSON of a program of more than one file (`drics.toml` counts), each element of `edits`
starts with the key `"file"`, the file as shown in diagnostics; and a likely edit ([mod.effects.fix])
ends with `"applicability":"likely"`, after `edits`. `drics fix` applies likely edits only with
`--likely`. `--dry-run` and `--check` print a unified diff per changed file, with the headers
`--- FILE` and `+++ FILE (fixed)`, and `ENTRY: N fix(es) would be applied` or `ENTRY: nothing to fix`;
otherwise it writes the changed files and reports as [tool.fix.write] does, naming the entry. The
edits of the module codes are `move-import` (E604), `remove-pub` (E614), `remove-import` (W600),
`rename-import` (E606), `module-name` (E615), `own-module-name` and `add-import` (E616), and
`add-uses` (E003, and E610 in a test).

[mod.fmt]
`drics fmt` puts a file's `import` lines first, one per line, sorted by module path, each with its
`as` and its trailing comment, followed by one blank line; comments above the first import stay above
it. It writes `pub` before the declaration with one space. It does not remove an unused or repeated
import (that is W600's and E605's business, which needs the checker).

[mod.trace]
In a program of modules, each event of a trace written by `--record` ends with a key `"module"`: the
module path of the innermost named function running when the built-in was called (the entry
module's path for a function of the entry; a function literal counts as code of the named function
that runs it). The trace format stays version 1; `drics replay` and `--fakes` read the key and ignore
it, so it does not take part in matching ([effects.journal.replay]). A program of one file never
writes it.

```json
{"drics_trace":1,"drics":"0.9.3","program":"examples/modules/shop.drc","events":[
  {"call":"read_file","effect":"File","args":["examples/modules/data/prices.txt"],"result":{"Ok":"apple,40\npear,55\n"},"module":"catalog"},
  {"call":"print","effect":"Io","args":["total: 130"],"result":null,"module":"shop"}
]}
```

[mod.contracts]
`drics test --props` tests the functions with contracts of every module, private ones included, and
`drics check --prove` proves the obligations of every module; both name a function of a module other
than the entry by its module path (``props pricing.line_total ... ok (703 cases, 200 met `requires`)``, `prove
pricing.line_total ensures ...`), and `--only` takes that name (`--only pricing.line_total`; the bare
`line_total` is "no function of that name"). A typed hole ([expr.hole]) lists the public functions of
the file's imports, written with the import's name (`st.permille: Fn(Int) -> Int`), and may suggest
calls of them; it never lists another module's private functions.

## 13.9 Dependencies (0.9.25)

[mod.dep]
*Approved December 24, 2026 (docs/APPROVALS.md); RFC 0012 A.1, first stage.* A package may use other
packages on the same disk: `[dependencies]` gives each a key and a `path`, relative to the
manifest's directory, `text_utils = { path = "../text_utils" }`. The directory must hold a
`drics.toml` whose `name` is the key. `import text_utils` loads the package's `lib.drc`, and
`import text_utils.words` its `words.drc`; inside the package, its own modules import each other by
their paths in it (`import words` in `lib.drc`), and its own `[dependencies]` give it packages in
turn. In the program, the package's modules are `text_utils` and `text_utils.words`, and their
files are shown relative to the program's root (`../text_utils/lib.drc`). One package (one
directory) is one package however often it is imported; a package imported under two keys is
E286, "the package at `../text_utils` is imported under two names, `text_utils` and `tu`", and two
directories imported under one key is E612. A key that is also a module or directory of the
program is E613, "`text_utils` is both a dependency and a local module". A missing package is
E600 at the `import`, "cannot find the package `text_utils`: there is no directory `../text_utils`"
(or "... has no drics.toml, so it is not a package"), with the note "drics.toml, line 7, gives
`text_utils = { path = "../text_utils" }`"; a package without `lib.drc` is E600 "cannot find module
`text_utils`: the package `text_utils` has no `lib.drc`, which `import text_utils` loads"; and a
package whose `name` is not its key is E282 "the package at `../text_utils` is named `textutils`,
not `text_utils`". Tested by `a_path_dependency_is_imported_by_its_key_with_its_own_modules`,
`a_missing_package_a_misnamed_one_and_a_key_that_is_a_local_module` and
`e286_one_package_under_two_names` (tests/packages.rs).

[mod.dep.source]
*Approved December 24, 2026.* A dependency has exactly one source. This release reads `path`; a
version string (`"1.4.2"`, the registry) and an inline table with `git`, `version`, `registry` or
`package` are E612 "drics.toml: registry dependencies are not supported yet (`text_utils`)" (until
the fifth step also "git dependencies"; since then `git` with `rev` is read, [mod.git]), with the
fix "use a local copy". E282 is a malformed source: a version that
is not a full semantic version, such as `"^1.2"` ("malformed version `^1.2` for `text_utils`",
with the note that a version is a minimum and there are no `^`, `~`, `*` or ranges), no source or
more than one, a key other than those six (`effects` in a dependency, RFC 0003's old form, gets
the fix "remove `effects` here, and write the grant as `"stripe" = [...]` under `[grants]`"), a
list, or an empty `path`. Tested by `e282_a_malformed_source_and_e612_for_sources_not_read_yet`
(tests/packages.rs).

[mod.grant]
*Approved December 24, 2026.* `[grants]` says what each dependency may do, as a list of effect
labels: `"text_utils" = []` grants nothing, `"store" = ["File"]` grants `File`. Every dependency
has an entry: one without is E281, "dependency `text_utils` has no entry in `[grants]`", at the
dependency, with the edit `add-grant`, which adds `"text_utils" = []` right after the `[grants]`
line (or a `[grants]` table at the end of the file). It grants nothing, so a tool may add it. An
entry that names no dependency is E274, "the grant `"text_util"` names no dependency", with a
"did you mean"; so is an unknown effect ("names an unknown effect `Files`", "did you mean `File`?")
and a value that is not a list. A narrowed grant, `"Net:api.example.com:443"`, is E274 "... is
narrowed, which is not supported yet": this release checks a dependency by effect label, and
narrowing to hosts, paths or names needs the run-time narrowing of capabilities, which is not
built yet. When the package has `effects`, a grant of an effect not in them is E270, "the grant of
`text_utils` allows `Net`, which the package's `effects` does not (drics.toml, line 4)", with the
note "the package itself may not use `Net`, so it cannot pass it on". Tested by
`e281_every_dependency_needs_a_grant_and_the_edit_adds_a_pure_one`,
`e274_a_grant_that_names_no_dependency_or_an_unknown_or_narrowed_effect` and
`e270_a_grant_may_not_be_wider_than_the_packages_own_effects` (tests/packages.rs).

[mod.grant.check]
*Approved December 24, 2026.* Every effect label written in a dependency's modules (the labels of
[mod.budget.rule], tests aside; effect variables are allowed) must be in its **effective grant**:
what its parent's manifest grants it, and, for a dependency of a dependency, only what the parent
was granted itself, so a package can pass on authority but never create it. Otherwise it is E270
at the label: "dependency `text_utils` uses `Io` in fn `log` (module `text_utils`), but drics.toml
grants it nothing" ("grants it only `Io`"; "but `mid`'s drics.toml grants it ..." for a dependency
of `mid`), with the notes "the grant is on line 10 of drics.toml" and the call path, "`Io` is used
by: log → print (line 12)", and the fix "choose another package, or, after reviewing it, add `Io`
to `"text_utils"` in [grants] yourself: no tool widens a grant". There is no edit. A dependency's
modules have no budget from the program's `[modules]`. This is a static check: at run time
`--allow` still limits the whole program ([effects.sandbox]). Not yet in this release: a
dependency's own `effects` and `[modules]`, and registry sources (RFC 0012, C.1); `git` sources,
the cache and `--offline` came in the fifth step ([mod.git]). Tested by
`e270_a_dependency_granted_nothing_cannot_use_an_effect`, `a_granted_effect_is_allowed_and_runs`
and `a_package_passes_on_only_what_it_was_granted` (tests/packages.rs).

[mod.lock]
*Approved December 24, 2026; RFC 0012 A.5.* A program with dependencies has a `drics.lock` beside
its `drics.toml`, generated, sorted and stable, to be committed. It holds `lock = 1`, the
toolchain that wrote it (`drics = "0.9.25"`), and one table per package the program imports, under
`"name@version"`: `source` (`"path+../text_utils"`, relative to the program's root), `hash` (the
SHA-256 of the package's archive, [mod.lock.archive], as `"sha256:"` and 64 hex digits), `uses`
(the effect labels its modules write, as [mod.grant.check] reads them; effect variables are not
the package's) and `deps` (the packages its own `[dependencies]` give it). `drics check`, `run`,
`test`, `capabilities` and `build` write the lock when it is missing or would change and the
program has no errors, and say so on standard error: "drics.lock: written", or "drics.lock: updated
(text_utils@0.1.0: new hash)", naming each change (`added`, `removed`, `new hash`, `uses`, `deps`,
`source`, the toolchain). Loading a program never writes it, so `drics lsp` and `drics mcp`
never do. A lock that cannot be read is written again, "the old lock could not be read (...)".
Tested by `the_lock_records_each_package_with_its_hash_uses_and_deps` and
`e276_locked_fails_when_the_lock_is_missing_or_would_change` (tests/lock.rs).

[mod.lock.archive]
*Approved December 24, 2026; RFC 0012 A.7.* A package's archive, `.drcpkg`, is the header
`drcpkg 1` and a newline, then its files in byte order of their paths, each as the path's length
(4 bytes, big-endian), the path, the content's length (8 bytes, big-endian) and the content: no
compression, timestamps, owners, modes or links. Only `drics.toml`, `.drc` files, `README.md`,
`LICENSE*`, `NOTICE` and files under `data/` are packed; hidden files and directories, `target/`
and `vendor/` are not looked at, and other files are left out. Paths are relative and
`/`-separated, with no empty, `.` or `..` segment, no `\`, no NUL, and no two that differ only
by case; the files are at most 10 MB in all, and `drics.toml` is one of them. Text files (all but
`data/`) are packed with `\n` line ends, so a checkout with `\r\n` has the same hash. A package
that breaks a rule (a symbolic link to a `.drc` file, too large, two names differing by case) is
E289, "cannot pack the package `text_utils` at `../text_utils`: its files are 10000001 bytes,
over the limit of 10000000", at its dependency line, and no lock is written. Reading an archive
checks the same rules, and anything else is not an archive. Tested by
`the_archive_is_deterministic_and_unpacks_to_its_files` and `e289_a_package_that_cannot_be_packed`
(tests/lock.rs).

[mod.lock.e271]
*Approved December 24, 2026; RFC 0012 A.5 [pkg.e271].* When a package's code now writes an effect
that its entry in the lock does not record, and its grant allows the effect, the program is E271
at the label, "`text_utils` 0.1.0 uses `Io`, which it did not when drics.lock was written" (or
"`text_utils` 0.2.0 uses `Io`, which 0.1.0 did not" at a new version), with the notes "new: fn
`log` (../text_utils/lib.drc:5), used by: log → print (line 6)", "drics.lock records that
text_utils@0.1.0 used nothing" and "this is how most supply-chain attacks start: new code that
gains an effect", and the fix "keep the code drics.lock was written for, or review the change and
run `drics update <file.drc> text_utils`, which records it". There is no edit, and the lock is
not written. An effect outside the grant is E270 instead ([mod.grant.check]), which no command
takes. `drics update FILE [NAME...]` checks the program, takes the E271 of the packages named (of
every package, with no name), prints "text_utils now uses `Io`: recorded in drics.lock" and
writes the lock; a name the program does not import is refused, "the program imports no
dependency `text_util`". It never changes `drics.toml`. Tested by
`e271_new_code_that_gains_an_effect_stops_until_drics_update` and
`e270_not_e271_when_the_new_effect_is_outside_the_grant_and_a_new_version_is_named` (tests/lock.rs).

[mod.lock.locked]
*Approved December 24, 2026; RFC 0012 A.5 [pkg.lock.locked].* With `--locked`, which `check`,
`run`, `test`, `capabilities` and `build` take, a lock that is missing or would change is E276,
"`--locked`: drics.lock is missing" or "`--locked`: drics.lock would change (text_utils@0.1.0: new
hash)", with the fix "run the command without `--locked`, review drics.lock and commit it", and
nothing is written or run. This is the form for CI. Tested by
`e276_locked_fails_when_the_lock_is_missing_or_would_change` (tests/lock.rs).

[mod.grant.unused]
*Approved December 24, 2026; RFC 0012 A.5 (W279, on by default as the RFC recommends).* A grant
that allows an effect which neither the package nor any package under it writes is warning W279,
"the grant of `text_utils` allows `File`, which it does not use", at the grant, with the note that
a grant of exactly what is used makes every new effect a grant change, and the fix "narrow the
grant to `"text_utils" = ["Io"]`". Tested by `w279_a_grant_wider_than_what_is_used`
(tests/lock.rs).

[mod.caps.deps]
*Approved December 24, 2026; RFC 0012 A.6.* `drics capabilities FILE --deps` prints, for each
package the program imports, in the order it was first imported: its name, version and source
(and "through `mid`" for a dependency of a dependency), what it is granted and where ("granted:
Io (drics.toml, line 9)", or "nothing"), what its code uses ("uses: nothing (pure)" for a pure
package), and one line for each function that declares an effect, "Io pub fn log
(../text_utils/lib.drc:5)", by effect. With `--json` it prints `{"dependencies": [...]}`, each with
`name`, `version`, `source`, `via` (or `null`), `grant`, `uses` and `functions` (`effect`,
`function`, `pub`, `file`, `line`). A program with no dependencies prints "FILE has no
dependencies". It writes nothing but the lock ([mod.lock]). Tested by
`capabilities_deps_shows_each_dependency_its_grant_and_the_functions_that_use_effects`
(tests/lock.rs).

[mod.vendor]
*Approved December 24, 2026; RFC 0012 A.7 [pkg.vendor].* `drics vendor FILE` reads every
dependency from its `path` (never from `vendor/`), writes drics.lock if it changed, and copies each
package's archive files ([mod.lock.archive]) to `vendor/<name>@<version>/`, with
`vendor/drics-vendor.lock`: `vendor = 1` and one `"name@version" = "sha256:..."` line per package,
the hashes of drics.lock. It replaces a `vendor/` it wrote before, and refuses one without
`drics-vendor.lock`, "vendor/ exists and has no drics-vendor.lock, so drics vendor did not write
it: move it away first", which it leaves alone. While `vendor/drics-vendor.lock` exists, every
command reads dependencies only from `vendor/`, so the program builds when the sources are gone;
files are shown as `vendor/text_utils@0.1.0/lib.drc`, and the lock's `source` stays the `path`.
Each copy is checked against its hash whenever it is read: a changed copy is E275 at the import,
"`text_utils@0.1.0`: vendor/text_utils@0.1.0 does not match its hash in vendor/drics-vendor.lock",
and a dependency it does not list is E280, "`text_utils` is not in vendor/, which builds read
dependencies from", with the fix "run `drics vendor` to copy it in, or remove vendor/ to read it
from its `path`". An unreadable `vendor/drics-vendor.lock` is E275. `drics fmt` and the search for
a program's modules skip a directory that holds `drics-vendor.lock`. Tested by
`vendor_copies_the_packages_and_builds_then_read_only_from_vendor` and
`e275_a_changed_vendor_copy_and_e280_a_package_vendor_does_not_have` (tests/lock.rs).

[mod.vendor.check]
*Approved December 24, 2026.* `drics vendor FILE --check`, for CI, reads the program as builds
do and prints "vendor/ matches drics.lock" when every copy matches its hash, drics.lock would not
change, and `vendor/drics-vendor.lock` lists exactly the packages and hashes of drics.lock;
otherwise it is E275, "vendor/ does not match drics.lock: text_utils@0.1.0 is missing or
different; text_utils@9.9.9 is not in drics.lock", and it exits 1. Tested by
`e275_a_changed_vendor_copy_and_e280_a_package_vendor_does_not_have` (tests/lock.rs).

[mod.git]
*Approved December 25, 2026; RFC 0012 A.1 [pkg.dep.source], A.7.* A dependency may come from
git: `csv = { git = "https://example.org/csv.git", rev = "<40 hex digits>" }`, the package at the
repository's top. The URL starts with `https://`, `ssh://` or `file://` and has no spaces, quotes,
backslashes or control characters, else E282 "drics.toml: the git URL `U` of the dependency `csv`
is refused: WHY" (so no URL is read by `git` as an option or as a transport that runs commands,
`ext::`). `rev` is a full commit, 40 lowercase hex digits; a short commit, a tag or branch name in
`rev`, a `tag` or `branch` key, or no `rev` is **E284**, "drics.toml: the git dependency `csv` must
name a full 40-digit commit in `rev`: WHY" (`rev = "3f9c1e0"` is not a full commit: tags and
branches can be moved, and a short commit can match more than one / a `tag` can be moved / it has
no `rev`), with the fix "find the commit with `git ls-remote URL`". `rev`, `tag` or `branch`
without `git` is E282. A grant of a dependency written with an error is not also E274. A package
from git may have only git dependencies: a `path` in its drics.toml is E282 "`csv` comes from git,
so its dependency `leaf` must come from git too, not from a `path`". Its files are shown as
`csv@3e49fbe/lib.drc`, and its lock entry has `source = "git+URL#COMMIT"`. Everything else is as
for a path source: grants and E270, the lock, E271 when a new commit uses an effect the lock says
it did not (`drics update` records it), `vendor/`, `add` and `remove`. Tested by
`e284_a_git_source_names_a_full_commit`,
`a_git_package_that_gains_net_in_a_new_commit_fails_with_e270_then_e271` and
`a_git_package_can_depend_only_on_git_packages` (tests/git.rs).

[mod.git.cache]
*Approved December 25, 2026; RFC 0012 A.7 [pkg.cache], [pkg.fetch].* The cache is `DRICS_HOME`,
else `.drics` in the home directory (`HOME`, else `USERPROFILE`). A commit not in the cache is
fetched with the system's `git`, run with fixed arguments, no terminal prompt
(`GIT_TERMINAL_PROMPT=0`), only the transports `https`, `ssh` and `file` (`GIT_ALLOW_PROTOCOL`),
and none of the variables that point git at another repository (`GIT_DIR` and the like): it fetches
that one commit (or, from a server that refuses an unadvertised commit, its branches and tags) into
a new bare repository under `tmp/`, lists the commit's tree and reads each kept file with
`git cat-file`, so nothing is checked out and no hook, filter, link or submodule is followed. The
files are kept by the rules of [mod.lock.archive], as a checkout of the commit would be packed (a
symbolic link where a package file would be is refused; a submodule is left out), so a commit and
its checkout have one hash. The archive is written to `archive/sha256/<hex>`, the files to
`src/git/<commit>/`, moved into place only when complete; the work directories are removed. A
failure is E600, "cannot fetch the package `csv` from URL at 0123456: WHY" (git's last line, or
"the repository has no commit C", or "commit C is not a package: WHY"). The cached copy is packed
and checked against drics.lock every time the program is read: a commit's files cannot change, so
a different hash is **E275**, "`csv@0.2.0`: the copy of URL at 3e49fbe in the cache does not match
its hash in drics.lock", with the note naming the directory and the fix "delete that directory and
run the command again to fetch it; if it repeats, report it". Tested by
`a_git_source_is_fetched_into_the_cache_locked_and_then_read_offline`,
`e275_a_changed_copy_in_the_cache_is_refused_until_it_is_fetched_again` and
`a_commit_packs_by_the_rules_of_a_checkout` (tests/git.rs).

[mod.offline]
*Approved December 25, 2026; RFC 0012 A.7 [pkg.offline].* Only `check`, `run`, `test`,
`capabilities`, `build`, `vendor`, `update`, `add` and `fetch` fetch, and none of them with
`--offline`; `drics lsp`, `drics mcp`, every other command and the library never do. A git
dependency not in the cache is then **E280** at the import, "`csv` (URL at 3e49fbe) is not in the
cache, and this command does not use the network", with the fix "run `drics fetch FILE` with the
network, or `drics vendor`", and nothing is written. `drics fetch FILE` reads the program from its
sources and puts every git dependency it needs in the cache, printing "1 git package(s) in the
cache, 0 from a path"; it writes nothing else, not even drics.lock. Tested by
`a_git_source_is_fetched_into_the_cache_locked_and_then_read_offline` and
`drics_fetch_fills_the_cache_and_a_missing_commit_is_e600` (tests/git.rs).

[mod.add]
*Approved December 25, 2026; RFC 0012 A.6.* `drics add FILE --path DIR` adds the package in DIR
to the program's `drics.toml`, written with its path from the program's root. It refuses, and
changes nothing, when the program has no `drics.toml`, DIR is not a package (no directory, no
`drics.toml`, no `name` or `version`, no `lib.drc`), the package does not check from its
`lib.drc` ("the package `bare` does not check, so drics add did not add it:", with its
diagnostics), or its name is already a dependency. It reads every `.drc` file of the package and
of the packages under it, imported or not, and prints what they use, "logger 0.3.0  (path
../logger)" and "effects:  Io     ← pub fn log (out.drc:1)" ("effects:  none (pure)" for a pure
package). A pure package is added: the line `text_utils = { path = "../text_utils" }` right after
the `[dependencies]` header and `"text_utils" = []` right after the `[grants]` header (each table
at the end of the file if it is missing), then the program is checked from its sources; if it
does not check (a local module of the same name, E613), `drics.toml` is put back as it was. A
package that needs effects is never added, since no tool widens a grant: the command prints
"logger needs effects, so drics add did not add it: no tool widens a grant", the two lines a
person would add after reviewing it, `[grants] "logger" = ["Io"]` among them, and exits 1. With
`--json` it prints `name`, `version`, `source`, `effects`, `functions`, `added` and `needs_grant`.
A name instead of `--path` is "registry dependencies are not supported yet (`stripe`)". Tested by
`add_a_pure_package_writes_its_dependency_and_a_grant_of_nothing`, `add_goes_under_existing_tables`,
`add_never_adds_a_package_that_needs_effects_and_prints_the_lines_a_person_adds`,
`add_counts_what_the_packages_own_dependencies_use`, `add_refuses_what_is_not_a_checked_package` and
`add_puts_drics_toml_back_when_the_program_would_not_check` (tests/add.rs). Since the fifth step,
`drics add FILE --git URL --rev COMMIT` does the same for a git commit ([mod.git]): `--rev` must be
a full 40-digit commit, else "drics add --git needs `--rev` with a full 40-digit commit (E284: tags
and branches can be moved)" before anything is fetched; the commit is fetched into the cache, shown
as "csv 0.2.0  (git URL at 3e49fbe)", and written as `csv = { git = "URL", rev = "COMMIT" }`.
`--path` and `--git` together is a usage error (exit 2). Tested by
`drics_add_git_adds_a_pure_package_at_a_full_commit` (tests/git.rs).

[mod.remove]
*Approved December 25, 2026; RFC 0012 A.6.* `drics remove FILE NAME` takes the dependency's line
and its grant's line out of `drics.toml`, checks the program from its sources and writes the lock
("drics.lock: updated (text_utils@0.1.0: removed)"). While the program still imports it, it is
refused and `drics.toml` is put back: "the program still imports `text_utils`: remove those imports
first", with the diagnostics. A name that is not a dependency is refused with a "did you mean".
With `vendor/`, both commands say to run `drics vendor` again. Tested by
`remove_takes_out_the_dependency_and_its_grant_unless_it_is_still_imported` (tests/add.rs).

[mod.semver]
*Approved December 25, 2026; RFC 0012 A.4, stage 0.9.(N+5).* `drics semver OLD NEW` compares
the API of two versions of one package, each named by its entry file (its `lib.drc`), and says
which version the changes need. The API is every `pub` function, type and enum of the package's
own modules, those its `lib.drc` does not import included (users can import `geo.shape`
directly); dependencies and the standard library are not part of it. Both versions must check
(else exit 2, "OLD does not check, so its API cannot be compared"), and both must be the same
package (else exit 2, "drics semver compares two versions of one package, but these are `geo` and
`plane`"). Each change is printed on a line, the largest first: **major** for an item removed,
made private or renamed, a parameter, return, field or variant type changed, a parameter added or
removed, type parameters added or removed, a bound added, **an effect added to `uses`**, a
`requires` added or an `ensures` dropped, and a field or variant added to or removed from a `pub`
type (callers build records and match enums); **minor** for a new `pub` item, an effect dropped, a
bound dropped, a `requires` dropped or an `ensures` added; **patch** when only other text changed
(bodies, private items, comments, tests); and "no change" when no module's text changed.
Contracts are compared as written, on one line, so a clause rewritten counts as one dropped and
one added; type parameters are compared by position, so renaming `T` to `U` is a patch. The last
line is "a major change: it needs 0.4.0 or later, and drics.toml says 0.3.2". For `0.y.z` the
minor counts as the major, as for dependencies: from 0.3.1 a major change needs 0.4.0 and a minor
one 0.3.2. If NEW's version is too small, it is **E288** at NEW's `version` line, "version 0.3.2
is too small: geo: fn gone is removed, or no longer `pub` is a major change, which needs 0.4.0 or
later (for 0.y.z, the minor counts as the major)", with the fix `version = "0.4.0"`, and exit 1;
`drics publish` will refuse a version with the same check. `--json` prints `package`, `old`,
`new`, `needs`, `at_least`, `ok`, `changes` (`bump`, `module`, `item`, `change`) and
`diagnostics`. Tested by `the_semver_checker_agrees_with_fifty_hand_labelled_pairs` (the stage's
exit check: 50 pairs labelled by hand) and
`drics_semver_lists_every_change_and_e288_refuses_a_version_too_small` (tests/semver.rs).

[mod.caps.diff]
*Approved December 25, 2026; RFC 0012 A.8, stage 0.9.(N+5).* `drics capabilities FILE --diff
REV` (or `--diff=REV`) checks the program, reads it again as it was at the git commit REV, and
prints every effect that was added since, under one of these labels: `[package] effects`, each
`[modules] "PATTERN"` budget, grant of `K` (the effective grant of each dependency, "(through
`P`)" for one a dependency names), `K` uses (what the dependency's code uses), and `fn M.NAME`
and `test "NAME" in M` (each function's and test's `uses`) for the program's own modules. A line
is "  grew    grant of `util`: + `Io`", with "  (new)" when the label is new, then "  shrank
`util` uses: - `Io`" for each effect taken away; the last line is "nothing grew" or "N grew: a
person who reviews drics.toml approves this before it is merged". The exit status is 1 if anything
grew, else 0, so CI can run it on each change. Effect variables (`uses e`) are left out. If FILE
did not exist at REV, everything it may do is new ("FILE did not exist at REV: everything it may
do is new"). The old version is read with the system's `git` from the repository FILE is in: the
commit's `.drc`, `drics.toml` and `drics.lock` files are copied into a new directory under the
system's temporary directory and removed afterwards; nothing in the working tree changes. A REV
that is not a commit is exit 2, "`REV` is not a commit of the repository at DIR", and so is
`--diff` with no commit ("--diff needs a commit, such as `--diff origin/main`") or with `--deps`.
`--json` prints `since`, `commit`, `existed`, `grew` and `shrank` (each `what`, `effects`, `new`).
Tested by `capabilities_diff_lists_every_grant_budget_and_uses_that_grew_since_a_commit`
(tests/capdiff.rs).

[mod.audit]
*Built December 25, 2026 (the plan approved: the file's format and the codes); RFC 0012 A.6,
stage 0.9.(N+5).* `drics audit FILE` checks the program and, for each locked dependency (drics.lock
as it is, or, when it is missing, the lock the program would write, which it says), looks it up in
the advisory file: `drics-advisories.toml` beside `drics.toml`, or the file given with
`--advisories FILE`. The file is in the TOML subset of `drics.lock`: `advisories = 1`, then one
`["ID"]` table per advisory with `package`, `versions` (exact versions) or `commits` (git commits)
or both, `status` (`"yanked"`, `"blocked"` or `"vulnerable"`), `reason` and an optional `fixed`; a
`#` comment may end a line. A malformed file is exit 2 with its line, as in "other.toml: line 6:
status `gone`: it is \"yanked\", \"blocked\" or \"vulnerable\"", and so are a missing `advisories =
1`, `package` or `status`, and an advisory that names no versions and no commits. A locked package
that an advisory names is **W277** "drics.lock uses yanked `util@0.1.0` (DRICS-2026-0001): published
by mistake", **E278** "`fmtx@1.2.0` is blocked (DRICS-2026-0003): an older release", with the note
"a blocked version is malware or leaks a secret: do not build or run it", or **W278** "`fmtx@1.2.0`
has a known vulnerability `DRICS-2026-0002`: slow on long input"; a git package is shown with its
commit, `csv@0.2.0 (3e49fbe)`. Each points at its advisory in the file. The report then lists every
dependency's grant ("pure (granted nothing)", or the effects, with "<- Unsafe" for `Unsafe`) and the
grants wider than used (W279's messages). It writes nothing. The exit status is 1 if there is an
error (E278, or the program does not check), else 0: warnings do not fail it. `--json` prints
`advisory_file`, `packages`, `advisories`, `grants` (`package`, `version`, `grant`, `uses`),
`wider_than_used` and `ok`. A blocked version is reported by `drics audit` only; refusing it in
every build comes with the registry (stage 0.9.(N+6)). Tested by
`audit_reports_advisories_for_locked_versions_granted_effects_and_wide_grants` and
`an_advisory_can_name_a_git_commit` (tests/audit.rs).

[mod.grant.cmd]
*Proposed for Hardik's approval; RFC 0012 A.6, stage 0.9.(N+5).* `drics grant FILE NAME EFFECT...`
is the only command that widens a grant, and it is for people. Before anything else it looks at
standard input: when it is not a terminal (an agent, a script, CI) the command exits 2 with "drics
grant is for people: it asks for the answer at a terminal, and standard input is not one, so
drics.toml is unchanged", and the line a person would run; no flag or variable skips this. At a
terminal it shows the grant now and after ("  now:    \"util\" = []", "  after:  \"util\" =
[\"Io\"]"), each new effect with its meaning and the functions of the dependency that use it ("used
by pub fn say (../util/lib.drc:1)", or that none does yet), a warning for `Unsafe`, and asks
"Type `util` to widen the grant, anything else to stop". Any other answer is "not confirmed:
drics.toml is unchanged", exit 1. The name typed rewrites the grant's line of `[grants]` (or adds
one), keeping the line ending; a grant written over several lines is refused. The program is then
checked from its sources and drics.lock written; if it does not check, `drics.toml` is put back.
`NAME` must be a dependency of the program's own drics.toml, and each `EFFECT` an effect. The
terminal check stops tools that do not hold a terminal; it cannot stop one that makes a
pseudo-terminal, as the test below does. That is why `capabilities --diff` in CI ([mod.caps.diff])
is the guard that every widening is reviewed. Tested by
`drics_grant_refuses_when_standard_input_is_not_a_terminal`,
`widen_rewrites_the_grant_line_or_adds_one` and
`at_a_terminal_drics_grant_shows_the_uses_and_needs_the_name_typed` (tests/grant.rs, the last on
Linux only, with util-linux `script`).
