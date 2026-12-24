# 2. Values and types

Every value in Drics has a type, and every type is checked before the program runs. You write the
types of function parameters and results. Inside a function, the types of local variables are
inferred.

## Variables

`let` binds a name. It cannot be changed afterwards unless you write `let mut`:

```drics
fn main() uses Io {
    let name = "Ada"
    let mut count = 0
    count += 1
    count = count * 10
    print("${name}: ${count}") // output: Ada: 10
}
```

There are no global variables. A top-level `let` is an error (P002). For a constant, write a
function with no parameters: `fn limit() -> Int { 100 }`.

## Numbers: `Int`, `Float` and `BigInt`

`Int` is a 64-bit integer. `Float` is a 64-bit floating-point number. Drics never converts between
them for you:

```drics
fn average(xs: List<Int>) -> Float {
    xs.sum().to_float() / xs.len().to_float()
}

fn main() uses Io {
    print(7 / 2)              // output: 3
    print(-7 / 2)             // output: -3
    print(7.0 / 2.0)          // output: 3.5
    print(average([1, 2, 4])) // output: 2.3333333333333335
    print(3.7.to_int())       // output: 3
    print(2.pow(10))          // output: 1024
    print(3.14159.fixed(2))   // output: 3.14
    print(1_000_000)          // output: 1000000
}
```

Integer `/` and `%` round toward zero, and `Float.to_int()` does too. Mixing the two types is a
compile-time error, with a fix that tells you which conversion to add:

```drics
fn half(n: Int) -> Float {
    n / 2.0 // error: E101
}
```

**Overflow is an error, never a silent wrap.** An `Int` that does not fit stops the program:

```drics
fn main() uses Io {
    let largest = 9223372036854775807
    print(largest + 1) // runtime error: R003
}
```

When you need numbers of any size, use `BigInt`. `big(n)` makes one, and both sides of an operator
must be `BigInt`:

```drics
fn factorial(n: Int) -> BigInt {
    let mut acc = big(1)
    for i in range(1, n + 1) {
        acc = acc * big(i)
    }
    acc
}

fn main() uses Io {
    print(factorial(25))         // output: 15511210043330985984000000
    print(factorial(5).to_int()) // output: Some(120)
}
```

`to_int()` on a `BigInt` returns an `Option`, because the value may not fit.

## `Bool`

`true` and `false`, combined with the words `and`, `or` and `not` (not `&&`, `||` and `!`).
`and` and `or` short-circuit, so `i < xs.len() and xs[i] > 0` is safe:

```drics
fn is_teen(age: Int) -> Bool {
    age >= 13 and age <= 19
}

fn main() uses Io {
    print(is_teen(15) and not is_teen(30)) // output: true
}
```

Chained comparisons such as `13 <= age <= 19` are an error (P006): write the `and`.

## `Str`

Strings are UTF-8 text. Lengths and indexes count characters, not bytes:

```drics
fn main() uses Io {
    let s = "héllo"
    print(s.len())                     // output: 5
    print(s[1])                        // output: é
    print(s.upper())                   // output: HÉLLO
    print("a,b,,c".split(","))         // output: ["a", "b", "", "c"]
    print("  two words ".words())      // output: ["two", "words"]
    print("ab" + "cd")                 // output: abcd
    print("${s.len() * 2} characters") // output: 10 characters
}
```

`s[i]` is a one-character `Str`; there is no separate character type. Interpolation is `${...}`
and can hold any expression. A plain `{` or `}` is just a character, and `\$` is a literal `$`.

Turning text into numbers gives a `Result`, because the text may not be a number:

```drics
fn main() uses Io {
    print(" 42".parse_int())   // output: Ok(42)
    print("4x".parse_int())    // output: Err("not an integer: \"4x\"")
    print("2.5".parse_float()) // output: Ok(2.5)
}
```

## Lists

`List<T>` holds items of one type. Lists are values: methods like `map` and `sort` return a new
list and leave the old one alone. Only a few methods change a `let mut` list in place: `push`,
`pop`, `insert` and `remove`, plus assignment `xs[i] = v`.

```drics
fn main() uses Io {
    let xs = [3, 1, 2]
    let sorted = xs.sort()
    print(xs)                               // output: [3, 1, 2]
    print(sorted)                           // output: [1, 2, 3]
    print(xs.map(fn(x) { x * 10 }))         // output: [30, 10, 20]
    print(xs.filter(fn(x) { x > 1 }).sum()) // output: 5
    let mut ys = xs
    ys.push(4)
    ys[0] = 0
    print(ys)         // output: [0, 1, 2, 4]
    print(xs)         // output: [3, 1, 2]
    print(xs.get(10)) // output: None
    print(xs + [9])   // output: [3, 1, 2, 9]
}
```

`let mut ys = xs` makes a copy, so changing `ys` never changes `xs`. (Copies are cheap: Drics
shares the data until one side changes.)

`xs[i]` stops the program if `i` is out of range. `xs.get(i)` returns an `Option` instead:

```drics
fn main() uses Io {
    let xs = [1, 2, 3]
    print(xs[5]) // runtime error: R005
}
```

Loops over lists use `for`. `range(a, b)` counts from `a` up to, not including, `b`:

```drics
fn main() uses Io {
    for (i, name) in ["ada", "bob"].enumerate() {
        print("${i}: ${name}")
    }
    let mut total = 0
    for n in range(0, 5) {
        total += n
    }
    print(total)
    // output: 0: ada
    // output: 1: bob
    // output: 10
}
```

## Maps

`Map<K, V>` maps keys to values. Keys are `Int`, `Str`, `Bool` or `BigInt`, and are always kept in
sorted order, so a map prints and loops the same way every time:

```drics
fn word_counts(text: Str) -> Map<Str, Int> {
    let mut counts = Map()
    for w in text.lower().words() {
        counts[w] = counts.get_or(w, 0) + 1
    }
    counts
}

fn main() uses Io {
    let c = word_counts("the cat saw the dog")
    print(c)            // output: {"cat": 1, "dog": 1, "saw": 1, "the": 2}
    print(c.get("cat")) // output: Some(1)
    print(c.get("cow")) // output: None
    for word in c {
        if c[word] > 1 {
            print(word) // output: the
        }
    }
}
```

`Map()` makes an empty map; Drics infers its types from how you use it later. If nothing says what
the map holds, that is error E102, and you write the type yourself: `let m: Map<Str, Int> = Map()`.
`m[k]` stops the program if `k` is missing (R013); `m.get(k)` and `m.get_or(k, default)` do not.

## Sets and heaps

A `Set<T>` holds each item once, in sorted order. A `Heap<T>` is a priority queue: `pop` always
removes the smallest item.

```drics
fn main() uses Io {
    let mut seen = Set()
    for x in [3, 1, 3, 2, 1] {
        seen.insert(x)
    }
    print(seen)             // output: Set([1, 2, 3])
    print(seen.contains(2)) // output: true

    let mut jobs = Heap()
    jobs.push((2, "write"))
    jobs.push((1, "plan"))
    jobs.push((3, "ship"))
    print(jobs.pop())  // output: Some((1, "plan"))
    print(jobs.peek()) // output: Some((2, "write"))
}
```

Tuples compare element by element, so pushing `(priority, item)` gives you a priority queue.

## Bytes

`Bytes` is raw binary data. `s.bytes()` gives the UTF-8 bytes of a string, `b.utf8()` turns them
back (a `Result`, since not every byte string is UTF-8), and `Bytes.from_list` builds them from
numbers:

```drics
fn main() uses Io {
    let b = "hi".bytes()
    print(b)                                // output: b"68 69"
    print(b.len())                          // output: 2
    print(Bytes.from_list([104, 105]) == b) // output: true
    print(b.utf8())                         // output: Ok("hi")
}
```

The standard library's `std.hex`, `std.base64` and `std.hash` work on `Bytes` (chapter 10).

## Tuples

A tuple groups a few values of different types. Take it apart with `let`, or read one part with
`.0`, `.1`:

```drics
fn min_max(xs: List<Int>) -> (Int, Int) {
    (xs.min().unwrap_or(0), xs.max().unwrap_or(0))
}

fn main() uses Io {
    let (lo, hi) = min_max([4, 9, 2])
    let pair = (lo, "low")
    print("${lo}..${hi}, ${pair.1}") // output: 2..9, low
}
```

`()` is the empty tuple, the one value of type `Unit`. A function with no return type returns it.

## `Option` and `Result`

Drics has no `null` and no exceptions. A value that may be missing is an `Option<T>`: `Some(x)` or
`None`. An operation that may fail returns a `Result<T, E>`: `Ok(x)` or `Err(e)`.

```drics
fn first_word(s: Str) -> Option<Str> {
    s.words().first()
}

fn main() uses Io {
    print(first_word("hello world"))          // output: Some("hello")
    print(first_word("   "))                  // output: None
    print(first_word("").unwrap_or("(none)")) // output: (none)
    if let Some(w) = first_word("drics rocks") {
        print(w.upper()) // output: DRICS
    }
    match "12".parse_int() {
        Ok(n) => print(n + 1), // output: 13
        Err(e) => print("not a number: ${e}"),
    }
}
```

The common helpers are `is_some`, `is_none`, `is_ok`, `is_err`, `unwrap_or`, `map`, `and_then`,
`map_err`, `ok` (Result to Option) and `ok_or` (Option to Result). There is no `unwrap()`: you
always say what happens in the missing case. Chapter 5 covers `?` and error handling.

## Type annotations

You rarely need one inside a function, but you may always write one:

```drics
fn main() uses Io {
    let names: List<Str> = []
    let ages: Map<Str, Int> = Map()
    print(names.len() + ages.len()) // output: 0
}
```

Without the annotations, nothing would say what `names` and `ages` hold. For the list that is
warning W006 (Drics makes it a `List<Unit>`); for the map it is error E102:

```drics
fn main() uses Io {
    let names = [] // warning: W006
    print(names.len())
}
```

## Arguments and input

`args()` gives the words after the file name on `drics run`. It needs the `Env` effect, and
reading standard input needs `Io`:

<!-- book: as=greet.drc -->
```drics
fn main() uses Io, Env {
    let who = args().first().unwrap_or("stranger")
    print("hi, ${who}")
}
```

```console
$ drics run greet.drc Ada
hi, Ada
$ drics run greet.drc
hi, stranger
```

`read_line()` returns the next line of standard input as an `Option<Str>`, and `read_stdin()` the
rest of it as a `Result<Str, Str>`. `exit(code)` ends the run with that status.
