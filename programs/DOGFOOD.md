# Dogfooding report: three tools in Drics 0.9.6 (December 23, 2026)

This is the "dogfooding" step of [docs/PLAN-0.9.md](../docs/PLAN-0.9.md) (update of December 23, point 3).
I wrote three tools the way a user would, with what Drics 0.9.6 has today, and wrote down every rough edge
I hit. I did not change the interpreter. Every reproduction below was run with `target/release/drics` 0.9.6.

| Tool | What it does | Modules | Lines | Tests | Time spent |
|---|---|---|---|---|---|
| [csvq](csvq/) | CSV query tool: a hand-written RFC 4180 parser, then `where`, `select`, `group ... : count, sum, avg, min, max`, `sort`, `limit`; prints an aligned table or CSV | csv, num, query, table, csvq (+ bench) | 843 (+29) | 17, 7 props | about 15 min |
| [mdlint](mdlint/) | Markdown checker: heading levels, a second `#` title, duplicate headings, trailing whitespace, unclosed fences, broken relative links and anchors; crawls links, because a folder cannot be listed | paths, scan, check, mdlint | 569 | 12, 4 props | about 10 min |
| [jsonfmt](jsonfmt/) | JSON pretty-printer, compactor and validator: a hand-written parser with line and column errors, duplicate-key report, `parse(print(x)) == x` as a `--props` contract | value, parse, print, jsonfmt (+ bench) | 681 (+44) | 13, 7 props | about 25 min, 10 of them on the performance rewrite |

All three pass `drics test`, `drics check` and `drics fmt --check`. `drics capabilities` shows every module
pure except the entry module (`Io, File, Env`), and each package's `drics.toml` sets that budget (`"*" = []`).
The `bench` modules (`["Io"]`) exist only to compare the VM against `drics build`. The existing programs still
pass: loglens 18, rules 15, todo 17.

Running them against real input: mdlint on `docs/` (31 files, 597 links) found 4 real problems: trailing
whitespace at `docs/CORE_CALCULUS.md:99`, and three files with more than one `#` title
(`TRADEMARK_SEARCH.md:37`, `research/dotnet.md:41` and `:428`). On the whole repository (103 files) it
found 50, mostly in the copies under `bench/`, where `../reference/index.md` links point nowhere.

---

## 0.9.11: jsonfmt and csvq on the standard library (December 23, 2026)

RFC 0011's 0.9.11 stage added `std.json`, `std.csv` and `std.base64`, written in Drics, and both tools
now use them instead of their hand-written parsers (the RFC's section 1.3 row "JSON: the whole of
jsonfmt, ~450 lines").

| Tool | Before | After | Tests |
|---|---|---|---|
| jsonfmt | value, parse, print: 579 lines with a hand-written parser and printer | `shape.drc`, 188 lines: `depth`, `pretty` with any indent (`json.pretty` is two spaces), and the `--props` laws; parsing, printing and errors are `json.decode`, `json.encode`, `json.pretty` | 14, 7 props |
| csvq | csv.drc: 219 lines with a hand-written RFC 4180 parser | `sheet.drc`, 97 lines: `Table` and its width check over `csv.parse`, and `csv.format`. The module is `sheet` because `import std.csv` binds `csv` | 18, 7 props |

**What changed for a user of jsonfmt.** Keys come out sorted (RFC 0011, 1: deterministic output), as
`json.encode` and `json.pretty` write them. A key twice in one object is now an error (strict, RFC 7493)
instead of a report: `--check` prints the first, `dup.json: at /a: the key "a" appears twice in this
object (line 1, column 10)`, and exits 1, where 0.9.10 listed every duplicate. Numbers are written as
Drics reads them: `2e10` becomes `20000000000.0`, and an integer beyond the Int range, such as
`12345678901234567890`, becomes the Float `12345678901234567168.0` (the old printer kept the token).
`--check` no longer counts duplicate keys, since there can be none.

**Error quality.** The line and column are the same on every case the old tests had, and std.json adds
the JSON Pointer of the place, so the errors are no worse and usually more useful:

| Input | 0.9.10 (hand-written) | 0.9.11 (std.json) |
|---|---|---|
| `[1, 2,]` | ``line 1, column 7: expected a value, found `]` `` | ``at /2: expected a value, found `]` (line 1, column 7)`` |
| missing `,` between members, line 3 | ``line 3, column 3: expected `,` or `}` in the object, found `"` `` | ``at : expected `,` or `}` after a member of the object, found `"` (line 3, column 3)`` |
| `{"a": 1, "a": 2}` | `duplicate key $.a` (and status 1) | `at /a: the key "a" appears twice in this object (line 1, column 10)` |

csvq's messages are std.csv's: "a lone carriage return" is now "a carriage return that does not end
the line", and "a quote inside an unquoted field" is "a quote inside a field that does not start with
one". The query output is unchanged (`sample.csv` with the README's query prints the same table).

**Speed** (least CPU time of 5 runs, a loaded machine):

| | 0.9.10 hand-written, VM | 0.9.11 std, VM | 0.9.11 std, native |
|---|---|---|---|
| jsonfmt `--check`, 1 MB | 0.77 s | 0.56 s | refused: E651 at `read_file` |
| jsonfmt `--compact`, 1 MB | 1.05 s | 0.88 s | refused |
| jsonfmt bench, 2.1 MB generated | 1.52 s | 1.29 s | 0.35 s (the old one did not build) |
| csvq bench, 1.8 MB generated | 1.08 s | 0.95 s | 0.12 s |

One lesson from writing std.json: a contract that re-encodes its result (`ensures json.decode(result)
== Ok(v)`) runs on every call, so jsonfmt's laws are separate functions that only `--props` calls;
with the contract on `read`, `--check` took twice as long.

## 0.9.12: mdlint on std.fs and std.path (December 23, 2026)

RFC 0011's `std.path` and `std.fs` stage shipped as 0.9.12 (ahead of `std.regex` and `std.time`,
which need vendored crates). mdlint now uses both:

- **`mdlint docs` works.** Each argument is a file or a folder; a folder is walked for `.md` files
  (`walk_md`, over `fs.list` and `fs.stat`), so `find docs -name '*.md' |` is no longer needed. On
  this repository, `drics run programs/mdlint/mdlint.drc --allow Io,File.read:docs,Env -- docs` reads
  all 31 files and reports the same 4 problems as before (now `docs/CORE_CALCULUS.md:106`), exit 1.
- **A file or folder it cannot read is a problem, not a crash or a silent skip**: M009, `cannot be
  read: permission denied`, from the `Err` of `fs.stat` or `fs.read_bytes`, and the walk goes on.
  Before, an unreadable start file was dropped without a word.
- **`paths.drc` lost its own `parent` and `normalize`** (std.path's), and `exists` lost its match
  on the OS text `"Is a directory"` (`fs.exists`). The grant is now the narrowest one,
  `File.read:docs`.

New findings while doing it:

- **F17. E009 does not see that `Ok(Some(x))`, `Ok(None)` and `Err(_)` cover a
  `Result<Option<T>, E>`**: it asks for an `Ok(_)` arm. `fs.stat` returns exactly that type, so the
  first natural `match` fails; mdlint nests a second `match`. Not fixed (the checker's exhaustiveness
  is its own change).
- **F18. `fs.walk` is all or nothing**: one unreadable folder makes the whole walk an `Err`. That is
  the documented, strict choice (no error callback, since Drics has no effectful callbacks in the
  library), but a linter wants to go on, so mdlint walks with `fs.list` itself.

## 0.9.13: std.regex, the JSON decisions, F17 and F18 (December 23, 2026)

- **F17 fixed.** E009 is now a pattern-matrix check (Maranget's usefulness), so nested patterns
  count: `Ok(Some(x))`, `Ok(None)` and `Err(_)` cover `Result<Option<T>, E>`, and a missing case is
  named nested (`Ok(None)`, `(true, Some(Dot))`). mdlint's `files_of` is now that one `match`.
- **F18 decided: a walk that goes on.** `fs.walk(dir)` is `Result<List<Result<Str, Str>>, Str>`: each
  entry is `Ok(path)`, and a folder below `dir` that cannot be listed is `Ok(folder)` then one
  `Err("folder: permission denied")` in place of its entries. Only `dir` itself is the outer `Err`.
  The other designs: an `on_error` callback (the library has no effectful callbacks), a
  `walk_lenient` twin (two names for one job), or `(List<Str>, List<Str>)` (loses where the error
  was). mdlint's `walk_md` is now `fs.walk` (30 lines to 15) with the same output on `docs` (4
  problems in 31 files) and M009 for a locked folder. `tests/fs.rs` tests a mode-000 folder.
- **jsonfmt's expectations changed back** (Hardik's JSON decisions): `pretty` keeps the input's key
  order (`{"b": 1, "a": 2}` stays so, where 0.9.11 and 0.9.12 sorted it to `{"a": 2, "b": 1}`), and
  `12345678901234567890` stays that integer (it was the Float `12345678901234567168.0`). `2e10` is
  still `20000000000.0`. `shape.drc`'s laws now say `requires decodable(v)`: a `Value` built in code
  with a key twice, or a `Big` within the Int range, is not what `decode` gives back.
- **std.json is fast on `drics run`.** Parsing and writing text are Rust on the tree-walker and the
  VM, against the Drics reference (`tests/json_diff.rs`). Least CPU time of 5 runs, one 994 KB file,
  decode then `encode` then `pretty`:

| | VM | tree-walker | native | Python `json` |
|---|---|---|---|---|
| 0.9.12 | 0.83 s | 1.44 s | 0.11 s | 0.04 s |
| 0.9.13 | 0.05 s | 0.04 s | 0.10 s (the Drics reference) | |
| 0.9.13, `DRICS_JSON=reference` | 0.80 s | | | |

  jsonfmt on the same file: `--check` 0.07 s, `--compact` 0.04 s (0.9.11: 0.56 s and 0.88 s).
  Native code keeps the Drics version: `libdrics_rt.a` is built by build.rs with plain rustc from
  three of the crate's files and no dependencies, and it is already within 2.5x of Python.
- **std.regex**: linear time, so the ReDoS corpus (`(a+)+$`, `(x+x+)+y`, `^(\w+\s?)*$` and six
  more) takes 0 to 1 ms at 100 KB and 200 KB (release VM), where Python's `re` takes 0.6 s on
  `(a+)+$` with 25 characters. Native code refuses it (E651): `drics_rt` does not link the crate.

## 0. Status (0.9.9, December 23, 2026)

One line per finding. Timings are `target/release/drics run` on the reproductions in `target/dogfood/`,
0.9.8 (frozen as `bench/perf/bin/drics-0.9.8`) against 0.9.9, VM / tree-walker.

| Finding | Status |
|---|---|
| F1 | Fixed in 0.9.7. |
| F2 | **Fixed.** The VM moves a value on its last use (`lower::moves`: register liveness over the bytecode; a `Copy`, `Match` or `let` pattern whose source is dead takes it, leaving a value of the same kind where an assignment checks it). The tree-walker does the same for `let y = x`, `y = x` and `x = match x { ... }` (`Interp::last_use`), and drops a `match`'s scrutinee before the arm runs. 20,000 rounds: `let mut t2 = tl; t2.push(i); tl = t2` 1,130 ms → 2 ms (tree 1,980 → 5); enum rebind 1,880 → 6 ms (tree 1,630 → 17); pop/rebind/push 1,442 → 6 ms (tree 1,536 → 13). Tests: `tests/engines.rs` `moves_on_the_last_use_keep_value_semantics`, `rebinding_and_string_building_are_linear`; a "rebind, change, reassign" pattern in `tests/vm_fuzz.rs` (20,000 seeds, 0 mismatches; a pass that moves a live value gives 159 mismatches in 1,000, one that leaves Unit gives 6). `drics build` still copies here (see below). |
| F3 | **Fixed** on the VM and the tree-walker. A `Str` is now `Text`: kept inline up to 64 bytes, longer ones shared with their character count and, when not ASCII, an offset table (every 32nd character). `len()` O(1), indexing and `slice()` O(1) on ASCII and at most 32 steps otherwise, `s += x` appends in place when the string is not shared. 160,000-character string: index loop 7,970 ms → 19 ms (tree 7,952 → 40), 40,000 `len()` 377 → 1 ms, 40,000 `slice` 994 → 7 ms, 160,000 `+=` 592 → 14 ms (tree 485 → 22). Speed suite (`ab.py`, 9 runs): geomean 1.01x, `strings` 0.97x. `drics build` keeps its own O(n) string runtime. |
| F4 | **Fixed** (`native_c.rs` writes struct bodies depth-first). `recenum.drc` and `recenum2` build and print 1. |
| F5 | **Fixed** (`modules.rs` renames a variant named like a built-in type). `m.Bool(false)` resolves on every engine. |
| F6 | **Fixed.** One character in six comes from `"` `\` line ends, tabs, control characters, `$ { }`, non-ASCII and non-BMP; every probe of F6 now fails. A function with `requires` reports `ok (T cases, N met `requires`)`. |
| F7 | **Kept by design in 0.9.12** (RFC 0011, 3.3 gives every grant's run-time check as R015, `File.read:` and `File.write:` included): a sandbox denial still stops the run. What 0.9.12 changes: `std.fs` returns `Err` for everything the file system refuses (a missing file, permission denied), and mdlint now walks its root itself (`fs.list`, `fs.stat`), so it never asks for a path outside the grant; it keeps its `inside` check for links that leave the root. A link *inside* the root that points out of it still stops the run (R015), since only the sandbox can tell. A program-visible grant query, or denial as `Err`, would need an RFC change. |
| F8 | **Fixed in 0.9.10** (RFC 0011, 9.1): `exit(code)`, typed `Never`. csvq, jsonfmt and mdlint now take `args()` (and standard input: `read_stdin()`; csvq's file `-`, jsonfmt with no file, mdlint with no files reads paths from it) instead of environment variables, and exit 1 on an error, invalid JSON, a duplicate key or a lint problem, 2 on a bad command line. `find docs -name '*.md' \| drics run programs/mdlint/mdlint.drc --allow Io,File:docs,Env` exits 1 on this repository's 4 known M003s. |
| F9 | **Fixed.** R014 points at the `?` that failed (`r014.drc:6:16`, was `2:1`). |
| F10 | **Fixed.** New code L009: "exponents are not supported in Float literals: `2.5e3`", fix "write 2500.0". |
| F11 | **Fixed** (`\r`, approved by Hardik on December 23, 2026). csvq and jsonfmt use `"\r"`; `\u{...}` is still not supported. |
| F12 | **Fixed.** P001 "expected `,` or `}` after the variant, found `B`", fix "add `,` after `A(Int)`". |
| F13 | **Fixed.** E612 "TOML syntax error in the value of `effects`: expected `,` or `]` after a list item, found `"`", fix "remove the stray `"`". |
| F14 | **Fixed for `std.fs` in 0.9.12**: its errors are `PATH: WHAT` with a few fixed words (`not found`, `permission denied`, `is a directory`, ...; RFC 0011 keeps `Str` errors, open question 13), and `fs.stat` (`Ok(None)` when missing) or `fs.exists` tells "missing" from "is a directory" without OS text. mdlint dropped its `"Is a directory"` match. `read_file`'s own text is unchanged, so as not to break programs that match it. |
| F15 | Not changed: JSON test results change the public `--json` format that MCP `test` and `bench/traps/grade.py` parse. Proposal for Hardik: JSON Lines on stdout. |
| F16 | **Fixed.** The replay command is always the fix; an error's own fix moves to a note. |
| `fmt --diff \| head` | **Fixed.** A broken pipe ends output quietly with status 0 (every `print!`, the program's `print` included). Natively built binaries still get SIGPIPE. |
| E651 | **Fixed.** One E651 names every construct outside the subset (ten in notes, then a count). |
| MCP `lookup` | **Fixed.** A built-in method gives its signatures, such as `Str.split_once(Str) -> Option<(Str, Str)>`. |
| Native code | Open: `drics build` of the F2/F3 loops (`tests/engines/linear.drc`) takes 28 s; its list moves and string runtime are not yet the VM's. |
| loglens `--props` | Open, found by `--props` (also in 0.9.8): `stats.analyse` breaks `model.status_class`'s `requires`. |

## 1. Ranked findings

The ranking puts first what blocks real programs or gives wrong answers, then what costs the most time.

### 1.1 Bugs and performance cliffs

**F1. The VM copies a whole `List` on every function call (O(n) for each call). Recursive descent over a
character list is quadratic.** This was the biggest surprise. jsonfmt's first parser passed `cs: List<Str>`
and a position to each function, as in any language. A 50 KB file took 11.7 s, 100 KB took 45 s, and 500 KB
did not finish in 100 s. Native code runs the same program in about 2 ms.

```drics
fn at(cs: List<Str>, i: Int) -> Str { cs[i] }

fn main() uses Io {
    let cs = "a".repeat(100000).chars()
    let mut k = 0
    for i in range(0, 20000) { if at(cs, i) == "a" { k += 1 } }
    print(k)          // drics run: 12.2 s.  drics build: 0.002 s.
}
```

Measured cost of one call: 1,000 elements 5 µs, 10,000 elements 30 µs, 100,000 elements 550 µs, for
`List<Str>` and `List<Int>` alike. A `Str` argument is cheap (5 ms for 2,000 calls at 100,000 characters),
and so is a capture in a closure (0 ms). `let c = big` is cheap too, so only calls copy. Workaround in
jsonfmt: one loop with explicit stacks (`parse.drc` explains it), and `pretty_at` returns its own text
instead of threading an accumulator. After that, 50 KB takes 0.09 s, 130 times faster.

**F2. Copy-on-write without moves: rebinding a list and then pushing to it copies the list every time.**

```drics
let mut tl = []
for i in range(0, 20000) {
    let mut t2 = tl      // still shared with `tl`, so the push below copies all of it
    t2.push(i)
    tl = t2
}                        // 2.06 s; `tl.push(i)` directly: 2 ms
```

The same happens with `f = match f { InArr(xs) => { let mut ys = xs; ys.push(i); InArr(ys) } }` (2.6 s for
20,000), so a stack of enum frames, the natural way to write an iterative parser, is quadratic too. Only
in-place forms (`xs.push`, `xs[k].push`, `r.field.push`, `pop` and `push`) are fast. No diagnostic warns
about this, and the guide does not say it. A warning ("this copies `xs`, which is still used") or a move on
the last use would remove both F1 and F2.

**F3. `Str` indexing, `len()` and `slice()` are O(n) and grow faster than linearly.** `for i in range(0,
s.len()) { s[i] }` over 40,000 characters takes 1.2 s; over 80,000, 2.6 s; over 160,000, 17 s. `s.len()`
alone, called 40,000 times on a 160,000-character string, takes 0.65 s. `s += "x"` repeated 160,000 times
takes 1.4 s, which is also quadratic. Workaround: `s.chars()` once, index the list, and collect pieces in a
list and `join` them once at the end. Every parser has to know this. loglens already worked around the
same problem in 0.3 (its comment on `top_n`), so this has hurt before.

**F4. `drics build` emits C that does not compile for a recursive enum held in a tuple (E652, "this is a
bug in Drics").**

```drics
enum J { Leaf(Int), Node(List<(Str, J)>) }

fn main() uses Io {
    let j = Node([("a", Leaf(1))])
    match j { Node(kv) => print(kv.len()), Leaf(n) => print(n) }
}
// error[E652]: ... <stdin>:686:22: error: field 'f1' has incomplete type
```

`enum J { Leaf(Int), Node(List<J>) }` builds and runs. So jsonfmt's `Json` (objects are `List<(Str, Json)>`)
cannot be built natively at all, even its closure-free `bench.drc`.

**F5. A variant named after a built-in type works in its own module, but not when qualified from another
module.**

```drics
// m.drc
pub enum J { Bool(Bool), Num(Int) }
// main.drc
import m
fn main() uses Io { print(m.Bool(false)) }   // E014: unknown function `m.Bool`; fix: did you mean `Bool`?
```

`m.Num(1)` works. Either the definition should be refused (with a clear code) or `m.Bool` should resolve.
The "did you mean `Bool`?" fix is wrong. I renamed the variant `Flag`.

**F6. `--props` never generates `"`, `\`, a line end, a control character or `$` in a `Str`, so it cannot
find escaping bugs, which are the main bugs of any printer.** I broke `print.quote` on purpose (no escape for
`"`), and `roundtrip` still passed 2,000 cases. Only the hand-written test caught it. Probe:

```drics
fn p_quote(s: Str) -> Bool ensures result { not s.contains("\"") }       // passes 5,000 cases
fn p_backslash(s: Str) -> Bool ensures result { not s.contains("\\") }   // passes
fn p_newline(s: Str) -> Bool ensures result { not s.contains("\n") }     // passes
fn p_ctrl(s: Str) -> Bool ensures result { s.chars().all(fn(c: Str) -> Bool { c.code() >= 32 }) }  // passes
fn p_long(s: Str) -> Bool ensures result { s.len() < 10 }                // fails only after 2,001 cases
```

There is a related problem: "ok (2000 cases)" does not say how many cases passed `requires`. W501 appears
only when none passed. For `roundtrip(j) requires value.valid(j)`, most generated `Num(s)` are invalid, so
the property may have been almost vacuous, and nothing says so. Suggestion: print "2000 cases, 37 met
`requires`", and generate the characters that matter for text (quotes, backslashes, line ends, control
characters, surrogates and non-BMP characters).

**F7. A denied `read_file` stops the program (R015) and does not return `Err`.** mdlint follows links. Under
`--allow File:docs`, one link to `../README.md` would stop the whole run. So the crawler has to decide
before it reads, with a hand-written `normalize` and `inside`, which copies the sandbox's own rule and could
drift from it. A denial returned as `Err` (or a `File` grant query) would let a program fail softly.

**F8. A validator cannot fail: there is no `exit(code)`.** jsonfmt `check` on invalid JSON, and mdlint
with 50 problems, both exit 0, so neither can fail CI or a shell `&&`. `exit` is in RFC 0011, 9.1 (prelude
additions). For linters and validators, this is the missing piece that matters most after `args()`.

### 1.2 Confusing or misleading messages

**F9. R014 (`?` stopped a test) points at the `test` line, not at the `?` that failed.**

```drics
fn f() -> Result<Int, Str> { Err("no") }
test "q" {
    let a = 1
    let b = f()?          // the failing `?`
}
// error[R014]: `?` stopped the test at Err("no")
//  --> r014.drc:2:1      <- the `test "q" {` line
```

In a test with five `?`s, you have to guess which one failed. Every other runtime error points at its
expression.

**F10. Floats in exponent form fail with a misleading parse error.** `print(2.5e3)` gives `P001: expected
`)` to close the call, found `e3``. The literal is simply not supported. A lexer error ("exponents are not
supported in Float literals; write 2500.0") would say what is wrong.

- **F11. There is no `\r` escape (L003), and no `\u{...}`.** Every CSV and JSON tool needs `\r`; all three
  tools define `fn cr() -> Str { from_code(13) }`. The L003 fix does list the valid escapes, which helps.
- **F12. Enum variants need commas on separate lines, but record fields do not.** `enum E {\n A(Int)\n B\n}`
  gives `P001: expected `}` to close the enum, found `B``, with no fix. `type T {\n a: Int\n b: Int\n}`
  is fine. Either accept both forms, or give a fix ("add `,` after `A(Int)`").
- **F13. A TOML syntax error in drics.toml is reported as a type error.** `effects = ["Io", "Env""]` (a
  stray quote) gives `E612: the value of effects must be a string or a list of strings`.
- **F14. Messages repeat the path.** `read_file` errors begin with the path (`docs/nope.md: No such file or
  directory (os error 2)`), so a program that adds context prints the path twice. The OS text is also the
  only way to tell "missing" from "is a directory" (mdlint matches `"Is a directory"`), which is
  platform-specific.
- **F15. `drics test --json` prints test results as text on stdout and only the diagnostics as JSON on
  stderr.** The MCP `test` tool does return structured per-test results, so this only affects shell
  scripts.
- **F16. The `replay with ...` hint moves between `note:` and `fix:`** across two `--props` failures in the
  same run.

### 1.3 Missing library functions (and the RFC 0011 module that would provide them)

In order of how much code each one cost. Lines are those I wrote to work around the gap.

| Missing | Workaround, and lines | RFC 0011 |
|---|---|---|
| `args()`, `read_stdin()` | every tool reads its input from environment variables (`CSVQ_QUERY`, `MDLINT_FILES`, ...), so it cannot be used in a pipe (added in 0.9.10; the tools use them) | 9.1 prelude |
| `exit(code)` | none possible (F8; added in 0.9.10) | 9.1 prelude |
| listing a folder | mdlint crawls links from `MDLINT_FILES="$(find docs -name '*.md')"`, ~30 lines | `std.fs` `list`, `walk`, `exists` |
| `parse_float` | `num.parse_num`, 30 lines; no exponents | 9.3 Str |
| `Float.fixed(n)` | `num.fixed`, 20 lines, which is inexact for 1.005 | 9.3 Float |
| CSV | `csv.drc`, 120 lines plus tests | `std.csv` (**done in 0.9.11**) |
| JSON | the whole of jsonfmt, ~450 lines | `std.json` (**done in 0.9.11**) |
| path `join`, `parent`, `normalize` | `paths.drc`, 45 lines | `std.path` |
| `trim_end`, `pad_start`, `pad_end` | in `table.drc`. `trim()` there first removed the padding of a right-aligned first column, a real bug | 9.3 Str |
| `Set<T>` | `List.contains` on anchors (O(n) for each link) or `Map<Str, Bool>` | 9.3 |
| `Map` keys of `List` or tuples (E028) | csvq joins the group-by key fields with `from_code(31)` | not proposed; RFC 0011's `Key` bound is still Int, Str, Bool |
| `List.enumerate`, `zip` | `for i in range(0, xs.len())` and then `xs[i]` | 9.3 List |
| `Map.entries()` | `for k in m { let v = m[k] }` | 9.3 Map |
| hex formatting and parsing | `hex4` twice in jsonfmt | `std.hex` (bytes only), or `Int.to_hex` (not proposed) |

### 1.4 Awkward syntax

- **No string literal inside `${}` (L004)** made me write `let sep = ", "` before every `join` that ends up
  in a message. `xs.join("")` outside `${}` is fine, but `"${xs.join(", ")}"` is not, and that is the most
  common case in report code. I ended up hoisting every separator out of habit (about 20 lines across the
  three tools), so the rule also costs more than its literal scope, because it is easier to always hoist
  than to remember where the rule applies.
- **`a | b` patterns cannot bind (E029)**, so `Sum(c) | Avg(c) | Least(c) | Most(c) => Some(c)` became four
  arms. This is documented, but it is the kind of thing a user writes first.
- **No `const`.** `fn max_depth() -> Int { 500 }` is fine but noisy.
- **Closures need written types** (`fn(r: List<Str>) -> Bool { ... }`) in most places I used them. The
  formatter then breaks one-line `filter`/`map` chains into blocks, such as
  `.filter(fn(s: Str) -> Bool {\n not s.is_empty()\n})`.
- **The formatter cannot split long string literals**, so test fixtures for parsers become very long
  lines, and a call around one becomes six lines (`issues.push(\n issue(\n ...`).

### 1.5 Native backend (`drics build`)

| Tool | Result |
|---|---|
| csvq (`csvq.drc`) | E651 at `read_file`. Behind it, `query` uses `Map` and closures everywhere |
| mdlint | E651 at `.map()` (`mdlint.drc:36`). `Map`, closures and `read_file` are everywhere |
| jsonfmt | E651 at `env_var`. Its closure-free `bench.drc` hits E652, a C compile error (F4) |
| csvq `bench.drc` (CSV parser only) | **builds and runs: 0.23 s, against 1.45 s on the VM (6.4 times faster)** |

- E651 names only the first unsupported construct. You fix it and find the next one, which for a real
  program is a long loop. A `--why-not` list of all of them would help.
- `read_file`, `env_var` and `now_ms` are not supported natively, so no real tool (input from a file or the
  environment) builds today, and a native benchmark cannot time itself. The benches generate their input and
  are timed from outside.

### 1.6 Tooling

- **MCP `run` cannot run any of the three tools.** It never grants `Env` (E448/E440), and without `args()`,
  `Env` is the only way to give a CLI program input. So an agent can `check` and `test` these tools through
  MCP but cannot run them. Once `args()` exists, MCP `run` needs an `args` parameter.
- **MCP `lookup` of a built-in method gives no types.** `split_once` returns `{"kind": "method",
  "arguments": 1, "effects": []}`, not `split_once(sep: Str) -> Option<(Str, Str)>`. A program function
  does get its full signature.
- **`drics fmt --diff | head` panics**: "failed printing to stdout: Broken pipe", with a Rust backtrace hint.
- **`check --prove`** proved 2 of the 20 distinct contracts and call preconditions it looked at in csvq and
  jsonfmt. The rest are "unsupported":
  any `for` or `while` loop, `Float`, tuples, `.ok_or()`, and recursive enums (`Json`). That is expected at
  this stage, but it means contracts in real code are, for now, checked only at run time and by `--props`.
- **LSP works well.** In a scripted session (`target/dogfood/lsp_session.py`): diagnostics on the unsaved
  buffer with a "did you mean `num.parse_num`" fix, hover with signature, effects and the doc comment,
  hover on locals, closure parameters, fields and modules (with their budget), go to definition across
  modules, formatting, and cross-module diagnostics: renaming `num.parse_num` in an open `num.drc` buffer
  re-publishes E601 for the open `query.drc`. Completion is "not supported" (-32601), as documented. My
  first client hung because of my own pipe buffering, not the server.

### 1.7 Performance (VM against native, and against Python)

| Input | `drics run` | `drics build` | Python 3 (for scale) |
|---|---|---|---|
| csvq: 50,000 rows, 1.7 MB, `where | group 2 keys: count, sum, avg | sort | limit` | 2.4 s (parsing alone 0.86 s) | refused (E651) | 0.29 s (csv module, the same query) |
| csvq bench: parse 1.8 MB of generated CSV | 1.45 s | 0.23 s | |
| mdlint: `docs/`, 31 files | 0.57 s | refused | |
| mdlint: whole repository, 103 files | 3.6 s (2.1 s user) | refused | |
| mdlint: 4 generated files, 2.3 MB, 36,000 links | 1.95 s | refused | |
| jsonfmt check / compact / pretty, 494 KB | 0.92 / 0.78 / 2.48 s | refused | 0.27 s (`json.load` and `dumps(indent=2)`) |
| jsonfmt, the first recursive-descent parser, 50 KB / 100 KB | 11.7 s / 45 s (F1) | | |
| jsonfmt bench: parse 2.1 MB of generated JSON | 3.2 s | E652 (F4) | |

After the F1/F2/F3 workarounds, the VM is about 3 to 10 times slower than Python's C-backed `csv` and `json`
modules. That is fine for tools. Without the workarounds it is unusable beyond about 50 KB, and nothing warns
you.

---

## 2. What was pleasant

- **Effect budgets cost nothing and read well.** `"*" = []` plus one entry module made every parser, query
  engine and printer provably pure, and `drics capabilities` shows the call path to each effect. The E611
  check (a module budget wider than the package's effects) caught my over-wide `bench` budget at once.
- **`--props` found two real missing preconditions within seconds.** `parse.space([], -1)` indexed below
  zero, and `[""].code()` crashed. Both came with a shrunk input and a replay command.
- **The checker's messages are mostly excellent.** E029, E028 and E004 each say what to do. E601 offers
  "did you mean `num.parse_num`?". E442 rejected a path outside `--allow File:docs` before the run started.
- **Value semantics made the logic simple.** No aliasing bugs in a query engine that rebuilds tables at each
  stage. Recursive enums, tuples in `for (a, b)`, `if let Some((l, r)) = s.split_once(...)` and `?` in tests
  all worked the first time.
- **`drics fmt` is predictable**, and `drics test` on the entry file runs every module's tests (they are
  listed per module in `capabilities`).
- **The LSP**: hover with effects and the call path, and cross-module go to definition, worked on the first
  try.
- **Native code, where it applies, is fast**: 6.4 times faster than the VM for the CSV parser, with one
  command.

## 3. Suggested next work, from this report

1. F1/F2: share list arguments instead of copying them (they are immutable parameters, E004), or move on
   the last use. This is a performance cliff that every non-trivial program hits.
2. `args()`, `read_stdin()`, `exit()` (RFC 0011, 9.1), then MCP `run` with `args`.
3. F6: the `--props` string generator (quotes, backslashes, line ends, control characters), and report how
   many cases met `requires`.
4. F4 (E652) and F5 (`m.Bool`): small, real bugs.
5. F9 (R014's location), F10 and F11 (float exponent, `\r`), F12 (enum commas): cheap message fixes.
6. F3: O(1) `Str.len()`, and indexing by a character offset table or byte offsets.

---

## 0.9.25: two programs split into a library and an application (December 25, 2026)

The first exit check of RFC 0012's stage 0.9.(N+4) ("two packages of `programs/` split into a library
and an application"). Nothing in the tools' behavior changed.

| Application | Library | What moved | Tests |
|---|---|---|---|
| [csvq](csvq/) (`Io, File, Env`) | [csvquery](csvquery/), `effects = []` | `sheet`, `num`, `query`, `table` and `answer` (now `csvquery.answer`, in its `lib.drc`) | 18 from csvq, as before: 2 of its own and the library's 16 |
| [jsonfmt](jsonfmt/) (`Io, File, Env`) | [jsonshape](jsonshape/), `effects = []` | `shape.drc`, now the library's `lib.drc` (`shape.x` became `jsonshape.x`) | 14 from jsonfmt, as before: 4 of its own and the library's 10 |

Each application names its library in `[dependencies]` with a `path`, grants it nothing (`"csvquery" = []`),
and commits its `drics.lock`. `drics capabilities --deps` shows each library as pure. The test
`the_programs_split_into_packages_check_locked_with_the_same_output_everywhere` (tests/lock.rs) runs
`check`, `capabilities --deps` and `test` with `--locked` on both, and compares their output byte for byte,
on Linux and on Windows CI: the second exit check, one lock giving the same output on two machines.

What I noticed while splitting them:

- Moving a module into a package changes its name in the program (`query` became `csvquery.query`), so
  `drics capabilities` and test names change too (`test csvquery.sheet: quoted fields`). Only the
  importing lines and the qualified calls had to change: four lines in csvq and six in jsonfmt, besides the code that moved.
- `drics test` on the application runs the library's tests too, which is what I wanted here; there is
  no flag to run only the application's own tests.
- A package without code of its own still needs a `lib.drc` for `import key`. csvquery's `lib.drc`
  holds `answer`, so there was something natural to put there.
