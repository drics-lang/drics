# Coming to Drics from TypeScript and JavaScript

Drics will look familiar: braces, `${}` in strings, `let`, arrow-style function literals, and types
on signatures. The differences are in what values are (copies, never shared references), how
absence and failure are spelled (`Option` and `Result`, never `undefined` or `throw`), and the
effects a function declares. The short list is in the Book, [chapter 14](../book/14-migrating.md);
this guide goes idiom by idiom. Every Drics example is checked against the `drics` binary.

## The shape of a program

| TypeScript | Drics |
|---|---|
| `const x = 1` | `let x = 1` (immutable) |
| `let x = 1; x = 2` | `let mut x = 1`, then `x = 2` |
| `function f(x: number): number` | `fn f(x: Int) -> Int` (`Int` and `Float` are different types) |
| `(x) => x + 1` | `fn(x) { x + 1 }` |
| `interface P { name: string }` | `type P { name: Str }` |
| `type Shape = { kind: "circle", r: number } \| ...` | `enum Shape { Circle(Float), Rect(Float, Float) }` |
| `` `total: ${n}` `` | `"total: ${n}"` (ordinary quotes) |
| `a && b`, `a \|\| b`, `!a` | `a and b`, `a or b`, `not a` (`&&` is L007, and `drics fix` rewrites it) |
| `c ? a : b` | `if c { a } else { b }` |
| `i++` | `i += 1` |
| `===` and `==` | `==` only: compares values deeply, and both sides must have the same type |
| `export function` | `pub fn` |
| a class with methods | a record and plain functions that take it |

```drics
enum Shape {
    Circle(Float),
    Rect(Float, Float),
}

fn area(s: Shape) -> Float {
    match s { Circle(r) => 3.14 * r * r, Rect(w, h) => w * h }
}

fn main() uses Io {
    print(area(Rect(2.0, 3.0))) // output: 6.0
    print([1, 2] == [1, 2])     // output: true
}
```

A `match` must cover every variant; leaving one out is E009, the check a `switch` with an
`assertNever` default gives you in TypeScript.

## Errors: `throw` becomes `Result`

```ts
function parseAge(text: string): number {
  const n = Number(text);
  if (!Number.isInteger(n) || n < 0) throw new Error(`bad age: ${text}`);
  return n;
}
```

```drics
fn parse_age(text: Str) -> Result<Int, Str> {
    let n = text.parse_int().map_err(fn(e) { "bad age: ${text}" })?
    if n < 0 {
        return Err("bad age: ${text}")
    }
    Ok(n)
}

fn main() uses Io {
    print(parse_age("41")) // output: Ok(41)
    print(parse_age("-1")) // output: Err("bad age: -1")
    print(parse_age("x"))  // output: Err("bad age: x")
}
```

`?` returns the `Err` to the caller, like an exception that the type system tracks. The error types
on both sides must be the same (no automatic conversion). There is no `try`/`catch`: a bug (an
index out of range, overflow, a broken contract) stops the program with an `R` code.

## `null` and `undefined` become `Option`

| TypeScript | Drics |
|---|---|
| `T \| undefined` | `Option<T>`: `Some(x)` or `None` |
| `user?.address?.city` | `user.and_then(fn(u) { u.address }).map(fn(a) { a.city })` |
| `x ?? 0` | `x.unwrap_or(0)` |
| `if (x !== undefined) { use(x) }` | `if let Some(v) = x { use(v) }` |
| `arr.find(...)` returns `T \| undefined` | `xs.find(...)` returns `Option<T>` |
| `map.get(k)` returns `V \| undefined` | `m.get(k)` returns `Option<V>`; `m.get_or(k, d)` |
| `x!` (non-null assertion) | does not exist; `match` or `?` |

```drics
type Address {
    city: Str
}

type User {
    name: Str
    address: Option<Address>
}

fn city_of(u: Option<User>) -> Str {
    u.and_then(fn(x) { x.address }).map(fn(a) { a.city }).unwrap_or("unknown")
}

fn main() uses Io {
    let ann = User { name: "ann", address: Some(Address { city: "Oslo" }) }
    print(city_of(Some(ann))) // output: Oslo
    print(city_of(None))      // output: unknown
}
```

## Objects and the spread operator

Records have fixed, checked fields. There is no `{ ...o, x: 1 }`: copy into a `let mut`, change the
field, and return it. Because values are copies, the caller's record is never changed, so there is
no need for `Object.freeze` or defensive copies.

```drics
type Settings {
    theme: Str
    size: Int
}

fn bigger(s: Settings) -> Settings {
    let mut t = s
    t.size += 2
    t
}

fn main() uses Io {
    let s = Settings { theme: "dark", size: 12 }
    let b = bigger(s)
    print(s.size) // output: 12
    print(b.size) // output: 14
}
```

For a bag of keys known only at run time, use a `Map`. Map keys are `Int`, `Str`, `Bool` (or
`BigInt`); a record or a list is not a key (E028 in a written `Map<K, V>`, E105 when the key type is inferred).

## Arrays and iteration

| TypeScript | Drics |
|---|---|
| `arr.length` | `xs.len()` |
| `arr.push(x)` | `xs.push(x)` on a `let mut` |
| `arr.map(f)`, `arr.filter(f)` | `xs.map(f)`, `xs.filter(f)` |
| `arr.reduce((a, x) => a + x, 0)` | `xs.fold(0, fn(a, x) { a + x })` |
| `arr.some(f)`, `arr.every(f)` | `xs.any(f)`, `xs.all(f)` |
| `arr.forEach(f)` | `for x in xs { ... }` |
| `arr.sort((a, b) => a.age - b.age)` (in place) | `xs.sort_by(fn(p) { p.age })` (a new list) |
| `arr.includes(x)` | `xs.contains(x)` |
| `arr.slice(1, 3)` | `xs.slice(1, 3)` |
| `for (const [i, x] of arr.entries())` | `for (i, x) in xs.enumerate()` |
| `for (const k in obj)` | `for k in m` (keys of a map, sorted) |
| `Object.entries(o)` | `m.entries()` |

```drics
type Person {
    name: Str
    age: Int
}

fn main() uses Io {
    let people = [Person { name: "bo", age: 40 }, Person { name: "al", age: 25 }]
    let names = people.sort_by(fn(p) { p.age }).map(fn(p) { p.name })
    print(names) // output: ["al", "bo"]
    let total = people.fold(0, fn(acc, p) { acc + p.age })
    print(total)             // output: 65
    print([10, 9, 1].sort()) // output: [1, 9, 10]
}
```

`[10, 9, 1].sort()` sorts numbers as numbers, not as strings, so the old JavaScript surprise
(`[1, 10, 9]`) does not happen.

## Closures

`fn(x) { ... }` captures a **copy** of each variable it uses, at the moment it is made. It cannot
assign to them, so the usual counter closure does not port as it is:

```drics
fn counter() -> Int {
    let mut count = 0
    let inc = fn() { count += 1 } // error: E004
    count
}
```

Keep state in a value you pass and return (`let (n, s) = step(s)`), or use `fold`. A literal's
effects are inferred: one that prints makes the function that calls it `uses Io`.

## Modules

`import`/`export` become `import` and `pub`. A file is a module named by its path from the root (the
directory with `drics.toml`, or the entry file's directory); `import util.text` binds `text`, used
qualified as `text.slug(...)`. There are no default exports, no `import { a } from`, no wildcard
imports and no cycles. There are no packages from a registry yet: the standard library is in the
binary (`import std.json`).

<!-- ref: as=app/util/text.drc -->
```drics
pub fn shout(s: Str) -> Str {
    s.upper() + "!"
}
```

<!-- ref: as=app/main.drc -->
```drics
import util.text

fn main() uses Io {
    print(text.shout("hi")) // output: HI!
}
```

## Testing: Jest becomes `test` blocks

```ts
test("shout", () => { expect(shout("hi")).toBe("HI!"); });
```

<!-- ref: as=shout.drc -->
```drics
fn shout(s: Str) -> Str {
    s.upper() + "!"
}

test "shout" {
    expect shout("hi") == "HI!"
    expect shout("") == "!"
}
```

```console
$ drics test shout.drc
1 passed, 0 failed
```

`expect` takes any `Bool` expression. Mocks are not written by hand: a test that needs `Net` or
`Proc` gets its answers from a recorded trace (`drics test --fakes trace.json`), and `drics test`
never reaches the network on its own.

## JSON: `JSON.parse` with a type that is checked

`JSON.parse(text) as Order` trusts the cast. `json.decode` checks the shape against the type and
reports the first place it differs:

```drics
import std.json

type Order {
    id: Int
    tags: List<Str>
}

fn main() uses Io {
    let o: Result<Order, Str> = json.decode("{\"id\": 7, \"tags\": [\"a\"], \"extra\": true}")
    print(o) // output: Ok(Order { id: 7, tags: ["a"] })
    let bad: Result<Order, Str> = json.decode("{\"id\": 7}")
    print(bad.is_err())                           // output: true
    print(json.encode(Order { id: 1, tags: [] })) // output: {"id":1,"tags":[]}
}
```

Unknown keys are ignored, an `Option` field may be missing, and JSON of unknown shape decodes into
`json.Value`. `json.decode` never creates `undefined`: a missing required field is an `Err`.

## HTTP: `fetch` becomes `std.http`

There is no `async`/`await`: `http.send` returns when the answer is in. `http.send_all` sends a list
of requests in parallel, like `Promise.all`.

```ts
const r = await fetch(`https://api.example.com/todos/${id}`);
if (!r.ok) throw new Error(`status ${r.status}`);
const todo = (await r.json()) as Todo;
```

```drics
import std.http

type Todo {
    id: Int
    title: Str
    done: Bool
}

fn fetch_todo(id: Int) -> Result<Todo, Str> uses Net {
    let resp = http.send(http.request("GET", "https://api.example.com/todos/${id}"))?
    if resp.status != 200 {
        return Err("status ${resp.status}")
    }
    http.json(resp.body)
}

fn fetch_all(ids: List<Int>) -> List<Result<http.Response, Str>> uses Net {
    http.send_all(ids.map(fn(id) { http.request("GET", "https://api.example.com/todos/${id}") }))
}
```

The client speaks HTTPS, refuses loopback and private addresses unless a grant names them (R703),
and keeps `authorization` headers out of traces. A server is `http.serve(addr, handle)` with a
plain function from `http.Request` to `http.Response`, which a test calls directly
([Book chapter 10](../book/10-standard-library.md#serving-http)).

## Processes: `child_process` becomes `std.proc`

`execFile` with an argument list is the only form; there is no `exec` with a shell string.

```drics
import std.proc

fn git_log(repo: Str) -> Result<Str, Str> uses Proc {
    let mut c = proc.command("git", ["log", "-1", "--format=%s"])
    c.dir = Some(repo)
    c.inherit_path = true
    let out = proc.run(c)?
    if out.code != 0 {
        return Err(out.stderr.trim())
    }
    Ok(out.stdout.trim())
}
```

The child gets an empty environment unless you add pairs to `c.env` (and `PATH` with
`inherit_path`). Run it with `--allow Proc:git,File:.`.

## Effects and grants

A Node module can read `process.env`, write files or open sockets the moment you import it. A Drics
function says what it does after `uses` (`Io`, `File`, `Clock`, `Env`, `Net`, `Proc`, `Random`), and a
function without `uses` can do none of them, nor can anything it calls:

```drics
fn total(cents: List<Int>) -> Int {
    print("adding") // error: E003
    cents.sum()
}
```

At run time, `drics run app.drc --allow Io,Net:api.example.com` grants only those, down to the
host; a program that needs more is refused before it starts (E440), and a call that slips past is
stopped (R015). `drics capabilities app.drc` lists what each function needs, and
`drics.toml` can give a module an effect budget (`"pricing" = []`), so a later edit cannot make
the pricing code reach the network.

## Traps for TypeScript programmers

1. **Changing an object you got from an array changes a copy.** `let mut t = todos[0]` then
   `t.done = true` leaves `todos[0]` as it was (W008); write `todos[0] = t`.
2. **`xs.sort()` and `xs.reverse()` return a new list**; on a line of their own they are E032.
3. **Numbers are `Int` or `Float`**, never mixed: `1 + 0.5` is E101, `7 / 2` is `3`, and `Int`
   overflow stops the program (R003) instead of losing precision past 2^53.
4. **No truthiness**: `if (name)` is `if not name.is_empty()`, and `if xs { }` is E101.
5. **`==` is deep and typed**: `[1] == [1]` is `true`, and `1 == "1"` is a check error.
6. **No `undefined` field**: a record literal must give every field (E005), and `Option` fields are
   written `None`.
7. **Line breaks**: a line that starts with `(`, `[` or `-` begins a new statement, much like the
   cases where JavaScript's semicolon insertion surprises you.

```drics
type Todo {
    title: Str
    done: Bool
}

fn draft() -> Todo {
    Todo { title: "write" } // error: E005
}
```

## Porting a small program

A function that totals an order, given the catalogue as JSON:

```ts
interface Product { sku: string; cents: number }
interface Line { sku: string; qty: number }

function total(catalogue: string, lines: Line[]): number {
  const products: Product[] = JSON.parse(catalogue);
  const price = new Map(products.map((p) => [p.sku, p.cents]));
  let sum = 0;
  for (const l of lines) {
    const c = price.get(l.sku);
    if (c === undefined) throw new Error(`unknown sku ${l.sku}`);
    sum += c * l.qty;
  }
  return sum;
}
```

The steps: the interfaces become `type`s; `JSON.parse` becomes `json.decode` with the type; the
`Map` of entries is built with a loop (map keys come from `m[k] = v`); `undefined` becomes the
`Option` from `get`, turned into an `Err` with `ok_or(...)?`; `throw` becomes a `Result`; and the
function stays pure, so it needs no `uses`.

<!-- ref: as=order.drc -->
```drics
import std.json

type Product {
    sku: Str
    cents: Int
}

type Line {
    sku: Str
    qty: Int
}

fn total(catalogue: Str, lines: List<Line>) -> Result<Int, Str> {
    let products: List<Product> = json.decode(catalogue)?
    let mut price = Map()
    for p in products {
        price[p.sku] = p.cents
    }
    let mut sum = 0
    for l in lines {
        let c = price.get(l.sku).ok_or("unknown sku ${l.sku}")?
        sum += c * l.qty
    }
    Ok(sum)
}

fn main() uses Io {
    let cat = "[{\"sku\": \"pen\", \"cents\": 150}, {\"sku\": \"pad\", \"cents\": 325}]"
    print(total(cat, [Line { sku: "pen", qty: 2 }, Line { sku: "pad", qty: 1 }])) // output: Ok(625)
    print(total(cat, [Line { sku: "ink", qty: 1 }]))                              // output: Err("unknown sku ink")
}

test "an empty order costs nothing" {
    expect total("[]", []) == Ok(0)
}
```
