# 8. Testing

Tests in Drics live in the same file as the code. They can call every function in the file,
private ones too.

## `test` and `expect`

A `test` block has a name and a body. `expect` checks a condition:

<!-- book: as=price.drc -->
```drics
fn discount(total: Int, code: Str) -> Int {
    match code.lower() {
        "half" => total / 2,
        "ten" => total - total / 10,
        _ => total,
    }
}

test "codes are case-insensitive" {
    expect discount(100, "HALF") == 50
    expect discount(100, "ten") == 90
}

test "an unknown code changes nothing" {
    expect discount(100, "free") == 100
}
```

```console
$ drics test price.drc --verbose
test codes are case-insensitive ... ok
test an unknown code changes nothing ... ok

2 passed, 0 failed
```

There is no `assert`, and no `assert_eq`: `expect a == b` shows both sides when it fails.

<!-- book: as=failing_test.drc -->
```drics
fn double(n: Int) -> Int {
    n + n
}

test "double" {
    expect double(3) == 7 // runtime error: R008
}
```

```console
$ drics test failing_test.drc
test double ... FAILED
error[R008]: expect failed: double(3) == 7
 --> failing_test.drc:6:5
  |
6 |     expect double(3) == 7 // runtime error: R008
  |     ^
  = note: left:  6
  = note: right: 7


0 passed, 1 failed
```

A few rules:

- Inside a test, `?` on an `Err` or `None` fails the test (R014), so `let n = parse(s)?` needs no
  `match`.
- `return` is not allowed in a test (E017).
- What a test prints is kept, not shown.
- Tests are hermetic: `args()` is `[]` and standard input is empty.
- A test that has effects declares them: `test "reads" uses File { ... }`.

```drics
fn parse_age(s: Str) -> Result<Int, Str> {
    let n = s.trim().parse_int()?
    if n < 0 {
        return Err("negative")
    }
    Ok(n)
}

test "parse_age" {
    let n = parse_age(" 42 ")?
    expect n == 42
    expect parse_age("-1") == Err("negative")
    expect parse_age("x").is_err()
}
```

Because most Drics code is pure (chapter 6), most tests need nothing else: call, compare, done.

## Property tests from contracts: `--props`

Unit tests check the cases you thought of. `--props` checks the ones you did not. For every pure
function with `requires` or `ensures`, it generates many inputs (200 by default), keeps the ones that
satisfy `requires`, and checks `ensures` and every run-time check on each.

This `clamp` has a bug that its one test misses:

<!-- book: as=clamp.drc -->
```drics
fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo {
        return lo
    }
    n
}

test "inside the range" {
    expect clamp(5, 0, 10) == 5
}
```

```console
$ drics test clamp.drc
1 passed, 0 failed
$ drics test clamp.drc --props
props clamp ... FAILED
error[R002]: contract broken: `clamp` ensures `result >= lo and result <= hi`
 --> clamp.drc:3:13
  |
3 |     ensures result >= lo and result <= hi
  |             ^
  = note: the function itself is wrong: it returned 1
  = note: found by --props after 3 case(s) (seed 1), shrunk from clamp(424147, -7, 409331)
  = note: arguments: n = 1, lo = 0, hi = 0; result = 1
  = fix: replay with `drics test clamp.drc --props --seed 1 --only clamp`


props (seed 1): 0 passed, 1 failed, 0 skipped
1 passed, 0 failed
```

The failure is **shrunk** to a small case (`clamp(1, 0, 0)`), and the seed is fixed, so it
reproduces every time. Useful flags:

| Flag | Does |
|---|---|
| `--seed N` | a different sequence of inputs |
| `--cases N` | how many inputs per function |
| `--only NAME` | one function |
| `--props=extreme` | also the smallest and largest `Int` |

Ints are drawn within a million of zero, so an overflow is only reported when ordinary inputs cause
it; `--props=extreme` goes further. Functions with effects or with function parameters are skipped,
and the report says so.

## Record and replay

Every effect goes through a built-in, so Drics can write down everything a run saw and did, and
play it back. Given a file and a program that reads it:

<!-- book: as=notes.txt -->
```text
first
second
```

<!-- book: as=lines.drc -->
```drics
fn count_lines(path: Str) -> Result<Int, Str> uses File {
    let text = read_file(path)?
    Ok(text.lines().len())
}

fn main() -> Result<Unit, Str> uses Io, File {
    let n = count_lines("notes.txt")?
    print("${n} lines")
    Ok(())
}
```

`--record` writes a trace:

```console
$ drics run lines.drc --record trace.json
2 lines
recorded 2 effect call(s) to trace.json
```

The trace is JSON, one event per line:

<!-- book: matches=trace.json -->
```json
{"drics_trace":1,"drics":"0.9.18","program":"lines.drc","seed":null,"tzdb":"2026f","events":[
  {"call":"read_file","effect":"File","args":["notes.txt"],"result":{"Ok":"first\nsecond\n"}},
  {"call":"print","effect":"Io","args":["2 lines"],"result":null}
]}
```

`drics replay` runs `main` again and answers every effect from the trace. It reads no file, no
variable and no clock, so a bug report with a trace reproduces on any machine:

```console
$ drics replay lines.drc trace.json
2 lines
$ drics replay lines.drc trace.json --check
replay: matches the trace (2 of 2 effect call(s))
```

If the program changes so that it makes different calls, the replay says exactly where it
diverged (R016), with the call path. `--diff` compares the output instead.

**A trace can contain secrets**: every file the program read and every environment variable.
Treat it like the data it records. (Random tokens and password hashes are redacted for you.)

## Traces as test fakes: `--fakes`

`drics test --fakes TRACE` answers the tests' file, environment and clock calls from a trace, so a
test with effects runs the same everywhere. A trace is plain JSON, so you can also write a small
one by hand as a fixture:

<!-- book: as=fake.json -->
```json
{"drics_trace":1,"events":[
  {"call":"read_file","effect":"File","args":["big.txt"],"result":{"Ok":"a\nb\nc\n"}}
]}
```

<!-- book: as=fakes.drc test="--fakes fake.json" -->
```drics
fn count_lines(path: Str) -> Result<Int, Str> uses File {
    let text = read_file(path)?
    Ok(text.lines().len())
}

test "counts three lines" uses File {
    expect count_lines("big.txt") == Ok(3)
}
```

```console
$ drics test fakes.drc --fakes fake.json
1 passed, 0 failed
```

There is no `big.txt` on disk; the test never touched the file system. Calls are matched by name
and arguments, and a call the trace cannot answer stops the test with R017.

## Deterministic time and randomness

Two flags take the last sources of surprise out of a run:

- `--seed N` makes `std.random` draw the same numbers every time. `drics test` always seeds it
  (with 1, unless you give `--seed`), so tests that draw are repeatable.
- `--clock 2026-12-23T09:30:00Z` starts a fake clock at that instant. Only `time.sleep` moves it,
  and it does so without waiting.

<!-- book: as=clock.drc -->
```drics
import std.time

fn main() uses Io, Clock {
    print(time.format_rfc3339(time.now()))
    time.sleep(time.minutes(90))
    print(time.format_rfc3339(time.now()))
}
```

```console
$ drics run clock.drc --clock 2026-12-23T09:30:00Z
2026-12-23T09:30:00Z
2026-12-23T11:00:00Z
```

The 90-minute sleep returns at once. Tests can use the same flags:

<!-- book: as=dice.drc -->
```drics
import std.random

fn roll() -> Int uses Random {
    random.int(1, 7)
}

test "a roll is a die face" uses Random {
    let r = roll()
    expect r >= 1 and r <= 6
}
```

```console
$ drics test dice.drc --seed 42
Random is seeded (--seed 42): not for secrets
1 passed, 0 failed
```
