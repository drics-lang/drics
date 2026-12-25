# Drics for models (prototype 0.9.24)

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

A file holds `import`s first, then only `fn`, `type`, `enum` and `test`: no globals, `const` (write
`fn limit() -> Int { 100 }`), traits, classes, null or exceptions.

## Differences from Rust, Python, Go

- **Operators**: `and or not`, not `&& || !`. `and`/`or` short-circuit: `i < n and xs[i] == c` is
  safe. `+= -= *= /=` exist (also `m[k] += 1`, `xs[i] -= 1`), `++` does not. `+` joins strings and
  lists. Unary `-x` works anywhere (`(-count, name)`). No implicit conversion: `1 + 2.0` is an error;
  use `n.to_float()`, `f.to_int()` (toward zero). Int `/` and `%` round toward zero. Int is 64-bit and
  overflow stops the program (the smallest Int is written `-9223372036854775807 - 1`); a Float total:
  `xs.sum_by(fn(x) { x.to_float() })`. No `a < b < c`.
- **Loops**: `for x in xs`, `for (a, b) in pairs` (names and `_` only), `for i in range(0, n)` (end
  excluded; backwards: `range(0, n).reverse()`), `for (i, x) in xs.enumerate()`, `for k in m` (keys,
  sorted), `for c in s` (characters), `while`, `break`, `continue`. No `loop`, `while let` or C-style `for`.
- **Functions**: parameter and return types are written, locals inferred. No return type = `Unit`. Literals: `fn(x) { x + 1 }`, not `|x|`. No named `fn` inside a function: `let sq = fn(x: Int) -> Int { x * x }`.
  Literals capture a copy of each variable they use (`let mut` ones too, as it is when the literal is
  made) and cannot assign them. Calls nest at most 10000 deep (R009): deeper, use a loop and a list.
- **Values are copied, never shared.** Methods return new values. Only these change a `let mut`
  variable in place: `push pop insert remove` on lists, `insert remove` on maps, sets and heaps,
  `xs[i] = v`, `m[k] = v`, `t[i][j] = v`, `m[k].push(v)`, `r.field = v`. Parameters are immutable
  (E004): `let mut ys = xs`. No state is shared between calls: a helper that updates a memo takes it
  and returns it (see Recipes). Copies are shared until one changes: passing or copying a list or map
  is cheap.
- **Option/Result**: `Some(x) None Ok(x) Err(e)`; use `match`, `if let Some(x) = o { } else { }`, `?`,
  `unwrap_or(d)`, `.map_err(f)`, `.ok_or(e)`, `.ok()`. Convert, then `?`: `m.get(k).ok_or("missing")?`,
  `s.parse_int().map_err(fn(e) { "bad: ${e}" })?`, `read_file(p).or_err("cannot read ${p}")?`.
  `parse_int()` returns `Result<Int, Str>` (match `Ok`/`Err`, not `Some`/`None`); it trims spaces and
  accepts a sign and leading zeros; anything else, or a value too big for Int, is an `Err` (no crash).
  No `unwrap()`: if a check already shows the value is there, index it (`xs[xs.len() - 1]`, `m[k]`);
  `xs.pop()` alone on a line drops the last item. To leave a loop on `None`: `let x = match o { Some(v) => v, None => break }`.
- **match**: patterns are literals, `_`, names, variants, tuples, `a | b` (no binding). No guards: put
  an `if` in the arm. Variant names are global: two enums cannot share one. An arm may be a statement
  (`return x`, `continue`, `total += n`) or a block.
- **Tuples**: `(Int, Str)`, `let (a, b) = pair`, `pair.0`. Tuples and records compare field by
  field: `xs.sort_by(fn(p) { (p.age, p.name) })`. Records: `P { name: "a", age: 3 }` or `P { name, age }`.
- **Generics**: `fn largest<T: Ord>(xs: List<T>) -> Option<T>`, `type Pair<A, B>`. Bounds are
  only `Eq`, `Ord` (`<`, `sort`, `min`), `Key` (map keys: Int, Str, Bool), joined with `+`.
- **Strings**: `"sum: ${a + b}"`, also with strings inside: `"${xs.join(", ")}"`. Only `${` starts
  interpolation: `"{"`, `"}"` and `"a{b}"` are plain strings, and `\$` is a literal `$`. `s[i]` is a
  one-character `Str` (fast in a loop over `i`: no need for `chars()` first); compare with `c >= "a"` or `c.code()`.
- **Line breaks**: a line starting with `-`, `(` or `[` starts a new statement.
- **Local types are inferred**, even `[]`, `Map()`, `Set()`, `Heap()` and `None` from later use:
  `let mut xs = []` then `xs.push(3)`. Annotate only if nothing fixes the type (W006, E102).

## Effects

`Io` (print), `File`, `Clock`, `Env`, `Net`, `Proc` (run programs), `Random`. Without `uses` a function is pure. Declare every effect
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
(File); `now_ms()` (Clock); `env_var(k) -> Option<Str>` (Env); `args() -> List<Str>`, `env_vars() -> Map<Str, Str>`, `cwd()` (Env);
`read_line() -> Option<Str>`, `read_stdin() -> Result<Str, Str>`, `exit(code)` (Io; never returns); pure: `range(a, b) min(a, b) max(a, b) Map() Set() Heap() big(n) from_code(n)`.

| On | Methods (no others exist) |
|---|---|
| Str | `len is_empty upper lower trim contains starts_with ends_with index_of slice(a, b) replace repeat split(sep) words lines chars reverse is_digit is_alpha is_space code parse_int parse_float parse_big split_once(sep) slice_from(a) trim_start trim_end strip_prefix strip_suffix pad_start(n, c) pad_end(n, c) bytes to_str` |
| List | `len is_empty get first last contains index_of slice slice_from(a) reverse sort min max sum join(sep) map filter fold(init, fn(acc, x)) any all find count sort_by(key) zip enumerate take(n) drop(n) chunks(n) windows(n) unique concat flat_map filter_map group_by(key) sum_by(key)`; in place: `push pop insert remove`; `concat()` flattens a list of lists (two lists: `a + b`) |
| Map | `len is_empty get get_or(k, d) contains keys values entries`; in place: `insert remove` |
| Set | `Set()`; `len is_empty contains union intersection difference to_list`; in place: `insert remove` |
| Int, Float | `abs to_float to_int to_str`; Int: `pow(e) clamp(lo, hi)`; Float: `floor ceil round sqrt pow ln exp sin cos fixed(digits)` |
| BigInt | any size: `+ - * / %`, `==`, `<`, `to_int` (Option), `to_str`; both sides BigInt: `b + big(1)` |
| Heap | priority queue of `Ord` items: `len is_empty peek` (smallest); in place: `push pop` (removes the smallest). Push tuples: `(priority, seq, item)` pops the lowest priority, then the lowest `seq` |
| Option, Result | `is_some is_none is_ok is_err unwrap_or map and_then map_err ok ok_or`; `r.or_err(e)` (replace the error), `o.or_else(fn() { .. })` |

`get first last find index_of pop min max peek split_once strip_prefix strip_suffix` return Options;
`parse_big` and `parse_float` a Result. Lists, tuples and records of `Ord` parts are `Ord` (element by
element), so `[0, 2] < [0, 3]`. `is_digit` is ASCII `0`-`9` and tests a whole Str (`"2024".is_digit()`;
`""` is `false`); `is_alpha` and `is_space` are Unicode (`"é".is_alpha()`); for ASCII letters test
`c >= "a" and c <= "z"` or use a regex. `trim trim_start trim_end` remove whitespace (spaces, tabs).
`xs[i]`, `m[k]` stop the program if missing.

## Recipes

```drics
// Priority queue: the smallest tuple pops first.
fn cheapest(next: Map<Int, List<(Int, Int)>>, start: Int, goal: Int) -> Option<Int> {
    let mut pq = Heap()
    pq.push((0, start))
    let mut done = Set()
    while not pq.is_empty() {
        let (cost, u) = match pq.pop() { Some(top) => top, None => break }
        if u == goal { return Some(cost) }
        if done.contains(u) { continue }
        done.insert(u)
        for (v, w) in next.get_or(u, []) { pq.push((cost + w, v)) }
    }
    None
}

// Count, then sort by a key: `-n` puts high counts first, then words in order.
fn top_words(text: Str, k: Int) -> List<Str> {
    let mut counts = Map()
    for w in text.lower().words() { counts[w] = counts.get_or(w, 0) + 1 }
    counts.entries().sort_by(fn(e) { (-e.1, e.0) }).take(k).map(fn(e) { e.0 })
}

// Numbered lines, `key = value`, errors converted and then `?`.
fn settings(text: Str) -> Result<Map<Str, Int>, Str> {
    let mut out = Map()
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() { continue }
        let (key, value) = line.split_once("=").ok_or("line ${i + 1}: missing =")?
        out[key.trim()] = value.parse_int().map_err(fn(e) { "line ${i + 1}: ${e}" })?
    }
    Ok(out)
}

// A stack: pop with `ok_or(..)?`, not `unwrap_or(dummy)`; BigInt has no size limit.
fn rpn(src: Str) -> Result<BigInt, Str> {
    let mut stack = []
    for tok in src.words() {
        if tok == "+" or tok == "*" {
            let b = stack.pop().ok_or("stack underflow")?
            let a = stack.pop().ok_or("stack underflow")?
            stack.push(if tok == "+" { a + b } else { a * b })
        } else {
            stack.push(tok.parse_big()?)
        }
    }
    if stack.len() != 1 { return Err("expected one value") }
    Ok(stack[0])
}

// A table: rows built with map, cells set in place, loops run backwards.
fn lcs(a: List<Str>, b: List<Str>) -> Int {
    let mut t = range(0, a.len() + 1).map(fn(_) { range(0, b.len() + 1).map(fn(_) { 0 }) })
    for i in range(0, a.len()).reverse() {
        for j in range(0, b.len()).reverse() {
            t[i][j] = if a[i] == b[j] { t[i + 1][j + 1] + 1 } else { max(t[i + 1][j], t[i][j + 1]) }
        }
    }
    t[0][0]
}

// Recursion with a memo: pass it in, return it.
fn fib(n: Int, memo: Map<Int, Int>) -> (Int, Map<Int, Int>) {
    if n < 2 { return (n, memo) }
    if let Some(v) = memo.get(n) { return (v, memo) }
    let (a, m1) = fib(n - 1, memo)
    let (b, m2) = fib(n - 2, m1)
    let mut m = m2
    m[n] = a + b
    (a + b, m)
}
```

Build long strings by pushing parts to a list and calling `parts.join("")` once.

## Modules

A file is a module: `shop/tax.drc` is `shop.tax`. `import shop.tax` (or `import shop.tax as t`) binds
the last part; use it qualified: `tax.rate(o)`, `tax.Band`, `tax.Low(3)` in patterns. No `from x import
y`, no wildcards, no cycles. Only `pub fn`, `pub type`, `pub enum` are visible outside. `drics.toml`
sets **effect budgets**: `"pricing" = []` means nothing in `pricing` may use effects (E610, with the
call path). Never edit `drics.toml` to pass a check: keep the effect in a module allowed it and pass
the value in. A test may use an effect its module may not, if the test declares it (`uses File`).
`drics capabilities main.drc` shows each module's budget and what uses it.

## The standard library

Rules: (1) `import std.x` binds `x`; call `x.f(..)`, never a method (`regex.find_all(re, s)`, not
`re.find_all(s)`). (2) Errors are `Result<T, Str>`; a non-200 status or non-zero exit is not an error
(check `resp.status`, `out.code`). (3) Decode by annotating: `let o: Order = json.decode(t)?` (`type_` reads `"type"`).

- `json`: `decode encode pretty to_value from_value pointer`, `json.Value`.
- `cli`: `let o: Opts = cli.decode(args())?`: `--max-count 5`/`=5` sets `max_count`, a `Bool` is a switch, an `Option` may be absent, a last `List<Str>` takes the positionals; `cli.usage(o)`.
- `csv`: `decode(text)` (header names fields), `encode(rows)`, `parse` (all `Str`), `format`. `base64`, `hex`: `encode(bytes) decode(s)`; `s.bytes()`, `b.utf8()`.
- `regex` (RE2): `new(p)?`, `is_match find find_all replace_all(re, s, "$1") split escape`; `m.text`, `m.groups[0]`.
- `time`: `now()` (Clock), `parse_rfc3339(s)?`, `format_rfc3339(t)`, `in_zone(t, "Europe/Berlin")?`, `format(dt, "%Y-%m-%d")?`, `seconds add since`.
- `random` (`uses Random`): `int(lo, hi)` (`hi` excluded), `float shuffle pick uuid`, `token(16)` for secrets. `hash.sha256(b)`; `crypto`: `hmac_sha256 equal password_hash password_verify`.
- `path`: `join parent name ext normalize glob_match`. `fs` (`uses File`): `walk(dir)?` (each path `Ok`), `list stat exists make_dir remove rename copy read_bytes`; text stays `read_file`.
- `url`: `parse(s)?` (`.host .port .path .query`), `format query encode_query escape unescape`.
- `http` (`uses Net`): `let mut r = http.request("GET", url)`, `r.headers.push((k, v))`, `send(r)?`, `get(url)?`, `json(resp.body)?`, `text(resp)?`, `with_json(r, v)`, `send_all(rs)`; https only, private addresses refused. Server: `serve("127.0.0.1:8080", handle)`, `respond(404, "no")`, `respond_json`; test `handle` directly. `tcp`: `connect read write listen accept`.
- `proc` (`uses Proc`): `let mut c = proc.command("git", ["log", "--", p])` (a list, no shell), `c.dir`, `c.env.push((k, v))` (starts empty), `proc.run(c)?`.

Tests answer `Net` and `Proc` from a trace: `drics test --fakes t.json`.

## Tools

`drics check f.drc --json`: errors have a `fix`, certain ones an `edit` that `drics fix f.drc`
applies. `drics fmt f.drc`: the one layout. Unsure what fits? Write a hole, `?name` or `_`: E031
gives its type, the allowed effects and the names that fit. `drics capabilities f.drc` lists the
effects it needs; `run`/`test --allow Io,File:./data` grants only those. `run --record t.json` logs
every effect; `replay f.drc t.json --check` reruns offline; `test --fakes t.json` fakes tests' effects
with it. `test --props` tries contracts on generated inputs (`--props=extreme` adds the largest Ints);
`check --prove` proves them (z3), effectful functions too. `test f.drc --filter NAME` runs the tests
whose name has NAME in it (`--list` names them); tests run in parallel (`-j 1` for one at a time),
each on its own, results in order. `test --coverage` lists the statements no test ran, per function
(`--coverage-out f.lcov`). Doc comments are `///` above a `pub` item (`//!` for the module); a
```` ```drics ```` block in one is a doc test that imports the module (`expect m.f(1) == 2`), run by
`test f.drc --doc` (`drics no-run` only checks it); `drics doc f.drc -o api` writes HTML pages
(`--format md`). The std API is in [docs/api/](../api/index.md). Slow? `run f.drc --profile` prints
each function's calls (exact) and self/total time; `--profile-out f.folded` writes flame-graph
stacks. `build f.drc -g` makes a native binary that gdb and perf map to `.drc` lines. In an editor,
`drics lsp` completes names (locals first; after `json.` the module's items) and renames across files.
`fix f.drc --edition 2026` migrates a package's edition (`edition = "2026"` in `drics.toml`; one so far).
An agent skill with this loop and the traps: [docs/skill/drics/](../skill/drics/SKILL.md).

## Traps

1. **`let result = ...` is E022** (also a parameter): `result` is reserved for `ensures`. Use `res`.
2. **A pure method as a statement does nothing**: `xs.reverse()`, `xs.sort()`, `xs.sort_by(f)`,
   `s.trim()` alone on a line is error E032. Assign it: `xs = xs.sort_by(f)`.
3. **Values are copies**: `let mut t = xs[0]` then `t.done = true` leaves `xs[0]` unchanged (W008).
   Write it back: `xs[0] = t`.
4. **Tests use `expect cond`, never `assert`**; an effectful test declares it: `test "t" uses File { }`.
5. **Not in Drics**: match guards, `Shape::Circle`, `unwrap()`, `to_string()` (use `to_str()`),
   `len(xs)`, `x.max(y)` (use `max(x, y)`), `while let`, `[0] * n` (use `range(0, n).map(fn(_) { 0 })`).
