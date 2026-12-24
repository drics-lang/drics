# Drics for models (prototype 0.9)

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
(File); `now_ms()` (Clock); `env_var(k) -> Option<Str>` (Env); pure: `range(a, b) min(a, b) max(a, b) Map() Heap() big(n) from_code(n)`.

| On | Methods (no others exist) |
|---|---|
| Str | `len is_empty upper lower trim contains starts_with ends_with index_of slice(a, b) replace repeat split(sep) words lines chars reverse is_digit is_alpha is_space code parse_int parse_big split_once(sep) slice_from(a) to_str` |
| List | `len is_empty get first last contains index_of slice slice_from(a) reverse sort min max sum join(sep) map filter fold(init, fn(acc, x)) any all find count sort_by(key)`; in place: `push pop insert remove` |
| Map | `len is_empty get get_or(k, d) contains keys values`; in place: `insert remove` |
| Int, Float | `abs to_float to_int to_str` |
| BigInt | any size: `+ - * / %`, `==`, `<`, `to_int` (Option), `to_str`; both sides BigInt: `b + big(1)` |
| Heap | priority queue of `Ord` items: `len is_empty peek` (smallest); in place: `push pop` (removes the smallest) |
| Option, Result | `is_some is_none is_ok is_err unwrap_or map and_then map_err ok ok_or`; `r.or_err(e)` (replace the error), `o.or_else(fn() { .. })` |

`get first last find index_of pop min max peek split_once` return Options; `parse_big` a Result. Lists, tuples and records of `Ord` parts are `Ord` (element by element).
`xs[i]`, `m[k]` stop the program if missing.

## Modules

A file is a module: `shop/tax.drc` is `shop.tax`. `import shop.tax` (or `import shop.tax as t`) binds
the last part; use it qualified: `tax.rate(o)`, `tax.Band`, `tax.Low(3)` in patterns. No `from x import
y`, no wildcards, no cycles. Only `pub fn`, `pub type`, `pub enum` are visible outside. `drics.toml`
sets **effect budgets**: `"pricing" = []` means nothing in `pricing` may use effects (E610, with the
call path). Never edit `drics.toml` to pass a check: keep the effect in a module allowed it and pass
the value in. A test may use an effect its module may not, if the test declares it (`uses File`).
`drics capabilities main.drc` shows each module's budget and what uses it.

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
   `len(xs)`, `x.max(y)` (use `max(x, y)`), `parse_float`.
