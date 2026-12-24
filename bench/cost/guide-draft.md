# Drics for models (prototype 0.9.13)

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
  safe. `+= -= *= /=` exist, `++` does not. `+` joins strings and lists. Unary `-x` works anywhere
  (`(-count, name)`). No implicit conversion: `1 + 2.0` is an error; use `n.to_float()`, `f.to_int()`
  (toward zero). Int `/` and `%` round toward zero. Int overflow stops the program. No `a < b < c`.
- **Loops**: `for x in xs`, `for (a, b) in pairs` (names and `_` only), `for i in range(0, n)` (end
  excluded; backwards: `range(0, n).reverse()`), `for (i, x) in xs.enumerate()`, `for k in m` (keys,
  sorted), `for c in s` (characters), `while`, `break`, `continue`. No `loop`, `while let` or C-style `for`.
- **Functions**: parameter and return types are written, locals inferred. No return type = `Unit`. Literals: `fn(x) { x + 1 }`, not `|x|`. No named `fn` inside a function: `let sq = fn(x: Int) -> Int { x * x }`.
  Literals capture copies and cannot assign them.
- **Values are copied, never shared.** Methods return new values. Only these change a `let mut`
  variable in place: `push pop insert remove` on lists, `insert remove` on maps, sets and heaps,
  `xs[i] = v`, `m[k] = v`, `t[i][j] = v`, `m[k].push(v)`, `r.field = v`. Parameters are immutable
  (E004): `let mut ys = xs`. No state is shared between calls: a helper that updates a memo takes it
  and returns it (see Recipes).
- **Option/Result**: `Some(x) None Ok(x) Err(e)`; use `match`, `if let Some(x) = o { } else { }`, `?`,
  `unwrap_or(d)`, `.map_err(f)`, `.ok_or(e)`, `.ok()`. Convert, then `?`: `m.get(k).ok_or("missing")?`,
  `s.parse_int().map_err(fn(e) { "bad: ${e}" })?`, `read_file(p).or_err("cannot read ${p}")?`.
  `parse_int()` returns `Result<Int, Str>` (match `Ok`/`Err`, not `Some`/`None`); it trims spaces and
  accepts a sign and leading zeros. To leave a loop on `None`: `let x = match o { Some(v) => v, None => break }`.
- **match**: patterns are literals, `_`, names, variants, tuples, `a | b` (no binding). No guards: put
  an `if` in the arm. Variant names are global: two enums cannot share one. An arm may be a statement
  (`return x`, `continue`, `total += n`) or a block.
- **Tuples**: `(Int, Str)`, `let (a, b) = pair`, `pair.0`. Tuples and records compare field by
  field: `xs.sort_by(fn(p) { (p.age, p.name) })`. Records: `P { name: "a", age: 3 }` or `P { name, age }`.
- **Generics**: `fn largest<T: Ord>(xs: List<T>) -> Option<T>`, `type Pair<A, B>`. Bounds are
  only `Eq`, `Ord` (`<`, `sort`, `min`), `Key` (map keys: Int, Str, Bool), joined with `+`.
- **Strings**: `"sum: ${a + b}"`; no string literal inside `${}`. Only `${` starts interpolation:
  `"{"`, `"}"` and `"a{b}"` are plain strings, and `\$` is a literal `$`. `s[i]` is a one-character
  `Str`; compare with `c >= "a"` or `c.code()`.
- **Line breaks**: a line starting with `-`, `(` or `[` starts a new statement.
- **Local types are inferred**, even `[]`, `Map()`, `Set()`, `Heap()` and `None` from later use:
  `let mut xs = []` then `xs.push(3)`. Annotate only if nothing fixes the type (W006, E102).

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
(File); `now_ms()` (Clock); `env_var(k) -> Option<Str>` (Env); `args() -> List<Str>`, `env_vars() -> Map<Str, Str>`, `cwd()` (Env);
`read_line() -> Option<Str>`, `read_stdin() -> Result<Str, Str>`, `exit(code)` (Io; never returns); pure: `range(a, b) min(a, b) max(a, b) Map() Set() Heap() big(n) from_code(n)`.

| On | Methods (no others exist) |
|---|---|
| Str | `len is_empty upper lower trim contains starts_with ends_with index_of slice(a, b) replace repeat split(sep) words lines chars reverse is_digit is_alpha is_space code parse_int parse_float parse_big split_once(sep) slice_from(a) trim_start trim_end strip_prefix strip_suffix pad_start(n, c) pad_end(n, c) bytes to_str` |
| List | `len is_empty get first last contains index_of slice slice_from(a) reverse sort min max sum join(sep) map filter fold(init, fn(acc, x)) any all find count sort_by(key) zip enumerate take(n) drop(n) chunks(n) windows(n) unique concat flat_map filter_map group_by(key) sum_by(key)`; in place: `push pop insert remove` |
| Map | `len is_empty get get_or(k, d) contains keys values entries`; in place: `insert remove` |
| Set | `Set()`; `len is_empty contains union intersection difference to_list`; in place: `insert remove` |
| Int, Float | `abs to_float to_int to_str`; Int: `pow(e) clamp(lo, hi)`; Float: `floor ceil round sqrt pow ln exp sin cos fixed(digits)` |
| BigInt | any size: `+ - * / %`, `==`, `<`, `to_int` (Option), `to_str`; both sides BigInt: `b + big(1)` |
| Heap | priority queue of `Ord` items: `len is_empty peek` (smallest); in place: `push pop` (removes the smallest). Push tuples: `(priority, seq, item)` pops the lowest priority, then the lowest `seq` |
| Option, Result | `is_some is_none is_ok is_err unwrap_or map and_then map_err ok ok_or`; `r.or_err(e)` (replace the error), `o.or_else(fn() { .. })` |

`get first last find index_of pop min max peek split_once strip_prefix strip_suffix` return Options;
`parse_big` and `parse_float` a Result. Lists, tuples and records of `Ord` parts are `Ord` (element by
element), so `[0, 2] < [0, 3]`. `is_alpha` is Unicode (`"é".is_alpha()`); for ASCII letters test
`c >= "a" and c <= "z"` or use a regex. `xs[i]`, `m[k]` stop the program if missing.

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

## JSON, CSV, files and regexes

`import std.json`, then the type you annotate is what `decode` reads (records, enums, lists, `Option`, `json.Value`):

```drics
import std.json

type Item { name: Str, qty: Int, note: Option<Str> }

fn load(text: Str) -> Result<List<Item>, Str> {
    let items: List<Item> = json.decode(text)?
    Ok(items)
}
```

`json.encode(x)` / `json.pretty(x)`; `import std.csv`: `csv.decode(text)` (header row names the fields), `csv.parse` (all `Str`).

`import std.fs` (`uses File`): `fs.walk(dir)?` (each path `Ok`, sorted; `Err` for an unreadable folder), `fs.list`, `fs.stat(p)?` (`None` if missing), `fs.remove`; text stays `read_file`. `import std.path`: `path.join(a, b)`, `path.ext(p) == ".md"`.
`import std.regex` (RE2, no backreferences): `let re = regex.new("(\\d+)-(\\d+)")?`, `regex.find(re, s)` (`Option<Match>`: `.text`, `.groups[0]`, `.named["k"]`), `find_all`, `replace_all(re, s, "$2")`, `split`, `is_match`.
These are module functions, not methods: `regex.find_all(re, s)`, never `re.find_all(s)` (E015).
ASCII words: `regex.find_all(regex.new("[A-Za-z]+")?, s).map(fn(m) { m.text })`.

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
   `s.trim()` alone on a line is error E032. Assign it: `xs = xs.sort_by(f)`.
3. **Values are copies**: `let mut t = xs[0]` then `t.done = true` leaves `xs[0]` unchanged (W008).
   Write it back: `xs[0] = t`.
4. **Tests use `expect cond`, never `assert`**; an effectful test declares it: `test "t" uses File { }`.
5. **A string literal inside `${}`** is L004: `let sep = ", "`, then `"${xs.join(sep)}"`.
6. **Not in Drics**: match guards, `Shape::Circle`, `unwrap()`, `to_string()` (use `to_str()`),
   `len(xs)`, `x.max(y)` (use `max(x, y)`), `while let`, `[0] * n` (use `range(0, n).map(fn(_) { 0 })`).

<!-- ===================================================================================== -->
<!-- Draft notes: everything below this line is NOT part of the proposed guide.            -->
<!-- ===================================================================================== -->

## Draft notes (not part of the guide)

**Base.** `docs/guide/drics-for-models.md` as it stood on December 23, 2026, 17:45 (10,157 bytes, md5
`a9cd65ef…`, "prototype 0.9.1" in its title; the coordinator confirmed this is the final 0.9.13 guide, already listing the 0.9.10–0.9.13 built-ins and
std.regex). The 0.9.13 release agent may change that file; merge these edits by hand, not by copy.

**Size.** 10,157 → about 13,600 bytes: roughly +800 tokens (measure with
`bench/cost/measure_text.py` before adopting; it was not run here because it calls a model). Cached,
each 100 guide tokens cost about $0.002–0.005 per three-model run (55 cache reads per model, plus the
0–3 cache writes per model seen in Run 10), so +800 tokens is about $0.014–0.043 a run.

**Diff summary**, in the order of the guide. Every changed line answers a question that a Run 10
answer shows a model working around (evidence in `bench/cost/ANALYSIS.md`, section 3):

1. Title: `prototype 0.9.1` → `0.9.13` (the content already describes 0.9.13).
2. "A file holds only `fn`, `type`, `enum` and `test`: no imports" → "A file holds `import`s first,
   then only …". The old line contradicts the Modules and JSON sections (and did in the 0.9.1 guide).
3. Operators: added "`and`/`or` short-circuit: `i < n and xs[i] == c` is safe" (9 answers nest an
   `if` to guard an index; the reference has the rule, the guide never did) and "Unary `-x` works
   anywhere" (8 answers write `0 - x`, 3 of them in sort keys).
4. Loops: added `range(0, n).reverse()` and `xs.enumerate()`; "No `loop` or `enumerate`" → "No
   `loop`, `while let` or C-style `for`" (`enumerate` exists since 0.9.10; the old line now says it
   does not).
5. Values: added `t[i][j] = v` and sets/heaps to the in-place list, and one sentence on threading a
   memo (047: two models return `(Int, Map<Int, Int>)` tuples, opus writes an explicit DFS stack).
6. Option/Result: added `read_file(p).or_err(..)?` and `match o { Some(v) => v, None => break }`
   (45 `pop().unwrap_or(dummy)` calls in 11 answers; 23 `Err(_) => return Err(..)` rewraps).
7. Strings: "`{` is a plain character" → "Only `${` starts interpolation: `"{"`, `"}"` and `"a{b}"`
   are plain strings". All three models avoided a plain `"{"` in 035 (two wrote the undocumented
   escape `"\{"`, opus compared character codes 123 and 125).
8. Local types: added `Set()` and `Heap()` (79 annotated empty locals in 37 answers).
9. Built-ins: `Set()` added to the pure functions (it was only in the table); the Heap row gains the
   `(priority, seq, item)` pattern; `strip_prefix strip_suffix` added to the Option list; one example
   of list order; one sentence on `is_alpha` being Unicode (040 and 050 hand-code ASCII ranges).
10. New **Recipes** section: one checked block with the six patterns that cost the most in Run 10
    (priority queue, count then sort_by, numbered `key = value` parsing, stack with `ok_or()?` and
    BigInt, a DP table, a memo through recursion), plus one line on building strings.
11. JSON section renamed "JSON, CSV, files and regexes"; one ASCII-words regex line added, and one
    line saying std functions are called as `regex.find_all(re, s)`, not `re.find_all(s)` (the
    coordinator hit E015 with no fix on the method form in 0.9.13; see proposal L5).
12. Trap 6: removed `parse_float` (it exists since 0.9.10 and is in the Str row: the old guide
    contradicts itself); added `while let` and `[0] * n` with the replacement.

Not changed on purpose: "Nothing unlisted exists" and "Methods (no others exist)" (they prevented the
invented methods of Run 8; see ANALYSIS.md section 6 for the harness-side experiment instead), trap 5
(L004 is still the language's rule; see proposal L1), and the opening example's `test` block.

**Checked.** Every `drics` block above passes `bench/guide/check_guide.py` with
`target/drics-0.9.12` for the blocks that need no 0.9.13 feature and with the 0.9.13 build for all.
The recipes block also passes a test file that calls every recipe
(`bench/cost/run10/probes/recipes_test.drc`; `bench/cost/run10/check_draft.sh` reruns both).
