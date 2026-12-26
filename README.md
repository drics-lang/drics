<div align="center">

<img src="docs/assets/drics-wordmark.svg" alt="Drics" width="320">

**A programming language for people and AI agents:<br>code that says what it does, checked before it runs.**

[![CI](https://github.com/drics-lang/drics/actions/workflows/ci.yml/badge.svg)](https://github.com/drics-lang/drics/actions/workflows/ci.yml)
[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue.svg)](LICENSE)
![Status: prototype 0.9.25](https://img.shields.io/badge/status-prototype%200.9.25-orange.svg)

[Website](https://drics.neodrics.com) · [Quick start](#quick-start) · [Language guide](docs/guide/language.md) · [Reference](docs/reference/index.md) · [Benchmarks](docs/BENCHMARKS.md) · [For AI models](docs/guide/drics-for-models.md)

</div>

---

Drics is a statically typed language by **Neodrics Technologies**. Every function declares the
effects it may have, such as printing, files or the network, and the checker enforces them: a
function without `uses` is pure, and a dependency can do only what your `drics.toml` grants it.
Every error comes with a fix, as JSON, that `drics fix` or an AI agent can apply.

```drics
type Item { sku: Str, price: Int, qty: Int }

fn total(items: List<Item>) -> Int
    requires items.all(fn(i: Item) -> Bool { i.qty > 0 })
    ensures result >= 0
{
    items.map(fn(i: Item) -> Int { i.price * i.qty }).sum()
}

fn main() uses Io {
    print(total([Item { sku: "a1", price: 250, qty: 2 }]))
}

test "a basket of one" {
    expect total([Item { sku: "b", price: 3, qty: 4 }]) == 12
}
```

`total` is pure: the checker refuses it if it prints, reads a file or calls the network. `main`
says `uses Io`, so it may print and nothing else.

> **Status: prototype.** Drics 0.9.25 is for evaluation, not production: there are no releases
> yet, and the language may change before 1.0. Drics 1.0 will cover every field: backend, web
> frontend, mobile and desktop, AI/ML, IoT and robotics ([PLAN.md](docs/PLAN.md), "The 1.0 scope").
> Until then releases are small 0.9.x steps, with no beta. Progress is tracked in
> [docs/gates/G3.md](docs/gates/G3.md).

## Why Drics

- **Effects in every signature.** `fn fetch(url: Str) -> Str uses Net`. Leaving an effect out is a
  compile error, and `drics run --allow Io` turns the declared effects into a sandbox.
- **Dependencies that cannot surprise you.** `[grants] "json" = []` keeps a dependency pure; if an
  update makes it use `Net`, the build stops until a person approves (E270, E271).
- **Built for AI agents.** Machine-applicable fixes (`drics check --json`, `drics fix`), an MCP
  server (`drics mcp`), a language server (`drics lsp`) and a compact guide for models.
- **Correct by construction.** No null, no exceptions (`Option`, `Result`, `?`), exhaustive
  `match`, value semantics, and contracts (`requires`, `ensures`) that are tested on generated
  inputs or proved with z3.
- **Fast native code.** `drics build` compiles through C, at about Go's speed.

## Measured, not claimed

From [docs/BENCHMARKS.md](docs/BENCHMARKS.md), with raw data and the commands to reproduce it
(Intel i7-1355U):

| | Result |
|---|---|
| Native speed, geomean of 10 programs | **1.03× Go**, 1.77× Rust, about **14× faster than CPython** |
| VM speed (`drics run`) | about CPython's (1.06×) |
| AI models (haiku, sonnet, opus), all 200 DricsBench tasks | **3rd of 5**: 598/600 after one fix round (Python and Go 599, TypeScript 597, Rust 584); first try 99.3% of Go's (Run 13) |
| AI token cost | 1.32× Python (1.22× on opus; Run 13): **not lower yet**. Models think 2.2–2.9× as long before writing it, the next target |

## Quick start

You need a Rust toolchain (1.97 or later) and, for `drics build`, a C compiler. Linux x86-64 is the
tier-1 platform; Windows builds in CI.

```sh
git clone https://github.com/drics-lang/drics.git && cd drics
cargo build --release
./target/release/drics run   examples/hello.drc
./target/release/drics test  examples/shop.drc
./target/release/drics check examples/mistakes.drc   # see the error messages and their fixes
./target/release/drics build examples/hello.drc -o hello && ./hello
```

<details>
<summary>More commands</summary>

```sh
cargo build --release
./target/release/drics run   examples/hello.drc
./target/release/drics run   examples/shop.drc
./target/release/drics test  examples/shop.drc
./target/release/drics test  examples/features.drc       # enums, closures, maps, effect variables
./target/release/drics check examples/mistakes.drc          # see the error messages
./target/release/drics check examples/mistakes.drc --json   # the same, for tools and AI
./target/release/drics fix   examples/mistakes.drc --dry-run  # the fixes Drics can make for you
./target/release/drics capabilities examples/shop.drc       # the effects `main` and each test need
./target/release/drics run   examples/hello.drc --allow Io  # run with only the effects you grant
./target/release/drics run   examples/hello.drc --record t.json  # record every effect to a trace
./target/release/drics replay examples/hello.drc t.json --check  # run it again from the trace
./target/release/drics test  examples/shop.drc --props      # generate inputs and check the contracts
./target/release/drics test  examples/shop.drc --coverage   # which statements the tests ran
./target/release/drics test  std --doc                      # the examples in the std doc comments
./target/release/drics doc   std -o target/api              # API documentation as HTML (docs/api/)
./target/release/drics fmt   examples programs              # format files the one canonical way
./target/release/drics fmt   --check examples programs      # list files that are not formatted (for CI)
./target/release/drics run   examples/modules/shop.drc      # a program of three modules
./target/release/drics capabilities examples/modules/shop.drc  # each module's effects and budget
./target/release/drics build bench/perf/progs/fib.drc -o fib  # early stage: a native binary, through C
cargo test                                                  # the prototype's own tests
```

</details>

## Documentation

| | |
|---|---|
| [drics.neodrics.com](https://drics.neodrics.com) | The website: all of the documentation below, rendered as one site |
| [Language guide](docs/guide/language.md) | The whole language and every tool, in one page |
| [Reference](docs/reference/index.md) | The precise, numbered rules, each with its tests |
| [Book](docs/book/) | A longer introduction, chapter by chapter |
| [Standard library](docs/api/) | Every `std` module |
| [Drics for AI models](docs/guide/drics-for-models.md), [`llms.txt`](llms.txt) | What AI models read |
| [Benchmarks](docs/BENCHMARKS.md) | Speed, memory and AI results |
| [Design plan](docs/PLAN.md), [RFCs](rfcs/) | Why the language is the way it is |
| [Version history](CHANGELOG.md) | What changed in each version |
| [Making Drics first](docs/RANK-1.md) | The scorecard (how Drics ranks, measured) and the SMART plan to improve it |
| [Tasks to 1.0](docs/TASKS.md) | Every task to 1.0, with status and description: pick the next one here |

## Project status

| Area | State |
|---|---|
| Checker, VM, interpreter | Working; 743 tests in CI on Linux and Windows |
| Native compiler (`drics build`) | Working; checked against the VM by differential fuzzing |
| Standard library | 16 modules: text, JSON, CSV, regex, time, files, HTTP client and server, TCP, processes and more |
| Packages | Path and git dependencies, grants, `drics.lock`, vendoring, `add`, `audit`, `semver`; no public registry yet |
| Editors and agents | `drics lsp` and `drics mcp` |
| Formal proofs | The effect system's soundness, proved in Lean ([proofs/](proofs/)) |
| WebAssembly | `drics build --target wasi` works on the `wasm` branch (same output as the VM, about 90 KB for a small program); it ships in 0.9.29, after the private preview |
| Web, mobile, AI/ML, IoT, robotics | Planned, all for 1.0: the order of steps for full-stack web is in [docs/research/full-stack.md](docs/research/full-stack.md), the designs in RFCs [0003](rfcs/0003-web-and-ui.md) to [0006](rfcs/0006-python-interop-and-tensors.md) |
| Toward 1.0 | Long fuzzing and soak runs, an external security audit, the 200-task AI benchmark (running), and every field above: [G3](docs/gates/G3.md) |

## A longer example

### Generics

Functions, records and enums can take type parameters, written in `<...>` after the name. A
parameter's **bounds** come from a fixed, built-in set; there are no user-defined traits:

| Bound | Allows | Types that have it |
|---|---|---|
| `T: Eq` | `==`, `!=`, and `.contains()` / `.index_of()` on `List<T>` | every type except function types and the types that hold them |
| `T: Ord` | `<` and the like, `.sort()`, `min`, `max`, `xs.min()`, `xs.max()`, `Heap<T>` items; implies `Eq` | Int, Float, Str, Bool and BigInt, and lists, tuples and records whose parts are all `Ord`, compared element by element or field by field in the order the fields are declared; a list that is a prefix of another comes first (`[1, 2] < [1, 2, 0]`) |
| `T: Key` | `Map<T, V>` keys; implies `Ord` | Int, Str, Bool and BigInt |
| `T: Data` | since 0.9.11, being read and written by `std.json` and `std.csv`; implies `Eq` | Int, Float, Bool, Str, Unit, Bytes and BigInt, and lists, sets, options, tuples, maps with Str or Int keys, records and enums whose parts are all `Data`; not functions, `Heap` or `Result` |

Write several bounds with `+`, as in `<T: Eq + Ord>`. A generic function is checked once, against
its bounds, not once per use; each call infers its own type arguments.

```drics
// `T: Ord` lets `largest` compare elements with `>`.
fn largest<T: Ord>(xs: List<T>) -> Option<T> {
    let mut best = xs.first()?
    for x in xs {
        if x > best { best = x }
    }
    Some(best)
}

type Pair<A, B> { first: A, second: B }

fn swap<A, B>(p: Pair<A, B>) -> Pair<B, A> {
    Pair { first: p.second, second: p.first }
}

enum Tree<T> {
    Leaf,
    Node(Tree<T>, T, Tree<T>),
}

fn size<T>(t: Tree<T>) -> Int {
    match t {
        Leaf => 0,
        Node(l, _, r) => size(l) + 1 + size(r),
    }
}

// Type parameters and effect variables together: `top_n` has the effects of `key`.
fn top_n<T>(xs: List<T>, n: Int, key: Fn(T) -> Int uses e) -> List<T> uses e
    requires n >= 0
{
    xs.sort_by(fn(x) { 0 - key(x) }).slice(0, min(n, xs.len()))
}
```

A record such as `type Name { last: Str, first: Str }` sorts by `last`, then `first`. To sort by
something else, use `sort_by` with a key, such as `fn(p) { (p.first, p.last) }`. Enums are not `Ord`.
When a call gives a type that lacks a bound, the error (E105) names the instantiated type and the
bound, as in "`Float` does not support `K: Key` in `index_by`".

## Diagnostics

Every code the checker and the runtime use, in one table; the [Reference](docs/reference/diagnostics.md)
gives each its precise rule.

<details>
<summary>Show all diagnostic codes</summary>

Every error has a stable code, a location, and usually a suggested fix. `--json` prints the same
information as JSON, so an AI agent or editor can apply the fix directly. Each diagnostic has a
`fix` (advice, in words) and an `edit`, which is `null` or the exact change `drics fix` would make:
`{"fix_id": "let-mut", "edits": [{"line": 2, "column": 6, "end_line": 2, "end_column": 6,
"replacement": " mut"}]}`. Lines and columns count from 1, columns in characters, and the end is just
past the text that is replaced. `fix_id` is stable: `let-mut`, `rename`, `add-uses`, `to-float`,
`float-literal`, `and-operator`, `or-operator`, `not-operator`, `parenthesize-not`,
`result-patterns`, `option-patterns`, `rename-result`, `assign-result`, `write-back`, `move-import`,
`remove-pub`, `remove-import`, `rename-import`, `module-name`, `own-module-name`, `add-import`, `call-std-function` (0.9.15) or `fill-hole`
(applied only with `drics fix --code E031`). In a program of several modules, each edit also has a
`"file"`. An edit with `"applicability": "likely"`, such as an E003 edit that changes the `pub`
signature of another module, is applied only by `drics fix --likely`.

| Code | Meaning |
|---|---|
| `L001`–`L009` | Lexing: number too large, unterminated string or `${`, unknown escape, (L004, a string literal inside `${...}`, is retired since 0.9.15: it is allowed), empty `${}`, (L006 is retired), `&&` / `\|\|` / `!` instead of `and` / `or` / `not`, unexpected character, a Float with an exponent (`2.5e3`, L009, since 0.9.9) |
| `P001` | Syntax: something unexpected, saying what was expected |
| `P002` | `let` at the top level: there are no global variables |
| `P003` | A parameter without a type |
| `P004` / `P007` | Interpolation in a test name / an invalid pattern |
| `P005` | Assigning to something that is not a variable, field or element |
| `P006` | Chained comparisons such as `a < b < c` |
| `P008` | A named `fn` inside a block: use `let name = fn(...) { ... }` |
| `P009` | `loop { ... }`: write `while true { ... }` |
| `P010` | A `for` loop variable that might not match every item, like `for (0, b) in xs`: loop over the items and `match` each one |
| `P011` | `not` right after `<`, `<=`, `>` or `>=`, as in `a < not b`: write `a < (not b)`; `drics fix` adds the parentheses. (After `==` and `!=`, `not` is allowed: `a == not b` is `a == (not b)`) |
| `P012` | Since 0.9.15: the code nests more than 1000 levels deep (nested expressions, blocks, `else if`, types or patterns, or a chain such as `1 + 1 + ...` with more than 1000 operands); before, deep nesting overflowed the stack. The fix: name the inner parts with `let`, or move them into functions |
| `E001` / `E014` / `E015` | Unknown variable / function / method, with a "did you mean"; since 0.9.15, for a method that is a standard module's function taking the receiver first, E015 says "call `regex.find_all(re, text)`", with an edit (`call-std-function`) when the module is imported |
| `E002` | Wrong number of arguments, or of values in an enum variant; since 0.9.10 a method whose count depends on the receiver says which, as in `` `.insert()` on a `Set<Int>` takes 1 argument(s) `` |
| `E003` | A function needs an effect that it does not declare |
| `E004` | Changing a variable that is not `mut`, or one a function literal captured |
| `E005` | Unknown type or bound, a struct with missing or unknown fields, or a field that a record or tuple does not have (`r.duraton_ms`), with a "did you mean" |
| `E006` | A contract that has a side effect |
| `E007` | `?` in a function that does not return `Result` or `Option` |
| `E008` | `result` outside an `ensures` clause |
| `E009` | A `match` that does not cover every case, naming the missing one; since 0.9.13 nested patterns count, so `Ok(Some(x))`, `Ok(None)` and `Err(_)` cover a `Result<Option<T>, E>`, and the missing case can be nested (`Ok(None)`) |
| `E010` | Unknown effect name |
| `E011` | A name defined twice, or a built-in type or constructor redefined (a function may shadow other built-in functions) |
| `E012` | Wrong number of type arguments, as in `List` or `Map<Int>` |
| `E013` | `main` with parameters, or `main` called or used as a value |
| `E016` | Changing something that is not a variable, as in `f().x = 1` |
| `E017` | `return` in a test |
| `E018` | `ensures` on a function with no return type |
| `E019` | `break` or `continue` outside a loop |
| `E020` | `return` inside a contract |
| `E021` | `return value` in a function with no return type |
| `E022` | A variable or parameter named `result`, which is reserved for `ensures`; `drics fix` renames a `let result` and its uses to `res` |
| `E023` | An effect variable that no parameter's function type introduces, or one in a record or enum |
| `E024` | An unknown enum variant in a pattern |
| `E025` | A function value with an effect that the expected `Fn` type does not allow |
| `E026` | An enum with no variants |
| `E027` | A variant name that does not start with an uppercase letter |
| `E028` | A `Map` key type other than Int, Str, Bool or BigInt |
| `E030` | A `let` pattern that may not match, as in `let (1, b) = pair`: use `if let` or `match` |
| `E029` | A name bound inside one alternative of a `\|` pattern |
| `E031` | A typed hole, `?name` or `_`: the expected type, the effects allowed there, the names in scope (best fit first) and up to 5 expressions that fit. With exactly one candidate, an edit that `drics fix --code E031` applies |
| `E032` | Since 0.9.1 (it was warning W007): the result of a call that does nothing else is thrown away, as in `rows.reverse()` on its own line, which makes a new list and changes nothing, or a call of a function without `uses` that returns a value. The fix assigns it, `rows = rows.reverse()` (edit `assign-result`), or says to use the result or remove the line |
| `E033` | Since 0.9.8: an effect would leak through a function type in argument position (CORE_CALCULUS decision 3A, proofs/FINDINGS.md F-07). A function type inside a parameter's type must match exactly, effects included, so `[pure_apply, ignore]`, where one takes `Fn(Int) -> Int` and the other `Fn(Int) -> Int uses Io`, is refused, as is a branch, field, return type, annotation or generic call that mixes them. A list (option, map value...) of functions given to a parameter, a record field, a variant or a function's result may hold pure functions where effects are allowed, never the other way. The fix says to write the same `uses` on both, or keep the functions apart. Since 0.9.17 (F-17) also a type argument of a record or enum, which is invariant: an `R<Fn(Unit) -> Int>` cannot be used as an `R<Fn(Unit) -> Int uses Io>` |
| `E034` | Since 0.9.15: a function whose name starts with `__` (`fn __regex_escape`): those names are the standard library's intrinsics, and such a function took over std's calls to it (proofs/FINDINGS.md, F-16, N1). The fix: rename it |
| `E510` | `--prove`: an `ensures` has a counterexample, confirmed by running it |
| `E511` | `--prove`: a call can break the callee's `requires`, confirmed by running it |
| `E512` | `--prove`: the `requires` clauses of a function can never all hold |
| `E513` | `--prove=safety`: a division can divide by zero, confirmed by running it |
| `E101` | A value of the wrong type: expected `X`, found `Y`, with a specific fix such as `.to_float()`, `.to_str()`, `.parse_int()`, `big(n)` (an Int where a BigInt is needed), `Some(x)`, `Ok(x)` or `.unwrap_or(default)`; for `?`, an error type that differs from the function's. A `match` that handles a `Result` with `Some`/`None` (or an `Option` with `Ok`/`Err`) gets one E101 that names the real type, with the right patterns or `.ok()` / `.ok_or(e)`, and, when the rewrite is certain, an edit that rewrites the patterns |
| `E102` | Cannot infer the type of a variable, as in `let m = Map()`, `let h = Heap()` or `let s = Set()` with nothing that says what it holds: add a type. Since 0.9.11 also `let v = json.decode(text)?` with nothing that says what to decode into |
| `E103` | Calling a value that is not a function |
| `E104` | A built-in method that this type does not have, as in `5.len()`, with a "did you mean" among that type's methods; `.or_err()` on an Option points to `.ok_or()`, and `.ok_or()` on a Result to `.or_err()`, with a rename edit |
| `E105` | A type that lacks a bound: `==` on functions, and since 0.9.8 on an enum with a variant that holds a function (decision 2A, F-05; the fix suggests `match`), `<` on records, `T: Ord` needed for `.sort()`, `K: Key` for map keys, or a call whose type argument lacks a bound, or a written type such as `Box<List<Int>>` for `type Box<T: Ord>`; since 0.9.11 a type that is not `Data` (a note names the field, as in "`Order.callback` has type `Fn() -> Unit`, which has no JSON form"). Since 0.9.17 (F-17) a bound of a record or enum is decided on its instantiated type, so `R<Int>` is not `Eq` when it holds an `R<Fn(Int) -> Int>`, and a recursive type whose type arguments grow at each level is not decided (a note says so) |
| `E106` | Wrong number of type arguments for a generic type, as in `Pair<Int>` for `Pair<A, B>` |
| `E107` | A record or enum type inside a function argument in its own definition, as in `type Loop { f: Fn(Loop) -> Bool }` (strict positivity, since 0.9.25): a call through such a field could loop forever without `Div`. Returning the type, and `List<Tree>`-style recursion, are allowed |
| `E270` | Since 0.9.25: a dependency uses an effect its grant in `[grants]` does not allow, with the function and the call path, and no edit (only a person widens a grant); or a grant wider than the package's own `effects` |
| `E271` | Since 0.9.25: a dependency's code now uses an effect that drics.lock records it did not (inside its grant); `drics update` records it after review |
| `E274` | Since 0.9.25: a `[grants]` entry that names no dependency, an unknown effect, a narrowed grant (`Net:host:port`, not supported yet), or a value that is not a list |
| `E275` | Since 0.9.25: a copy under `vendor/` or in the cache that does not match its hash, or a `vendor/` that does not match drics.lock (`drics vendor --check`) |
| `E276` | Since 0.9.25: `--locked`, and drics.lock is missing or would change |
| `E278` | Since 0.9.25: `drics audit`: a locked dependency that the advisory file marks blocked (malware, or a leaked secret) |
| `E280` | Since 0.9.25: a dependency that `vendor/` does not have, while builds read from `vendor/`; or a git dependency not in the cache, with `--offline` (or in `drics lsp` and `drics mcp`) |
| `E281` | Since 0.9.25: a dependency with no entry in `[grants]`; the edit adds `"name" = []`, which grants nothing |
| `E282` | Since 0.9.25: a malformed dependency: a version that is not a full semantic version (`^1.2`), no source or two, an unknown key (such as RFC 0003's old `effects`), or a package whose `name` is not its key; a git URL that is not `https://`, `ssh://` or `file://`, or a package from git with a `path` dependency |
| `E284` | Since 0.9.25: a git dependency without a full 40-digit commit in `rev`: a short commit, a tag, a branch, or no `rev` |
| `E286` | Since 0.9.25: one package directory imported under two keys |
| `E288` | Since 0.9.25: `drics semver OLD NEW`, and the version in NEW's drics.toml is too small for its API changes: an effect added to a `pub` function, for one, needs a new major |
| `E289` | Since 0.9.25: a package that cannot be packed as a `.drcpkg` archive to be hashed (a symbolic link, a bad path, names differing only by case, over 10 MB) |
| `W001` / `W002` | A declared effect that is never used / listed twice |
| `W003` | Retired in 0.5: static types give every function value known effects (RFC 0001). The code stays reserved. The prototype reports it only where it could not infer a function value's type at all |
| `W004` | A value computed and never used, such as a stray line `-1`, or the last line of a function with no return type |
| `W005` | Text like `{total}` in a string, where `total` is a variable: interpolation is `${total}` |
| `W006` | `let xs = []` with nothing that says what the list holds, so it is a `List<Unit>`: add a type |
| `W007` | Retired in 0.9.1: a thrown-away result is now error E032. The code stays reserved and is never reported |
| `W008` | A change to a copy that nothing reads afterwards, as in `let mut t = out[0]` then `t.status = "closed"`: Drics values are copies, so `out[0]` does not change. The fix writes it back, `out[0] = t` |
| `W510` | `--prove=verbose`: a clause was not proved (unknown or unsupported), so it is checked at run time |
| `W512` | `--prove`: z3 was not found, so no contract was proved |
| `W513` | `--prove`: the solver failed on some obligations, which are checked at run time |
| `W500` | `--props`: a function was not tested because a parameter has a function type, which has no generator |
| `W501` | `--props`: no generated input satisfies the function's `requires`; the precondition may be impossible |
| `W502` | `--props`: a function was not tested because it has effects, which `--props` does not fake yet |
| `E600` | `import` of a module that has no file under the root, with a "did you mean"; since 0.9.10 also `import std.x` where the standard library has no `x`, with a "did you mean" among its modules |
| `E601` | `m.x` where module `m` has no `x` (imports are not re-exported), with a "did you mean" among its public items |
| `E602` | `m.x` where `x` is private to module `m`: the fix says where to add `pub` |
| `E603` | Modules that import each other in a circle, with the chain and the items to move into a new module |
| `E604` | An `import` after a declaration; `drics fix` moves it up |
| `E605` | Two imports that bind one name, or one module imported twice: add `as NAME` |
| `E606` | An import name that is also a function or type of the file, or a parameter or variable that is used with `.` where the import is also visible (`codes.x` could mean either; since 0.9.1 a local that is never used with `.` is allowed). The edit `rename-import` renames the import, `import shop.codes as codes_mod`, and its uses as a module in that file |
| `E607` | A `pub` item whose signature, contracts, fields or variants mention a private item of its module |
| `E608` | An import of a file whose name is not a module name (lowercase letters, digits and `_`, not a keyword) |
| `E609` | An import of a module that declares `main` |
| `E610` | An effect outside the module's budget in drics.toml, with the call path; no tool ever widens a budget. In a test, which may use the effect if it declares it, the fix is "add `uses File` to the test: tests may use effects their module may not, but must declare them", with the `add-uses` edit, when the package's `effects` allow it; otherwise the fix says to add the effect to `[package] effects` in drics.toml, with no edit |
| `E611` | A budget in `[modules]` that allows an effect the package's `effects` does not |
| `E612` | drics.toml: a TOML syntax error, an unknown table, key or effect, a bad version or module pattern, or a missing `name` or `version`; since 0.9.25 also a registry dependency (not supported yet; `git` until it was read), a bad dependency name, or two directories imported under one key |
| `E613` | A local module named like a standard-library module (`http`, `sql`, `ui`); since 0.9.10 also a local `std` directory or `std.drc`, which the standard library's prefix reserves; since 0.9.25 also a dependency key that is a local module |
| `E614` | `pub` on a test or on `main`; `drics fix` removes it |
| `E615` | `shop.cart.total(x)` after `import shop.cart`: the module is called `cart`; `drics fix` shortens it |
| `E616` | In a program of modules (a file with an `import`, or with a drics.toml), `m.x` where `m` is not imported (`drics fix` adds the `import` when the module exists), or a module that names itself. A single file with neither is not a program of modules, so there `m.x` is E001 (and E015 for the method), even when `m.drc` is beside it |
| `E617` | A test that declares an effect the package's `effects` in drics.toml does not allow, `test "t" uses File` with `effects = ["Io"]` |
| `E700` | Since 0.9.13: `regex.new` of a literal pattern that is not a valid regex, with the engine's reason ("the regex `(a` is invalid: unclosed group"); for a backreference or look-around, the fix says that Drics regexes run in linear time. A pattern made at run time gives the same text as an `Err` |
| `E701` | Since 0.9.10: `intrinsic fn` outside the standard library. Only the library's own modules declare the built-ins they wrap (RFC 0011, 2.3) |
| `E702` | Since 0.9.20: `--allow Proc:...`: a literal program given to `proc.command` is not one of the granted programs ("the program `curl` at line 4 is not one of the granted programs `git`"); the fix names the grant (RFC 0011, 3.3 and 12) |
| `E703` | Since 0.9.10: `hex.encode(...)` where `hex` is a standard module (`std.hex`) that the file does not import. `drics fix` adds `import std.hex` (edit `add-import`) |
| `E705` | Since 0.9.13: a literal of an opaque type of the standard library, `regex.Regex {}`: only `regex.new` makes one (since 0.9.14 also `random.Rng {}`: only `random.seeded` makes one; since 0.9.21 `tcp.Conn {}` and `tcp.Listener {}`: only `tcp.connect` and `tcp.listen` make one). An opaque type is not `Eq`, `Ord`, `Key` or `Data` (E105, E028) |
| `E704` | Since 0.9.11: `csv.decode` or `csv.encode` with a row type that is not a record of cells (Int, Float, Bool, Str, BigInt, or an `Option` of one), such as a field of type `List<Str>`; read such rows with `csv.parse` |
| `W600` | An import that nothing uses; `drics fix` deletes the line, except while a hole's suggestion in the same file needs the import (a suggestion is not a use, so the warning stays, with no edit) |
| `W277` | Since 0.9.25: `drics audit`: a locked dependency that the advisory file marks yanked |
| `W278` | Since 0.9.25: `drics audit`: a locked dependency with a known vulnerability in the advisory file |
| `W279` | Since 0.9.25: a grant in `[grants]` allows an effect the dependency does not use; narrow it, so every new effect is a grant change |
| `W601` | A budget in drics.toml that matches no module |
| `W700` | Since 0.9.20: `--allow Proc` grants every program: the sandbox does not apply inside child processes; grant only the programs needed, as in `--allow Proc:git` (RFC 0011, 3.3) |
| `W701` | Since 0.9.16: `drics run --record` wrote a trace that redacted a secret (the result of `random.token` or `crypto.password_hash`, kept as its SHA-256; since 0.9.19 also a response of `http.send` that sets a cookie; since 0.9.20 an output of `proc.run` that holds a secret of the command; since 0.9.21 a request to `http.serve` with a credential header): a replay stops at that call (R700). A trace never keeps a secret in clear |
| `E440` | `--allow`: the program needs an effect that this run does not grant, with the calls that need it; since 0.9.19 also `drics test` of a test that needs `Net` without `--allow` or `--fakes` ("this test needs `Net`, which `drics test` does not grant unless asked"), and since 0.9.20 one that needs `Proc` ("this test needs `Proc`, ...") |
| `E442` | `--allow File:...`: a literal path given to `read_file`, `write_file` or a function of `std.fs` is outside the granted paths; since 0.9.12, with `File.read:` or `File.write:` grants, the message ends "(reading)" or "(writing)" and the fix names that grant |
| `E443` | Since 0.9.19: `--allow Net:...`: a literal URL given to `http.get` or `http.request` goes to a host and port outside the granted `Net` hosts; the fix names the grant (RFC 0007 and 0011, 3.3). Since 0.9.21 also a literal address given to `http.serve` (or its other forms) or `tcp.listen` outside the `Net.listen:` grants ("the listen address `0.0.0.0:8080` at line 9 is outside the granted `Net.listen` addresses `Net.listen:8080`") |
| `E444` | `--allow`: an unknown effect, or a narrowing that does not exist (only `File:`, `File.read:`, `File.write:`, `Env:`, `Net:`, `Net.listen:` and `Proc:` narrow; `File.read`, `File.write` and `Net.listen` need a scope); since 0.9.19 also a `Net:` grant whose host or port cannot be read (`Net:host:99999`, `Net:[::1`); since 0.9.20 a `Proc:` grant whose program is not found on `PATH`, is not an executable file, or is a relative path (`Proc:./tool`); since 0.9.21 a `Net.listen:` grant that is not `PORT` or `ADDR:PORT` with an IP address or `localhost` (`Net.listen:example.com:80`) |
| `E445` | `drics replay` or `--fakes`: the trace cannot be used: it cannot be read, is not JSON, has another `drics_trace` version, or has a malformed event (since 0.9.14 also a `seed` that is not a whole number, or `drics replay --seed N` of a trace recorded with another seed or none) |
| `E446` | `drics mcp`: a path in a tool call is outside the server's root (`--root`), after `..` and symbolic links are resolved; also a program whose modules or drics.toml lie outside the root |
| `E447` | `drics mcp`: the call would change files, but the server was started read-only: `fix` or `fmt` with `apply: true`, `run` or `test` of a program that calls `write_file` or a `std.fs` function that changes files, or a `File.write` grant. Restart with `--write`, or use the returned diff |
| `E448` | `drics mcp`: an effect that the server never grants was asked for in `allow`: `Net`, `Env` and `Unsafe` never, and nothing beyond `Io`, `File` under the root and `Random` (seeded; since 0.9.14). A person can run the program with `drics run --allow` |
| `E650` | `drics build` (early stage): no C compiler was found (DRICS_CC names none, or none of `cc`, `gcc`, `clang` and `zig` is on the PATH); the fix says how to install one, and that `drics run` needs none |
| `E651` | `drics build` (early stage): the program uses something this stage does not compile yet, such as `Box`, `assert` or a generic function used as a value, in a function that `main` reaches; the message names it and its place, and since 0.9.9 the notes name every other one (ten, then a count). Run it with `drics run` |
| `E652` | `drics build` (early stage): the C compiler failed on the C that `drics build` made, which is a bug in Drics; the note has the compiler's message |
| `E653` | `drics build` (early stage): its run-time library `libdrics_rt.a` is not at `DRICS_RT`, next to the `drics` executable, or where `cargo build` put it; the note lists where it looked |
| `R000` | `drics run` (or `drics build`) on a program with no `main` |
| `R001` / `R002` | A `requires` (caller's fault) / `ensures` (function's fault) was broken. Since 0.9.8 (decision 4A, F-06) also a contract that could not be checked: an error while evaluating it (the message says the contract itself failed, and a note gives the error, such as `inside the contract: error[R004]: division by zero`), or more than 1000000 steps (calls and loop iterations) |
| `R003` / `R004` / `R005` | Integer overflow / division by zero / index or slice out of bounds |
| `R006` | A value of the wrong type, or a wrong argument to a built-in. Checked programs no longer reach most of these; the interpreter keeps the check as a second line of defense. Since 0.9.14 also an invalid `time.Date` given to `time.add_days`, `time.weekday` or `time.days_between`, or a date beyond the years -9999 to 9999 (`time: 2026-02-30 is not a date: February 2026 has 28 days`), reported where the program called |
| `R007` | No `match` arm matched (only possible when the checker could not see every case) |
| `R008` | A failed `expect`, showing both sides |
| `R009` | Recursion deeper than 10,000 calls |
| `R010` | A `range` of more than 10 million items, or a `repeat` that is negative or makes more than 10 million bytes |
| `R011` | A missing field |
| `R012` | A function value used an effect that the running code did not declare |
| `R013` | A map key that is not in the map |
| `R014` | `?` on an `Err` or `None` inside a test: the test fails, showing the value |
| `R015` | `--allow`: a built-in was denied, such as `read_file` or `fs.list` outside the granted paths (since 0.9.12 "(reading)" or "(writing)" with `File.read:` or `File.write:` grants) or `env_var` of a key that is not granted (since 0.9.19 also `http.send` of a host and port outside the `Net` grants, at the first request or at a redirect, and in `drics test` any `http.send` that neither `--allow` nor `--fakes` covers; since 0.9.20 `proc.run` of a program outside the `Proc` grants, with a working directory outside the `File` grants, or with `inherit_path` without `Env:PATH`, and in `drics test` any `proc.run` that neither `--allow` nor `--fakes` covers; since 0.9.21 `http.serve` or `tcp.listen` on an address no `Net.listen:` grant covers, since `Net` grants are for connecting only, and `tcp.connect` of a host and port outside the `Net` grants). A denial stops the run; it is not an `Err` (RFC 0011, 3.3) |
| `R016` | `drics replay`: the run diverged from the trace: a different call, different arguments, a call after the trace ended, or calls left over when the program finished |
| `R017` | `drics test --fakes`: the trace has no recorded answer for this call |
| `R018` | A typed hole such as `?x` or `_` was reached while running: fill it first. `drics check` refuses holes (E031), so only code that was not checked gets here |
| `R700` | Since 0.9.16: `drics replay` or `drics test --fakes` reached a call whose result the trace redacted (`random.token`, `crypto.password_hash`; since 0.9.19 a response of `http.send` that sets a cookie; since 0.9.20 an output of `proc.run` that holds a secret of the command; since 0.9.21 a request to `http.serve` that carried `authorization`, `cookie` or `proxy-authorization`): a secret, which a trace keeps only as its SHA-256. Test that code with `drics test`, which seeds `Random` |
| `R703` | Since 0.9.19: `http.send` refused to connect to an internal address: loopback, private, shared, link-local (the cloud metadata service among them), multicast, unspecified or reserved, given as an IP or resolved from a name, also at a redirect. Only a grant of that exact address and port (`--allow Net:127.0.0.1:8080`) lets it through (SSRF; RFC 0011, 7.1) |
| `R704` | Since 0.9.19: `http.send`: the response body is larger than 64 MiB |
| `R705` | Since 0.9.19: `http.send`: the response headers are larger than 64 KiB or have more than 256 lines |
| `R706` | Since 0.9.19: `http.send` followed 5 redirects and was sent on again, or was redirected from `https` to plain `http` |
| `R707` | Since 0.9.19: `http.send` of a request that could change what is sent: a method or header name that is not a token, a line break or NUL in a header value, or a header the client writes itself (`host`, `content-length`, `transfer-encoding`, `connection`) |
| `R708` | Since 0.9.19: `http.send` refused plain `http` to a host that no `Net:HOST` grant names; use `https://` |
| `R709` | Since 0.9.20: `proc.run`: the program's stdout or stderr is over `max_output` (16 MiB by default); the program and its process group were killed |
| `R710` | Since 0.9.20: `proc.run` refused the command: a program named by a relative path (`./tool`), an empty program, a NUL byte in the program, an argument, `dir` or an `env` value, or an `env` name that is empty or has `=` |
| `R711` | Since 0.9.21: `http.serve` or `tcp.listen` refused to listen on an address that is not loopback (`0.0.0.0`, `[::]`, a LAN address) because no `Net.listen:ADDR:PORT` grant names it, with or without `--allow`; the fix suggests loopback behind a proxy, or the grant (RFC 0011, 3.3 and 7.3) |
| `R701` | Since 0.9.11: `json.encode` or `json.pretty` of a Float that is NaN or an infinity, which JSON cannot represent; the message gives its JSON Pointer, as in "the Float at /xs/1 is NaN" |
| `R702` | Since 0.9.10: `exit(n)` with a status other than 0 ended a test, which fails it (`exit(0)` ends a test that passes) |
| `R501` | `--props`: a function did not finish within 200,000 calls and loop iterations for the generated arguments |

</details>

## Contributing, security and license

- **Contributing:** issues and pull requests are welcome. Language changes start as an RFC
  ([template](rfcs/0000-template.md)). AI agents follow [AGENTS.md](AGENTS.md).
- **Security:** report vulnerabilities privately, as [SECURITY.md](SECURITY.md) describes.
- **License:** [Apache License 2.0](LICENSE); see [NOTICE](NOTICE).

Drics is developed by Neodrics Technologies. Hardik is its maintainer, and builds it with AI agents.
