# Coming to Drics from Python

You know how to write the program; this guide shows how each Python habit is spelled in Drics, which
habits Drics turns into errors, and how to port a small program end to end. The short list of
differences is in the Book, [chapter 14](../book/14-migrating.md); read that first. Every Drics
example here is checked against the `drics` binary by `docs/reference/check_reference.py`.

## The shape of a program

| Python | Drics |
|---|---|
| indentation | braces; `drics fmt` sets the indentation |
| `def f(x: int) -> int:` (hints optional) | `fn f(x: Int) -> Int` (types required on signatures; locals inferred) |
| `x = 1`, then `x = 2` | `let mut x = 1`, then `x = 2` (`let` alone is immutable, E004) |
| `@dataclass class P: name: str` | `type P { name: Str }` |
| `class Shape` with subclasses | `enum Shape { Circle(Float), Rect(Float, Float) }` |
| module-level `LIMIT = 100` | `fn limit() -> Int { 100 }` (no globals) |
| `if __name__ == "__main__": main()` | `fn main()`, run with `drics run file.drc` |
| `f"total: {n}"` | `"total: ${n}"` (`"{n}"` is plain text, warning W005) |
| `x and y`, `not x` | the same words: `and`, `or`, `not` |
| `a if c else b` | `if c { a } else { b }` |
| `assert x > 0` | `requires x > 0` on the function, or `expect` in a test |

```drics
type Point {
    x: Int
    y: Int
}

fn manhattan(a: Point, b: Point) -> Int {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

fn main() uses Io {
    let p = Point { x: 1, y: 2 }
    let q = Point { x: 4, y: -2 }
    print("distance: ${manhattan(p, q)}") // output: distance: 7
}
```

## Errors: exceptions become `Result`

Python raises and catches. Drics returns `Result<T, E>`, and `?` passes an `Err` up to the caller,
which must itself return a `Result` with the same error type.

```python
def parse_port(text: str) -> int:
    n = int(text)               # ValueError on "abc"
    if not 0 < n < 65536:
        raise ValueError(f"port out of range: {n}")
    return n

try:
    port = parse_port(arg)
except ValueError as e:
    print(e)
```

```drics
fn parse_port(text: Str) -> Result<Int, Str> {
    let n = text.parse_int()?
    if n <= 0 or n >= 65536 {
        return Err("port out of range: ${n}")
    }
    Ok(n)
}

fn main() uses Io {
    match parse_port("8080") {
        Ok(p) => print(p),
        Err(e) => print(e),
    }
    // output: 8080
    print(parse_port("99999"))      // output: Err("port out of range: 99999")
    print(parse_port("x").is_err()) // output: true
}
```

- There is no `try`/`except` and no `raise`. A bug (an index out of range, a missing map key, an
  integer overflow, a broken contract) stops the program with an `R` code and cannot be caught.
- `?` does not convert error types. Convert first: `.map_err(fn(e) { "bad port: ${e}" })?`, or
  `.or_err("bad port")?` to replace the error with your own text.
- `text.parse_int()` trims spaces and gives `Result<Int, Str>`, so match it with `Ok`/`Err`, not
  `Some`/`None`.

```drics
fn port_or_default(text: Str) -> Int {
    match text.parse_int() {
        Some(n) => n, // error: E101
        None => 80,
    }
}
```

## `None`: `Option` instead of a nullable value

Python's `None` can turn up anywhere; Drics's `None` is one case of `Option<T>`, and the checker
makes you handle it before you use the value.

```python
def find_user(users, name):
    for u in users:
        if u.name == name:
            return u
    return None

age = find_user(users, "ann").age   # AttributeError when absent
```

```drics
type User {
    name: Str
    age: Int
}

fn find_user(users: List<User>, name: Str) -> Option<User> {
    users.find(fn(u) { u.name == name })
}

fn main() uses Io {
    let users = [User { name: "ann", age: 31 }]
    if let Some(u) = find_user(users, "ann") {
        print(u.age) // output: 31
    }
    let age = find_user(users, "bob").map(fn(u) { u.age }).unwrap_or(0)
    print(age) // output: 0
}
```

Using the `Option` as if it were the value is a check error, not a crash in production:

```drics
type User {
    name: Str
    age: Int
}

fn age_of(users: List<User>, name: Str) -> Int {
    users.find(fn(u) { u.name == name }).age // error: E005
}
```

There is no `.unwrap()` (E015). Use `match`, `if let`, `unwrap_or(default)`, or `.ok_or("why")?`
inside a function that returns a `Result`.

## Collections

| Python | Drics |
|---|---|
| `xs = [1, 2]`; `xs.append(3)` | `let mut xs = [1, 2]`; `xs.push(3)` |
| `len(xs)` | `xs.len()` (`len(xs)` is E014) |
| `xs[-1]` | `xs.last()` (an `Option`); a negative index stops the program (R005) |
| `xs[1:3]`, `xs[2:]` | `xs.slice(1, 3)`, `xs.slice_from(2)` |
| `sorted(xs)`, `sorted(xs, key=f)` | `xs.sort()`, `xs.sort_by(f)` (both return a new list) |
| `xs.sort()` (in place) | `xs = xs.sort()` |
| `sum(xs)`, `min(xs)`, `max(xs)` | `xs.sum()`, `xs.min()`, `xs.max()` (the last two are `Option`s) |
| `x in xs` | `xs.contains(x)` |
| `d = {}`; `d[k] = v` | `let mut d = Map()`; `d[k] = v` |
| `d.get(k, 0)` | `d.get_or(k, 0)`; `d.get(k)` is an `Option` |
| `d.items()` | `d.entries()`, a list of `(key, value)` tuples |
| `set()`, `s.add(x)` | `Set()`, `s.insert(x)` |
| `(1, "a")`, `t[0]` | `(1, "a")`, `t.0` |
| `[x * x for x in xs if x > 0]` | `xs.filter(fn(x) { x > 0 }).map(fn(x) { x * x })` |
| `[0] * n` | `range(0, n).map(fn(_) { 0 })` |

Two differences matter more than the spelling:

- **Values are copied.** Passing a list to a function gives it a copy; the caller's list never
  changes. There is no aliasing, so no `copy.deepcopy` either.
- **Maps keep their keys in sorted order**, not in insertion order, and `m[k]` on a missing key stops
  the program (R013), like a `KeyError` you cannot catch.

```drics
fn word_counts(text: Str) -> Map<Str, Int> {
    let mut counts = Map()
    for w in text.lower().words() {
        counts[w] = counts.get_or(w, 0) + 1
    }
    counts
}

fn main() uses Io {
    let c = word_counts("the cat saw the dog")
    print(c)             // output: {"cat": 1, "dog": 1, "saw": 1, "the": 2}
    print(c.get("bird")) // output: None
    let top = c.entries().sort_by(fn(e) { (-e.1, e.0) }).take(2)
    print(top) // output: [("the", 2), ("cat", 1)]
}
```

## Iteration

```drics
fn main() uses Io {
    let names = ["ann", "bob"]
    for (i, name) in names.enumerate() {
        print("${i}: ${name}")
    }
    // output: 0: ann
    // output: 1: bob
    for i in range(0, 3).reverse() {
        print(i)
    }
    // output: 2
    // output: 1
    // output: 0
    let mut n = 0
    while n < 100 {
        n += 37
    }
    print(n) // output: 111
    for (a, b) in [1, 2].zip(["x", "y"]) {
        print("${a}${b}")
    }
    // output: 1x
    // output: 2y
}
```

`range(a, b)` excludes `b`, as in Python, and there is no step argument. `for k in m` goes over a
map's keys in sorted order; `for c in s` over a string's characters. There is no `while ... else`,
no `for ... else`, and no `loop` (write `while true`).

## Closures

`lambda x: x + 1` is `fn(x) { x + 1 }`. A literal's body can be a whole block. It captures a copy of
the variables it uses, so the Python trick of updating an outer variable (with `nonlocal`, or by
mutating a captured list) does not exist:

```drics
fn count_long(words: List<Str>) -> Int {
    let mut n = 0
    let _ = words.map(fn(w) { n += 1 }) // error: E004
    n
}
```

Use `filter(...).len()`, `count`, or `fold` instead: `words.count(fn(w) { w.len() > 3 })`. A named
`def` inside a function becomes `let helper = fn(x: Int) -> Int { ... }`.

## Modules

A file is a module, named by its path from the root: `shop/tax.drc` is `shop.tax`. `import shop.tax`
binds the last part, `tax`, and you use its names qualified. Only `pub` items are visible outside.
There is no `from shop.tax import rate`, no `import *`, and no import cycles.

<!-- ref: as=shop/tax.drc -->
```drics
pub fn with_vat(cents: Int) -> Int {
    cents + cents * 20 / 100
}
```

<!-- ref: as=shop/main.drc -->
```drics
import tax

fn main() uses Io {
    print(tax.with_vat(1000)) // output: 1200
}
```

## Testing: `pytest` becomes `test` blocks

Tests live next to the code, in the same file, and `drics test file.drc` runs them. `expect` takes a
`Bool`; there is no `assert`. Inside a test, `?` on an `Err` or `None` fails the test with that
value.

<!-- ref: as=slug.drc -->
```drics
fn slug(title: Str) -> Str {
    title.trim().lower().words().join("-")
}

test "slug joins words with dashes" {
    expect slug("  Hello  World ") == "hello-world"
    expect slug("") == ""
}

test "parse_int in a test" {
    let n = " 42".parse_int()?
    expect n == 42
}
```

```console
$ drics test slug.drc
2 passed, 0 failed
```

`drics test --props` also tries every `requires`/`ensures` contract on generated inputs, a little
like Hypothesis. A test that needs an effect says so: `test "reads" uses File { ... }`.

## JSON: `json.loads` reads into your types

`json.loads` gives dicts, and a wrong shape shows up later as a `KeyError`. `json.decode` checks the
shape against the type you ask for and tells you where it is wrong:

```drics
import std.json

type Order {
    id: Int
    items: List<Str>
    note: Option<Str>
}

fn main() uses Io {
    let ok: Result<Order, Str> = json.decode("{\"id\": 1, \"items\": [\"pen\"]}")
    print(ok) // output: Ok(Order { id: 1, items: ["pen"], note: None })
    let bad: Result<Order, Str> = json.decode("{\"id\": \"one\", \"items\": []}")
    print(bad) // output: Err("at /id: expected Int, found Str \"one\" (line 1, column 8)")
    let o = Order { id: 2, items: [], note: Some("gift") }
    print(json.encode(o)) // output: {"id":2,"items":[],"note":"gift"}
}
```

An `Option` field may be missing; unknown keys are ignored. For JSON of unknown shape, decode into
`json.Value` and `match` on its variants.

## HTTP: `requests` becomes `std.http`

```python
r = requests.get(f"https://api.example.com/users/{uid}", headers={"authorization": f"Bearer {key}"}, timeout=5)
r.raise_for_status()
user = r.json()
```

```drics
import std.http

type ApiUser {
    id: Int
    name: Str
}

fn fetch_user(uid: Int, key: Str) -> Result<ApiUser, Str> uses Net {
    let mut req = http.request("GET", "https://api.example.com/users/${uid}")
    req.headers.push(("authorization", "Bearer " + key))
    req.timeout_ms = 5000
    let resp = http.send(req)?
    if resp.status != 200 {
        return Err("status ${resp.status}")
    }
    http.json(resp.body)
}
```

Every status is an `Ok` (the server answered); an `Err` means no answer. The client speaks HTTPS,
and refuses loopback and private addresses unless a grant names them (R703). `drics test` never
reaches the network: answer `Net` from a recorded trace with `drics test --fakes trace.json`
([Book chapter 10](../book/10-standard-library.md#stdhttp)).

## Processes: `subprocess.run` becomes `std.proc`

There is no `shell=True`, and no function that takes a command line: the program and its arguments
are a list, so `;`, `|` and `$HOME` in an argument are only characters. The child's environment
starts empty.

<!-- ref: as=echo.drc run="--allow Io,Proc:/bin/echo,File:." -->
```drics
import std.proc

fn main() uses Io, Proc {
    let c = proc.command("/bin/echo", ["a; ls | wc", "$HOME"])
    match proc.run(c) {
        Ok(out) => print(out.stdout.trim()),
        Err(e) => print(e),
    }
    // output: a; ls | wc $HOME
}
```

Any exit code is an `Ok`; check `out.code`. `c.inherit_path = true` passes `PATH` so a bare name
such as `"git"` is found; `c.dir = Some(repo)` sets the working directory.

## Effects and grants

A Python function can print, read files, read the environment or open sockets without saying so.
A Drics function lists what it does after `uses`, and the checker holds every function to its list.
The effects are `Io`, `File`, `Clock`, `Env`, `Net`, `Proc` and `Random`. A function with no `uses`
is pure: it cannot do any of them, and nothing it calls can.

```drics
fn price(cents: Int) -> Int {
    let rate = env_var("VAT_RATE").unwrap_or("20") // error: E003
    cents
}
```

The fix is to read the setting in `main` and pass the value in. `drics fix` adds a missing `uses`
when you do want the effect, and `drics capabilities file.drc` lists what a program needs. At run
time, `--allow` grants only what you name, and a program that needs more is refused before it
starts:

<!-- ref: as=hello.drc -->
```drics
fn main() uses Io, Env {
    print("hello, ${env_var("USER").unwrap_or("you")}")
}
```

```console
$ drics run hello.drc --allow Io
error[E440]: this program needs `Env`, which this run does not grant
...
  = fix: re-run with `--allow Io,Env`, or remove the call to `env_var` at line 2
```

## Traps for Python programmers

1. **`xs.sort()` or `xs.reverse()` on its own line does nothing**, because it returns a new list;
   Drics makes that error E032. Write `xs = xs.sort()`.

```drics
fn ranked(scores: List<Int>) -> List<Int> {
    let mut s = scores
    s.sort() // error: E032
    s
}
```

2. **Changing an item you took out of a list changes only your copy.** `let mut t = xs[0]`, then
   `t.done = true`, leaves `xs[0]` as it was (warning W008 when nothing reads `t` again). Write it
   back: `xs[0] = t`.
3. **Integer division rounds toward zero**: `-7 / 2` is `-3` and `-7 % 2` is `-1` (Python: `-4` and
   `1`). Ints are 64 bits and overflow stops the program (R003); use `big(n)` for Python-sized
   integers.
4. **No truthiness**: `if xs { }` is E101; write `if not xs.is_empty() { }`.
5. **No mixing of `Int` and `Float`**: `1 + 2.0` is E101. Convert with `n.to_float()`.
6. **`result` is reserved** for `ensures` (E022); call the variable `res`.
7. **Maps are sorted by key**, so printing or iterating a map does not keep insertion order.

```drics
fn main() uses Io {
    print(-7 / 2)    // output: -3
    print(-7 % 2)    // output: -1
    print(7 / 2)     // output: 3
    print(7.0 / 2.0) // output: 3.5
}
```

## Porting a small program

A script that reads `name,score` lines, skips blanks, reports bad lines and prints the average:

```python
import sys

def parse(text):
    scores = {}
    for i, line in enumerate(text.splitlines(), 1):
        if not line.strip():
            continue
        name, _, score = line.partition(",")
        if not _:
            raise ValueError(f"line {i}: missing comma")
        scores[name.strip()] = int(score)
    return scores

def average(scores):
    return sum(scores.values()) / len(scores) if scores else None

def main():
    scores = parse(open(sys.argv[1]).read())
    print(f"{len(scores)} players, average {average(scores)}")

def test_parse():
    assert parse("ann, 3\n\nbob,5") == {"ann": 3, "bob": 5}
```

The steps: give every function types; turn the `raise` into an `Err` and the `int()` into
`parse_int()` with `?`; return an `Option` where Python returned `None`; keep the file reading in
`main`, which declares `uses Io, File, Env`; and move the test into a `test` block.

<!-- ref: as=scores.txt -->
```text
ann, 3

bob,5
```

<!-- ref: as=scores.drc run="--allow Io,Env,File:." -->
```drics
fn parse(text: Str) -> Result<Map<Str, Int>, Str> {
    let mut scores = Map()
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue
        }
        let (name, score) = line.split_once(",").ok_or("line ${i + 1}: missing comma")?
        scores[name.trim()] = score.parse_int().map_err(fn(e) { "line ${i + 1}: ${e}" })?
    }
    Ok(scores)
}

fn average(scores: Map<Str, Int>) -> Option<Float> {
    if scores.is_empty() {
        return None
    }
    Some(scores.values().sum().to_float() / scores.len().to_float())
}

fn main() -> Result<Unit, Str> uses Io, File, Env {
    let path = args().get(0).unwrap_or("scores.txt")
    let scores = parse(read_file(path)?)?
    let avg = match average(scores) {
        Some(a) => a.to_str(),
        None => "none",
    }
    print("${scores.len()} players, average ${avg}") // output: 2 players, average 4.0
    Ok(())
}

test "parse skips blank lines and trims names" {
    let m = parse("ann, 3\n\nbob,5")?
    expect m.len() == 2
    expect m.get("ann") == Some(3) and m.get("bob") == Some(5)
}

test "a line without a comma is an error" {
    expect parse("ann 3") == Err("line 1: missing comma")
}
```
