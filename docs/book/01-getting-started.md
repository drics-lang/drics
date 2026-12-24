# 1. Getting started

This chapter gets Drics onto your machine and walks through the four commands you will use every
day: `run`, `check`, `test` and `fmt`.

## Installing Drics

Drics is one program, `drics`. Today you build it from source with Rust's `cargo`. It needs no
other dependencies:

```sh
cargo build --release
./target/release/drics --version      # Drics 0.9.18 (prototype)
```

Put `target/release/drics` somewhere on your `PATH`. The rest of this book just writes `drics`.

Drics files end in `.drc`.

## Your first program

Save this as `hello.drc`:

<!-- book: as=hello.drc -->
```drics
fn greeting(name: Str) -> Str {
    "Hello, ${name}!"
}

fn main() uses Io {
    print(greeting("world")) // output: Hello, world!
}

test "greeting uses the name" {
    expect greeting("Ada") == "Hello, Ada!"
}
```

A few things to notice already:

- `fn` declares a function. Parameter types and the return type are written out.
- The last expression of a block is its value, so `greeting` needs no `return`.
- `"${name}"` puts a value inside a string.
- `main` says `uses Io`, because it prints. A function that prints, reads a file or looks at the
  clock must say so in its signature. Chapter 6 explains why. `greeting` has no `uses`, so it is
  *pure*: it can only compute.
- A `test` lives right next to the code it tests.

Comments in this book that say `// output: ...` show what the program prints. They are ordinary
comments, and the book's checker uses them to make sure the output really is what the book says.

## `drics run`

`drics run` checks the whole program and then runs `main`:

```console
$ drics run hello.drc
Hello, world!
```

If the program has an error, nothing runs. Words after the file name are the program's arguments
(chapter 2 shows `args()`).

## `drics check`

`drics check` finds mistakes without running anything. Every type, effect and name is checked
before the program starts:

```console
$ drics check hello.drc
hello.drc: ok
```

Here is a program with two mistakes:

<!-- book: as=oops.drc -->
```drics
fn total(prices: List<Int>) -> Int {
    let sum = 0
    for p in prices {
        sum += p // error: E004
    }
    print(sum) // error: E003
    sum
}
```

```console
$ drics check oops.drc
error[E004]: cannot assign to `sum`: it is not mutable
 --> oops.drc:4:9
  |
4 |         sum += p // error: E004
  |         ^
  = fix: declare it with `let mut sum = ...`

error[E003]: fn `total` calls `print`, which uses effect `Io`, but fn `total` does not declare it
 --> oops.drc:6:5
  |
6 |     print(sum) // error: E003
  |     ^
  = fix: add `uses Io` to the signature of fn `total`

```

(The `// error:` comments are markers the book's checker uses: they say which error that line must
produce. They are not part of Drics.)

Every diagnostic has a stable code (`E004`), the place, and usually a `fix` line. Many fixes are
mechanical, and `drics fix` can apply them for you (chapter 12):

```console
$ drics fix oops.drc
fixed 1 x E004 (let-mut)
fixed 1 x E003 (add-uses)
oops.drc: ok (2 fix(es) applied)
```

`let sum` became `let mut sum`, and `total` gained `uses Io`.

## `drics test`

`drics test` checks the program and runs every `test` block. By default it prints only the
failures and the totals:

```console
$ drics test hello.drc
1 passed, 0 failed
```

Add `--verbose` to see every test:

```console
$ drics test hello.drc --verbose
test greeting uses the name ... ok

1 passed, 0 failed
```

Chapter 8 covers testing in depth.

## `drics fmt`

There is exactly one layout for Drics code, and `drics fmt` produces it. It has no options, so
there is nothing to configure and nothing to argue about. Given this file:

<!-- book: as=messy.drc nofmt -->
```drics
fn  add(a:Int,b:Int)->Int{a+b}
```

```console
$ drics fmt --check messy.drc
messy.drc
1 file(s) checked, 1 would be reformatted
$ drics fmt messy.drc
formatted messy.drc
1 file(s) checked, 1 reformatted
```

Now `messy.drc` reads:

```drics
fn add(a: Int, b: Int) -> Int {
    a + b
}
```

`drics fmt` also takes folders (`drics fmt src tests`), and `--check` exits with status 1 when a file
would change, which is what you want in CI. It never changes what a program means: it checks its own
output before writing.

## The commands at a glance

| Command | What it does |
|---|---|
| `drics run FILE [ARGS]` | check, then run `main` |
| `drics check FILE` | check only; `--json` for tools |
| `drics test FILE` | check, then run the tests |
| `drics fmt FILE-OR-DIR` | format in place; `--check`, `--diff` |
| `drics fix FILE` | apply the checker's safe fixes |
| `drics capabilities FILE` | list the effects `main` and each test need (chapter 7) |
| `drics build FILE` | compile to a native binary (chapter 11) |
| `drics --help` | everything else |
