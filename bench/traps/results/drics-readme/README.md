# Drics (prototype 0.5)

*A programming language by Neodrics Technologies.*

Drics is a planned programming language that is meant to be easy for both people and AI to write, while
compiling to fast native code for every platform. This folder holds its prototype: a checker and
interpreter written in Rust, with no dependencies.

The prototype tests the language's core ideas before any compiler is built. See
[docs/PLAN.md](docs/PLAN.md) for the full design, the research behind it, and the roadmap, and
[docs/reference/](docs/reference/index.md) for the precise rules.

## Quick start

```sh
cargo build --release
./target/release/drics run   examples/hello.drc
./target/release/drics run   examples/shop.drc
./target/release/drics test  examples/shop.drc
./target/release/drics test  examples/features.drc       # enums, closures, maps, effect variables
./target/release/drics check examples/mistakes.drc          # see the error messages
./target/release/drics check examples/mistakes.drc --json   # the same, for tools and AI
cargo test                                                  # the prototype's own tests
```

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
| Effects are declared with `uses Io, File, Clock, Env, Net` | You and an AI can see what a function touches from its signature alone. |
| Every type is checked before the program runs | Signatures are written out; the types inside a function are inferred. `1 + 2.0`, a field typo or a wrong return type is an error from `drics check`, not a crash later. |
| No null: `Option<T>` is `Some(x)` or `None` | Missing values must be handled. |
| No exceptions: `Result<T, E>` is `Ok(x)` or `Err(e)`, with `?` | Every failure is visible in the types. |
| `match` must cover every case | Forgetting `Err` or `None` is a compile error. |
| Values are copied, not shared | Changing a list never changes another variable's list. |
| `and`, `or`, `not` instead of `&&`, `\|\|`, `!` | One readable way to write each thing. |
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
            Err(_) => return Some(s), // `continue`, `expect`, `for`, `while`, assignments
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
- In a function where the checker already found an error (such as E003), type errors wait until it
  is fixed, so one mistake is not reported twice.
- A value that is thrown away is not checked: a `match` used as a statement may have arms of
  different types, and a function literal passed as `Fn(...) -> Unit` may end in a value.

### Generics

Functions, records and enums can take type parameters, written in `<...>` after the name. A
parameter's **bounds** come from a fixed, built-in set; there are no user-defined traits:

| Bound | Allows | Types that have it |
|---|---|---|
| `T: Eq` | `==`, `!=`, and `.contains()` / `.index_of()` on `List<T>` | every type except function types and the types that hold them |
| `T: Ord` | `<` and the like, `.sort()`, `min`, `max`; implies `Eq` | Int, Float, Str and Bool, and tuples and records whose parts are all `Ord`, compared element by element or field by field in the order the fields are declared |
| `T: Key` | `Map<T, V>` keys; implies `Ord` | Int, Str and Bool |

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

**Types**: `Int` (64-bit, overflow-checked), `Float`, `Bool`, `Str`, `Unit`, `List<T>`, `Map<K, V>`,
`Option<T>`, `Result<T, E>`, `Fn(A) -> R uses E`, and your own `type` records and `enum`s.

**Functions**

| Function | Effect | Result |
|---|---|---|
| `print(value)` | Io | prints `value` and a newline |
| `eprint(value)` | Io | prints `value` and a newline to standard error |
| `read_file(path: Str)` | File | `Result<Str, Str>` |
| `write_file(path: Str, text: Str)` | File | `Result<Unit, Str>` |
| `now_ms()` | Clock | `Int` milliseconds since 1970 |
| `env_var(name: Str)` | Env | `Option<Str>` |
| `range(start: Int, end: Int)` | | `List<Int>` from `start` up to, not including, `end` |
| `min(a, b)`, `max(a, b)` | | two values of one `Ord` type: Int, Float, Str or Bool |
| `Map()` | | an empty `Map` |
| `from_code(n: Int)` | | the one-character `Str` with Unicode code point `n` |

**Methods.** Indexes count characters, not bytes, from 0. `s[i]` gives the `i`th character of a
`Str` as a one-character `Str`. `xs[i]` and `s[i]` stop the program if `i` is out of bounds (R005), `m[k]` if `k` is missing (R013); `.get()` returns an `Option` instead.

| On | Methods |
|---|---|
| `Str` | `len() -> Int`, `is_empty()`, `upper()`, `lower()`, `trim()`, `contains(s)`, `starts_with(s)`, `ends_with(s)`, `index_of(s) -> Option<Int>`, `slice(start, end) -> Str`, `replace(from, to)`, `repeat(n)`, `split(sep) -> List<Str>` (keeps empty pieces), `words()` (split on whitespace, no empty pieces), `lines()`, `chars() -> List<Str>`, `reverse()`, `is_digit()`, `is_alpha()`, `is_space()` (false for ""), `code() -> Int` (of a one-character Str), `parse_int() -> Result<Int, Str>` (allows spaces around and a leading `+` or `-`), `to_str()` |
| `List<T>` | `len()`, `is_empty()`, `get(i) -> Option<T>`, `first()`, `last() -> Option<T>`, `contains(x)`, `index_of(x) -> Option<Int>`, `slice(start, end)`, `reverse()`, `sort()` (Ints, Floats, Strs or Bools), `sum()`, `join(sep) -> Str`; with a function: `map(f)`, `filter(f)`, `fold(init, f)` where `f(acc, x)`, `any(f)`, `all(f)`, `find(f) -> Option<T>`, `count(f) -> Int`, `sort_by(f)` (stable, by the key `f` gives); changing it (needs `let mut`): `push(x)`, `pop() -> Option<T>`, `insert(i, x)`, `remove(i) -> T`, and `xs[i] = x` |
| `Map<K, V>` | keys are Int, Str or Bool, kept in sorted order. `len()`, `is_empty()`, `get(k) -> Option<V>`, `get_or(k, default)`, `contains(k)`, `keys()`, `values()`; changing it: `insert(k, v)`, `remove(k) -> Option<V>`, `m[k] = v`. `for k in m` loops over the keys |
| `Int`, `Float` | `abs()`, `to_float()`, `to_int()` (Float to Int rounds toward zero), `to_str()`. `/` and `%` on Ints round toward zero |
| `Option`, `Result` | `is_some()`, `is_none()`, `is_ok()`, `is_err()`, `unwrap_or(default)`; with a function: `map(f)` (changes the `Some` or `Ok` value), `and_then(f)` (`f` returns an `Option` / `Result`), `map_err(f)` (changes the `Err` value); `Result.ok() -> Option`, `Option.ok_or(err) -> Result` |

**Strings**: `"total: ${price * qty}"` interpolates an expression, which cannot itself contain a string
literal. A plain `{` or `}` is just a character, so `"{[()]}"` needs no escapes. `+` joins two strings.
Escapes: `\n`, `\t`, `\"`, `\\`, and `\$` for a literal `$` before `{`.

**Tests** declare the effects they need, like functions: `test "saves" uses File { ... }`. Inside a test, `?` on
an `Err` or `None` fails the test (R014), so `let n = parse(s)?` needs no `match`.

**Exit status.** `main` may return `Result<Unit, Str>`. If it returns `Err`, `drics run` prints the
error and exits with status 1. Use `eprint` for messages that belong on standard error.

## Diagnostics

Every error has a stable code, a location, and usually a suggested fix. `--json` prints the same
information as JSON, so an AI agent or editor can apply the fix directly.

| Code | Meaning |
|---|---|
| `L001`–`L008` | Lexing: number too large, unterminated string or `${`, unknown escape, string literal inside `${...}`, empty `${}`, (L006 is retired), `&&` / `\|\|` / `!` instead of `and` / `or` / `not`, unexpected character |
| `P001` | Syntax: something unexpected, saying what was expected |
| `P002` | `let` at the top level: there are no global variables |
| `P003` | A parameter without a type |
| `P004` / `P007` | Interpolation in a test name / an invalid pattern |
| `P005` | Assigning to something that is not a variable, field or element |
| `P006` | Chained comparisons such as `a < b < c` |
| `P008` | A named `fn` inside a block: use `let name = fn(...) { ... }` |
| `P009` | `loop { ... }`: write `while true { ... }` |
| `E001` / `E014` / `E015` | Unknown variable / function / method, with a "did you mean" |
| `E002` | Wrong number of arguments, or of values in an enum variant |
| `E003` | A function needs an effect that it does not declare |
| `E004` | Changing a variable that is not `mut`, or one a function literal captured |
| `E005` | Unknown type or bound, a struct with missing or unknown fields, or a field that a record or tuple does not have (`r.duraton_ms`), with a "did you mean" |
| `E006` | A contract that has a side effect |
| `E007` | `?` in a function that does not return `Result` or `Option` |
| `E008` | `result` outside an `ensures` clause |
| `E009` | A `match` that does not cover every case, naming the missing one |
| `E010` | Unknown effect name |
| `E011` | A name defined twice, or a built-in name redefined |
| `E012` | Wrong number of type arguments, as in `List` or `Map<Int>` |
| `E013` | `main` with parameters, or `main` called or used as a value |
| `E016` | Changing something that is not a variable, as in `f().x = 1` |
| `E017` | `return` in a test |
| `E018` | `ensures` on a function with no return type |
| `E019` | `break` or `continue` outside a loop |
| `E020` | `return` inside a contract |
| `E021` | `return value` in a function with no return type |
| `E022` | A variable or parameter named `result`, which is reserved |
| `E023` | An effect variable that no parameter's function type introduces, or one in a record or enum |
| `E024` | An unknown enum variant in a pattern |
| `E025` | A function value with an effect that the expected `Fn` type does not allow |
| `E026` | An enum with no variants |
| `E027` | A variant name that does not start with an uppercase letter |
| `E028` | A `Map` key type other than Int, Str or Bool |
| `E030` | A `let` pattern that may not match, as in `let (1, b) = pair`: use `if let` or `match` |
| `E029` | A name bound inside one alternative of a `\|` pattern |
| `E101` | A value of the wrong type: expected `X`, found `Y`, with a specific fix such as `.to_float()`, `.to_str()`, `.parse_int()`, `Some(x)`, `Ok(x)` or `.unwrap_or(default)`; for `?`, an error type that differs from the function's |
| `E102` | Cannot infer the type of a variable, as in `let m = Map()` with nothing that says what its keys are: add a type |
| `E103` | Calling a value that is not a function |
| `E104` | A built-in method that this type does not have, as in `5.len()`, with a "did you mean" among that type's methods |
| `E105` | A type that lacks a bound: `==` on functions, `<` on records, `T: Ord` needed for `.sort()`, `K: Key` for map keys, or a call whose type argument lacks a bound |
| `E106` | Wrong number of type arguments for a generic type, as in `Pair<Int>` for `Pair<A, B>` |
| `W001` / `W002` | A declared effect that is never used / listed twice |
| `W003` | Retired in 0.5: static types give every function value known effects (RFC 0001). The code stays reserved. The prototype reports it only where it could not infer a function value's type at all |
| `W004` | A value computed and never used, such as a stray line `-1`, or the last line of a function with no return type |
| `W005` | Text like `{total}` in a string, where `total` is a variable: interpolation is `${total}` |
| `W006` | `let xs = []` with nothing that says what the list holds, so it is a `List<Unit>`: add a type |
| `R000` | `drics run` on a program with no `main` |
| `R001` / `R002` | A `requires` (caller's fault) / `ensures` (function's fault) was broken |
| `R003` / `R004` / `R005` | Integer overflow / division by zero / index or slice out of bounds |
| `R006` | A value of the wrong type, or a wrong argument to a built-in. Checked programs no longer reach most of these; the interpreter keeps the check as a second line of defense |
| `R007` | No `match` arm matched (only possible when the checker could not see every case) |
| `R008` | A failed `expect`, showing both sides |
| `R009` | Recursion deeper than 10,000 calls |
| `R010` | A `range` of more than 10 million items, or a `repeat` that is negative or makes more than 10 million bytes |
| `R011` | A missing field |
| `R012` | A function value used an effect that the running code did not declare |
| `R013` | A map key that is not in the map |
| `R014` | `?` on an `Err` or `None` inside a test: the test fails, showing the value |

## What the prototype does not do yet

This is an interpreter for testing the design, not the real compiler. It does not yet have:

- **Complete static types**: every type is checked before running, but where the prototype cannot
  infer a type yet it falls back to not checking rather than report a false error. It does not
  look inside a method call on a value whose type is still unknown at that point (such as the
  parameter of a function literal that nothing has fixed yet), or the iteration of such a value.
  An enum counts as `Eq` when one of its variants holds no function; comparing the others stops
  the program (R006).
- **Modules and traits**: there are no imports, no user-defined traits (only the bounds `Eq`, `Ord`
  and `Key`), no enums as map keys, and no fixed-width integers such as `I32`.
- **Native code, concurrency, web or mobile**: all of these come in later phases of [the plan](docs/PLAN.md).
- **Performance**: a tree-walking interpreter is far slower than the planned compiler. Copies of lists
  and maps are shared until one of them changes, so reading `xs[i]` or passing a list is cheap.

## Layout

| Path | Contents |
|---|---|
| `src/lexer.rs` | Source text to tokens, including string interpolation |
| `src/parser.rs` | Tokens to a syntax tree (`src/ast.rs`) |
| `src/checker.rs` | Static checks: names, effects, mutability, exhaustiveness |
| `src/types.rs` | Static types: local bidirectional inference, generics and bounds, and the effects of function values |
| `src/interp.rs` | The interpreter, with runtime contract and safety checks |
| `src/builtins.rs` | Built-in functions, methods, types and effects |
| `src/diag.rs` | Error messages for people and JSON for tools |
| `examples/` | `hello.drc`, `shop.drc`, `features.drc` (the 0.2 additions), and `mistakes.drc` (wrong on purpose) |
| `bench/` | DricsBench: 40 tasks for measuring how well AI models write Drics (001–030 run on 0.1) |
| `docs/reference/` | The Drics Reference: numbered, testable rules of the language |
| `tests/language.rs` | End-to-end tests of the checker and interpreter |
| `docs/PLAN.md` | The language design, research and roadmap |
| `docs/REVIEW.md` | The design review: 22 findings and their fixes |
| `docs/PRODUCTION.md` | The production plan: spec, testing, security, releases, team, gates, 1.0 checklist |
| `docs/CORE_CALCULUS.md` | The formal model of effects and the theorems to prove in Lean |
| `rfcs/0000-template.md` | The template for proposing language changes |
| `.github/workflows/ci.yml` | Continuous integration: formatting, lints, tests and examples on three OSes |

## License

Drics is licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE).

Drics is developed by Neodrics Technologies. Hardik is its maintainer, and builds it with AI agents. Agents working in this repository follow [AGENTS.md](AGENTS.md).
