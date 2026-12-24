# Drics for models (prototype 0.5–0.6)

Drics (`.drc`): Rust-like syntax, value semantics, effects in signatures. Nothing unlisted exists. Full rules: [docs/reference/](../reference/index.md).

```drics
type Item { name: Str, price: Int }          // record: no methods, no `impl`, no `..spread`
enum Shape { Circle(Float), Rect(Float, Float), Empty }

fn total(items: List<Item>) -> Int           // no `uses`: pure
    requires items.len() > 0                 // contracts: after the signature, before `{`
    ensures result >= 0                      // `result` exists only here; contracts are pure
{
    let mut sum = 0                          // `let` is immutable, `let mut` is not
    for item in items { sum += item.price }  // Int overflow stops the program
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
  (toward zero). Int `/` and `%` round toward zero. No `a < b < c`.
- **Loops**: `for x in xs`, `for i in range(0, n)` (end excluded), `for k in m` (keys, sorted),
  `for c in s` (characters), `while`, `break`, `continue`. No `loop`, C-style `for`, `for (i, x)` or
  `enumerate`.
- **Functions**: parameter and return types are written, locals inferred. No return type = `Unit` (`()`). Literals: `fn(x) { x + 1 }`, not `|x|`. No named `fn` inside a function: `let sq = fn(x: Int) -> Int { x * x }`.
  Literals capture copies and cannot assign them.
- **Values are copied, never shared.** Methods return new values. Only these change a `let mut`
  variable in place: `push pop insert remove` on lists, `insert remove` on maps, `xs[i] = v`,
  `m[k] = v`, `r.field = v`. Parameters are immutable: `let mut ys = xs`.
- **Option/Result**: `Some(x) None Ok(x) Err(e)`; use `match`, `if let Some(x) = o { } else { }`, `?`,
  `unwrap_or(d)`, `.map_err(f)`, `.ok_or(e)`, `.ok()`.
- **match**: patterns are literals, `_`, names, variants, tuples, `a | b` (no binding). No guards: put
  an `if` in the arm. Variant names are global: two enums cannot share one. An arm may be a statement
  (`return x`, `continue`, `x = v`) or a block.
- **Tuples**: `(Int, Str)`, `let (a, b) = pair`, `pair.0`. Tuples and records compare field by
  field: `xs.sort_by(fn(p) { (p.age, p.name) })`. Records: `P { name: "a", age: 3 }` or `P { name, age }`.
- **Generics**: `fn largest<T: Ord>(xs: List<T>) -> Option<T>`, `type Pair<A, B> {...}`. Bounds are
  only `Eq`, `Ord` (`<`, `sort`, `min`), `Key` (map keys: Int, Str, Bool), joined with `+`.
- **Strings**: `"sum: ${a + b}"`; no string literal inside `${}`. `{` is a plain character. `\$` is a literal `$`.
  `s[i]` is a one-character `Str`; compare with `c >= "a"` or `c.code()`.
- **Line breaks**: a line starting with `-`, `(` or `[` starts a new statement.
- **Empty collections need a type**: `let mut xs: List<Int> = []`.

## Effects

`Io` (print), `File`, `Clock`, `Env`, `Net`. Without `uses` a function is pure. Declare every effect
the body needs; tests too: `test "reads" uses File { ... }`. A parameter `Fn(Int) -> Int` takes only pure functions; an
**effect variable** `uses e` gives a higher-order function the effects of its argument. A literal's
effects are **inferred** from its body; the enclosing function must still declare them.

```drics
// pure when `f` is pure: apply_all(xs, fn(x) { x * 2 })
fn apply_all(xs: List<Int>, f: Fn(Int) -> Int uses e) -> List<Int> uses e { xs.map(f) }

fn padded(xs: List<Int>) -> List<Int> uses Env {
    apply_all(xs, fn(x) { x + env_var("PAD").unwrap_or("").len() })
}

fn counts(words: List<Str>) -> Map<Str, Int> {
    let mut m: Map<Str, Int> = Map()
    for w in words { m[w] = m.get_or(w, 0) + 1 }
    m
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

## Traps

1. **`let result = ...` is E022**, also in parameters and your own tests: `result` is reserved for
   `ensures`. Use `res`.
2. **A pure method as a statement does nothing, silently**: `xs.reverse()`, `xs.sort()`, `s.trim()`
   alone on a line. Assign it: `xs = xs.reverse()`.
3. **`Ok(n) => total += n,` works from 0.6; 0.5 rejects it.** `Ok(n) => { total += n },` works in both.
4. **Changing a parameter** (`xs.push(1)`) is E004: copy it into a `let mut` first.
5. **A string literal inside `${}`** is L004: `let sep = ", "`, then `"${xs.join(sep)}"`.
6. **Not in Drics**: `|x|`, `for (i, x)`, `enumerate`, match guards, `Shape::Circle`, `unwrap()`,
   `to_string()` (use `to_str()`), `len(xs)`, `xs.min()` (fold with `min`),
   `x.max(y)` (use `max(x, y)`), `parse_float`, `const`, `loop`.
7. **Effects reach through helpers**: a helper that prints needs `uses Io`, and so does every caller.
8. **Int and Float do not mix**; Int overflow stops the program, so divide before multiplying.
