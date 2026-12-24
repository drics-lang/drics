# Drics for models (short v2, prototype 0.8.1)

Rust-like syntax, value semantics, effects in signatures. Nothing unlisted exists.

```drics
type Item { name: Str, price: Int }
enum Shape { Circle(Float), Rect(Float, Float), Empty }

fn total(items: List<Item>) -> Int     // no `uses`: pure
    requires items.len() > 0           // contracts go before `{`
    ensures result >= 0
{
    let mut sum = 0                    // `let mut` to reassign
    for item in items { sum += item.price }
    sum                                // last expression = value
}

fn area(s: Shape) -> Float {
    match s {                          // no guards; bare variant names
        Circle(r) => 3.14 * r * r,
        Rect(w, h) => w * h,
        Empty => 0.0,
    }
}

fn price_of(line: Str) -> Result<Int, Str> {
    let eq = line.index_of("=").ok_or("missing =")?
    let n = line.slice(eq + 1, line.len()).trim().parse_int()?   // Result<Int, Str>
    if n < 0 { return Err("negative: ${n}") }
    Ok(n)
}

fn show(p: Int) uses Io { print("price: ${p}") }
```

Tests: `test "name" { expect f(2) == 4 }`, with `expect`, never `assert`.

Only `fn type enum test` at top level: no imports, globals, `const`, traits, null, exceptions.

- `and or not`, never `&& || !`; write `a == (not b)`. `+=` exists, `++` does not. `+` joins strings and lists. No implicit conversion: `n.to_float()`, `f.to_int()`.
- `for x in xs`, `for (a, b) in pairs`, `for i in range(0, n)`, `for k in m` (sorted keys), `for c in s`, `while`, `break`, `continue`. No `loop`, no `enumerate`.
- Parameter and return types are written, locals inferred. Lambda: `fn(x) { x + 1 }`, never `|x|`; local function: `let sq = fn(x: Int) -> Int { x * x }`.
- Values are copied; methods return new values. In place on a `let mut`: `push pop insert remove`, `xs[i] = v`, `m[k] = v`, `r.f = v`, `m[k].push(v)`, `xs[i].f = v`. Parameters are immutable: `let mut ys = xs`.
- `Some None Ok Err`; `match`, `if let Some(x) = o { } else { }`, `?`. No `unwrap()`.
- Tuples `(a, b)`, `p.0`, `let (a, b) = p`; tuples and records compare field by field: `xs.sort_by(fn(p) { (p.age, p.name) })`. Record: `P { name: "a", age: 3 }`.
- `"sum: ${a + b}"`, no string literal inside `${}`. `s[i]` is a 1-char `Str`.
- Generic bounds: `Eq`, `Ord`, `Key`. Empty collections need a type: `let mut xs: List<Int> = []`.
- Effects `Io File Clock Env Net`: declare every one the body uses, in callers and tests too. `f: Fn(Int) -> Int uses e` with `-> R uses e` passes on f's effects.

Built-ins: `print eprint` (Io); `read_file(p) -> Result<Str, Str>`, `write_file(p, s)` (File); `now_ms()` (Clock); `env_var(k) -> Option<Str>` (Env); `range min(a, b) max(a, b) Map() from_code(n)`.

| On | Methods (no others) |
|---|---|
| Str | `len is_empty upper lower trim contains starts_with ends_with index_of slice(a, b) replace repeat split(sep) words lines chars reverse is_digit is_alpha is_space code parse_int to_str` |
| List | `len is_empty get first last contains index_of slice reverse sort sum join(sep) map filter fold(init, f) any all find count sort_by(key) push pop insert remove` |
| Map | `len is_empty get get_or(k, d) contains keys values insert remove` |
| Int, Float | `abs to_float to_int to_str` |
| Option, Result | `is_some is_none is_ok is_err unwrap_or map and_then map_err ok ok_or` |

`get first last find index_of pop` return Options; `xs[i]`, `m[k]` stop the program if missing.

Traps: `result` is reserved, use `res`. `xs.reverse()` alone does nothing: `xs = xs.reverse()`. `let mut t = xs[0]` then changing `t` leaves `xs[0]` alone. Not in Drics: `xs.min()`, `x.max(y)`, `to_string()`, `len(xs)`, `parse_float`, `xs[-1]`.
