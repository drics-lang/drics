<div align="center">

# Drics

**A programming language for people and AI agents: code that says what it does, checked before it runs.**

[![CI](https://github.com/drics-lang/drics/actions/workflows/ci.yml/badge.svg)](https://github.com/drics-lang/drics/actions/workflows/ci.yml)
[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue.svg)](LICENSE)
![Status: prototype 0.9.25](https://img.shields.io/badge/status-prototype%200.9.25-orange.svg)

[Quick start](#quick-start) · [Why Drics](#why-drics) · [Benchmarks](docs/BENCHMARKS.md) · [Reference](docs/reference/index.md) · [Guide for AI models](docs/guide/drics-for-models.md) · [Roadmap](docs/gates/G3.md)

</div>

---

Drics is a statically typed language by **Neodrics Technologies**. Every function declares the
effects it may have (printing, files, the network, ...), and the checker enforces it, so a
function without `uses` is pure, and a dependency can do only what your `drics.toml` grants it.
The toolchain is built for AI agents as much as for people: every error comes with a fix, as JSON,
that `drics fix` can apply.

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

> **Status: prototype.** Drics 0.9.25 is a working prototype for evaluation, not for production:
> there are no releases or binaries yet, and the language may still change before 1.0. The checks
> that gate 1.0 are tracked openly in [docs/gates/G3.md](docs/gates/G3.md).

## Why Drics

| | |
|---|---|
| **Effects in every signature** | `fn fetch(url: Str) -> Str uses Net`. Effects propagate through calls and function values; leaving one out is a compile error. `drics run --allow Io` turns them into a sandbox. |
| **Dependencies with effect manifests** | `[grants] "json" = []` keeps a dependency pure. If an update makes it use `Net`, the build stops (E270, E271) until a person approves. `drics capabilities --diff` in CI shows every widening. |
| **Built for AI agents** | `drics check --json` gives every diagnostic a fix and an edit; `drics fix` applies it. `drics mcp` is an MCP server and `drics lsp` a language server. A [compact guide](docs/guide/drics-for-models.md) teaches models the language. |
| **Correct by construction** | Static types with inference, no null, no exceptions (`Option`, `Result`, `?`), exhaustive `match`, value semantics (no shared mutation), contracts with `requires` and `ensures`. |
| **Tests and proofs built in** | `test` blocks; `drics test --props` checks contracts on generated inputs; `drics check --prove` proves them with z3. The effect system's soundness is proved in Lean ([proofs/](proofs/)). |
| **Fast native code** | `drics build` compiles through C. Measured on an Intel i7: **about Go's speed** (1.03× Go) and about 14× faster than CPython. |

## Measured, not claimed

From [docs/BENCHMARKS.md](docs/BENCHMARKS.md), where every number has its raw data and a command to
reproduce it:

| | Result |
|---|---|
| Native speed (`drics build`), geomean of 10 programs | **1.03× Go**, 1.77× Rust, **0.07× CPython** (about 14× faster) |
| VM speed (`drics run`) | 1.06× CPython |
| AI models, 55 tasks, after one fix round | **55/55** for haiku, sonnet and opus (Go, Python, Rust and TypeScript: 55/55) |
| AI token cost | **1.17–1.51× Python**, 1.35–1.47× Go: not yet lower, and the main target of the next work |

## Quick start

You need a Rust toolchain (1.97 or later) and, for `drics build`, a C compiler. Linux x86-64 is the
tier-1 platform; Windows builds in CI.

```sh
git clone https://github.com/drics-lang/drics.git
cd drics
cargo build --release
./target/release/drics run   examples/hello.drc
./target/release/drics test  examples/shop.drc
./target/release/drics check examples/mistakes.drc          # see the error messages
./target/release/drics check examples/mistakes.drc --json   # the same, for tools and AI
./target/release/drics fix   examples/mistakes.drc --dry-run  # the fixes Drics can make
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

| Document | For |
|---|---|
| [The language in one page](#the-language-in-one-page) (below) | A tour of the language, its built-ins and the standard library |
| [Reference](docs/reference/index.md) | The precise, numbered rules, each with its tests; [every diagnostic](docs/reference/diagnostics.md) |
| [Book](docs/book/) | A longer introduction |
| [Standard library API](docs/api/) | Every `std` module, generated by `drics doc` |
| [Drics for AI models](docs/guide/drics-for-models.md) and [`llms.txt`](llms.txt) | The compact guide models read, and the index for AI tools |
| [Agent skill](docs/skill/drics/SKILL.md) | How an agent should work on Drics code |
| [Benchmarks](docs/BENCHMARKS.md) | Speed and AI results, with raw data |
| [Design plan](docs/PLAN.md), [RFCs](rfcs/) | The design, its research, and every accepted change |
| [Compatibility](docs/COMPATIBILITY.md) and [Security](SECURITY.md) | What 1.x will promise; how to report a vulnerability |

## Project status

| Area | State |
|---|---|
| Checker, VM and tree-walking interpreter | Working; 730 tests, run in CI on Linux and Windows |
| Native compiler (`drics build`) | Working for the measured programs; built and checked against the VM by differential fuzzing |
| Standard library | 16 modules: text, JSON, CSV, regex, time, files, HTTP client and server, TCP, processes, and more |
| Packages | Path and git dependencies, `[grants]`, `drics.lock`, vendoring, `drics add`, `audit`, `semver`, `grant`; no public registry yet |
| Editors and agents | `drics lsp` (diagnostics, fixes, hover, completion, rename) and `drics mcp` |
| Formal proofs | Theorems 1–6 of the core calculus proved in Lean |
| Toward 1.0 | Tracked in [docs/gates/G3.md](docs/gates/G3.md): long fuzzing and soak runs, an external security audit, 200-task AI benchmark, pilot users |

## The language in one page

```drics
type Item {
    name: Str
    price: Int
}

// No `uses`: the function is pure. It cannot print, read files or use the network.
fn total(items: List<Item>) -> Int
    requires items.len() > 0      // the caller must make this true
    ensures result >= 0           // the function promises this
{
    let mut sum = 0               // variables are immutable unless `mut`
    for item in items {
        sum = sum + item.price    // overflow is an error, never a silent wrap
    }
    sum                           // the last expression is the value
}

// Errors are values. `?` returns the Err early.
fn parse_price(text: Str) -> Result<Int, Str> {
    let n = text.parse_int()?
    if n < 0 { return Err("negative price") }
    Ok(n)
}

// Side effects are part of the signature.
fn main() uses Io {
    match parse_price("250") {
        Ok(p) => print("price: ${p}"),
        Err(why) => print("bad input: ${why}"),
    }
}

// Tests live next to the code.
test "parse_price rejects text" {
    expect parse_price("abc").is_err()
}
```

| Rule | Why |
|---|---|
| Effects are declared with `uses Io, File, Clock, Env, Net, Proc, Random` | You and an AI can see what a function touches from its signature alone. |
| Every type is checked before the program runs | Signatures are written out; the types inside a function are inferred. `1 + 2.0`, a field typo or a wrong return type is an error from `drics check`, not a crash later. |
| No null: `Option<T>` is `Some(x)` or `None` | Missing values must be handled. |
| No exceptions: `Result<T, E>` is `Ok(x)` or `Err(e)`, with `?` | Every failure is visible in the types. |
| `match` must cover every case | Forgetting `Err` or `None` is a compile error. |
| Values are copied, not shared | Changing a list never changes another variable's list. |
| `and`, `or`, `not` instead of `&&`, `\|\|`, `!` | One readable way to write each thing. `not` binds looser than `==`, so `not a == b` is `not (a == b)`; right after `==` or `!=` it covers the next operand only, so `a == not b` is `a == (not b)`. |
| No global variables, no macros, no operator overloading, no implicit conversions | Code means what it says. |
| Contracts (`requires`, `ensures`) must be pure | Checking a contract can never change the program. |
| A line that starts with `-`, `(` or `[` starts a new statement | `let b = a` followed by a line `-1` never silently means `a - 1`. Inside `(...)` and `[...]`, lines join freely. |

### Enums, function values and maps

```drics
enum Shape {
    Circle(Float),
    Rect(Float, Float),
    Empty,
}

fn area(s: Shape) -> Float {
    match s {                         // forgetting a variant is error E009
        Circle(r) => 3.14 * r * r,
        Rect(w, h) => w * h,
        Empty => 0.0,
    }
}

// A function type. `uses e` is an effect variable: `apply_all` has exactly
// the effects of the function passed in, so it stays pure when `f` is pure.
fn apply_all(xs: List<Int>, f: Fn(Int) -> Int uses e) -> List<Int> uses e {
    xs.map(f)
}

fn make_adder(n: Int) -> Fn(Int) -> Int {
    fn(x: Int) -> Int { x + n }       // a function literal; it captures a copy of `n`
}

fn word_counts(text: Str) -> Map<Str, Int> {
    let mut counts: Map<Str, Int> = Map()
    for w in text.lower().words() {
        counts[w] = counts.get_or(w, 0) + 1
    }
    counts
}

fn level(s: Str) -> Int {
    match s {
        "high" | "h" => 3,            // `|` joins alternatives; they cannot bind names
        "low" | "l" => 1,
        _ => 2,
    }
}

fn first_bad(items: List<Str>) -> Option<Str> {
    for s in items {
        match s.parse_int() {
            Ok(_) => continue,        // statements can be match arms: `return`, `break`,
            Err(_) => return Some(s), // `continue`, `expect`, `for`, `while`, assignments (also `+=`)
        }
    }
    None
}
```

- **Effects and function values.** A function value carries its effects in its type. Calling one
  needs them, and so does passing one to `map`, `filter` or a parameter typed `Fn(...) uses e`. A
  parameter typed `Fn(Int) -> Int` with no `uses` accepts only pure functions (E025). Since every
  function value has a static type, its effects are always known before the program runs; the
  interpreter still stops a program whose effects are not allowed (R012), as a second line of defense.
- **Function literals infer their effects.** `fn(n) { env_var(n) }` uses `Env` because its body
  does; the function that creates or calls it must still declare `Env`. Write `uses` on a literal only
  to state its effects exactly (then the body is checked against them).
- **Closures copy.** A function literal captures copies of the variables it uses, when it is created.
  It cannot change them (E004).
- **Function types** are written `Fn(A, B) -> R uses E`. In a parameter list, `uses` takes the
  effects up to the next `name:`. Wrap a function type in parentheses if that is ambiguous.
- **Tuples, `()`, `if let` and `+=`.**

  ```drics
  type Person { name: Str, age: Int }

  fn min_max(xs: List<Int>) -> (Int, Int) {   // a tuple type
      let mut lo = xs[0]
      let mut hi = xs[0]
      for x in xs {
          if x < lo { lo = x }
          if x > hi { hi = x }
      }
      (lo, hi)
  }

  fn demo() -> Result<Unit, Str> uses Io {
      let (lo, hi) = min_max([3, 9, 1])       // `let` patterns must always match (E030)
      let pair = (lo, hi)
      print(pair.0)                           // elements by position; `(t.0).1` for nested ones
      let mut total = 0
      total += hi                             // also -=, *=, /=; `x += v` means `x = x + v`
      if let Some(n) = "42".parse_int().ok() { print(n) } else { print("no number") }
      let name = "ada"
      let age = 36
      print(Person { name, age })             // field shorthand: `name` is `name: name`
      Ok(())                                  // `()` is the Unit value
  }
  ```

  Tuples compare and sort element by element, so `items.sort_by(fn(t) { (t.priority, t.due) })`
  sorts by priority, then due date.
  A `for` loop can take a tuple apart too: `for (name, qty) in pairs { ... }` (names and `_` only,
  nested tuples allowed). A pattern that might not match, like `for (0, b) in xs`, is P010: use a
  `match` inside the loop instead.
- **Line breaks.** An expression continues onto the next line when it is unfinished (the line ends
  with an operator or a comma) or when the next line starts with an operator such as `+`, `and` or
  `.method()`. The exceptions are `-`, `(` and `[`: a line that starts with one of them begins a new
  statement, because each can also start an expression. Inside `(...)` and `[...]` lines always join.
  A `;` also ends a statement, and after an expression it discards its value.

### Static types

Every expression has a type, checked before the program runs (RFC 0001). What you write and what is
inferred:

- **Written:** function signatures, record fields, enum payloads and type parameters. These are
  what people and AI read, so they are never inferred.
- **Inferred, inside one function:** the types of `let` bindings, the parameters of a function
  literal where a function type is expected (`items.map(fn(i) { i.price })` knows `i` is an
  `Item`), the element types of `[]` and `Map()` from how they are used later, and the type
  arguments of generic calls. A local function literal has one type: `let add = fn(a, b) { a + b }`
  then `add(1, 2)` makes it `Fn(Int, Int) -> Int`.
- **No implicit conversions:** `1 + 2.0` is E101, with the fix "convert the Int with `.to_float()`".
- **`?` keeps the error type:** in a function returning `Result<T, E>`, `?` needs a `Result<_, E>`;
  use `.map_err(...)` to convert, `.ok_or(e)` for an Option, and `.ok()` the other way.
- **When nothing says what `[]` holds**, it is a `List<Unit>`, with warning W006; write the type
  instead: `let xs: List<Int> = []`. For `Map()`, that is error E102.
- A type error about code that already has a checker error (such as `print(n) == n` in a contract,
  which is E006) is left out, so one mistake is not reported twice. Every other type error is
  reported, so independent mistakes in one function all show up in one run.
- A value that is thrown away is not checked: a `match` used as a statement may have arms of
  different types, and a function literal passed as `Fn(...) -> Unit` may end in a value.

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

### Built-ins

**Types**: `Int` (64-bit, overflow-checked), `BigInt` (any size), `Float`, `Bool`, `Str`, `Unit`,
`List<T>`, `Map<K, V>`, `Set<T>` (since 0.9.10), `Heap<T>` (a priority queue), `Bytes` (since
0.9.10), `Option<T>`, `Result<T, E>`, `Fn(A) -> R uses E`, and your own `type` records and `enum`s.

**Functions**

| Function | Effect | Result |
|---|---|---|
| `print(value)` | Io | prints `value` and a newline |
| `eprint(value)` | Io | prints `value` and a newline to standard error |
| `read_file(path: Str)` | File | `Result<Str, Str>` |
| `write_file(path: Str, text: Str)` | File | `Result<Unit, Str>` |
| `now_ms()` | Clock | `Int` milliseconds since 1970 |
| `env_var(name: Str)` | Env | `Option<Str>` |
| `args()` | Env | `List<Str>`: the words after `drics run file.drc` (or after `--`); `[]` in a test |
| `env_vars()` | Env | `Map<Str, Str>` of every variable; under `--allow Env:KEY`, only the granted keys |
| `cwd()` | Env | `Str`, the current directory; denied (R015) under `--allow Env:KEY` |
| `read_line()` | Io | `Option<Str>`: the next line of standard input without its `\n` or `\r\n`; `None` at the end |
| `read_stdin()` | Io | `Result<Str, Str>`: the rest of standard input; `Err` if it is not UTF-8 |
| `exit(status: Int)` | Io | ends the run with `status` (0 to 255) and never returns (its type fits anywhere) |
| `range(start: Int, end: Int)` | | `List<Int>` from `start` up to, not including, `end` |
| `min(a, b)`, `max(a, b)` | | two values of one `Ord` type: Int, Float, Str, Bool, BigInt, or lists, tuples and records of them |
| `Map()` | | an empty `Map` |
| `Set()` | | an empty `Set<T>`; `T` must be a map-key type (Int, Str, Bool, BigInt) |
| `Bytes.from_list(xs: List<Int>)` | | `Bytes` of the Ints, each 0 to 255 (R006 otherwise) |
| `Heap()` | | an empty `Heap<T>`; `T` must be `Ord` |
| `big(n: Int)` | | `n` as a `BigInt` |
| `from_code(n: Int)` | | the one-character `Str` with Unicode code point `n` |

**Name resolution.** A call `f(...)` means, in this order: a local variable holding a function,
an enum variant, a function of the program, then a built-in function. So a function you write
**shadows a built-in function of the same name** in the whole program (and a module's function
shadows it in that module): `fn fill(n: Int) -> List<Int>` or `fn big(...)` is your function, with
your signature and effects, and a later version of Drics that adds a built-in of that name does not
break your program. Two functions of your own with one name are still `E011`, and so is a function
named after a constructor of a built-in type (`Ok`, `Err`, `Some`, `Map`, `Heap`). Built-in types,
methods and keywords cannot be shadowed.

**Methods.** Indexes count characters, not bytes, from 0. `s[i]` gives the `i`th character of a
`Str` as a one-character `Str`. `xs[i]` and `s[i]` stop the program if `i` is out of bounds (R005), `m[k]` if `k` is missing (R013); `.get()` returns an `Option` instead.

| On | Methods |
|---|---|
| `Str` | `len() -> Int`, `is_empty()`, `upper()`, `lower()`, `trim()`, `contains(s)`, `starts_with(s)`, `ends_with(s)`, `index_of(s) -> Option<Int>`, `slice(start, end) -> Str`, `replace(from, to)`, `repeat(n)`, `split(sep) -> List<Str>` (keeps empty pieces), `words()` (split on whitespace, no empty pieces), `lines()`, `chars() -> List<Str>`, `reverse()`, `is_digit()`, `is_alpha()`, `is_space()` (false for ""), `code() -> Int` (of a one-character Str), `parse_int() -> Result<Int, Str>` (allows spaces around and a leading `+` or `-`), `parse_big() -> Result<BigInt, Str>` (the same, of any size), `split_once(sep) -> Option<(Str, Str)>` (the text before and after the first `sep`), `slice_from(start)` (to the end), `to_str()`; since 0.9.10: `parse_float() -> Result<Float, Str>` (digits, an optional fraction and exponent; no `inf` or `NaN`), `trim_start()`, `trim_end()`, `strip_prefix(s)`, `strip_suffix(s) -> Option<Str>`, `pad_start(n, fill)`, `pad_end(n, fill)` (to `n` characters with a one-character `fill`), `bytes() -> Bytes` (UTF-8) |
| `List<T>` | `len()`, `is_empty()`, `get(i) -> Option<T>`, `first()`, `last() -> Option<T>`, `contains(x)`, `index_of(x) -> Option<Int>`, `slice(start, end)`, `slice_from(start)`, `reverse()`, `sort()` (of `Ord` items), `min()`, `max() -> Option<T>` (of `Ord` items; `None` if empty), `sum()`, `join(sep) -> Str`; with a function: `map(f)`, `filter(f)`, `fold(init, f)` where `f(acc, x)`, `any(f)`, `all(f)`, `find(f) -> Option<T>`, `count(f) -> Int`, `sort_by(f)` (stable, by the key `f` gives); since 0.9.10: `zip(ys) -> List<(T, U)>` (as long as the shorter), `enumerate() -> List<(Int, T)>`, `take(n)`, `drop(n)`, `chunks(n)`, `windows(n) -> List<List<T>>`, `unique()` (first of each, of `Eq` items), `concat()` (of a list of lists), `flat_map(f)`, `filter_map(f)` (`f` returns an `Option`), `group_by(f) -> Map<K, List<T>>`, `sum_by(f)`; changing it (needs `let mut`): `push(x)`, `pop() -> Option<T>`, `insert(i, x)`, `remove(i) -> T`, and `xs[i] = x` |
| `Map<K, V>` | keys are Int, Str or Bool, kept in sorted order. `len()`, `is_empty()`, `get(k) -> Option<V>`, `get_or(k, default)`, `contains(k)`, `keys()`, `values()`, `entries() -> List<(K, V)>` (since 0.9.10); changing it: `insert(k, v)`, `remove(k) -> Option<V>`, `m[k] = v`. `for k in m` loops over the keys |
| `Set<T>` | since 0.9.10. Items are Int, Str, Bool or BigInt, kept in sorted order, each once. `len()`, `is_empty()`, `contains(x)`, `union(t)`, `intersection(t)`, `difference(t)`, `to_list()`; changing it: `insert(x)`, `remove(x) -> Bool` (whether it was there). `for x in s` loops in order. Prints as `Set([1, 2])` |
| `Bytes` | since 0.9.10. `len()`, `is_empty()`, `get(i) -> Option<Int>`, `slice(start, end)`, `utf8() -> Result<Str, Str>`, `+`, `==` and `<`. Prints as `b"68 69"`. `std.hex` encodes and decodes them |
| `Int`, `Float` | `abs()`, `to_float()`, `to_int()` (Float to Int rounds toward zero), `to_str()`. `/` and `%` on Ints round toward zero. Since 0.9.10: `Int.pow(e)` (`e >= 0`; overflow is R003), `Int.clamp(lo, hi)`; `Float`: `floor()`, `ceil()`, `round()` (a tie away from zero), `sqrt()`, `pow(x)`, `ln()`, `exp()`, `sin()`, `cos()`, `fixed(digits) -> Str` (0 to 20 digits after the point, a tie to even) |
| `BigInt` | `+ - * / %` (rounding toward zero, as for Int), unary `-`, `==` and `<` and the like, `to_int() -> Option<Int>` (`None` if it does not fit), `to_str()`; interpolation prints the digits. Both sides of an operator must be BigInt: `b + big(1)`, not `b + 1` (E101) |
| `Heap<T>` | `len()`, `is_empty()`, `peek() -> Option<T>` (the smallest); changing it (needs `let mut`): `push(x)`, `pop() -> Option<T>` (removes the smallest). Like the other collections it is a value: `let copy = h` is not changed by `h.pop()`. Two heaps are `==` when they hold the same items |
| `Option`, `Result` | `is_some()`, `is_none()`, `is_ok()`, `is_err()`, `unwrap_or(default)`; with a function: `map(f)` (changes the `Some` or `Ok` value), `and_then(f)` (`f` returns an `Option` / `Result`), `map_err(f)` (changes the `Err` value); `Result.ok() -> Option`, `Option.ok_or(err) -> Result`, `Result.or_err(err)` (replaces the error, as in `s.parse_int().or_err(400)?`), `Option.or_else(f)` (`f()` gives the Option to use when it is `None`) |

**Strings**: `"total: ${price * qty}"` interpolates an expression; since 0.9.15 the expression may
contain string literals, as in `"${xs.join(", ")}"`. A plain `{` or `}` is just a character, so
`"{[()]}"` needs no escapes. `+` joins two strings. Escapes: `\n`, `\r` (since 0.9.9), `\t`, `\"`,
`\\`, `\$` for a literal `$` before `{`, and `\{` and `\}` for a literal brace.

**Tests** declare the effects they need, like functions: `test "saves" uses File { ... }`. Inside a test, `?` on
an `Err` or `None` fails the test (R014), so `let n = parse(s)?` needs no `match`. What a test prints
is kept, not shown: `drics test` shows only each test's result and the errors. `drics test --compact`
prints only the tests that fail, each with its error, and then the totals (`61 passed, 0 failed`);
By default only failures and the totals are printed; `--verbose` and `--json` list every test.

**Exit status.** `main` may return `Result<Unit, Str>`. If it returns `Err`, `drics run` prints the
error and exits with status 1. Use `eprint` for messages that belong on standard error. Since 0.9.10,
`exit(n)` ends the run at once with status `n`. In a test, `exit(0)` ends the test, which passes, and
any other status fails it (R702).

**Arguments and standard input** (since 0.9.10). `drics run tool.drc a b` and
`drics run tool.drc --allow Io,Env -- --verbose a` give the program `args() == ["a", "b"]` and
`["--verbose", "a"]`: the words after the file, or all the words after `--`. `drics test` is
hermetic: there `args()` is `[]` and standard input is empty.

### The standard library: `import std.x`

Since 0.9.10, modules whose name starts with `std.` come with Drics, embedded in the `drics` binary,
so they need no file (RFC 0011, 2.1). They are written in Drics, so they behave the same on every
engine, and their names never enter the prelude: `json.Value` is used qualified, after the import.
Some parts are Rust: `std.regex` runs on the vendored `regex` crate, `std.time` converts zones with
the vendored `jiff` crate's embedded tz database, `std.random` draws from the OS (through `ring`) or
from ChaCha20 under a seed, `std.hash` and `std.crypto` call the vendored `ring` and `argon2` crates
(0.9.16), `std.http` speaks HTTP/1.1 over the vendored `rustls` with the `webpki-roots` trust
store, and `std.url` parses with the same Rust parser as the `Net` sandbox (0.9.19), `std.proc` runs
programs through the standard library's `std::process`, with no shell (0.9.20), `http.serve` and
`std.tcp` listen and connect through `std::net` and the vendored `httparse` (0.9.21), `std.cli` (0.9.24) is Drics over `std.json`, and since 0.9.13 std.json parses
and writes text in Rust on `drics run` (the Drics code stays the reference, which native code runs,
and `DRICS_JSON=reference` selects it; a differential test keeps the two identical).

| Module | Functions |
|---|---|
| `std.json` (0.9.11) | `decode<T: Data>(text: Str) -> Result<T, Str>`, `encode<T: Data>(value: T) -> Str` (compact), `pretty<T: Data>(value: T) -> Str` (two spaces), `to_value<T: Data>(value: T) -> Value`, `from_value<T: Data>(v: Value) -> Result<T, Str>`, `pointer(v: Value, path: Str) -> Option<Value>` (RFC 6901), and `enum Value { Null, Bool(Bool), Int(Int), Big(BigInt), Float(Float), Str(Str), Arr(List<Value>), Obj(List<(Str, Value)>) }`. Since 0.9.13 an object keeps the order of its keys, a record is written in field order (a `Map` in key order), and an integer outside the Int range is a `Big`, exact both ways |
| `std.regex` (0.9.13) | pure, linear time (no ReDoS): `new(pattern: Str) -> Result<Regex, Str>` (RE2 syntax, no backreferences or look-around; a literal pattern that is invalid is E700), `is_match(re, text) -> Bool`, `find(re, text) -> Option<Match>`, `find_all(re, text) -> List<Match>`, `replace_all(re, text, with: Str) -> Str` (`$1`, `$name`, `$$`), `split(re, text) -> List<Str>`, `escape(text) -> Str`; `Match { text, start, end, groups: List<Option<Str>>, named: Map<Str, Str> }`, positions in characters; `Regex` is opaque (E705). Native code refuses it (E651) |
| `std.csv` (0.9.11) | `parse(text: Str) -> Result<List<List<Str>>, Str>` (RFC 4180), `decode<T: Data>(text: Str) -> Result<List<T>, Str>` (the first row names the fields), `format(rows: List<List<Str>>) -> Str`, `encode<T: Data>(rows: List<T>) -> Str` |
| `std.base64` (0.9.11) | `encode(b: Bytes) -> Str`, `decode(s: Str) -> Result<Bytes, Str>` (RFC 4648, padded, strict), `encode_url(b: Bytes) -> Str` (URL-safe, no padding), `decode_url(s: Str) -> Result<Bytes, Str>` (padding optional) |
| `std.hex` | `encode(b: Bytes) -> Str` (lowercase), `decode(s: Str) -> Result<Bytes, Str>` |
| `std.cli` (0.9.24) | pure, in Drics: `decode<T: Data>(args: List<Str>) -> Result<T, Str>` maps the arguments (`cli.decode(args())`) onto a record: `--name=v` or `--name v` sets the field `name` (`-` read as `_`, so `--max-count` sets `max_count`; `--type` sets `type_`), a `Bool` field is a switch (`--ignore-case`, or `=true`/`=false`; false when left out), an `Option` field may be left out, the **last** field, if a `List<Str>`, takes the positional arguments, every other `Str` field without a flag is positional, in order, and after `--` everything is positional; fields are Str, Int, Float, Bool, BigInt or an Option of one. An unknown flag is an `Err` with a "did you mean" and the list of flags; `--help` or `-h` give `Err(usage)`. `usage<T: Data>(example: T) -> Str` lists the flags of `T`, from any value of it (RFC 0011, open question 9: there are no type arguments at call sites yet). Native code compiles it |
| `std.path` (0.9.12) | pure, on `/`-separated text: `join(a: Str, b: Str) -> Str` (an absolute `b` wins; not normalized), `parent(p: Str) -> Str` (`.` for a bare name, `/` at the root), `name(p: Str) -> Str`, `stem(p: Str) -> Str` and `ext(p: Str) -> Str` (with its dot: `ext("a.tar.gz")` is `.gz`, `ext(".bashrc")` is `""`), `normalize(p: Str) -> Str` (removes `.`, `//` and a final `/`, folds `..`; from the text, so links are not followed), `glob_match(pattern: Str, path: Str) -> Bool` (`*`, `?`, `[a-z]`, `[!x]` within a part, `**` for any number of parts) |
| `std.time` (0.9.14) | `Instant { ns: Int }` (nanoseconds since 1970, UTC; 1677 to 2262), `Duration { ns: Int }`, `Date { year, month, day }`, `DateTime { date: Date, hour, minute, second, ns }` (a wall time, no zone). `now() -> Instant`, `monotonic() -> Duration` and `sleep(d)` use `Clock`; `local_zone() -> Str` uses `Env` (`TZ`, then the system's); the rest are pure: `ms`, `seconds`, `minutes`, `hours`, `days(n: Int) -> Duration`, `add(t, d) -> Instant`, `since(earlier, later) -> Duration`, `date(y, m, d) -> Result<Date, Str>`, `add_days(d, n) -> Date`, `weekday(d) -> Int` (1 is Monday), `days_between(a, b) -> Int`, `utc(t) -> DateTime`, `in_zone(t, zone: Str) -> Result<DateTime, Str>` and `from_zone(dt, zone) -> Result<Instant, Str>` (IANA names; a gap or a fold gives the earlier instant), `format_rfc3339(t) -> Str`, `parse_rfc3339(s) -> Result<Instant, Str>` (strict RFC 3339), `format(dt, pattern) -> Result<Str, Str>` (`%Y %m %d %H %M %S %a %b %j %%`). The tz database (2026f) is embedded, so conversions are pure and the same everywhere. Native code refuses it (E651) |
| `std.random` (0.9.14) | `uses Random`, each draw one journal event: `int(lo, hi) -> Int` (`requires lo < hi`; `lo <= n < hi`, no modulo bias), `float() -> Float` (`[0, 1)`), `bytes(n) -> Bytes`, `shuffle(xs) -> List<T>`, `pick(xs) -> Option<T>`, `uuid() -> Str` (version 4), `token(n_bytes) -> Str` (URL-safe base64, for secrets); pure and seeded: `seeded(seed: Int) -> Rng`, `next_int(g, lo, hi) -> (Int, Rng)`, `next_float(g) -> (Float, Rng)`; `Rng` is opaque (E705). Since 0.9.16 an unseeded draw comes from the OS CSPRNG through `ring`; `--seed` gives ChaCha20, which is not for secrets. **`token` is never seeded** outside `drics test`, and a trace keeps it only as its SHA-256. Native code refuses it (E651) |
| `std.hash` (0.9.16) | pure, from `ring`: `sha256(data: Bytes) -> Bytes`, `sha512(data: Bytes) -> Bytes` (FIPS 180-4), `legacy_sha1(data: Bytes) -> Bytes` (for git and old protocols, not for security). No MD5: no audited source is vendored. Native code refuses it (E651) |
| `std.crypto` (0.9.16) | `hmac_sha256(key: Bytes, message: Bytes) -> Bytes` (`ring`), `equal(a: Bytes, b: Bytes) -> Bool` (constant time: compare MACs, tokens and hashes with it, not `==`), `password_hash(password: Str) -> Str` (`uses Random` for its salt; Argon2id from the `argon2` crate with OWASP's m = 19 MiB, t = 2, p = 1, a 16-byte salt from the OS, never from `--seed`, as a PHC string `$argon2id$v=19$m=19456,t=2,p=1$...`), `password_verify(password: Str, hash: Str) -> Bool` (Argon2id strings only, at most 256 MiB, 16 passes and 16 lanes; anything else is `false`). Nothing is written by the project, and there are no raw ciphers. Native code refuses it (E651) |
| `std.url` (0.9.19) | pure: `parse(s: Str) -> Result<Url, Str>` (the WHATWG URL Standard for `http`, `https`, `ws`, `wss` and `ftp`: the host lowercased, IPv4 in any of its forms read as dotted decimal, IPv6 compressed, the default port dropped, `.` and `..` folded, the path and query percent-encoded; a URL with a user name or password, a non-ASCII host or another scheme is an `Err`), `format(u: Url) -> Str` (`parse(format(u))` gives `u` back), `query(s: Str) -> List<(Str, Str)>` (`application/x-www-form-urlencoded`, of a query, a `?query` or a whole URL), `encode_query(pairs) -> Str`, `escape(s: Str) -> Str` (every byte but `A-Z a-z 0-9 - . _ ~` as `%XX`), `unescape(s: Str) -> Result<Str, Str>` (strict: a bad `%` or bytes that are not UTF-8 are an `Err`); `Url { scheme, host, port: Option<Int>, path, query: List<(Str, Str)>, fragment: Option<Str> }` |
| `std.http` (0.9.19) | `uses Net`. The client: `request(method, url) -> Request` (`Request { method, url, headers: List<(Str, Str)>, body: Bytes, timeout_ms: Int }`, 30 s by default), `with_json<T: Data>(r, value) -> Request`, `send(r) -> Result<Response, Str>`, `send_all(rs: List<Request>) -> List<Result<Response, Str>>` (in parallel, 16 at a time, in order), `get(url) -> Result<Response, Str>`, `json<T: Data>(body: Bytes) -> Result<T, Str>`, `text(resp) -> Result<Str, Str>` (0.9.20: the body as strict UTF-8, an `Err` naming the first bad byte), `header(headers, name) -> Option<Str>` (any case); `Response { status, headers, body: Bytes }`. Any status is an `Ok`; a network failure or a timeout is an `Err`. The server (0.9.21): `serve(addr, handler: Fn(Request) -> Response uses e) -> Result<Unit, Str> uses Net, e`, `serve_state<S>(addr, init: S, handler: Fn(S, Request) -> (S, Response) uses e)`, `serve_with` and `serve_state_with` (the same with `Limits`), `limits() -> Limits` (`Limits { max_line, max_head, max_headers, max_body, read_timeout_ms, write_timeout_ms, idle_timeout_ms, max_conns, max_keep_alive, max_requests }`), `respond(status, text) -> Response`, `respond_json<T: Data>(status, value) -> Response`; a server's `Request` has the target in `url` and `timeout_ms` 0. The rules that keep both safe are below. Native code refuses it (E651) |
| `std.tcp` (0.9.21) | `uses Net`: `connect(host, port) -> Result<Conn, Str>`, `connect_tls(host, port)`, `connect_timeout(host, port, tls: Bool, timeout_ms)`, `read(c, max) -> Result<Bytes, Str>` (empty: the peer closed), `read_timeout(c, max, timeout_ms)`, `write(c, data: Bytes) -> Result<Unit, Str>`, `write_timeout(c, data, timeout_ms)`, `close(c)`, `listen(addr) -> Result<Listener, Str>`, `accept(l) -> Result<Conn, Str>`, `accept_timeout(l, timeout_ms)`, `local_addr(l) -> Str`. `Conn` and `Listener` are opaque handles (E705): a copy names the same connection, and the last copy dropped closes it. 30 s timeouts, at most 16 MiB a read, 64 MiB a write, 1,024 open handles. Native code refuses it (E651) |
| `std.proc` (0.9.20) | `uses Proc`: `command(program: Str, args: List<Str>) -> Command` (pure; `Command { program, args, env: List<(Str, Str)>, inherit_path: Bool, dir: Option<Str>, stdin: Bytes, timeout_ms: Int, max_output: Int, secret: List<Str> }`: an empty environment, no `PATH`, the current directory, empty stdin, 30 s, 16 MiB per stream, no secrets), `run(c) -> Result<Output, Str>` (`Output { code: Int, signal: Option<Int>, stdout: Str, stderr: Str, timed_out: Bool, lossy: Bool }`). Any exit is an `Ok`; `Err` only if the program could not start. No shell, ever. The rules that keep it safe are below. Native code refuses it (E651) |
| `std.fs` (0.9.12) | `uses File`, each one effect call that `--allow` checks and the journal records: `list(dir) -> Result<List<Str>, Str>` (names, sorted), `walk(dir) -> Result<List<Result<Str, Str>>, Str>` (every path under `dir` as `Ok`, depth first, sorted; links listed, never followed; since 0.9.13 a folder it cannot read is one `Err` in its place, and the walk goes on), `stat(p) -> Result<Option<Stat>, Str>` (`None` if nothing is there; `Stat { is_file, is_dir, is_link, size, modified_ms }`), `exists(p) -> Bool`, `make_dir(p)` (with its parents), `remove(p)` (a file, a link or an empty directory), `remove_tree(p)`, `rename(from, to)`, `copy(from, to)`, `read_bytes(p) -> Result<Bytes, Str>`, `write_bytes(p, data: Bytes)`, `append(p, text: Str)`, `temp_dir() -> Result<Str, Str>` (a new directory); the others return `Result<Unit, Str>`. Text files stay `read_file` and `write_file` |

```drics
import std.json

type Line { sku: Str, qty: Int, note: Option<Str> }
type Order { id: Int, lines: List<Line>, type_: Str }   // `type_` is the key "type"

fn main() -> Result<Unit, Str> uses Io {
    let o: Order = json.decode("{\"id\": 1, \"type\": \"web\", \"lines\": []}")?
    print(json.encode(o))   // {"id":1,"lines":[],"type":"web"}: the fields in declaration order
    let bad: Result<Order, Str> = json.decode("{\"id\": 1, \"type\": \"web\", \"lines\": [{\"sku\": \"a\", \"qty\": \"2\"}]}")
    print(bad)   // Err("at /lines/0/qty: expected Int, found Str \"2\" (line 1, column 56)")
    Ok(())
}
```

`decode` takes its type from what the result must be, through `?`; with nothing to say which, it is
E102. A type with no JSON form, such as a record with a function field, is E105, with a note that names
the field. The mapping (RFC 0011, 4.3): numbers are `Int` (an integer token in range) or `Float`, a
`BigInt` is an integer token, exact at any size (since 0.9.13, through `json.Big`; in 0.9.11 and
0.9.12 only within the Int range), `Bytes` a base64 string, `Unit` and `None` are `null`, lists, sets and
tuples are arrays, maps and records are objects (Int keys as decimal strings; a field's trailing `_` is
dropped; an `Option` field may be missing; unknown keys are ignored), a variant without a payload is
`"Red"` and one with a payload `{"Circle": 1.5}`. Decoding is strict: a duplicate key, nesting deeper
than 128, text after the value, a lone surrogate or a token that is too large for a Float is an error.
Errors start with the JSON Pointer of the place, `at /lines/0/qty: ...`, (`at : ` for the whole text)
and end with the line and column. Encoding a NaN or an infinity stops the program with R701. `csv.decode`
reads each row into a record whose fields are Int, Float, Bool, Str, BigInt or an `Option` of one (an
empty cell is `None`; another field type is E704), with errors such as
`line 4, column price: expected Int, found "abc"`; `csv.format` and `csv.encode` end lines with LF.

`std.fs` errors are values that start with the path and end in a few fixed words: `Err("docs/x.md: not
found")`, `permission denied`, `already exists`, `is a directory`, `is not a directory`, `the directory
is not empty` (`rename` and `copy` name both paths, `a -> b: ...`). A path that `--allow` does not grant
is not an `Err`: as for `read_file`, the run stops with R015 (RFC 0011, 3.3). `drics build` refuses
`std.fs` (E651, naming each call), because native code has no sandbox yet; `std.path` builds.

```drics
import std.regex

fn errors(log: Str) -> Result<List<(Str, Str)>, Str> {
    let re = regex.new("^(?P<time>\\S+) ERROR (?P<msg>.*)$")?
    Ok(log.lines().filter_map(fn(line: Str) -> Option<(Str, Str)> {
        regex.find(re, line).map(fn(m: regex.Match) -> (Str, Str) { (m.named["time"], m.named["msg"]) })
    }))
}
```

`std.regex` uses RE2's syntax: classes, `\\d`, `\\w`, `\\b`, Unicode (`\\p{Greek}`), flags inside the
pattern (`(?i)`, `(?m)`, `(?s)`, `(?x)`), greedy and lazy repetition, named groups `(?P<name>...)`.
Alternation is leftmost-first, as in Perl. There are no backreferences and no look-around: they need
backtracking, and backtracking can take exponential time (`(a+)+$`). A literal pattern is checked
before the run (E700); one made at run time is an `Err` from `regex.new`, with the same text. In a
string literal each backslash is doubled, and a replacement's `${1}` is written `"\${1}"`, since
`${` starts an interpolation. A pattern is at most 4 KiB and compiles to at most 1 MiB.

```drics
import std.time

fn meeting() -> Result<Str, Str> {
    let start = time.from_zone(time.DateTime { date: time.date(2026, 3, 29)?, hour: 9, minute: 0, second: 0, ns: 0 }, "Europe/Berlin")?
    let there = time.in_zone(start, "America/New_York")?
    time.format(there, "%a %H:%M in New York")   // Ok("Sun 03:00 in New York")
}
```

**Time and random numbers** (0.9.14, RFC 0011, 6 and 9.5). Zones are always named; the only way to
learn the machine's is `time.local_zone()`, which is `Env`. `drics run --clock 2026-12-23T09:30:00Z`
(and `drics test --clock`) starts a fake clock that only `time.sleep` moves on, without waiting; it
also drives `now_ms()`. Each draw of `std.random` is `uses Random`, so a pure function, a contract or
`--props` never sees one. `--seed N` on `run`, `test` and `replay` makes the draws repeat (stderr says
"Random is seeded (--seed N): not for secrets"); `drics test` always seeds `Random`, with 1 unless
`--seed`, and every test starts from the seed's first draw. **Secrets are never seeded** (0.9.16):
outside `drics test`, `random.token` and the salt of `crypto.password_hash` come from the OS even
under `--seed`, and each call says so on stderr; in `drics test`, which keeps no secret, they come
from the seed, so tests repeat (and with `--seed` each call says "not for secrets"). `random.seeded(N)` gives the same numbers as `--seed N`. An invalid date given to `add_days`,
`weekday` or `days_between` stops the run with R006 where the program called; the functions that
return a `Result` give an `Err`.

**HTTP** (0.9.19, RFC 0011, 7.1). `http.send` is one `Net` effect call: `--allow` checks it, the
journal records it, `--fakes` answers it. It is built so that a program you did not write cannot
use it against you:

- **HTTPS by default, verified.** Certificates are checked by `rustls` against the Mozilla roots
  that `webpki-roots` embeds; the system's store is never read, and nothing turns verification off.
  Plain `http://` is refused (R708) unless a `Net:HOST` or `Net:HOST:PORT` grant names that host.
- **No requests to internal addresses (SSRF).** Before it connects, the client resolves the name and
  refuses (R703) if any address is loopback (127/8, `::1`), private (10/8, 172.16/12, 192.168/16,
  `fc00::/7`), shared (100.64/10), link-local (169.254/16, among them the cloud metadata service
  169.254.169.254, `fe80::/10`), multicast, unspecified (0/8, `::`), broadcast or reserved, also when
  written as an IPv4-mapped (`::ffff:127.0.0.1`), NAT64 or 6to4 IPv6 address, or as a number
  (`0x7f.1`, `2130706433`). It then connects to the address it checked, so a name cannot resolve to
  another address in between (DNS rebinding). Only a grant of that exact address and port lets a
  local server through: `--allow Net:127.0.0.1:8080` (or `Net:localhost:8080`, for loopback).
- **Redirects** (301, 302, 303, 307, 308) are followed up to 5 times, each hop checked against the
  grants and the address rules again; more is R706, and so is a redirect from `https` to `http`. The
  `authorization`, `cookie` and `proxy-authorization` headers are dropped when a redirect changes the
  host or the port.
- **Limits.** A response body over 64 MiB is R704, response headers over 64 KiB or 256 lines are
  R705, and every request has a timeout (`timeout_ms`, 30000 by default), after which `send` is
  `Err("timed out after N ms")`. A method or header that could split the request (a line break or NUL in a value, a name that is
  not a token) or a header the client writes itself (`host`, `content-length`, `transfer-encoding`,
  `connection`) is R707; the URL cannot, since parsing removes line breaks and percent-encodes the
  rest. The client asks for `accept-encoding: identity` and never decompresses, so a small body
  cannot expand.
- **Secrets stay out of traces.** A trace keeps the values of `authorization`, `proxy-authorization`,
  `cookie` and `set-cookie` headers, and a URL with a user name or password, only as their SHA-256
  (`{"$redacted":"sha256:..."}`). A response that sets a cookie is W701 when recorded, and R700 when
  a replay needs it. `--fakes` matches a call by its method, URL and body, not its headers, so a
  recorded trace answers a test whatever key it sends.
- **`drics test` does not grant `Net`**: a test that needs it is E440 unless `--allow` grants the
  hosts or `--fakes` answers the calls from a trace.
- **Text.** `http.text(resp)` (0.9.20) gives the body as text: strict UTF-8, or an `Err` such as
  `"http: the body is not text: invalid UTF-8 at byte 1"`. (`resp.body.to_str()` shows the bytes.)

```drics
import std.http

type Repo { name: Str, stars: Int }

fn repo(token: Str) -> Result<Repo, Str> uses Net {
    let mut req = http.request("GET", "https://api.example.com/repos/drics")
    req.headers.push(("authorization", "Bearer " + token))
    let resp = http.send(req)?
    if resp.status != 200 {
        return Err("status ${resp.status}")
    }
    http.json(resp.body)
}
```

**Processes** (0.9.20, RFC 0011, 8). `proc.run` is one `Proc` effect call. A child process runs
outside every rule of Drics, so `Proc` is its own label, never implied by another, and the call is
built so that the arguments a program passes cannot turn into commands:

- **No shell, ever.** The program and its arguments are a list, given to the OS as they are
  (`execve`). `;`, `|`, `$()`, backticks, quotes and newlines in an argument reach the program as
  text, and there is no function that takes a command line. A program is an absolute path or a
  bare name, looked up on the absolute entries of `PATH` (an empty or relative entry such as `.` is
  skipped, so a file in the current directory cannot stand in for `git`). A relative program such
  as `./tool`, a NUL byte, or an `env` name with `=` stops the run (R710). Put `--` before
  arguments that come from users, as in `["-l", "--", path]`, so a file named `-x` is not an option.
- **An explicit environment.** The child sees exactly `env`, which is empty by default, plus `PATH`
  only when `inherit_path` is true. It never inherits this process's environment, so secrets in
  it do not leak to children.
- **Grants.** `--allow Proc:git` looks `git` up on `PATH` when the grants are read, fixes that file,
  and says so on stderr (``note: `Proc:git` runs `/usr/bin/git` ``); `--allow Proc:/usr/bin/git`
  names it exactly. A program that is not found, or a relative path, is E444. A call of any other
  program is R015, and a literal one (`proc.command("curl", ...)`) is E702 before the run. The whole
  of `Proc` is W700: the sandbox does not apply inside child processes. In a sandboxed run the
  working directory (`dir`, or the current directory) must be inside a `File` grant for reading and
  writing, and `inherit_path` needs `Env:PATH` (R015 otherwise).
- **Limits.** `timeout_ms` (30000 by default) kills the program and everything it started, its
  whole process group, and `run` gives the output so far with `timed_out: true`, `code` 137 and
  `signal: Some(9)`. A program that exits while something it started still holds its output open
  has that process group killed too. Each of stdout and stderr is at most `max_output` bytes (16 MiB
  by default, at most 1 GiB); over it, the group is killed and the run stops (R709). `code` is the
  exit code, or 128 + the signal that ended the program, which `signal` also gives. Output is UTF-8,
  with U+FFFD for bytes that are not, and `lossy` then set.
- **Secrets stay out of traces.** The trace has the whole command and output. An argument, `env`
  value or stdin that holds a value of `secret`, or the value of an `env` variable whose name looks
  like a secret (it contains `KEY`, `TOKEN`, `SECRET`, `PASS`, `CREDENTIAL`, `AUTH`, `COOKIE`,
  `SESSION` or `PRIVATE`, in any case), is kept only as its SHA-256, and so is a stdout or stderr
  that holds one; `secret` itself is withheld. Such an output is W701 when recorded and R700 when a
  replay needs it. `--fakes` matches a call by its program and arguments.
- **`drics test` does not grant `Proc`**: a test that needs it is E440 unless `--allow` grants the
  programs or `--fakes` answers the calls.

```drics
import std.proc

fn branch(repo: Str) -> Result<Str, Str> uses Proc {
    let mut c = proc.command("git", ["rev-parse", "--abbrev-ref", "HEAD"])
    c.dir = Some(repo)
    let out = proc.run(c)?
    if out.code != 0 {
        return Err("git: ${out.stderr.trim()}")
    }
    Ok(out.stdout.trim())
}
```

`examples/proc_tool.drc` counts lines with `wc`, and its tests answer from a recorded trace.

**Servers** (0.9.21, RFC 0011, 7.3). `http.serve(addr, handler)` serves a handler that is a plain
Drics function from `http.Request` to `http.Response`, with its effects checked as usual: a pure
handler is tested by calling it, with no socket, no grant and no fake, and `drics test --props`
can throw random requests at it. `serve_state` threads a state value through the handler.

- **One request at a time, as the RFC says.** The program handles requests one after another, in
  the order they arrived, with keep-alive. The bytes are read and written alongside: one thread per
  connection, at most `max_conns` (128), reads and checks a request and waits for its response, so a
  slow client holds its own thread, not the server.
- **Listening has its own grant, and loopback is the default.** In a sandboxed run, listening needs
  `--allow Net.listen:PORT` (loopback, IPv4 and IPv6) or `Net.listen:ADDR:PORT` (that address);
  `Net` and `Net:HOST` grants are for connecting only (R015, and E443 before the run for a literal
  address). An address without a host (`"8080"`, `":0"`) is `127.0.0.1`; port 0 lets the system
  choose. **Any address that is not loopback**, `0.0.0.0` and `[::]` above all, needs a
  `Net.listen:ADDR:PORT` grant that names it, even with no `--allow` at all (R711). A host name
  other than `localhost` is an `Err`: a server binds an address, never a name. The run says
  `http.serve: listening on http://127.0.0.1:41234` on stderr.
- **Limits, on by default** (`http.limits()`, changed with `serve_with`): a request line of 8 KiB
  (else 414), a head of 64 KiB and 256 header lines (431), a body of 64 MiB (413), 30 s for a whole
  request from its first byte, which cuts off slowloris clients (408), 30 s to write a response,
  128 connections (one more gets 503 at once), 5 s of idle time and 100 requests on a kept-alive
  connection. HTTP/1.0 and `connection: close` close after one request.
- **A strict parser** (httparse, plus Drics's rules): a request with both `content-length` and
  `transfer-encoding`, two `content-length` headers (even equal ones), a `content-length` that is not
  digits, a `transfer-encoding` other than one `chunked` (501 for an unknown coding), a chunk size
  that is not strict hex, chunk data that does not end in CR LF, a bare CR or LF in the head,
  obsolete line folding, no `host` (or two) on HTTP/1.1, or a target that is not a path is refused
  with 400 and the connection closed, before the handler sees it (no request smuggling).
  `expect: 100-continue` is answered; another expectation is 417.
- **No header injection.** A response is checked before a byte is sent: a status from 200 to 599,
  header names that are tokens, values without CR, LF or NUL, and none of `content-length`,
  `transfer-encoding` and `connection`, which the server writes. A response that fails is not sent:
  the client gets a 500, and stderr says why.
- **The journal records exchanges.** Each request in (`http.next`) and response out (`http.reply`)
  is one event, so `drics replay` feeds a recorded session to the handler with no socket and
  compares every response (R016 at the first difference). The values of `authorization`, `cookie`
  and `set-cookie` (and `proxy-authorization`) are kept only as their SHA-256, both ways: a
  request that carried one is W701 when recorded and R700 when replayed. `--fakes` answers a test
  that serves with the recorded requests, then ends the server.
- **No TLS, and no signal handling.** The server speaks plain HTTP: put it behind a proxy that
  terminates TLS. Rust's standard library cannot catch SIGINT or SIGTERM without `unsafe` code or
  a crate this build does not link, so a signal ends the process at once, as for any program:
  requests in flight are dropped and a `--record` trace is not written. `max_requests` ends `serve`
  cleanly with `Ok(())` after that many exchanges, once their responses are written.

```drics
import std.http
import std.url

fn handle(n: Int, req: http.Request) -> (Int, http.Response) {
    if req.method == "POST" and url.path(req.url) == "/hits" {
        return (n + 1, http.respond(201, "hit ${n + 1}"))
    }
    (n, http.respond(200, "${n} hits"))
}

fn main() -> Result<Unit, Str> uses Net {
    http.serve_state("127.0.0.1:8080", 0, handle)
}

test "a post counts" {
    let (n, resp) = handle(0, http.request("POST", "/hits"))
    expect n == 1 and resp.status == 201
}
```

`programs/todo` is a REST API for to-dos on `serve_state`, with a pure handler, its tests, and an
end-to-end test over loopback in `tests/serve.rs`.

**TCP** (0.9.21, RFC 0011, 7.4). `tcp.connect` follows `http.send`'s rules with the same code: the
host and port must be granted in a sandboxed run (R015), the name is resolved once, every address
must be public unless a `Net:HOST:PORT` grant names that address (or `localhost`) and port (R703:
loopback, private, link-local and the metadata service, multicast, unspecified, mapped IPv6), and
the connection goes to the address that was checked. `connect_tls` always verifies the certificate.
`tcp.listen` has the server's rules (`Net.listen:`, loopback by default, R711). Every call is one
journal event; a handle is `{"$handle":["tcp.Conn",2]}` in a trace, numbered in order of creation,
so a replay hands out the same numbers. `--fakes` answers a connection by its host, port and TLS,
then its reads in order, and a read past the recorded ones is the peer closing. The bytes read and
written are recorded as they are: nothing in them is redacted.

A name `std` of your own is E613; a module that does not exist is E600 with a "did you mean"; using
`json.decode` without the import is E703, which `drics fix` corrects. Inside the standard library,
`intrinsic fn` declares a built-in that a standard function wraps; anywhere else it is E701.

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
- A parameter or local may have the name of an import, as in `fn count(codes: List<Str>)` after
  `import shop.codes`: inside its scope, `codes` is the local. Only `codes.x` there is an error (E606),
  because it could mean either; `drics fix` renames the import, `import shop.codes as codes_mod`,
  and its uses in that file. A function or type with an import's name is always E606.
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
`effects`, there is no budget. A budget may not be wider than the package's `effects` (E611). A test
that declares an effect, `test "save" uses File { ... }`, may use it whatever its module's budget,
within the package's `effects`: a test that declares an effect the package's `effects` does not have
is E617. A test that uses an effect without declaring it gets E610, whose fix and edit add `uses File`
to the test when the package allows `File`; otherwise the fix says to add it to `[package] effects`,
with no edit (without a budget, the same mistake is E003). Effect variables
(`uses e`) are allowed in every budget, since the effects they pass on are the caller's. Since 0.9.25 a package may use other packages on the same disk, `[dependencies]` with a `path`, and `[grants]` says what each may do: `"text_utils" = []` keeps it pure, checked against every effect its code writes (E270). `drics.lock`, written beside `drics.toml` by `check`, `run`, `test` and `build`, records each package's SHA-256 and the effects its code uses: new code that gains an effect stops the build (E271) until `drics update` records it, and `--locked` (for CI) fails if the lock is missing or would change (E276). `drics vendor` copies every dependency into `vendor/`, which builds then read from, checking each copy's hash (E275); `drics capabilities --deps` lists what each dependency is granted and which functions use which effects. `drics add FILE --path DIR` adds a pure package at once, with `"name" = []`; a package that needs effects is never added by a tool: it prints what the package uses and the lines a person adds after review. `drics remove FILE NAME` takes a dependency out. A dependency can also be a git commit, `csv = { git = "https://...", rev = "<40 hex digits>" }`: never a tag or branch, which can be moved (E284). It is fetched with the system's `git` into the cache (`~/.drics`, or `DRICS_HOME`), and checked against drics.lock each time it is read (E275). `--offline` never fetches (E280), and neither do `drics lsp` and `drics mcp`; `drics fetch FILE` fills the cache first. `drics semver OLD NEW` compares the `pub` API of two versions of a package and says whether the changes need a new major, minor or patch version; an effect added to a `pub` function needs a new major (E288 if the version is too small). `drics capabilities FILE --diff REV` lists every grant, budget and `uses` that grew since a git commit, and exits 1 if any did, for CI. `drics audit FILE` checks the locked dependencies against a local advisory file, `drics-advisories.toml` (yanked W277, blocked E278, vulnerable W278), and lists every granted effect and every grant wider than used (W279). `drics grant FILE NAME EFFECT...` is the only command that widens a grant: it shows what the dependency's code does with each effect and asks a person at a terminal to type the dependency's name. Registry sources come later (E612).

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

A program that imports standard modules gets a row for each of them too (`std.json`, `std.fs`,
...), with the budget `none`: they declare no budget of their own, and their effects are counted in
the functions that call them.

`examples/modules/` is this three-module shop, and `programs/loglens/` is a real program in five
modules with a pure budget for four of them.

## Running code you did not write: `--allow`

Every effect a Drics program can have is in its signatures, so Drics can tell what a program will
do before it runs it. `--allow` turns that into a sandbox:

```sh
drics capabilities agent.drc            # what does it need? (add --json for tools)
drics run  agent.drc --allow Io         # it may print, and nothing else
drics run  agent.drc --allow Io,File:./data,Env:PORT
drics test agent.drc --allow File:./fixtures
```

- **Nothing runs if the program needs more than you granted.** Drics follows the calls from `main`
  (or from each test, for `drics test`) and stops with E440, naming the missing effect and the calls
  that lead to it, such as `main → load (line 5) → read_file (line 9)`.
- **A grant can be narrow.** `File:./data` allows reading and writing only inside `./data` (after
  resolving `..` and symbolic links, a broken link included, and comparing whole parts, so
  `File:/data` does not grant `/database`), `File.read:./docs` only reading there (`read_file`,
  `fs.list`, `fs.walk`, `fs.stat`, `fs.exists`, `fs.read_bytes`, and the source of `fs.copy`) and
  `File.write:./out` only changing (`write_file`, `fs.write_bytes`, `fs.append`, `fs.make_dir`,
  `fs.remove`, `fs.remove_tree`, both paths of `fs.rename`, the target of `fs.copy`; `fs.temp_dir`
  needs the system's temporary directory) (0.9.12, RFC 0011, 3.3), `Env:PORT` allows reading only the variable `PORT` (any `Env` grant also allows `args()`; under
  it `env_vars()` has only the granted keys, and `cwd()` is refused), and
  `Net:example.com` allows only that host and its subdomains, on any port, and `Net:example.com:443`
  only on that port (0.9.19; an IPv6 host is written `Net:[::1]:8080`, and an IP address grants
  only itself); `Net` grants are for connecting, and listening needs `Net.listen:8080` (loopback
  only) or `Net.listen:0.0.0.0:8080` (that address; 0.9.21), and `Proc:git` only the file that `git` names on `PATH` when the run starts, or
  `Proc:/usr/bin/git` exactly that file (0.9.20; the whole of `Proc` is W700). `Io`, `Clock` and `Random` cannot be
  narrowed; `time.local_zone()` needs `Env` whole or `Env:TZ`
  (under `Env:TZ` it reads only `TZ`, since 0.9.15; the system's zone files need `Env` whole). Grants add up:
  `--allow File:./a,File:./b`. A literal path outside the grant, as in `read_file("/etc/passwd")`, is
  reported before the run (E442; with `File.read:` or `File.write:` grants it ends "(reading)" or
  "(writing)"); a literal URL given to `http.get` or `http.request` outside the `Net` grants is E443
  (0.9.19), and so is a literal address given to `http.serve` or `tcp.listen` outside the
  `Net.listen` grants (0.9.21), and a literal program given to `proc.command` outside the `Proc` grants is E702
  (0.9.20). Other paths, keys and URLs are checked as the program runs: the built-in refuses and the
  program stops with R015. `drics capabilities` says whether `main`
  and each test read or write files, and the narrowest grant: `File.read:PATH`.
- **Without `--allow`, nothing changes**: a program may use every effect that `main` declares.
- A misspelled grant, such as `--allow Fiel`, is E444, with a "did you mean".

This is a check on the language's own rules, not an operating-system sandbox: for code that may be
hostile, run it inside a container or VM as well (RFC 0007, "defense in depth").

## Recording and replaying a run: `--record` and `drics replay`

A Drics program can touch the outside world only by calling a built-in with an effect: `print`,
`eprint`, `read_file`, `write_file`, `now_ms`, `env_var`, and since 0.9.10 `args`, `env_vars`, `cwd`,
`read_line`, `read_stdin` and `exit` (the table above), and the intrinsics of the standard modules
(`fs.list`, `time.now`, `random.int`, ...). Functions must declare
those effects with `uses`, and nothing else in the language has one; all methods are pure. So a record
of those calls is a complete record of everything the program saw and did. Drics can write it down
and play it back:

```sh
drics run    app.drc --record trace.json     # run as usual, and write every effect call to the trace
drics replay app.drc trace.json              # run main again; every effect is answered from the trace
drics replay app.drc trace.json --check      # only say whether the run still matches the trace
drics replay app.drc trace.json --diff       # show how the output differs from the recorded output
drics test   app.drc --fakes trace.json      # answer the tests' effects from a trace
```

- **Replay touches nothing.** It reads no file, no environment variable and no clock: each call gets
  the result that was recorded. It still prints the program's output, so you can see the run again.
  It also goes through `--allow` exactly like a real run: E440 before it starts, and R015 for a path
  or key the grant refuses.
- **A changed program is caught.** If the program makes a different call, the same call with
  different arguments, one call too many or one too few, replay stops with **R016**, says which call
  (`effect call 3`), what the trace has instead, and the call path, such as
  `main → load (line 8) → read_file (line 2)`. With `--diff`, output lines are compared at the end
  instead, as a unified diff of the recorded and the replayed output.
- **Recordings as test fakes.** With `--fakes`, the tests' effects are answered from a recording:
  each call is matched by its name and arguments (`write_file` by its path), answers are used in the
  order they were recorded, and the last one is used again when they run out. Every test starts from
  the first answer. A call the trace has no answer for stops the test with **R017**. Files, the
  environment, the clock and the network are answered only from the trace, so effectful tests are
  deterministic; `print` and `eprint` (Io) still write to the terminal.
- `--record` writes the trace even when the run fails, which is when it is most useful.
- `args()`, `read_line()` and `read_stdin()` are recorded like any other call, so a replay needs
  neither the arguments nor the input. `exit(n)` is recorded too: replay ends with the same status,
  and a program that exits elsewhere, or with another status, is R016.
- In a program of several modules, each event also has `"module"`: the module of the named function
  that made the call (a function literal counts as code of the function that runs it; since 0.9.14,
  a call inside the standard library counts as its caller's, so `time.now` is `"main"`'s).
- Since 0.9.14 every draw of `std.random` is an event (`random.int` with its arguments and result),
  and so are `time.now`, `time.monotonic`, `time.sleep` (answered at once in a replay) and
  `time.local_zone`. The header also has `"seed"` (the `--seed` of the run, or `null`) and `"tzdb"`
  (the embedded tz database, `"2026f"`); a reader ignores keys it does not know, so the version stays
  1. `drics replay --seed N` refuses a trace recorded with another seed (E445). With `--fakes`, the
  draws and the clock are each one sequence, whatever arguments they are called with.
- Since 0.9.21 a server's run is its exchanges: `http.listen`, then `http.next` with each request
  received and `http.reply` with each response sent, so a replay runs the handler on the recorded
  requests with no socket and checks every response. `std.tcp` calls are events too, and a handle
  (a connection, a listener, a server) is written `{"$handle":["tcp.Conn",2]}`.
- **Secrets are redacted** (0.9.16, RFC 0011, 3.4). The result of `random.token` and
  `crypto.password_hash` is recorded as `{"$redacted":"sha256:<hex>"}`, and the password as
  `{"$redacted":"withheld"}`. The recording run warns with W701, and a replay or `--fakes` that
  needs such a result stops with R700. There is no flag that records secrets in clear. What the
  program prints is recorded as printed, so do not print a secret you want kept out of traces.

**The trace format** is JSON with a version number, one event per line so that traces diff well:

```json
{"drics_trace":1,"drics":"0.9.14","program":"app.drc","seed":null,"tzdb":"2026f","events":[
  {"call":"read_file","effect":"File","args":["data.txt"],"result":{"Ok":"a\nb\n"}},
  {"call":"print","effect":"Io","args":["lines: 2"],"result":null}
]}
```

Values are written as: `()` as `null`; Bool, Int and Str as themselves; a Float always with a `.` or
an exponent; `Some(x)`, `None`, `Ok(x)` and `Err(x)` as `{"Some": x}`, `{"None": null}`, `{"Ok": x}`
and `{"Err": x}`. `print` and `eprint` record the text they printed. A trace that cannot be read, or
has another `drics_trace` version, is **E445**.

**A trace can contain secrets.** It holds the contents of every file the program read or wrote and
the value of every environment variable it read, such as an API key. Treat a trace like the data it
records: do not commit or share one without reading it.

## Property tests from contracts: `drics test --props`

`requires` and `ensures` usually catch a bug only if some test happens to call the function with the
wrong values. `--props` looks for those values itself (RFC 0008, part A):

```sh
drics test shop.drc --props                    # after the tests, check every contract
drics test shop.drc --props --seed 7 --cases 500
drics test shop.drc --props --only line_total  # one function
drics test shop.drc --props=extreme            # also the smallest and largest Int
```

For every function with `requires` or `ensures` and no effects, Drics generates arguments from the
parameter types (200 sets by default), keeps the ones that satisfy `requires`, calls the function,
and checks `ensures` and every run-time check: overflow, division by zero, bounds, a missing key, and
the `requires` of the functions it calls. Ints start with the edge values (0, 1, -1, 100, 1,000,000)
and stay within 1,000,000 of 0, so an overflow is reported only when ordinary inputs cause it;
`--props=extreme` also tries the smallest and largest Int and any 64-bit value; strings include empty, space, digit and non-ASCII text; lists, maps, options, results,
tuples, records and enums are built from their parts, nested at most four deep. A type parameter is
tried as Int, then as Str. Simple `requires` clauses such as `n >= 0`, `lo <= hi` and
`xs.len() > 0` guide the generator.

A failure is reported with its usual code (R002 for a broken `ensures`, R003 for overflow, and so on),
**shrunk** to a small counterexample, with the command that reproduces it:

```
error[R002]: contract broken: `clamp` ensures `result >= lo and result <= hi`
 --> clamp.drc:3:13
  = note: the function itself is wrong: it returned 1
  = note: found by --props after 3 case(s) (seed 1), shrunk from clamp(424147, -7, 409331)
  = note: arguments: n = 1, lo = 0, hi = 0; result = 1
  = fix: replay with `drics test clamp.drc --props --seed 1 --only clamp`
```

With `--json`, the diagnostic also has a `counterexample` object: `source` (`"props"`), `function`,
`clause`, `args` (by parameter name, in the trace value form), `result`, `shrunk_from`, `seed`,
`cases`, `replayed` and `replay`. The seed is fixed (1 unless you give `--seed`), so every run is the
same and every failure reproduces. A function that takes more than 200,000 calls and loop iterations
for one input is **R501**. Functions with effects (**W502**), with a function-typed parameter
(**W500**), or whose `requires` no generated input satisfies (**W501**) are skipped, and the report
says so.

## Proving contracts: `drics check --prove`

With z3 installed (`DRICS_Z3`, or `z3` on `PATH`), `drics check f.drc --prove` tries to prove every
`ensures` (given the `requires`) and the `requires` of every function at each call (RFC 0008, part C):

    drics check clamp.drc --prove                  # one line per clause: proved, counterexample, unknown, unsupported
    drics check clamp.drc --prove=verbose --json   # W510 for each clause left to run time; JSON with a "prove" summary
    drics check clamp.drc --prove=safety           # also prove that no divisor is zero (E513)
    drics check clamp.drc --prove --timeout-ms 500 --only clamp

The solver handles Int (as mathematical integers: overflow is still checked at run time), Bool, Str,
Option, Result, List, records and enums, `let`, `if`, `match`, `return`, `?`, arithmetic with `/` and
`%` as Drics rounds them, and calls, by the callee's contract. A function with effects is proved too:
each call of an effectful built-in or function is a value the solver may choose (within the
callee's `ensures`), and nothing runs. A loop is not followed: the clauses inside it, and those that
depend on a variable it changes, are unsupported, and the rest of the function is still proved. So is
code around a statement the solver cannot handle (Float, a function value, a Map), which leaves only
what depends on that statement unsupported, with the reason. Every counterexample is run in the
interpreter before it is shown, so a reported one is real. It is the smallest that --prove found:
it asks again with small bounds (|n| <= 10, then 1,000, then 2^31), then shrinks the arguments as
`--props` does, replaying each. A function with effects is replayed with none: printing is only
kept, and if the replay reaches another effect the clause is `unknown` ("not replayed: the
function has effects").

    error[E510]: `clamp` does not always ensure `result >= lo and result <= hi`
     --> clamp.drc:3:13
      = note: found by --prove (z3), and confirmed by running clamp(1, 0, 0)
      = note: arguments: n = 1, lo = 0, hi = 0; result = 1
      = note: path: 5:8 `n < lo` is false
      = fix: replay with `drics check clamp.drc --prove --only clamp`

A proof removes no run-time check. Without z3, `--prove` reports W512 and every contract stays a
run-time check; plain `drics check` never looks for z3.

## Profiling: `drics run --profile` (0.9.23)

```sh
drics run app.drc --profile                      # a table of the functions on stderr
drics run app.drc --profile-out app.folded       # also folded stacks (implies --profile)
flamegraph.pl app.folded > app.svg               # or inferno-flamegraph, or speedscope
```

```text
profile: 3 function(s) called, 1.203 ms in all (instrumented; self time is in the function's own body, total time includes its callees)
       calls      self ms  self %     total ms  function
        1973        0.706    58.7        0.706  fib
           1        0.098     8.2        0.805  main
           3        0.001     0.1        0.001  twice
```

- **Instrumented**, not sampled: the interpreter notes the start and end of every call of the
  program's own functions, on the VM (and on the tree-walker for the functions that run there,
  or with `DRICS_ENGINE=tree`). The **calls** are exact and the same on every run; the **times**
  are wall-clock times and vary, and they include the profiler's small cost per call.
- **Self time** is the time in the function's own body, built-ins and function literals included;
  **total time** also counts the functions it calls, from the outermost call's start, so a
  recursive function is not counted twice. Rows are sorted by self time, the most first.
- **`--profile-out FILE`** writes one line `main;f;g N` for each call path (sorted), N the self
  time in microseconds with that path on the stack: the folded format of flame-graph tools.
- The profile is printed after a failed run too (the R-code comes after it), and after `exit`.
  The program's own output is unchanged. Only `drics run` takes it. For native binaries, build with
  `drics build -g` and use `perf record` / `perf report`, which then name `.drc` lines.

## Testing tools: `--filter`, parallel runs, `--coverage` (0.9.22)

```sh
drics test shop.drc --filter total           # only the tests whose name has `total` in it
drics test shop.drc --list                   # their names; nothing runs
drics test shop.drc -j 1                     # one test at a time (the default: one per CPU)
drics test shop.drc --coverage               # statements run, per function and per file
drics test shop.drc --coverage-out shop.lcov # the same as an lcov file (implies --coverage)
```

- **Each test runs on its own** interpreter: the seed of `Random`, the `--clock` (since 0.9.22 it
  starts again at the given instant for each test), the `--fakes` answers, handles and output all
  start afresh, so a test gives the same result alone (`--filter`) as among the others.
- **Parallel by default**: one thread for each CPU the process may use (`-j N` to choose, `-j 1` for
  one at a time); results are printed in the order the tests are written, so the output is the
  same with any `-j`. `drics mcp` runs its tests with `-j 1`.
- **`--filter TEXT`** keeps the tests whose name, as printed (`lib: t` for another module's), has
  `TEXT` in it; the totals then say `, N filtered out`. **`--list`** prints `test NAME` for each, or,
  with `--json`, `{"tests":[{"kind":"test","name":...,"file":...,"line":...}]}`.
- **`--coverage`** counts statements: every statement in the bodies of the program's own functions
  (and of the function literals in them), and every `match` arm whose body is an expression. The
  functions of `std.*` modules, the tests and contracts are not counted, nor `--props` runs. The
  counting is done by the tree-walker, the reference interpreter (the run is slower; the VM is not
  used while it is on). The summary comes after the totals: `coverage (statements, run on the
  tree-walker): 5 of 8 (62.5%)`, then each file and each function with the lines not run. With
  `--json` it is one object on the last line, `{"coverage":{"unit":"statement","engine":"tree",
  "statements":8,"covered":5,"files":[{"file","statements","covered","functions":[{"name","line",
  "calls","statements","covered","missed_lines"}]}]}}`. `--coverage-out FILE` writes the `lcov`
  tracefile format: `SF`, `FN`/`FNDA` (calls), `FNF`, `FNH`, `DA` (for each line, the most times a
  statement on it ran), `LF`, `LH`.

## API documentation and doc tests: `drics doc`, `drics test --doc` (0.9.22)

```drics
//! A module's documentation: `//!` lines at the top of the file.

/// The total of `prices`, less `percent` off. Markdown: paragraphs, `- ` lists, `code`, fences.
///
/// ```drics
/// expect money.total([1000, 500], 10) == 1350
/// ```
pub fn total(prices: List<Int>, percent: Int) -> Int
    requires percent >= 0 and percent <= 100
{
    prices.sum() - prices.sum() * percent / 100
}
```

```sh
drics doc money.drc -o api                    # api/index.html and api/money.html (default dir: doc)
drics doc money.drc --format md -o api        # the same as Markdown
drics doc std -o docs/api                     # the standard library (std.NAME for one module)
drics test money.drc --doc                    # run the ```drics blocks of the doc comments
drics test std --doc --verbose                # the standard library's examples
```

- A **doc comment** is `///` lines directly above a `fn`, `type` or `enum` (`////` is a plain
  comment), and `//!` lines at the top of a file document the module. To the lexer, checker and
  `drics fmt` they are ordinary comments.
- **Pages**: one per module and an index, static HTML with no JavaScript (a small inline stylesheet;
  readable without it), or Markdown. Every `pub` item in source order: a function's signature, with
  its `uses`, `requires` and `ensures`, "Effects: pure" or the list, the number of contracts and its
  line; a record's fields; an enum's variants. Private items are left out. A program that does not
  check is not documented (status 1). A program of modules gives a page for each of its modules.
- **Doc tests**: each fenced block tagged `drics` is a program that imports the documented module
  (`import M` is added unless the block has it), so it sees the module's `pub` API as a user does.
  A block with a top-level `fn`, `pub`, `test`, `type` or `enum` line is a whole file, whose tests
  run; any other block is the body of one test (its `import` lines go above it), which gets the
  `uses` that E003 says it needs. `drics no-run` blocks are only checked. A doc test passes when it
  checks with no error and its tests pass; it runs as `drics test` runs tests (hermetic, seeded, no
  `Net` or `Proc`). Its diagnostics give the documented file's lines. Doc tests are named
  `doc MODULE.ITEM` (`#2` for a second block, `doc MODULE` for the module's own) and printed as
  `doc NAME ... ok`. `--doc` takes `--filter`, `--list`, `-j`, `--json`, `--verbose`, `--compact`.
- The standard library's pages are checked in under `docs/api/`; `docs/api/check_api.py` (with
  `DRICS` set, as for the Book) checks that they are up to date and that every doc test of std
  passes, and so does `cargo test` (tests/doc.rs).

## Fixing mistakes automatically: `drics fix`

Where a fix is mechanical and certain, the diagnostic carries the exact edit, and `drics fix`
applies it:

```sh
drics fix prog.drc               # apply every safe fix, then check again
drics fix prog.drc --dry-run     # print the changes as a unified diff, change nothing
drics fix prog.drc --check       # exit 1 if there is something to fix (for CI)
drics fix prog.drc --code E004   # only the fixes for one code
drics fix prog.drc --edition 2026 --check   # edition migrations (0.9.25); one edition so far
```

The fixes: `let` to `let mut` (E004); a "did you mean" rename of a variable, function, method, field
or type, when exactly one name is closest (E001, E014, E015, E104, E005); `.set()` on a map to
`.insert()`; the missing `uses X` (E003), which `drics fix` follows up the chain of callers;
`.to_float()` where a Float is expected (E101); `&&` and `||` to `and` and `or` (L007); `let result`
to `let res` with its uses (E022); `rows = rows.reverse()` for a result thrown away (E032); and
`out[0] = t` to write back a changed copy (W008).
Anything that needs a choice, such as which of two equally close names you meant, the value of a
missing `else` or a missing `match` arm, or the type of an empty `Map()` (E102), gets advice but no
edit.

`drics fix` works in rounds, at most 10, until nothing changes. It keeps a round only if it lowers the
number of problems without adding a new kind; otherwise it tries the fixes one at a time and keeps each
one that helps. So it never makes a file worse.

**Editions** (0.9.25, COMPATIBILITY.md §4, pending approval). A package names its edition in
`drics.toml`, `[package] edition = "2026"`; without it, and for a lone file, it is the first
edition, 2026. `drics fix prog.drc --edition YEAR` runs the migrations of each edition after the
package's, up to YEAR, rewrites every module of the package and sets `edition` in `drics.toml`
(`--dry-run` and `--check` as above). There is one edition and no migration yet, so
`--edition 2026` changes nothing; an unknown edition is an error (exit 2), and in `drics.toml` it is
E612. See [tooling.md 12.17](docs/reference/tooling.md#1217-completion-and-editions-0925).

## Formatting: `drics fmt`

`drics fmt` lays out Drics code in one fixed style. It has no options, so every Drics file looks the
same and nobody argues about layout (docs/PLAN.md: "The formatter has no options").

```sh
drics fmt prog.drc               # rewrite the file in place
drics fmt src tests              # every .drc file under these folders
drics fmt --check examples       # change nothing; list the files that would change, exit 1 if any
drics fmt --diff prog.drc        # change nothing; print the changes as a unified diff
```

- **It never changes what a program means.** Before it writes anything, it parses its own output and
  checks that the program is the same as before and that every comment is still there, in the same
  order. If not, it leaves the file alone and says so (that would be a bug in `drics fmt`).
- **A file that does not parse is never touched.** `drics fmt` prints the error (an L- or P-code)
  and goes on with the other files, then exits with 1 (with `--check` too).
- **The standard library is formatted as std**: since 0.9.15 a file `src/std/NAME.drc` of a standard
  module is parsed as the std loader parses it, where `intrinsic fn` is allowed (`drics fmt --check
  src/std`).
- **Comments stay where they are**: a comment on its own line stays above the code below it, and a
  comment after code stays at the end of that line. Trailing comments on consecutive lines are lined
  up, one space after the longest line.
- **It keeps** the parentheses you wrote, numbers and strings exactly as written (`1_000`, `\n`),
  `x += 1`, and the field shorthand `Point { x, y }`.

The style, in brief:

| What | Rule |
|---|---|
| Indentation | 4 spaces per level |
| Line width | 100 characters. A construct goes on one line if it fits |
| Lists that do not fit | arguments, list and tuple elements, record fields and parameters go one per line, with a trailing comma. A function literal as the last argument stays on the line, and only its body breaks |
| Method chains that do not fit | one `.method()` per line, indented once; a variable keeps its first call on its line (`text.chars()`) |
| Long `and`, `or`, `+` | break before each operator, indented once (after a `-`, since a line that starts with `-` starts a new statement) |
| Blocks | the bodies of functions, tests, `for`, `while` and an `if` without `else` always break. A block with one simple statement may stay on one line elsewhere, as in `fn(x) { x + 1 }` |
| `if`/`else`, `match` | on one line only if it fits in 80 (`if`) or 60 (`match`) characters: `if n < 10 { "0" } else { "" }` |
| `match` arms | one per line, each ending with a comma |
| Records and enums | a record's fields one per line, without commas; an enum on one line if no variant holds a value (`enum Status { Open, Done }`), otherwise one variant per line with a comma |
| Contracts | each `requires` and `ensures` on its own line, indented once, with `{` on the line below them |
| Spaces | around binary operators and `=`, after commas and `:`; none inside `()` and `[]`; one inside `{ }` on one line |
| Blank lines | one between top-level items; inside blocks, runs of blank lines become one, and blank lines at the start and end of a block go |

## Typed holes: `?name` and `_`

When you, or an AI agent, do not know yet what goes somewhere, write a **hole** there instead of
guessing. A hole is `?name` (any name, for your own reference) or a bare `_`, and it can go wherever
an expression can. `drics check` reports each hole (E031) with what would fit:

```drics
type Order {
    id: Int
    total: Int
}

fn tax(o: Order) -> Int {
    o.total / 10
}

fn label(o: Order, extra: Int) -> Str uses Io {
    let n: Int = ?count
    "${n} ${extra}"
}
```

```
error[E031]: hole `?count` needs a value of type `Int`
  --> label.drc:11:18
   |
11 |     let n: Int = ?count
   |                  ^
   = note: effects allowed here: Io
   = note: in scope, best fit first: `extra: Int`, `o: Order`, `tax: Fn(Order) -> Int`
   = note: a program with a hole does not run
   = fix: fill it with one of `extra`, `o.id`, `o.total`, `tax(o)`
```

- **The expected type** comes from the code around the hole, after inference: `?x / 2` in a
  function returning `Int` is an `Int`. A hole whose value is thrown away, such as a statement on
  its own line, says so; a hole that nothing constrains says that its type is not known yet.
- **The effects allowed** are those that the code at the hole may use: the function's or test's
  `uses`, a function literal's own `uses`, or none in a contract.
- **The names in scope** are listed with their types, best fit first: those of exactly the expected
  type, then those that can give one (a record with a field of that type, an `Option`, `Result`,
  `List` or `Map` of it, a function that returns it), then the rest.
- **Suggestions**: up to 5 expressions of exactly the expected type: a variable, a field of a
  variable (`o.total`), or a call of a function whose arguments are all in scope and whose effects
  are allowed (`tax(o)`).
- With `--json`, the diagnostic has a `"hole"` object: `name` (`null` for `_`), `expected_type`
  (`null` if unknown), `value_used`, `effects`, `in_scope` (each with `name`, `type`, `kind`:
  `parameter`, `variable`, `function` or `result`, and `match`: `exact`, `produces` or `other`),
  `suggestions` and `candidates` (how many there are in all). When there is exactly one candidate,
  the diagnostic also has an edit, `fill-hole`. `drics fix` applies it only when asked with
  `--code E031`, never by default, since the one value of the right type may still be the wrong one.
- **A program with a hole never runs**: `run`, `test` and `replay` stop at the check, like for any
  other error.
- `?name` is one token: a `?` with a name right after it, with no space. `x?` (the `?` operator) and
  a `?` at the start of a line that continues the line above are unchanged. `_` stays the wildcard
  in patterns, and `let _ = x` still binds; only `_` where a value is expected is a hole.

## Native binaries: `drics build` (early stage)

`drics build app.drc -o app` compiles a program to a native binary: it writes C and runs the system C
compiler. It compiles all ten speed-suite programs; see bench/perf/RESULTS.md for how long each
takes against the same program in Rust. This is [RFC 0010](rfcs/0010-native-backend.md)
(approved): stage 1 in 0.9.5, stage 2, the memory model, in 0.9.6, and stage 3, maps, closures
and generic functions, in 0.9.7. It is an early stage that compiles only a subset of the language.
Nothing else changes: `drics run` and `drics test` still run the VM, and they need no C compiler.

```sh
drics build bench/perf/progs/fib.drc -o fib   # C compiler at -O2 by default
./fib                                         # 1964180, as `drics run` prints
drics build app.drc -O0                       # -O0 to -O3; without -o, the binary is `app`
drics build app.drc --emit-c                  # write app.c instead, with no C compiler needed
drics build app.drc --release                 # the release profile: see contracts below
drics build -g -O0 app.drc -o app             # with debug information: gdb, lldb and perf show .drc lines
```

- **Debug information, `-g` (0.9.23).** `drics build -g` writes a `#line N "app.drc"` directive
  (standard C) before the C of every instruction and every function, and passes `-g` to the C
  compiler, so its DWARF line table maps the machine code to `.drc` files and lines: `gdb ./app`
  then `break app.drc:12`, `bt` and `list` show Drics lines (the frames are named after the C
  functions, `drc_f0`, ..., for now), and `perf report` and sanitizers name them too. Without `-g`
  the C and the binary are as before. A `-g` build is reproducible: the working directory is mapped
  to `.` in the debug information (`-fdebug-prefix-map`), so the same command gives the same bytes in
  any directory; the `.drc` paths are recorded as written on the command line. Debug information
  makes the binary much larger (it also keeps the run-time library's), and `-O0 -g` steps line by
  line best. Run-time errors (R-codes) name their `.drc` file, line and column with or without
  `-g`: each message is rendered when the program is built, as `drics run` renders it.

- **The C compiler** is `DRICS_CC` when it is set (a command, such as `gcc-14` or `zig cc`), and
  otherwise the first of `cc`, `gcc`, `clang` and `zig cc` on the PATH. With none, `drics build`
  stops with E650, which says how to install one on each system. The build prints the compiler's
  version.
- **What it compiles so far:** Int, Float, Bool, Unit and `Str` values, `List<T>`, `Option`,
  `Result`, tuples, and the program's records and enums that have no type parameters (an enum
  may hold itself, as a tree does); functions, `if`, `match`, `if let`, `?`, `while`, `for` over a
  range, a list or a string, `break`, `continue`, `return`, `let`, `let mut` and `let` patterns;
  assignments to variables, fields and items; `print`, `eprint`, `min`, `max`, `range` and
  `from_code`; and the methods of these types (`.len()`, `.split()`, `.push()`, `.get()`,
  `.unwrap_or()`, ...). Stage 3 (0.9.7) adds `Map<K, V>` (a B-tree, in key order as on the VM),
  `Heap<T>`, `BigInt`, function literals that capture variables, named functions used as values,
  effect variables (`uses e`), the methods that take a function (`.map()`, `.filter()`,
  `.fold()`, `.any()`, `.find()`, `.sort_by()`, ...), `.sort()`, generic functions (each use with
  new types gets its own copy of the function), and contracts. Every function that `main` reaches
  must stay inside that subset: a program that uses anything else (a generic function used as a
  value, `Box`, `assert`, file and network built-ins, ...) is refused as a whole with E651, which
  names the first such construct and its place. Native code is never mixed with the VM in one
  binary.
- **Since 0.9.10** it also compiles the prelude functions `args`, `exit`, `read_line`,
  `read_stdin`, `cwd` and `env_vars` (a native binary has no sandbox, so `env_vars` is not
  narrowed); the Float methods `floor`, `ceil`, `round`, `sqrt`, `ln`, `exp`, `sin`, `cos`, `pow`
  and `fixed`; Int `pow` and `clamp`; Str `trim_start`, `trim_end`, `strip_prefix`,
  `strip_suffix`, `pad_start`, `pad_end` and `parse_float`; List `take`, `drop`, `enumerate`, `zip`
  and `concat`; and Map `entries`. Their errors are the VM's, byte for byte. `Set`, `Bytes` and the
  methods `chunks`, `windows`, `unique`, `flat_map`, `filter_map`, `group_by` and `sum_by` are
  refused with E651, which names them; run such programs with `drics run`.
- **`std.fs` is refused (0.9.12).** A native binary has no sandbox yet, so it could not honour
  `--allow` or the journal for files: every call of a `std.fs` function is E651, which names each
  one (`fs.list`, ...), as `read_file` and `write_file` already were. `std.path` is pure and builds.
- **`std.regex` is refused (0.9.13).** `drics_rt` is built from the crate's own files with `std`
  only, and does not link the `regex` crate yet, so every call of a `std.regex` function is E651
  ("std.regex needs the `regex` crate, which native code does not link"). `std.json` builds, and
  runs its Drics code, which the VM's Rust fast path is tested against.
- **`std.time` and `std.random` are refused (0.9.14).** Native code has no journal for the clock
  or the draws, no `--seed`, and does not link the `jiff` crate, so every call of either module is
  E651, which names it (`time.now`, `random.int`, ...).
- **`std.http` and `std.url` are refused (0.9.19).** Native code has no `Net` sandbox or journal and
  does not link `rustls`, and `std.url`'s parser is the Rust one the sandbox uses, so every call of
  either module is E651, which names it (`http.send`, `url.parse`, ...).
- **`std.proc` is refused (0.9.20).** Native code has no `Proc` sandbox or journal, so every call
  of `proc.run` is E651, which names it.
- **The server and `std.tcp` are refused (0.9.21).** Native code has no `Net` sandbox, listen
  grants or journal, so every call of `http.serve` and its forms, and of a `std.tcp` function, is
  E651, which names it.
- **Other built-ins that are refused:** `env_var` and `now_ms` (E651, "the built-in function
  `env_var`"), and records and enums with type parameters (E651, "the record type `Pair`"): only
  records and enums without type parameters build.
- **`std.hash` and `std.crypto` are refused (0.9.16).** `drics_rt` does not link `ring` or
  `argon2` (ring's C and assembly need its own build script), so every call is E651, which names it
  (`hash.sha256`, `crypto.password_hash`, ...).
- **Contracts by profile (stage 3):** a default (debug) build checks every `requires` and
  `ensures`, as `drics run` does, and stops with the same R001 or R002. `drics build --release`
  checks only the `requires` of `pub` functions, the promises a module makes to its callers, and
  no `ensures`; a release binary can therefore run on where `drics run` would stop.
- **Effects (stage 3):** a function value carries the effects it may use, and a call of one
  where those effects are not allowed stops with the same R012 as on the VM.
- **Memory (stage 2, 0.9.6):** each value has one owner and a reference count, as on the VM. A
  copy counts one more reference and a last use moves the value; functions borrow their
  parameters. A change in place (`xs.push(v)`, `xs[i] = v`, `p.name = s`) first copies a value
  that is shared, so a copy made before still sees the old value. Small records and tuples (up to
  four words) are plain C structs, with no count. With `DRICS_LEAK_CHECK=1`, a native binary counts
  its heap objects and, if any is left at a normal exit, says so and exits with code 3; a leak is a
  bug in `drics build`.
- **The run-time library** `libdrics_rt.a` is the interpreter's own Rust code for float formatting
  and text (`src/text.rs`, `src/rt.rs`), built by `build.rs` with the same `rustc`, `std` only.
  Every binary links it. `drics build` finds it at `DRICS_RT`, else next to the `drics`
  executable, else where `cargo build` put it, and stops with E653 when it is in none of them.
- **The same results as `drics run`:** a native binary prints the same output, and stops with the
  same run-time errors (R001 to R006, R009, R010, R012 and R013 so far), byte for byte, with the same
  message, place, fix and exit code; a `main` that returns `Err` prints the same line and exits
  with 1. Floats print exactly as the VM prints them. `tests/vm_fuzz.rs` builds random programs at
  `-O0` and `-O2` and compares them with the VM, and `tests/engines.rs` compares hand-written ones.

## Editors: `drics lsp`

`drics lsp` is a language server (LSP 3.17) on standard input and output, from the same binary as
the compiler, so the editor and `drics check` never disagree. It is the first stage of Part B of
[RFC 0012](rfcs/0012-packages-and-editor-tooling.md):

- **Diagnostics** from the real checker on the unsaved buffers, as you type: every diagnostic of
  `drics check`, with its code, its notes as related information and its advice as a `fix:` line.
  In a program of several modules, every open buffer is checked as the entry of its program, and
  other modules are read from their open buffers or from disk, so an error that an edit in
  `cart.drc` causes in `main.drc` shows up in `main.drc`, even before anything is saved; an error
  in a module that is not open is shown in that module's file.
- **Quick fixes**: every diagnostic with an edit (`drics check --json`'s `edit`) is a `quickfix`.
  Machine fixes are preferred; `likely` ones (an edit to another module's `pub` signature) and
  `fill-hole` (E031) are offered but not preferred. **Fix all** (`source.fixAll.drics`) makes
  exactly the changes `drics fix` would make, without `--likely` or `--code E031`, to the buffers.
- **Formatting** with `drics fmt`'s formatter, as one edit for the whole buffer. The client's tab
  and width options are ignored: the formatter has none. A buffer that does not parse is left as it is.
- **Hover**: for a function, its signature with `uses`, `requires` and `ensures`, its `//` comment,
  and the call path to each effect it needs (as `drics capabilities` prints it); for a variable or
  parameter, its type, inferred by the type checker when it is not written; for a record field,
  its type and record; for a type, enum or variant, its declaration; for a module name, its file,
  its budget and where the budget comes from, and the effects it declares; for a built-in, its
  signature and effect.
- **Completion** (0.9.25), on `.` and as you type: the variables and parameters in scope first,
  with the types the checker infers; the module's functions, types and variants; after `json.`,
  an imported module's `pub` items, with their signatures, effects and `///` docs; after `v.`, the
  fields of `v`'s record and the built-in methods of its type; after `uses`, the effect labels;
  types after `->` and `let x:`; and the keywords. A function whose effects are not allowed where
  you are comes last, marked "needs `uses Io`". It works with a syntax error after the cursor.
- **Go to definition** for functions, types, variants, fields, local variables and modules, across
  modules (`cart.total` opens `cart.drc` at `total`).
- **Find references** (0.9.23) to a local variable, parameter, function, type, enum, variant or
  record field: every place it is written in the program's files, `cart.total` in `main.drc` as
  well as `total` in `cart.drc`, with or without the declaration (`context.includeDeclaration`).
- **Rename** (0.9.23, with `prepareRename`) of the same names, as one `WorkspaceEdit` across the
  files of the program: the declaration, every use, qualified uses (`cart.Item`), record literals,
  and a shorthand field (`Item { name }` becomes `Item { title: name }` when the field is renamed,
  `Item { name: label }` when the variable is). The server finds the program's files from the
  buffer's own program and every other `.drc` file under its root (the folder of `drics.toml`, else
  the buffer's folder), open or not. A rename is **refused** with LSP's RequestFailed (-32803) and
  the reason, which the editor shows, when the new name is a keyword or not a name; changes the case
  of the first letter (a capital tells a type or variant from a variable); is already a function,
  type, enum, variant, import, built-in or field in the same module or record; is a variable of the
  same function (one would hide the other) or would hide, or be hidden by, a name where the renamed
  item is used; when the name is built in (`print`), in the standard library (`hex.encode`), a
  module (rename the file), or outside the root (a dependency); when a use could be a field of
  either of two records (`f().name`); and when a file of the program does not parse. Last, the
  renamed program is checked again, and a rename that would add an error is refused with that error.

Columns are counted in UTF-16 code units, as LSP asks, or in bytes when the client offers `utf-8`
(`general.positionEncodings`). Buffers are sent whole on each change.

**It is safe to open a folder you do not trust.** The server never runs program code (not `main`,
not a test, not `--props`, and never z3), never writes a file and never uses the network: it reads
the program's files, parses and checks them, and answers. Fixes and formatting are edits that the
editor applies to its buffers.

Completion puts a hole's E031 suggestions first (since 0.9.25). Not yet: incremental checking (RFC 0012's next stage). Local variables are found
by name in their function, not by block scope, so a rename of a variable refuses a new name that the
function already uses anywhere.

**Editor setup.** Any editor with a generic LSP client can start `drics lsp` for `*.drc` files:

- **VS Code**: a generic client extension, or a few lines of your own extension, that run
  `drics lsp` for the language `drics` (files `*.drc`).
- **Neovim** (0.11 and later):

  ```lua
  vim.filetype.add({ extension = { drc = "drics" } })
  vim.lsp.config("drics", { cmd = { "drics", "lsp" }, filetypes = { "drics" },
                            root_markers = { "drics.toml" } })
  vim.lsp.enable("drics")
  ```
- **Helix** (`languages.toml`):

  ```toml
  [language-server.drics]
  command = "drics"
  args = ["lsp"]

  [[language]]
  name = "drics"
  scope = "source.drics"
  file-types = ["drc"]
  roots = ["drics.toml"]
  comment-token = "//"
  language-servers = ["drics"]
  ```

## AI agents: `drics mcp`

For an agent that writes Drics, start with the **agent skill**, [docs/skill/drics/](docs/skill/drics/SKILL.md)
(0.9.25, in the Agent Skills format: copy the folder into the agent's skills directory). It gives the
loop (`drics check --json`, `drics fix`, `drics fmt`, `drics test`, `--allow` grants), points to
[Drics for models](docs/guide/drics-for-models.md), the one-file guide, and lists the traps, each with
a checked example.

`drics mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server on standard
input and output, one JSON message per line, from the same binary as the compiler (RFC 0012,
B.2). It speaks MCP 2026-07-28 (requests that carry their version in `_meta`, and
`server/discover`) and the `initialize` handshake of 2025-11-25 and earlier, which most clients
still use.

```sh
drics mcp --root .                # read-only: fix and fmt return diffs
drics mcp --root . --write        # fix and fmt may write, with `apply: true`
drics mcp --time-limit 3000 --output-limit 65536   # lower the limits (never raise them)
```

| Tool | Does | Writes |
|---|---|---|
| `check` | `drics check --json`: every diagnostic with its fix and edit | never |
| `holes` | Only the typed holes (E031), each with its type, effects, names in scope and suggestions | never |
| `capabilities` | `drics capabilities --json`: what `main` and each test need, and why | never |
| `explain` | An error code's row of docs/reference/diagnostics.md (every code, since 0.9.15: severity, message, fix, paragraph), then its row of the diagnostics table below and its note if it has more than one meaning | never |
| `lookup` | A built-in's, method's or effect's signature and effect, an error code, or (with `path`) a function, type or enum of the program, with its effects and their call paths | never |
| `fix` | `drics fix` as a unified diff (`code`, `likely`) | only with `--write` and `apply: true` |
| `fmt` | `drics fmt --diff` for a file or every `.drc` file in a directory | only with `--write` and `apply: true` |
| `test` | `drics test` (`props`, `seed`), sandboxed; each test's result, the failures as JSON | never |
| `run` | `drics run`, sandboxed; `stdout`, `stderr`, the exit code | never, unless `--write` |
| `replay` | `drics replay --check` or `--diff` with a trace under the root | never |
| `prove` | `drics check --prove --json` (`only`, `timeout_ms` up to 10 s); listed only when z3 was found when the server started | never |

Every tool takes paths relative to the root, and returns structured JSON (`structuredContent`)
and a one-line summary that the server writes itself. Tools for packages (`deps`, `add_preview`)
come with packages. **No tool writes drics.toml, adds a dependency or widens a grant.**

**Security.** The server is built for code and prompts that may be hostile:

- **One root.** Every path is resolved, `..` and symbolic links included, and one outside the
  root is refused with E446. So is a program whose modules, or whose drics.toml, lie outside it.
- **Read-only unless `--write`.** Without it, `fix` and `fmt` return diffs, and `apply: true` is
  E447. `run` and `test` of a program that calls `write_file` anywhere (any module, also inside a
  `${...}`), or a function of `std.fs` that changes files, are refused before they start with
  E447, and the run's grant is `File.read:<root>` (since 0.9.12), so the sandbox refuses any
  change too. Every tool is annotated `readOnlyHint` unless
  the server can write, so clients can approve them without asking.
- **Runs grant `Io` (captured), `File` under the root and, since 0.9.14, `Random`, always
  seeded, nothing else.** A run of a program that draws gets `--seed` (the call's `seed`, else 1),
  and `drics test` seeds it itself, so an agent sees the same numbers on every call; since 0.9.16 the
secrets of `random.token` and `crypto.password_hash` still come from the OS. `allow` can narrow
  the grant (`["Io"]`, `["File:data"]`, `["File.read:docs"]`; `File.write:` only with `--write`),
  never widen it: `Clock` is not granted, and `Net`, `Env` and `Unsafe` are never
  granted, nor anything else, even when asked (E448). A program that needs more stops before it
  starts with E440, whose fix says the server cannot grant it. Paths are checked again as the
  program runs (R015), so a link out of the root is denied.
- **Every run is a child process** of `drics` with an empty environment, a time limit (10 s), an
  output limit (1 MB on each of stdout and stderr; more stops the run and is cut), and an
  address-space limit of 2.5 GB (2 GB of it is the interpreter's stack reservation, mostly never
  touched). On Linux with [bubblewrap](https://github.com/containers/bubblewrap) (`bwrap`)
  installed, the child also has no network, sees only the root and the system's read-only
  files, and cannot change an existing drics.toml or drics.lock even with `--write`. Landlock and
  seccomp need system calls that the standard library does not offer, and Drics takes no crates,
  so bubblewrap is the OS wall; where it is missing or cannot start, the server says so when it
  starts and in every run result (`os_sandbox`), and the effect check still holds. The server
  itself never opens a connection. `prove` uses the z3 found at start, never one named in the
  input.
- **Output is data.** What a program prints comes back in `stdout` and `stderr`, and what a file
  says in `diagnostics` or `diff`, never in the summary. Treat it as data, not as instructions.
- The server logs each call (the tool, its paths, the time and the result code; never file
  contents) to standard error.

**Client setup.** Claude Code:

```sh
claude mcp add drics -- drics mcp --root .
```

Any other MCP client that starts stdio servers takes the same command, usually as JSON:

```json
{
  "mcpServers": {
    "drics": { "command": "drics", "args": ["mcp", "--root", "/path/to/project"] }
  }
}
```

## Hardening: the parser fuzz campaign and the security review (0.9.24)

`tests/parser_fuzz.rs` fuzzes every parser, using std only: std.json, std.csv, std.url, std.time
(RFC 3339 and `time.format` patterns), std.base64, std.hex, std.regex, std.cli, the server's HTTP
request parser, the client's response parser and the `--allow` grant parser. It feeds them
structure-aware mutations of valid inputs and random bytes, and checks for no panic and no hang (a
watchdog stops any input over 10 s). It also checks that the tree-walker and the VM print the same,
and so does std.json's Drics reference. Native code built with AddressSanitizer,
UndefinedBehaviorSanitizer and LeakSanitizer must print the same for json, csv and cli. And the
round-trip laws must hold (`decode(encode(v)) == v`, a request or response written back reads the
same, a response reads the same whatever the size of each read). `cargo test` runs a short fixed
campaign; `DRICS_PFUZZ_SECS=600 DRICS_PFUZZ_TARGET=json DRICS_PFUZZ_NATIVE=1 cargo test --release
--test parser_fuzz -- --nocapture` runs a long one (bench/timers/PARSER_FUZZ.md).

The 0.9.24 campaign found three faults in the HTTP client's response parser, each fixed with a
regression test:
- a status from `000` to `099` was accepted;
- a head that went past the limit was refused with a different message depending on how its bytes
  arrived;
- the trailers of a chunked response had no limit in all, so endless short trailer lines were read
  until the timeout.

It also found that `drics run app.drc -- --help` printed drics' own usage, where `--help` after `--`
belongs to the program.

docs/security/REVIEW-0.9.24.md is an **internal** review of the Net, Proc, File and Env sandbox
code. It stands in for the external review that RFC 0011 asks for, which is still to be done. It
found and fixed four more gaps:
- a link outside a `File` grant that points into it can no longer be removed, renamed over, or
  inspected by `fs.stat` and `fs.exists` unless the link's own place is granted too;
- `proc.run` ends the background processes a program left behind;
- `fs.walk` cannot be led out of its grant by a directory swapped for a link while it runs;
- `::ffff:0:a.b.c.d` is judged by its IPv4 address.

It leaves one open: Ctrl-C to drics does not reach a running child.

## Diagnostics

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

## What the prototype does not do yet

This is an interpreter for testing the design, not the real compiler. It does not yet have:

- **Complete static types**: every type is checked before running, but where the prototype cannot
  infer a type yet it falls back to not checking rather than report a false error. It does not
  look inside a method call on a value whose type is still unknown at that point (such as the
  parameter of a function literal that nothing has fixed yet), or the iteration of such a value.
  An enum counts as `Eq` when one of its variants holds no function; comparing the others stops
  the program (R006).
- **A package registry and traits**: packages come from a path or a git commit (see
  [modules.md](docs/reference/modules.md)); there is no public registry yet, no user-defined traits
  (only the bounds `Eq`, `Ord` and `Key`), no enums as map keys, and no fixed-width integers such
  as `I32`.
- **Concurrency in the language, web or mobile targets**: these come in later phases of
  [the plan](docs/PLAN.md). The HTTP server runs each connection on its own thread, and
  `drics build` compiles to native code through C (see "Native binaries" above).
- **Performance of the VM**: `drics run` is an interpreter, about CPython's speed; `drics build` is
  about Go's ([docs/BENCHMARKS.md](docs/BENCHMARKS.md)). Since 0.9.3 programs run on
  a register bytecode VM: each function is lowered, the first time it is called, to compact
  instructions with variables in numbered slots and calls resolved to function numbers. The
  tree-walking interpreter stays as the reference semantics, and runs what the VM does not lower
  (only code the checker refuses), the bodies of `test` blocks, and contracts. `DRICS_ENGINE=tree`
  runs everything on the tree-walker. `DRICS_VM_REPORT=1` prints, as each function is lowered,
  its size or the reason it runs on the tree-walker. Both engines must give the same output and
  the same errors; `bench/perf/diff_engines.py`, `tests/engines.rs` and the random programs of
  `tests/vm_fuzz.rs` check this. Copies of lists, maps, records and variants are shared until one
  of them changes, so reading `xs[i]` or passing a list is cheap, and a map finds, adds and removes
  a key in logarithmic time. On the speed suite in [bench/perf/](bench/perf/RESULTS.md) (ten
  CPU-bound programs in Drics, Python, Rust and JavaScript) 0.9.3 is about 2.3 times as fast as
  0.9.2; `python3 -I bench/perf/run_perf.py` measures it.

## Layout

| Path | Contents |
|---|---|
| `src/lexer.rs` | Source text to tokens, including string interpolation |
| `src/parser.rs` | Tokens to a syntax tree (`src/ast.rs`) |
| `src/checker.rs` | Static checks: names, effects, mutability, exhaustiveness |
| `src/types.rs` | Static types: local bidirectional inference, generics and bounds, and the effects of function values |
| `src/interp.rs` | The interpreter, with runtime contract and safety checks: the tree-walker, the reference semantics |
| `src/interp/lower.rs`, `src/interp/vm.rs` | The bytecode VM: a function's syntax tree lowered to register instructions, and the loop that runs them |
| `src/builtins.rs` | Built-in functions, methods, types and effects |
| `src/diag.rs` | Error messages for people and JSON for tools, with machine-applicable edits |
| `src/sandbox.rs` | `--allow` and `drics capabilities`: what a program needs, and the grants (RFC 0007) |
| `src/fix.rs` | `drics fix`: applies the edits, checks again, and prints diffs (RFC 0007), over every module of a program |
| `src/modules.rs` | Modules (RFC 0009): the loader, cycles, the resolver that merges the modules into one program, privacy and effect budgets |
| `src/manifest.rs` | `drics.toml`: the small part of TOML that modules need, read by hand |
| `src/journal.rs` | The effect journal: `--record`, `drics replay` and `--fakes`, and the trace format |
| `src/json.rs` | A small JSON reader, and the JSON form of values used by traces and counterexamples |
| `src/testrun.rs` | `drics test`'s runner: each test on its own interpreter, on several threads, results in order (0.9.22) |
| `src/coverage.rs` | `drics test --coverage`: statement counts, the summary, JSON and lcov (0.9.22) |
| `src/profile.rs` | `drics run --profile`: calls, self and total time per function, folded stacks (0.9.23) |
| `src/doc.rs` | `drics doc` and `drics test --doc`: doc comments, the HTML and Markdown pages, doc tests (0.9.22) |
| `docs/api/` | The standard library's API documentation, written by `drics doc std`, and `check_api.py` |
| `src/props.rs` | `drics test --props`: generators, shrinking and counterexamples (RFC 0008, part A) |
| `src/prove.rs`, `src/prove/` | `drics check --prove`: SMT encoding, z3 subprocess, replayed counterexamples (RFC 0008, part C) |
| `src/fmt.rs` | `drics fmt`: the canonical formatter, and the check that it keeps the program and its comments |
| `src/lsp/` | `drics lsp` (RFC 0012, B.1): the JSON-RPC framing and writer, positions in UTF-16, diagnostics and fixes on the buffers, hover and go to definition; references and rename (`rename.rs`, 0.9.23) |
| `src/mcp/` | `drics mcp` (RFC 0012, B.2): the MCP server, its tools, and the sandboxed child process for every run |
| `src/lost.rs` | W008: changes to a copy that nothing reads |
| `src/stdurl.rs`, `src/stdhttp.rs`, `src/stdtls.rs` | `std.url`'s WHATWG parser (also used by the `Net` sandbox), `std.http`'s client with its address rules and limits, and its TLS crypto provider (0.9.19) |
| `src/stdserve.rs`, `src/stdtcp.rs` | `std.http`'s server: its connection threads, the strict request parser, the limits and the response checks; and `std.tcp`, the handles, and the rules for listening (0.9.21) |
| `examples/` | `hello.drc`, `shop.drc`, `features.drc` (the 0.2 additions), `mistakes.drc` (wrong on purpose), `http_client.drc` (std.http, tested from `http_client.trace.json`), and `modules/`, a program of three modules with effect budgets |
| `bench/` | DricsBench: the tasks for measuring how well AI models write Drics, in five languages, and every run's results ([bench/RESULTS.md](bench/RESULTS.md)) |
| `bench/perf/` | The speed suite: ten programs in Drics, Python, Rust, Go and JavaScript, `run_perf.py`, results by version, and the profile and research behind each speed-up |
| `docs/reference/` | The Drics Reference: numbered, testable rules of the language |
| `tests/language.rs` | End-to-end tests of the checker and interpreter |
| `tests/tooling.rs` | Tests of `--allow`, `drics capabilities` and `drics fix` |
| `tests/journal.rs` | Tests of `--record`, `drics replay` and `--fakes` |
| `tests/props.rs` | Tests of `drics test --props` |
| `tests/doc.rs` | Tests of `drics doc`, doc tests, `--filter`, `--list`, `-j` and `--coverage` |
| `tests/prove.rs`, `tests/smt/` | Tests of `--prove`, with z3's recorded answers |
| `tests/fmt.rs` | Tests of `drics fmt` |
| `tests/lsp.rs` | Scripted LSP sessions against `drics lsp` |
| `tests/mcp.rs` | Scripted MCP sessions against `drics mcp`, with hostile inputs |
| `tests/modules.rs` | Tests of modules, imports, `pub` and effect budgets, one small program for each code |
| `tests/http.rs` | Tests of `std.http` and `std.url` through the `drics` binary, against local servers, on both engines |
| `tests/serve.rs` | Tests of `http.serve` and `std.tcp` through the `drics` binary on loopback, port 0, on both engines, and `programs/todo` end to end |
| `tests/parser_fuzz.rs` | The parser fuzz campaign (0.9.24): every parser of std and the toolchain, on both engines and in native code with the sanitizers, with the round-trip laws |
| `docs/PLAN.md` | The language design, research and roadmap |
| `docs/REVIEW.md` | The design review: 22 findings and their fixes |
| `docs/PRODUCTION.md` | The production plan: spec, testing, security, releases, team, gates, 1.0 checklist |
| `docs/CORE_CALCULUS.md` | The formal model of effects and the theorems to prove in Lean |
| `rfcs/0000-template.md` | The template for proposing language changes |
| `.github/workflows/ci.yml` | Continuous integration: formatting, lints, tests and examples on Linux, a Windows build, and `drics capabilities --diff` on `programs/` |

## Contributing, security and license

- **Contributing:** issues and pull requests are welcome. Language changes start as an RFC from
  [rfcs/0000-template.md](rfcs/0000-template.md). AI agents working in this repository follow
  [AGENTS.md](AGENTS.md).
- **Security:** please report vulnerabilities privately, as [SECURITY.md](SECURITY.md) describes,
  not in a public issue.
- **License:** Drics is licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE).

Drics is developed by Neodrics Technologies. Hardik is its maintainer, and builds it with AI agents. Agents working in this repository follow [AGENTS.md](AGENTS.md).
