# 6. Effects

This is the chapter that makes Drics different. Read it even if you skim the others.

## The idea

In most languages, any function can print, read a file, call the network or look at the clock,
and the only way to know is to read its body, and the bodies of everything it calls. In Drics,
**a function's signature says everything it can touch**. Those things are called *effects*:

| Effect | What it allows |
|---|---|
| `Io` | the terminal: `print`, `eprint`, `read_line`, `read_stdin`, `exit` |
| `File` | reading and writing files: `read_file`, `write_file`, `std.fs` |
| `Clock` | the current time: `now_ms`, `time.now`, `time.sleep` |
| `Env` | environment variables, `args()`, the current directory |
| `Net` | the network (reserved: no built-in uses it yet) |
| `Random` | random numbers: `std.random` |

`drics effects` prints this list. A function declares its effects with `uses`:

```drics
fn load(path: Str) -> Result<Str, Str> uses File {
    read_file(path)
}

fn main() uses Io, File {
    match load("missing.txt") {
        Ok(text) => print(text),
        Err(_) => print("no file"), // output: no file
    }
}
```

A function with no `uses` is **pure**: it can only compute a value from its arguments. Same
arguments, same answer, nothing else happens.

## The checker enforces it

Effects pass up the call chain. If `report` calls `load`, and `load` uses `File`, then `report`
needs `File` too:

```drics
fn load(path: Str) -> Result<Str, Str> uses File {
    read_file(path)
}

fn report(path: Str) -> Int {
    load(path).unwrap_or("").len() // error: E003
}
```

The fix line says exactly what to add (`add uses File to the signature of fn report`), and
`drics fix` adds it, following the chain of callers all the way up.

The opposite mistake is a warning. Declaring an effect you do not use is W001:

```drics
fn add(a: Int, b: Int) -> Int uses File { // warning: W001
    a + b
}
```

Methods on values (`.len()`, `.map()`, ...) are always pure in themselves, and so are operators.
There is no hidden way to perform an effect: no global variables, no static initializers, no
reflection.

## Why it matters

- **Reading code.** `fn price(order: Order) -> Int` cannot touch the disk or the network. You can
  trust that from the signature, without reading the body.
- **Testing.** A pure function needs no mocks, fixtures or setup: call it and compare the result.
  A good Drics program keeps its effects in a thin layer near `main`, and everything else pure.
- **Safety.** Because Drics knows what a program can do before it runs, it can run code you did
  not write in a sandbox that grants only some effects (chapter 7), and refuse to start if the
  program needs more.
- **Replay.** Every effect goes through a known built-in, so Drics can record a run and replay it
  exactly (chapter 8).
- **AI agents.** A model that writes code gets an error, with a fix, the moment it reaches for an
  effect it was not given. Module budgets (chapter 9) make that a project-wide rule.

## Contracts are pure

`requires` and `ensures` may not have effects, so checking a contract can never change what the
program does:

```drics
fn positive(n: Int) -> Int
    requires print(n) == () // error: E006
{
    n
}
```

## Function values carry their effects

A function type can say what effects it allows: `Fn(Int) -> Int uses Io`. Without `uses`, it
allows none, so a parameter of type `Fn(Int) -> Int` takes only pure functions:

```drics
fn twice(f: Fn(Int) -> Int, x: Int) -> Int {
    f(f(x))
}

fn loud(x: Int) -> Int uses Io {
    print(x)
    x
}

fn main() uses Io {
    print(twice(loud, 1)) // error: E025
}
```

A function literal's effects are **inferred** from its body; you rarely write `uses` on one. But
the function that creates or calls it must still declare them:

```drics
fn main() uses Io {
    let shout = fn(s: Str) { print(s.upper()) }
    shout("hi") // output: HI
}
```

## Effect variables

What about a function like `map`, which should be pure when given a pure function and print when
given one that prints? That is what an **effect variable** is for. Any lowercase name in `uses`
is one:

```drics
fn apply_all(xs: List<Int>, f: Fn(Int) -> Int uses e) -> List<Int> uses e {
    xs.map(f)
}

fn doubled(xs: List<Int>) -> List<Int> {
    apply_all(xs, fn(x) { x * 2 })
}

fn traced(xs: List<Int>) -> List<Int> uses Io {
    apply_all(xs, fn(x) {
        print("visiting ${x}")
        x
    })
}

fn main() uses Io {
    print(doubled([1, 2])) // output: [2, 4]
    print(traced([7]).len())
    // output: visiting 7
    // output: 1
}
```

Read `uses e` as "has whatever effects `f` has". `doubled` passes a pure literal, so the call to
`apply_all` is pure and `doubled` needs no `uses`. `traced` passes one that prints, so it needs
`Io`. Built-in methods that take a function, such as `map`, `filter` and `fold`, work the same way.

An effect variable must come from a parameter's function type; otherwise it means nothing:

```drics
fn plain(x: Int) -> Int uses e { // error: E023
    x
}
```

Effect variables can be combined with fixed effects (`uses e, Io`) and with type parameters:

```drics
fn each<T>(xs: List<T>, f: Fn(T) -> Unit uses e) uses e {
    for x in xs {
        f(x)
    }
}

fn main() uses Io {
    each(["a", "b"], fn(s) { print(s) })
    // output: a
    // output: b
}
```

## A pattern: pure core, thin shell

Here is the shape most Drics programs take. All the logic is pure and tested without any setup;
`main` reads, calls the logic, and prints:

```drics
// Pure: easy to test, safe to reuse.
fn summarize(text: Str) -> Str {
    let lines = text.lines().filter(fn(l) { not l.trim().is_empty() })
    "${lines.len()} non-empty lines, ${text.words().len()} words"
}

// The only function with effects.
fn main() -> Result<Unit, Str> uses Io, File {
    let text = read_file("notes.txt").unwrap_or("one two\n\nthree\n")
    print(summarize(text)) // output: 2 non-empty lines, 3 words
    Ok(())
}

test "summarize counts lines and words" {
    expect summarize("a b\n\nc") == "2 non-empty lines, 3 words"
}
```
