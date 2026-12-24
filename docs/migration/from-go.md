# Coming to Drics from Go

Go and Drics agree on a lot: errors are values, there are no exceptions, no classes and no
inheritance, a program is a set of plain functions and structs, `gofmt` has an equivalent
(`drics fmt`), and tests sit next to the code. The differences: `if err != nil` becomes `?`, `nil`
becomes `Option`, slices and maps are values that are copied, and every function declares its
effects. There are no goroutines. The short list is in the Book,
[chapter 14](../book/14-migrating.md); this guide goes idiom by idiom. Every Drics example is checked
against the `drics` binary.

## The shape of a program

| Go | Drics |
|---|---|
| `x := 1` | `let x = 1` (immutable); `let mut x = 1` to reassign |
| `func f(x int) int` | `fn f(x: Int) -> Int` |
| `type P struct { Name string }` | `type P { name: Str }` |
| `Name` (capitalized = exported) | `pub fn`, `pub type`, `pub enum`; names keep their case |
| `interface{ Area() float64 }` | an `enum` of the cases, and a function that matches on it |
| `switch v := s.(type)` | `match s { Circle(r) => ..., Rect(w, h) => ... }` |
| `const Limit = 100` | `fn limit() -> Int { 100 }` |
| `for i := 0; i < n; i++` | `for i in range(0, n)` |
| `for { }` | `while true { }` |
| `&&`, `\|\|`, `!` | `and`, `or`, `not` |
| `fmt.Println(x)` | `print(x)`, with `uses Io` |
| `fmt.Sprintf("%d items", n)` | `"${n} items"` |
| `defer f()` | none: release things on each path, or return a value |
| `panic(...)` | none: a bug stops the program with an `R` code; contracts state the rest |

```drics
type Rect {
    w: Int
    h: Int
}

fn area(r: Rect) -> Int {
    r.w * r.h
}

fn main() uses Io {
    let rs = [Rect { w: 2, h: 3 }, Rect { w: 1, h: 1 }]
    for i in range(0, rs.len()) {
        print("${i}: ${area(rs[i])}")
    }
    // output: 0: 6
    // output: 1: 1
}
```

## Errors: `if err != nil` becomes `?`

```go
func loadPort(s string) (int, error) {
    n, err := strconv.Atoi(strings.TrimSpace(s))
    if err != nil {
        return 0, fmt.Errorf("bad port %q: %w", s, err)
    }
    if n < 1 || n > 65535 {
        return 0, fmt.Errorf("port out of range: %d", n)
    }
    return n, nil
}
```

```drics
fn load_port(s: Str) -> Result<Int, Str> {
    let n = s.parse_int().map_err(fn(e) { "bad port \"${s}\": ${e}" })?
    if n < 1 or n > 65535 {
        return Err("port out of range: ${n}")
    }
    Ok(n)
}

fn main() uses Io {
    print(load_port(" 8080")) // output: Ok(8080)
    print(load_port("0"))     // output: Err("port out of range: 0")
}
```

`(T, error)` becomes `Result<T, E>`, which holds a value or an error, never both and never neither,
so a caller cannot use the zero `0` by forgetting the check. `?` returns the error; `map_err` is
`fmt.Errorf` with `%w`. For errors that callers tell apart (`errors.Is`), use an enum:

```drics
enum FetchError {
    NotFound(Str),
    Denied,
}

fn lookup(id: Str) -> Result<Int, FetchError> {
    if id == "" {
        return Err(Denied)
    }
    if id != "a" {
        return Err(NotFound(id))
    }
    Ok(1)
}

fn main() uses Io {
    match lookup("b") {
        Ok(n) => print(n),
        Err(NotFound(id)) => print("no ${id}"),
        Err(Denied) => print("denied"),
    }
    // output: no b
}
```

## `nil` becomes `Option`, and there are no zero values

A pointer that may be `nil` is an `Option<T>`; you cannot read the value without handling `None`.
There are no zero values either: a struct literal gives every field (E005), and an empty map
needs no `make`.

```drics
type Node {
    name: Str
    parent: Option<Str>
}

fn parent_name(n: Node) -> Str {
    match n.parent { Some(p) => p, None => "(root)" }
}

fn main() uses Io {
    print(parent_name(Node { name: "a", parent: None }))      // output: (root)
    print(parent_name(Node { name: "b", parent: Some("a") })) // output: a
}
```

```drics
type Config {
    host: Str
    port: Int
}

fn defaults() -> Config {
    Config { host: "localhost" } // error: E005
}
```

## Slices and maps are values

In Go a slice shares its backing array and a map is a reference, so `append` and a write through a
copy can change what the caller sees. In Drics every assignment and every argument is a copy:

```go
func addOne(xs []int) []int { xs[0]++; return xs } // changes the caller's xs[0]
```

```drics
fn add_one(xs: List<Int>) -> List<Int> {
    let mut ys = xs
    ys[0] += 1
    ys
}

fn main() uses Io {
    let a = [1, 2]
    let b = add_one(a)
    print(a) // output: [1, 2]
    print(b) // output: [2, 2]
}
```

| Go | Drics |
|---|---|
| `xs = append(xs, x)` | `xs.push(x)` on a `let mut` |
| `len(xs)` | `xs.len()` (`len(xs)` is E014) |
| `xs[1:3]`, `xs[2:]` | `xs.slice(1, 3)`, `xs.slice_from(2)` |
| `sort.Ints(xs)` (in place) | `xs = xs.sort()` |
| `sort.Slice(xs, func(i, j int) bool { ... })` | `xs = xs.sort_by(fn(p) { p.age })` |
| `m := map[string]int{}` | `let mut m = Map()` |
| `v, ok := m[k]` | `m.get(k)`, an `Option`; `m.get_or(k, 0)` |
| `m[k]` (zero value if missing) | `m[k]` stops the program if missing (R013) |
| `delete(m, k)` | `m.remove(k)` |
| `for k, v := range m` (random order) | `for (k, v) in m.entries()` (sorted by key) |
| `map[string]struct{}` as a set | `Set()` |

## Iteration

```drics
fn main() uses Io {
    let mut m = Map()
    m["b"] = 2
    m["a"] = 1
    for (k, v) in m.entries() {
        print("${k}=${v}")
    }
    // output: a=1
    // output: b=2
    for (i, c) in "hé".chars().enumerate() {
        print("${i} ${c}")
    }
    // output: 0 h
    // output: 1 é
}
```

A string's `chars()` and `for c in s` go over characters, not bytes; `s.bytes()` gives the bytes.
`range(0, n).reverse()` counts down.

## Closures

`func(x int) int { return x + 1 }` is `fn(x) { x + 1 }`. A Go closure shares the variables it
captures; a Drics one gets a copy and cannot assign to it, so the "loop variable captured by
reference" bug cannot happen, and neither can a closure-based counter:

```drics
fn count() -> Int {
    let mut n = 0
    let inc = fn() { n += 1 } // error: E004
    n
}
```

## Packages become modules

A Go package is a directory; a Drics module is one file, named by its path from the root (the
directory with `drics.toml`, which plays the part of `go.mod`). `import store.price` binds `price`;
names are used qualified (`price.total(...)`), only `pub` items are visible, and cycles are an
error, as in Go. There are no third-party dependencies yet: the standard library ships in the binary.

<!-- ref: as=store/drics.toml -->
```toml
[package]
name = "store"
version = "0.1.0"
effects = ["Io"]

[modules]
"price" = []
```

<!-- ref: as=store/price.drc -->
```drics
pub fn total(cents: List<Int>) -> Int {
    cents.sum()
}
```

<!-- ref: as=store/main.drc -->
```drics
import price

fn main() uses Io {
    print(price.total([150, 325])) // output: 475
}
```

The `[modules]` table is an effect budget: `price` may never use an effect, whatever a later edit
tries (E610).

## Testing: `go test` becomes `drics test`

<!-- ref: as=rev.drc -->
```drics
fn reverse_words(s: Str) -> Str {
    s.words().reverse().join(" ")
}

test "reverse_words" {
    let cases = [("a b c", "c b a"), ("", ""), ("  x  ", "x")]
    for (input, want) in cases {
        expect reverse_words(input) == want
    }
}
```

```console
$ drics test rev.drc
1 passed, 0 failed
```

Table-driven tests port directly. Tests run in parallel, each on its own (`-j 1` for one at a
time), `--filter NAME` picks some, and `--coverage` lists the statements no test ran.

## JSON: no struct tags

Field names are the JSON keys, so no tags are needed; `json.decode` checks types, and reports where
the input is wrong instead of leaving a zero value:

```drics
import std.json

type Event {
    kind: Str
    at_ms: Int
    user: Option<Str>
}

fn main() uses Io {
    let e: Result<Event, Str> = json.decode("{\"kind\": \"login\", \"at_ms\": 5}")
    print(e) // output: Ok(Event { kind: "login", at_ms: 5, user: None })
    let bad: Result<Event, Str> = json.decode("{\"kind\": \"login\"}")
    print(bad.is_err()) // output: true
}
```

A missing `Int` is an error, not `0`. A field named `type_` stands for the key `"type"`.

## HTTP: `net/http` becomes `std.http`

```drics
import std.http

type Status {
    ok: Bool
}

fn health(base: Str) -> Result<Bool, Str> uses Net {
    let mut req = http.request("GET", base + "/health")
    req.timeout_ms = 2000
    let resp = http.send(req)?
    if resp.status != 200 {
        return Ok(false)
    }
    let s: Status = http.json(resp.body)?
    Ok(s.ok)
}
```

A server is a plain function, `fn handle(req: http.Request) -> http.Response`, given to
`http.serve(addr, handle)`, much like an `http.HandlerFunc`; a test calls the handler with
`http.request("GET", "/health")` and needs no socket. The server listens on loopback unless a grant
names another address, and enforces limits on every request
([Book chapter 10](../book/10-standard-library.md#serving-http)). The client refuses loopback and
private addresses unless a grant names them (R703).

## Processes: `os/exec` becomes `std.proc`

`exec.Command(name, args...)` maps almost one to one, with two differences: the environment starts
empty instead of inheriting `os.Environ()`, and running is the effect `Proc`.

```drics
import std.proc

fn go_version() -> Result<Str, Str> uses Proc {
    let mut c = proc.command("go", ["version"])
    c.inherit_path = true
    let out = proc.run(c)?
    if out.code != 0 {
        return Err(out.stderr.trim())
    }
    Ok(out.stdout.trim())
}
```

A non-zero exit is an `Ok` with `out.code` set (Go returns an `*ExitError`); an `Err` means the
program did not start.

## Effects and grants

A Go function can read the environment, write files or dial out without its signature saying so.
A Drics function lists its effects (`Io`, `File`, `Clock`, `Env`, `Net`, `Proc`, `Random`) after
`uses`, and the checker holds it to them:

```drics
fn discount(cents: Int) -> Int {
    let code = env_var("PROMO").unwrap_or("") // error: E003
    cents
}
```

Read the setting in `main` and pass it in. At run time, `--allow` grants effects down to a path,
host or program (`--allow Io,File:./data,Net:api.example.com`), and `drics run --record` keeps a
journal of every effect that `drics test --fakes` replays in tests.

## Concurrency

There are no goroutines, channels or `sync` yet. What runs in parallel today: `http.send_all`
(requests), `http.serve` (connections), and `drics test` (tests). Each call otherwise returns when
it is done.

## Traps for Go programmers

1. **`m[k]` on a missing key stops the program** (R013) instead of giving a zero value; use
   `m.get_or(k, 0)`.
2. **Integer overflow stops the program** (R003) instead of wrapping. Division truncates toward
   zero, as in Go.
3. **Changing a struct you took from a slice changes a copy**, as with Go's `for _, t := range ts`
   loop variable; write it back with `ts[i] = t` (W008 warns when the change is lost).
4. **Methods that return a new value do nothing as statements**: `xs.sort()` alone is E032.
5. **No `:=` and no multiple return values**: return a tuple `(a, b)` or a record, and unpack with
   `let (a, b) = f()`.
6. **`result` is reserved** for contracts (E022).
7. **Maps iterate in key order**, so output is deterministic, but do not rely on insertion order.

```drics
type Ticket {
    id: Int
    open: Bool
}

fn close_first(ts: List<Ticket>) -> List<Ticket> {
    let mut out = ts
    let mut t = out[0]
    t.open = false // warning: W008
    out
}
```

## Porting a small program

A word-frequency tool: read a file named on the command line, count words, print the top three.

```go
func top(text string, k int) []string {
    counts := map[string]int{}
    for _, w := range strings.Fields(strings.ToLower(text)) {
        counts[w]++
    }
    words := make([]string, 0, len(counts))
    for w := range counts { words = append(words, w) }
    sort.Slice(words, func(i, j int) bool {
        if counts[words[i]] != counts[words[j]] { return counts[words[i]] > counts[words[j]] }
        return words[i] < words[j]
    })
    if len(words) > k { words = words[:k] }
    return words
}

func main() {
    data, err := os.ReadFile(os.Args[1])
    if err != nil { fmt.Fprintln(os.Stderr, err); os.Exit(1) }
    fmt.Println(strings.Join(top(string(data), 3), " "))
}
```

The port: `top` stays pure; the comparator becomes a sort key, a tuple whose first part is the
negated count; `os.Args[1]` is `args().get(0)`; `os.ReadFile` is `read_file`, and the error goes up
with `?`, which `main` reports and exits with 1.

<!-- ref: as=words.txt -->
```text
the cat and the dog and the bird
```

<!-- ref: as=top.drc run="--allow Io,Env,File:. -- words.txt" -->
```drics
fn top(text: Str, k: Int) -> List<Str> {
    let mut counts = Map()
    for w in text.lower().words() {
        counts[w] = counts.get_or(w, 0) + 1
    }
    counts.entries().sort_by(fn(e) { (-e.1, e.0) }).take(k).map(fn(e) { e.0 })
}

fn main() -> Result<Unit, Str> uses Io, File, Env {
    let path = args().get(0).ok_or("usage: top FILE")?
    let text = read_file(path)?
    print(top(text, 3).join(" ")) // output: the and bird
    Ok(())
}

test "ties are broken alphabetically" {
    expect top("b a", 2) == ["a", "b"]
    expect top("", 3) == []
}
```
