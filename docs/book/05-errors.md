# 5. Errors

Drics has no exceptions and no `null`. There are two kinds of failure, and they are handled
differently:

- **Expected failures**, like a file that is missing or text that is not a number, are *values*:
  a `Result<T, E>` or an `Option<T>`. The types make you handle them.
- **Bugs**, like an index out of range, an overflow or a broken contract, *stop the program* with
  a run-time error (an R-code). You do not catch these; you fix the code.

## `Result` and `?`

A function that can fail returns `Result<T, E>`. Inside it, `?` after a `Result` means: if this
is an `Err`, return it from the function now; otherwise give me the `Ok` value.

```drics
fn parse_pair(text: Str) -> Result<(Int, Int), Str> {
    let parts = text.split(",")
    if parts.len() != 2 {
        return Err("expected two numbers, got `${text}`")
    }
    let a = parts[0].parse_int()?
    let b = parts[1].parse_int()?
    Ok((a, b))
}

fn main() uses Io {
    print(parse_pair("3, 4")) // output: Ok((3, 4))
    print(parse_pair("3"))    // output: Err("expected two numbers, got `3`")
    print(parse_pair("3,x"))  // output: Err("not an integer: \"x\"")
}
```

`?` works on an `Option` too, in a function that returns an `Option`: a `None` returns `None`.

### The error types must match

`?` passes the error on unchanged, so its type must be the function's error type. Here
`parse_int` fails with a `Str`, but the function promises an `Int` error:

```drics
fn port(text: Str) -> Result<Int, Int> {
    let n = text.parse_int()? // error: E101
    Ok(n)
}
```

Convert the error first. There are three helpers for that:

| You have | You want | Write |
|---|---|---|
| `Result<T, E1>` | `Result<T, E2>`, built from the old error | `r.map_err(fn(e) { ... })?` |
| `Result<T, E1>` | `Result<T, E2>`, with a fixed error | `r.or_err(new_error)?` |
| `Option<T>` | `Result<T, E>` | `o.ok_or(error)?` |
| `Result<T, E>` | `Option<T>` | `r.ok()?` |

```drics
type Config {
    port: Int
    host: Str
}

fn parse_config(lines: Map<Str, Str>) -> Result<Config, Str> {
    let host = lines.get("host").ok_or("missing `host`")?
    let raw = lines.get("port").ok_or("missing `port`")?
    let port = raw.parse_int().map_err(fn(e) { "bad port: ${e}" })?
    Ok(Config { port, host })
}

fn status(code: Str) -> Result<Int, Int> {
    let n = code.parse_int().or_err(400)?
    if n < 100 {
        return Err(400)
    }
    Ok(n)
}

fn main() uses Io {
    let mut m = Map()
    m["host"] = "localhost"
    m["port"] = "80x"
    print(parse_config(m)) // output: Err("bad port: not an integer: \"80x\"")
    print(status("abc"))   // output: Err(400)
    print(status("204"))   // output: Ok(204)
}
```

### Handling the error

At some point you decide what an error means. Use `match`, `if let`, or `unwrap_or` for a
default:

```drics
fn main() uses Io {
    let n = "x".parse_int().unwrap_or(0)
    print(n) // output: 0
    match "12".parse_int() {
        Ok(v) => print("got ${v}"), // output: got 12
        Err(e) => print("error: ${e}"),
    }
}
```

There is no `unwrap()` that crashes on `Err`. If you are sure a value is there, say what happens
if you are wrong.

### `main` can fail too

If `main` returns `Result<Unit, Str>`, `?` works in `main`, and an `Err` ends the run with status 1:

<!-- book: as=failing.drc -->
```drics
fn main() -> Result<Unit, Str> uses Io {
    let n = "seven".parse_int()?
    print(n)
    Ok(())
}
```

```console
$ drics run failing.drc
main returned Err("not an integer: \"seven\"")
```

## Contracts: `requires` and `ensures`

A function can state what it needs from its caller (`requires`) and what it promises in return
(`ensures`). They go after the signature, before the `{`. In an `ensures`, `result` is the value
the function returns:

```drics
fn withdraw(balance: Int, amount: Int) -> Int
    requires amount > 0
    requires amount <= balance
    ensures result >= 0
{
    balance - amount
}

fn main() uses Io {
    print(withdraw(10, 3)) // output: 7
}
```

Contracts are checked every time the function runs. A broken `requires` is the caller's bug
(R001):

<!-- book: as=withdraw.drc -->
```drics
fn withdraw(balance: Int, amount: Int) -> Int
    requires amount > 0
    requires amount <= balance
    ensures result >= 0
{
    balance - amount
}

fn main() uses Io {
    print(withdraw(1, 3)) // runtime error: R001
}
```

```console
$ drics run withdraw.drc
error[R001]: contract broken: `withdraw` requires `amount <= balance`
  --> withdraw.drc:10:11
   |
10 |     print(withdraw(1, 3)) // runtime error: R001
   |           ^
   = note: the caller broke this precondition
   = note: called with balance = 1, amount = 3
```

A broken `ensures` is the function's own bug (R002). Here `abs` forgot the negative case:

```drics
fn abs(n: Int) -> Int
    ensures result >= 0 // runtime error: R002
{
    n
}

fn main() uses Io {
    print(abs(-2))
}
```

Contracts are more than comments:

- `drics test --props` generates inputs and checks every contract on them (chapter 8).
- `drics check --prove` tries to prove them with the z3 solver, if you have it installed.
- `drics build --release` keeps the `requires` of `pub` functions in native code (chapter 11).

Two rules keep contracts honest. A contract must be pure: printing or reading a file in one is
error E006. And `result` is reserved for `ensures`, so you cannot name a variable `result`:

```drics
fn total(xs: List<Int>) -> Int {
    let result = xs.sum() // error: E022
    result
}
```

`drics fix` renames it to `res` for you.

## Run-time errors

When a bug stops the program, Drics prints an R-code, the line, and usually a fix. These are the
ones you will meet most:

| Code | Cause | Avoid it with |
|---|---|---|
| R001 | a `requires` is false | check before calling |
| R002 | an `ensures` is false | fix the function |
| R003 | `Int` overflow | `BigInt`, or smaller numbers |
| R004 | division by zero | check the divisor |
| R005 | index out of bounds | `xs.get(i)` |
| R013 | missing map key | `m.get(k)`, `m.get_or(k, d)` |

```drics
fn ratio(a: Int, b: Int) -> Int {
    a / b // runtime error: R004
}

fn main() uses Io {
    print(ratio(10, 0))
}
```

The exit status is 1. In a test, a run-time error fails that test, and the others still run.
