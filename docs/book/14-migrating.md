# 14. Migrating from Python, JavaScript or Rust

Drics looks a lot like Rust, reads a little like Python, and behaves like neither in a few places.
This chapter collects the differences that trip people up, each with what to write instead.
Most of them are caught by `drics check`, often with a fix that `drics fix` applies.

## For everyone

### Values are copied, never shared

The biggest change. Assigning or passing a list, map or record gives the receiver its own copy.
Nothing you pass to a function can be changed by it, and there are no references or pointers.

```drics
fn add_item(xs: List<Str>) -> List<Str> {
    let mut ys = xs
    ys.push("new")
    ys
}

fn main() uses Io {
    let a = ["old"]
    let b = add_item(a)
    print(a) // output: ["old"]
    print(b) // output: ["old", "new"]
}
```

So "update in place" means: copy into a `let mut`, change it, return it, and assign the result.
Changing a copy that nothing reads afterwards is warning W008 (chapter 4).

### Methods return new values

`sort`, `reverse`, `trim`, `map` and the rest return a new value. Calling one as a statement does
nothing, so Drics makes it an error:

```drics
fn sorted(xs: List<Int>) -> List<Int> {
    let mut ys = xs
    ys.sort() // error: E032
    ys
}
```

Write `ys = ys.sort()`, or just `xs.sort()` as the last expression. Only `push`, `pop`, `insert`,
`remove` and index or field assignment change a variable in place.

### No null, no exceptions, no `unwrap`

`Option` and `Result` instead (chapter 5). There is no `unwrap()`; use `?`, `match`, `if let` or
`unwrap_or(default)`:

```drics
fn port(text: Str) -> Int {
    text.parse_int().unwrap() // error: E015
}
```

### Operators are words

`and`, `or`, `not` instead of `&&`, `||`, `!`. `drics fix` converts them.

```drics
fn ok(a: Bool, b: Bool) -> Bool {
    a && b // error: L007
}
```

There is no `++` or `--`; write `i += 1`. There is no ternary `a ? b : c`; `if` is an
expression: `if a { b } else { c }`.

### No implicit conversions

`1 + 2.0` is an error (E101). Convert with `n.to_float()` or `f.to_int()`.

### Effects are declared

A function that prints must say `uses Io` (chapter 6). This is the error you will see most in your
first hour, and `drics fix` adds the missing `uses` for you, up the chain of callers.

### Line breaks

A line that starts with `-`, `(` or `[` begins a new statement. This program returns `-1`, not
`a - 1`:

```drics
fn f() -> Int {
    let a = 10
    let b = a
    -1
}

fn main() uses Io {
    print(f()) // output: -1
}
```

To continue an expression on the next line, end the line with the operator, or wrap it in
parentheses.

### Things that do not exist

| Not in Drics | Write instead |
|---|---|
| global variables, `const` | a function with no parameters: `fn limit() -> Int { 100 }` |
| classes, methods, `impl`, traits | records and enums, plus plain functions |
| `loop { }` | `while true { }` (P009 says so) |
| `while let` | `while` with a `match` that `break`s |
| C-style `for (i = 0; ...)` | `for i in range(0, n)` |
| match guards `x if x > 0 =>` | an `if` inside the arm |
| `len(xs)` | `xs.len()` (E014 says so) |
| `x.max(y)` | `max(x, y)` |
| `n.to_string()` | `n.to_str()` (E015 suggests it) |
| `[0] * n` | `range(0, n).map(fn(_) { 0 })` |
| `assert` | `expect` in a test |
| a named `fn` inside a function | `let f = fn(x: Int) -> Int { ... }` |

## Coming from Python

- **Types on signatures.** Parameters and results are typed; locals are inferred.
- **Braces, not indentation.** Indentation is cosmetic; `drics fmt` sets it.
- **Integer division rounds toward zero**, not down. `-7 / 2` is `-3` (Python: `-4`), and `-7 % 2`
  is `-1` (Python: `1`). `7 / 2` is `3`: integer division stays integer.
- **Ints do not grow.** An `Int` is 64 bits, and overflow stops the program (R003). Use `BigInt`
  (`big(n)`) for Python-style big numbers.
- **f-strings** become `"${x}"`. A plain `"{x}"` is just text, and Drics warns when it looks like a
  forgotten `$`:

```drics
fn hello(name: Str) -> Str {
    "hi {name}" // warning: W005
}
```

- **Dicts** are `Map`s, always kept in key order, not insertion order. `m[k]` on a missing key
  stops the program (R013), like a `KeyError` you cannot catch; use `m.get(k)` or
  `m.get_or(k, default)`.
- **Truthiness does not exist.** `if xs { }` is a type error; write `if not xs.is_empty() { }`.
- **No list comprehensions.** Use `map`, `filter` and `filter_map`:

```drics
fn main() uses Io {
    let xs = [1, 2, 3, 4]
    let squares_of_evens = xs.filter(fn(x) { x % 2 == 0 }).map(fn(x) { x * x })
    print(squares_of_evens) // output: [4, 16]
}
```

## Coming from JavaScript and TypeScript

- **No `undefined`, no `null`**, and no `==` versus `===`: `==` compares values deeply, with
  types checked, so `[1, 2] == [1, 2]` is `true` and `1 == "1"` is a type error.
- **Arrow functions** become `fn(x) { x + 1 }`.
- **Objects** become records (`type`) or `Map`s. A record's fields are fixed and checked.
- **No `async` or promises.** There is no concurrency yet; every call simply returns.
- **JSON** is typed: `json.decode` reads straight into your record and reports where the shape is
  wrong (chapter 10).
- **Numbers**: `Int` and `Float` are separate types, and `0.1 + 0.2` prints
  `0.30000000000000004`, as in JavaScript.

## Coming from Rust

The syntax will feel familiar. The differences are mostly things Drics leaves out:

- **No ownership or borrowing.** Values are copied (cheaply, with sharing under the hood), so there
  are no lifetimes, `&`, `&mut`, `Box` or `clone()`.
- **Variants are bare names**: `Circle(1.0)`, not `Shape::Circle(1.0)`, and so two enums cannot
  share a variant name (E011).
- **Closures** are `fn(x) { ... }`, not `|x| ...`, and they capture copies, so they cannot change
  captured variables (E004).
- **No traits.** Generics take only the built-in bounds `Eq`, `Ord`, `Key` and `Data`.
- **`?` keeps the error type**: there is no `From` conversion, so use `map_err` or `or_err`
  (chapter 5).
- **`let result` is reserved** for `ensures` (E022); call it `res`.
- **No `unwrap`, `expect` method or `panic!`**: `expect` is a test statement, and bugs stop the
  program through run-time checks and contracts.
- **No macros**: `print(x)` is a function, `format!` is string interpolation, `vec![]` is `[]`,
  and `assert!` is `expect`.
- **`for` loops** take a list: `for i in range(0, n)`, `for (i, x) in xs.enumerate()`,
  `for k in map`.

```drics
fn total(xs: List<Int>) -> Int {
    let result = xs.sum() // error: E022
    result
}
```

## A checklist for your first program

1. Write signatures with types and `uses`.
2. Run `drics check` often. Read the `fix` line.
3. Run `drics fix` for the mechanical ones.
4. Keep effects in `main` and a few helpers; keep everything else pure and tested.
5. Run `drics fmt` before you commit.
