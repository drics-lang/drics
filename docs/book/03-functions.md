# 3. Functions, closures and generics

## Functions

A function lists its parameters with their types, then `->` and the result type. The last
expression of the body is the result; `return` leaves early.

```drics
fn clamp(n: Int, lo: Int, hi: Int) -> Int {
    if n < lo {
        return lo
    }
    if n > hi {
        return hi
    }
    n
}

fn greet(name: Str) uses Io {
    print("hello ${name}")
}

fn main() uses Io {
    print(clamp(15, 0, 10)) // output: 10
    greet("Ada")            // output: hello Ada
}
```

- A function without `->` returns `Unit`.
- Parameters are immutable. To change one, copy it first: `let mut ys = xs`.
- `if` is an expression, so `let sign = if n < 0 { -1 } else { 1 }` works.
- Functions may be declared in any order, and may call themselves.

```drics
fn fib(n: Int) -> Int {
    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
}

fn main() uses Io {
    print(fib(20)) // output: 6765
}
```

## Function values and literals

A function literal is written `fn(params) { body }`. Its parameter types can usually be left out
when Drics knows what kind of function is expected, as in a call to `map`:

```drics
fn main() uses Io {
    let names = ["ada", "grace", "linus"]
    let long = names.filter(fn(n) { n.len() > 3 })
    print(long.map(fn(n) { n.upper() })) // output: ["GRACE", "LINUS"]
    let total = [1, 2, 3].fold(0, fn(acc, x) { acc + x })
    print(total) // output: 6
}
```

There is no `|x| ...` or `x => ...` syntax, and a named `fn` inside another function is an error
(P008). Bind a literal to a name instead:

```drics
fn main() uses Io {
    let square = fn(x: Int) -> Int { x * x }
    print(square(7)) // output: 49
}
```

Function types are written `Fn(A, B) -> R`. Named functions are values too:

```drics
fn double(x: Int) -> Int {
    x * 2
}

fn twice(f: Fn(Int) -> Int, x: Int) -> Int {
    f(f(x))
}

fn main() uses Io {
    print(twice(double, 5))          // output: 20
    print(twice(fn(x) { x + 1 }, 5)) // output: 7
}
```

## Closures capture copies

A literal can use variables from around it. It captures a **copy** of each one, at the moment it
is created:

```drics
fn make_adder(n: Int) -> Fn(Int) -> Int {
    fn(x: Int) -> Int { x + n }
}

fn main() uses Io {
    let add5 = make_adder(5)
    print(add5(10)) // output: 15
    let mut base = 1
    let show = fn() -> Int { base }
    base = 100
    print(show()) // output: 1
}
```

Because the literal holds a copy, it cannot assign to a captured variable:

```drics
fn main() uses Io {
    let mut count = 0
    let bump = fn() { count += 1 } // error: E004
    bump()
    print(count)
}
```

This is on purpose. No two pieces of code ever share a changing variable, so a function call can
never change your variables behind your back. To count, return the new value instead, or use a
loop.

## Generics

Functions, records and enums can take type parameters, written in `<...>`:

```drics
fn first_or<T>(xs: List<T>, fallback: T) -> T {
    xs.first().unwrap_or(fallback)
}

fn main() uses Io {
    print(first_or([3, 4], 0))  // output: 3
    print(first_or([], "none")) // output: none
}
```

A type parameter can have **bounds**, which say what you may do with its values. Drics has no
user-defined traits or interfaces; the bounds are a fixed set:

| Bound | Allows | Types that have it |
|---|---|---|
| `Eq` | `==`, `!=`, `contains`, `index_of` | almost every type except functions |
| `Ord` | `<`, `sort`, `min`, `max`, `Heap` items (implies `Eq`) | Int, Float, Str, Bool, BigInt, and lists, tuples and records of them |
| `Key` | map keys and set items (implies `Ord`) | Int, Str, Bool, BigInt |
| `Data` | reading and writing with `std.json` and `std.csv` (implies `Eq`) | plain data: no functions, heaps or results |

Join several with `+`, as in `<T: Eq + Ord>`.

```drics
fn largest<T: Ord>(xs: List<T>) -> Option<T> {
    let mut best = xs.first()?
    for x in xs {
        if x > best {
            best = x
        }
    }
    Some(best)
}

fn count_each<K: Key>(xs: List<K>) -> Map<K, Int> {
    let mut m = Map()
    for x in xs {
        m[x] = m.get_or(x, 0) + 1
    }
    m
}

fn main() uses Io {
    print(largest([3, 9, 2]))          // output: Some(9)
    print(largest(["pear", "apple"]))  // output: Some("pear")
    print(count_each(["a", "b", "a"])) // output: {"a": 2, "b": 1}
}
```

A generic function is checked once, against its bounds. Using `>` without `T: Ord` is an error at
the definition, not at some later call:

```drics
fn biggest<T>(a: T, b: T) -> T {
    if a > b { a } else { b } // error: E105
}
```

And a call with a type that lacks the bound is an error at the call, naming the type and bound:

```drics
fn count_each<K: Key>(xs: List<K>) -> Map<K, Int> {
    let mut m = Map()
    for x in xs {
        m[x] = m.get_or(x, 0) + 1
    }
    m
}

fn main() uses Io {
    print(count_each([1.5, 2.5])) // error: E105
}
```

## Functions that take functions, and effects

A parameter of type `Fn(Int) -> Int` accepts only **pure** functions. If you want a higher-order
function to accept a function that prints or reads files, it needs an *effect variable*:
`Fn(Int) -> Int uses e`. That is the subject of chapter 6; here is a preview:

```drics
fn apply_all(xs: List<Int>, f: Fn(Int) -> Int uses e) -> List<Int> uses e {
    xs.map(f)
}

fn main() uses Io {
    let doubled = apply_all([1, 2], fn(x) { x * 2 })
    let logged = apply_all(doubled, fn(x) {
        print("saw ${x}")
        x
    })
    print(logged)
    // output: saw 2
    // output: saw 4
    // output: [2, 4]
}
```
