# Coming to Drics from Rust

The syntax will feel close to home: `fn`, `let mut`, `match`, `Option`, `Result`, `?`, generics,
`for x in`. Most of the work of porting Rust is deleting things: ownership, borrows, lifetimes,
traits, `impl` blocks, macros and integer widths are gone, and in exchange every function says
which effects it has. The short list is in the Book, [chapter 14](../book/14-migrating.md); this
guide goes idiom by idiom. Every Drics example is checked against the `drics` binary.

## The shape of a program

| Rust | Drics |
|---|---|
| `struct P { name: String }` | `type P { name: Str }` |
| `enum Shape { Circle(f64) }`, `Shape::Circle(1.0)` | `enum Shape { Circle(Float) }`, `Circle(1.0)` (bare variant names) |
| `impl P { fn area(&self) }` | a plain function `fn area(p: P) -> Float` |
| `trait Show` | none; generics take only the bounds `Eq`, `Ord`, `Key` and `Data` |
| `i32`, `u8`, `usize`, `i64` | `Int` (64-bit, overflow always stops the program); `BigInt` for any size |
| `f64` | `Float` |
| `String`, `&str` | `Str` |
| `Vec<T>`, `vec![]` | `List<T>`, `[]` |
| `HashMap`, `BTreeMap` | `Map<K, V>`, kept in key order like a `BTreeMap` |
| `HashSet` | `Set<T>` |
| `|x| x + 1` | `fn(x) { x + 1 }` |
| `x as f64` | `x.to_float()`; `f.to_int()` rounds toward zero |
| `format!("{x}")` | `"${x}"` |
| `println!("{}", x)` | `print(x)`, which needs `uses Io` |
| `assert!`, `debug_assert!` | `requires`/`ensures` contracts, `expect` in tests |
| `loop { }` | `while true { }` (P009) |
| `const LIMIT: i64 = 100;` | `fn limit() -> Int { 100 }` |

```drics
enum Shape {
    Circle(Float),
    Rect(Float, Float),
}

fn area(s: Shape) -> Float {
    match s { Circle(r) => 3.14 * r * r, Rect(w, h) => w * h }
}

fn largest<T: Ord>(xs: List<T>) -> Option<T> {
    xs.max()
}

fn main() uses Io {
    print(area(Rect(2.0, 3.0)))             // output: 6.0
    print(largest([3, 9, 2]))               // output: Some(9)
    print(largest(["b", "a"]))              // output: Some("b")
    print(largest([].map(fn(x) { x + 1 }))) // output: None
}
```

## Ownership: values are copies

There is no `&`, `&mut`, `Box`, `Rc`, `clone()` or lifetime. Assigning or passing a value gives the
receiver its own copy (shared under the hood until one side changes it), so a function cannot change
its caller's data. A `&mut self` method becomes a function that takes the value and returns the new
one:

```rust
fn add_tag(post: &mut Post, tag: &str) { post.tags.push(tag.to_string()); }
```

```drics
type Post {
    title: Str
    tags: List<Str>
}

fn add_tag(post: Post, tag: Str) -> Post {
    let mut p = post
    p.tags.push(tag)
    p
}

fn main() uses Io {
    let a = Post { title: "hi", tags: [] }
    let b = add_tag(a, "news")
    print(a.tags) // output: []
    print(b.tags) // output: ["news"]
}
```

Parameters are immutable (E004), which is the closest thing to the borrow checker: you copy into a
`let mut` to change something.

## Errors: `Result` and `?`, without `From`

`?` works as in Rust, but it never converts the error: the function's error type must be the same
one. There is no `From`, no `anyhow`, no `Box<dyn Error>`; most programs use `Str` errors and
convert at the boundary with `map_err` or `or_err`.

```rust
fn read_port(text: &str) -> Result<u16, String> {
    let n: u16 = text.trim().parse().map_err(|e| format!("bad port: {e}"))?;
    Ok(n)
}
```

```drics
fn read_port(text: Str) -> Result<Int, Str> {
    let n = text.parse_int().map_err(fn(e) { "bad port: ${e}" })?
    if n < 1 or n > 65535 {
        return Err("bad port: ${n}")
    }
    Ok(n)
}

fn main() uses Io {
    print(read_port(" 443"))  // output: Ok(443)
    print(read_port("70000")) // output: Err("bad port: 70000")
}
```

There is no `unwrap()` (E015), `expect()` method or `panic!`. A bug stops the program through the
run-time checks (index, overflow, division by zero, a missing map key) and contracts.

```drics
fn port(text: Str) -> Int {
    text.parse_int().unwrap() // error: E015
}
```

## `Option`

The same type with the same methods you use most: `map`, `and_then`, `unwrap_or`, `ok_or`, `is_some`,
`is_none`, plus `or_else(fn() { ... })`. `if let Some(x) = o { } else { }` works; `while let` and
`let ... else` do not exist. To leave a loop on `None`, match and `break`:

```drics
fn drain(xs: List<Int>) -> Int {
    let mut stack = xs
    let mut total = 0
    while true {
        let x = match stack.pop() { Some(v) => v, None => break }
        total += x
    }
    total
}

fn main() uses Io {
    print(drain([1, 2, 3])) // output: 6
}
```

## Collections and iterators

There are no lazy iterators and no `.iter()...collect()`: the methods are on the list itself, and
each returns a new list.

| Rust | Drics |
|---|---|
| `xs.iter().map(f).collect::<Vec<_>>()` | `xs.map(f)` |
| `xs.iter().filter(p).count()` | `xs.count(p)` |
| `xs.iter().sum::<i64>()` | `xs.sum()` |
| `xs.iter().enumerate()` | `xs.enumerate()`, a list of `(Int, T)` |
| `xs.iter().zip(ys)` | `xs.zip(ys)` |
| `xs.sort()` (in place) | `xs = xs.sort()` |
| `xs.sort_by_key(\|p\| p.age)` | `xs = xs.sort_by(fn(p) { p.age })` |
| `xs.windows(2)`, `xs.chunks(3)` | `xs.windows(2)`, `xs.chunks(3)` |
| `xs.get(i)` | `xs.get(i)` (an `Option`); `xs[i]` stops the program if out of range |
| `m.entry(k).or_insert(0) += 1` | `m[k] = m.get_or(k, 0) + 1` |
| `for (k, v) in &m` | `for (k, v) in m.entries()` |
| `BinaryHeap` (a max-heap) | `Heap()`, a min-heap: `pop` gives the smallest |

```drics
fn main() uses Io {
    let words = "b a c a b a".words()
    let mut counts = Map()
    for w in words {
        counts[w] = counts.get_or(w, 0) + 1
    }
    print(counts) // output: {"a": 3, "b": 2, "c": 1}
    let mut h = Heap()
    h.push(5)
    h.push(1)
    h.push(3)
    print(h.pop())                                            // output: Some(1)
    print([1, 2, 3, 4].windows(2).map(fn(w) { w[1] - w[0] })) // output: [1, 1, 1]
}
```

## Closures

`|x| x + 1` is `fn(x) { x + 1 }`. A literal captures copies, like a `move` closure of `Copy` values,
and cannot assign to them: there is no `FnMut`.

```drics
fn total(xs: List<Int>) -> Int {
    let mut sum = 0
    let add = fn(x: Int) { sum += x } // error: E004
    sum
}
```

A function that takes a function writes its type, `Fn(Int) -> Int`, and passes on the argument's
effects with an effect variable, the nearest thing to being generic over a closure's side effects:

```drics
fn apply_all(xs: List<Int>, f: Fn(Int) -> Int uses e) -> List<Int> uses e {
    xs.map(f)
}

fn main() uses Io {
    print(apply_all([1, 2], fn(x) { x * 10 })) // output: [10, 20]
    let logged = apply_all([3], fn(x) {
        print("saw ${x}")
        x
    })            // output: saw 3
    print(logged) // output: [3]
}
```

## Modules

`mod`, `use` and `pub` become: one file is one module, named by its path from the root (the
directory with a `drics.toml`, or the entry file's directory), `import a.b` binds `b`, and only
`pub` items are visible. Names are used qualified (`b.f()`); there is no `use a::b::f`, no glob, no
`pub(crate)`, and no cycles. `drics.toml` is a much smaller `Cargo.toml`: `[package]` and per-module
effect budgets; there are no dependencies yet.

<!-- ref: as=geo/units.drc -->
```drics
pub type Metres {
    v: Float
}

pub fn km(m: Metres) -> Float {
    m.v / 1000.0
}
```

<!-- ref: as=geo/main.drc -->
```drics
import units

fn main() uses Io {
    print(units.km(units.Metres { v: 2500.0 })) // output: 2.5
}
```

## Testing: `#[test]` becomes `test` blocks

<!-- ref: as=gcd.drc -->
```drics
fn gcd(a: Int, b: Int) -> Int
    requires a >= 0 and b >= 0
    ensures result >= 0
{
    if b == 0 { a } else { gcd(b, a % b) }
}

test "gcd" {
    expect gcd(12, 18) == 6
    expect gcd(7, 0) == 7
}
```

```console
$ drics test gcd.drc
1 passed, 0 failed
```

`drics test --props` runs every function's contracts on generated inputs, like `proptest`, and
`drics check --prove` asks z3 to prove them. Tests may use `?`: an `Err` fails the test.

## JSON: `serde` without derives

No `#[derive(Serialize, Deserialize)]`: any record, enum, list, map or `Option` of data types can be
decoded and encoded, and the annotated type drives `json.decode`, much like
`serde_json::from_str::<T>`:

```drics
import std.json

type Config {
    name: Str
    retries: Int
    tags: Option<List<Str>>
}

fn main() -> Result<Unit, Str> uses Io {
    let c: Config = json.decode("{\"name\": \"svc\", \"retries\": 3}")?
    print(c.retries)      // output: 3
    print(json.encode(c)) // output: {"name":"svc","retries":3,"tags":null}
    Ok(())
}
```

A field named `type_` maps to the JSON key `"type"`. Untyped JSON is `json.Value`, the
`serde_json::Value` of Drics.

## HTTP: `reqwest::blocking` becomes `std.http`

```drics
import std.http

type Release {
    tag_name: Str
}

fn latest(repo: Str, token: Str) -> Result<Str, Str> uses Net {
    let mut req = http.request("GET", "https://api.github.com/repos/${repo}/releases/latest")
    req.headers.push(("authorization", "Bearer " + token))
    req.headers.push(("user-agent", "drics"))
    let resp = http.send(req)?
    if resp.status != 200 {
        return Err("status ${resp.status}")
    }
    let r: Release = http.json(resp.body)?
    Ok(r.tag_name)
}
```

The client is blocking, HTTPS only (plain `http` needs a grant that names the host), refuses private
addresses (R703) and redirects from `https` to `http`, and keeps `authorization` out of traces.

## Processes: `std::process::Command` becomes `std.proc`

The model is the same (a program and a list of arguments, no shell); the differences are that the
command is a record you change, the environment starts empty, and running it is an effect:

```drics
import std.proc

fn rustc_version() -> Result<Str, Str> uses Proc {
    let mut c = proc.command("rustc", ["--version"])
    c.inherit_path = true
    c.timeout_ms = 5000
    let out = proc.run(c)?
    if out.code != 0 {
        return Err(out.stderr)
    }
    Ok(out.stdout.trim())
}
```

## Effects and grants

Rust tracks memory safety; Drics also tracks what a function does to the world. A function without
`uses` is pure: it cannot print, read a file or the clock, use the network or start a program, and
neither can anything it calls. The checker reports the first call that breaks this, with a fix:

```drics
fn checksum(data: List<Int>) -> Int {
    let t = now_ms() // error: E003
    data.sum()
}
```

`drics capabilities app.drc` lists what each function needs. At run time `--allow Io,File:./data`
grants only those effects, down to a path, host or program; `drics run --record trace.json` writes
every effect to a journal that `drics replay` and `drics test --fakes` reuse.

## Traps for Rust programmers

1. **`Shape::Circle` does not parse** (P001); write `Circle`. Variant names are global, so two enums
   cannot both have a variant `Empty` (E011).
2. **`let result = ...` is E022**: `result` is reserved for `ensures`.
3. **Method calls that return a new value do nothing as statements**: `xs.sort()` alone is E032.
4. **Match guards do not exist** (`n if n > 2 =>` is P001); put an `if` inside the arm.
5. **No `while let`**: match and `break`, as above.
6. **`x as Float` is not a cast**: `as` is an ordinary name outside `import`, so the line is three
   expressions and fails with E001. Write `x.to_float()`.
7. **No `!` and no macros**: `!x` is L007 (`not x`), and `vec![1]` gets the same L007.
8. **Overflow is never wrapping**, in debug or release: `Int` overflow stops the program (R003).

```drics
fn total(xs: List<Int>) -> Int {
    let result = xs.sum() // error: E022
    result
}
```

## Porting a small program

A function that reads `key=value` lines into settings, and a test:

```rust
use std::collections::BTreeMap;

fn parse(text: &str) -> Result<BTreeMap<String, i64>, String> {
    let mut out = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let (k, v) = line.split_once('=').ok_or(format!("line {}: missing =", i + 1))?;
        let n = v.trim().parse::<i64>().map_err(|e| format!("line {}: {e}", i + 1))?;
        out.insert(k.trim().to_string(), n);
    }
    Ok(out)
}

#[test]
fn parses() { assert_eq!(parse("a = 1\n# c\nb=2").unwrap()["b"], 2); }
```

The port: drop `&`, `.to_string()` and the turbofish; `||` becomes `or`; `format!` becomes
interpolation; `.insert` becomes `out[k] = n`; `unwrap()` in the test becomes `?`; and `assert_eq!`
becomes `expect`.

<!-- ref: as=settings.drc -->
```drics
fn parse(text: Str) -> Result<Map<Str, Int>, Str> {
    let mut out = Map()
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim()
        if line.is_empty() or line.starts_with("#") {
            continue
        }
        let (k, v) = line.split_once("=").ok_or("line ${i + 1}: missing =")?
        let n = v.parse_int().map_err(fn(e) { "line ${i + 1}: ${e}" })?
        out[k.trim()] = n
    }
    Ok(out)
}

fn main() uses Io {
    print(parse("a = 1\n# c\nb=2")) // output: Ok({"a": 1, "b": 2})
    print(parse("a"))               // output: Err("line 1: missing =")
}

test "parses" {
    let m = parse("a = 1\n# c\nb=2")?
    expect m["b"] == 2
}
```
