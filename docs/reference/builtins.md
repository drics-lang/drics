# 7. Built-in functions and methods

*The Drics Reference, v0.5 (paragraphs affected by static types revised), with BigInt, `Heap`,
`split_once`, `slice_from`, `List.min`/`max`, `Result.or_err` and `Option.or_else` added for 0.9.1
(7.6) and the shadowing of built-in functions for 0.9.2, checked against `target/release/drics` 0.9.3;
the rest as in v0.2. Ground truth: `src/builtins.rs` (`FUNCTIONS`, `METHODS`, `FN_METHODS`,
`MUTATING_METHODS`) and `src/interp.rs` (`call_builtin`, `method`, `mutate`, `map_find`,
`sort_values`).*

Signatures below use Drics type syntax for readability. Since v0.5 argument types are checked before
running ([types.static]); the R006 cases below are the interpreter's second line of defense. Built-in
types, methods and the constructors `Ok`, `Err`, `Some`, `Map` and `Heap` cannot be redefined (E011);
since 0.9.2 a user function with the name of any other built-in function shadows it
([fn.decl.unique]), and the paragraphs of 7.2 then do not apply to that name.

## 7.1 Printed form

[builtins.show]
Every value has a printed form, used by `print`, `to_str`, `join` and string interpolation. A Str prints
as its text. Inside other values, and for every other type, values print as: Int in decimal; Float with
at least one decimal place when it is whole (`1.0`), otherwise in shortest round-trip form, and `inf`,
`-inf`, `NaN`; `true`/`false`; Str quoted with escapes (`"a\"b"`); `()` for Unit; `[a, b]` for lists;
`{k: v, k2: v2}` for maps, in key order, and `{}` when empty; `Name { f: v, g: w }` for records, in
declaration order, and `Name {}` for a record with no fields; `V` or `V(a, b)` for enum values;
`<fn name>` for a named function value and `<fn>` for one made from a literal; `Ok(v)`, `Err(v)`,
`Some(v)`, `None`; since 0.9.1, a BigInt as its decimal digits, with a leading `-` if it is negative
and no suffix (`1180591620717411303424`), and a heap as `Heap([a, b])`, its items smallest first
(`Heap([1, 2, 3])`), whatever order they were pushed in. In a program of several modules, a record,
enum or variant of another module prints with its own name, without the module (`Missing`, not
`catalog.Missing`).

```drics
type Point {
    x: Int
    y: Int
}

enum Shape {
    Circle(Float),
}

fn main() uses Io {
    print(["a", "b"])
    print(Point { x: 1, y: 9 })
    print(Circle(1.5))
    print(1.0)
    print(Some("x"))
    let mut m: Map<Str, Int> = Map()
    m.insert("b", 2)
    m.insert("a", 1)
    print(m)
}
// output: ["a", "b"]
// output: Point { x: 1, y: 9 }
// output: Circle(1.5)
// output: 1.0
// output: Some("x")
// output: {"a": 1, "b": 2}
```

## 7.2 Functions

[builtins.ctor]
`Ok(v) -> Result`, `Err(e) -> Result` and `Some(v) -> Option` build those values from any value. They
are pure and take exactly one argument.

[builtins.fn.print]
`print(value) -> Unit`, effect `Io`. Writes the printed form of any value ([builtins.show]) and a
newline to standard output. Under the `test` command, the output is collected and not shown
([test.output]).

[builtins.fn.read_file]
`read_file(path: Str) -> Result<Str, Str>`, effect `File`. Reads the whole file as UTF-8 text. On
failure, including invalid UTF-8, it returns `Err("path: reason")`. A non-Str path is R006.

[builtins.fn.write_file]
`write_file(path: Str, text: Str) -> Result<Unit, Str>`, effect `File`. Creates or replaces the file
with `text`. On failure it returns `Err("path: reason")`. A non-Str argument is R006.

<!-- ref: covers=builtins.fn.read_file -->
```drics
fn main() -> Result<Unit, Str> uses Io, File {
    write_file("note.txt", "héllo")?
    print(read_file("note.txt")?)
    print(read_file("missing.txt").is_err())
    Ok(())
}
// output: héllo
// output: true
```

[builtins.fn.now_ms]
`now_ms() -> Int`, effect `Clock`. Milliseconds since the Unix epoch, from the system clock (0 if
the clock is before the epoch).

[builtins.fn.env_var]
`env_var(name: Str) -> Option<Str>`, effect `Env`. `Some(value)` if the variable is set and its value
is valid Unicode, otherwise `None`. A non-Str name is R006.

[builtins.fn.args]
Since 0.9.10 (RFC 0011, 9.1), `args() -> List<Str>`, effect `Env`. The words given to the program:
those after the file in `drics run file.drc a b`, or all those after `--` (`drics run file.drc
--allow Io,Env -- --verbose a`). In `drics test` it is `[]`. Another command given words after `--`
stops with "only `drics run` takes arguments for the program" and the usage; a word after the file
without `--` is a usage error with no message.

[builtins.fn.env_vars]
Since 0.9.10, `env_vars() -> Map<Str, Str>`, effect `Env`. Every environment variable whose name and
value are valid Unicode; under narrow `Env:KEY` grants, only the granted keys
([effects.sandbox.env]).

[builtins.fn.cwd]
Since 0.9.10, `cwd() -> Str`, effect `Env`. The current directory, or `""` if it cannot be read.
Under narrow `Env:KEY` grants it is R015 ([effects.sandbox.env]).

<!-- ref: as=env.drc run="--allow Io,Clock,Env -- --verbose x" covers=builtins.fn.now_ms,builtins.fn.env_var,builtins.fn.args,builtins.fn.env_vars -->
```drics
fn main() uses Io, Clock, Env {
    print(now_ms() > 0)
    print(env_var("DRICS_REF_UNSET_VARIABLE"))
    print(args())
    print(cwd() != "")
    print(env_vars().contains("DRICS_REF_UNSET_VARIABLE"))
}
// output: true
// output: None
// output: ["--verbose", "x"]
// output: true
// output: false
```

```console
$ drics test env.drc -- x
error: only `drics run` takes arguments for the program
...
```

[builtins.fn.read_line]
Since 0.9.10, `read_line() -> Option<Str>`, effect `Io`. The next line of standard input, without its
`\n` or `\r\n`; `None` at the end of the input. Invalid UTF-8 is replaced by U+FFFD. In `drics test`,
standard input is empty, so it is `None` (unless `--fakes` answers it).

[builtins.fn.read_stdin]
Since 0.9.10, `read_stdin() -> Result<Str, Str>`, effect `Io`. The rest of standard input, or
`Err("standard input: invalid UTF-8 at byte N")`. In `drics test` it is `Ok("")`.

<!-- ref: covers=builtins.fn.read_line,builtins.fn.exit -->
```drics
fn first_line() -> Str uses Io {
    match read_line() { Some(l) => l, None => "(no input)" }
}

test "standard input is empty in a test" uses Io, Env {
    expect first_line() == "(no input)"
    expect read_stdin() == Ok("")
    expect args() == []
}

test "exit(0) ends a test, which passes" uses Io {
    exit(0)
}
```

[builtins.fn.exit]
Since 0.9.10, `exit(status: Int) -> Never`, effect `Io`. Flushes standard output and error and ends
the run with `status`, which must be 0 to 255 (otherwise R006, "`exit` needs a status from 0 to 255,
not N", fix "use 0 for success and 1 for a failure"). Its type is `Never`, so it fits where any value
is expected, as in `None => exit(1)`. In a test, `exit(0)` ends the test, which passes, and any other
status fails it with R702.

```drics
fn main() uses Io {
    print("bye")
    exit(256) // runtime error: R006
}
// output: bye
```

[builtins.fn.set]
Since 0.9.10, `Set() -> Set<T>`, pure: an empty set. `T` must be `Key` (Int, Str, Bool or BigInt;
E105), and if nothing fixes it, it is E102 with the fix "add a type: `let s: Set<Str> = Set()`". A
user function, type or variant cannot be named `Set` (E011).

```drics
fn main() uses Io {
    let s = Set() // error: E102
}
```

[builtins.fn.bytes]
Since 0.9.10, `Bytes.from_list(xs: List<Int>) -> Bytes`, pure. Each Int must be 0 to 255, otherwise
R006 "`Bytes.from_list` needs Ints from 0 to 255, not N".

```drics
fn main() uses Io {
    print(Bytes.from_list([104, 105]))
    print(Bytes.from_list([1, 300])) // runtime error: R006
}
// output: b"68 69"
```

[builtins.fn.range]
`range(start: Int, end: Int) -> List<Int>`, pure. The Ints from `start` up to but not including
`end`; empty if `end <= start`. If `end - start` is more than 10,000,000, it is runtime error R010. A
non-Int argument is R006.

```drics
fn main() uses Io {
    for i in range(0, 3) {
        print(i)
    }
    print(range(5, 2))
}
// output: 0
// output: 1
// output: 2
// output: []
```

[builtins.fn.minmax]
`min(a, b)` and `max(a, b)`, pure. Both arguments must have one `Ord` type ([types.bound.ord]):
Int, Float, Str, Bool, BigInt (since 0.9.1), or a tuple, record or (since 0.9.1) list of `Ord` values
(otherwise E101 or E105; R006 at run time). They return the smaller or larger argument; on a tie,
they return `a`. `max(["b"], ["a", "z"])` is `["b"]`.

[builtins.fn.map]
`Map() -> Map<K, V>`, pure. An empty map ([types.map]). `K` and `V` are inferred from later uses or
the expected type; if nothing fixes them, it is E102 ([types.empty]), and `K` must be `Key`
([types.map.keys]).

[builtins.fn.big]
Since 0.9.1, `big(n: Int) -> BigInt`, pure: the Int `n` as a BigInt ([types.bigint]). A BigInt
argument is E101 (`big(b)` does not take a BigInt).

[builtins.fn.heap]
Since 0.9.1, `Heap() -> Heap<T>`, pure: an empty heap ([types.heap]). `T` is inferred from later uses
or the expected type; if nothing fixes it, it is E102, "cannot infer the type of `h`", with the fix
"add a type: `let h: Heap<Int> = Heap()`", and `T` must be `Ord` (E105). A user function cannot be
named `Heap` (E011).

[builtins.fn.from_code]
`from_code(code: Int) -> Str`, pure. The one-character Str whose Unicode scalar value is `code`:
`from_code(98)` is `"b"`. A negative number, a surrogate (55296 to 57343) or a number above 1114111 is
R006 ("N is not a Unicode code point"), and so is a non-Int argument.

[builtins.fn.not-values]
Built-in functions are not values: their names cannot be used without a call ([expr.var]). The
name alone is E001, with the fix "built-in functions are not values: wrap it, as in
`fn(x) { print(x) }`".

```drics
fn main() uses Io {
    let f = print // error: E001
}
```

## 7.3 Methods

[builtins.method]
There are 101 built-in method names (`METHODS` in `src/builtins.rs`; 64 in 0.9.3, 51 in v0.2), all
pure; `push`, `pop`, `insert` and `remove` change their receiver ([expr.method.mutating]). The 0.9.1
additions are in 7.6 and the 0.9.10 ones in 7.7. `map_err`, `and_then`, `ok`, `ok_or` and `get_or`
are in README but not yet specified here. A method called on a receiver type not listed below is
E104 when the program is checked, and R006 if it is reached at run time anyway
([expr.method.receiver]). An argument of the wrong type is E101 when checked, R006 at run time.

```drics
fn main() uses Io {
    let n = 5
    print(n.trim()) // error: E104
    print("5".contains(5)) // error: E101
}
```

[builtins.method.to_str]
`v.to_str() -> Str` on any value: its printed form ([builtins.show]).

```drics
fn main() uses Io {
    print(3.to_str() + "!")
    print([Some(1)].to_str().len())
}
// output: 3!
// output: 9
```

[builtins.method.to_float]
`n.to_float() -> Float` on an Int (rounded to the nearest Float) or a Float (unchanged). A BigInt has
no `to_float` (E104).

```drics
fn main() uses Io {
    print(7.to_float())
    print(2.5.to_float())
    print(big(7).to_float()) // error: E104
}
```

[builtins.method.to_int]
`x.to_int() -> Int` on a Float truncates toward zero. If `x` is infinite, NaN, at least 2^63
(9223372036854775808.0) or below -2^63, it is R003 ("X does not fit in Int"). Every other Float fits,
including `9200000000000000000.0`. On an Int it returns the Int unchanged. On a BigInt it returns an
`Option<Int>` instead ([builtins.method.bigint]).

[builtins.method.abs]
`n.abs()` on an Int or Float gives its absolute value. The absolute value of the minimum Int is R003.

```drics
fn main() uses Io {
    print((-4).abs())
    print((-2.5).abs())
    let m = -9223372036854775807 - 1
    print(m.abs()) // runtime error: R003
}
// output: 4
// output: 2.5
```

[builtins.method.len]
`s.len() -> Int` on a Str counts Unicode scalar values (`"héy".len()` is 3). On a List it counts
elements, on a Map entries, and, since 0.9.1, on a Heap items.

[builtins.method.is_empty]
`v.is_empty() -> Bool` on a Str, a List, a Map or, since 0.9.1, a Heap.

[builtins.method.case]
`s.upper() -> Str` and `s.lower() -> Str` on a Str use Unicode case mapping.

[builtins.method.trim]
`s.trim() -> Str` removes Unicode whitespace from both ends.

```drics
fn main() uses Io {
    print("[" + "  hi \n".trim() + "]")
}
// output: [hi]
```

[builtins.method.contains]
`s.contains(sub: Str) -> Bool` on a Str tests for a substring; a non-Str argument is R006.
`xs.contains(v) -> Bool` on a List tests whether any element equals `v` structurally; elements of
another type are unequal (`[1].contains(1.0)` is `false`). `m.contains(k) -> Bool` on a Map tests
whether `k` is a key ([types.map.keys]).

```drics
fn main() uses Io {
    print("hello".contains("ell"))
    print([1, 2].contains(2))
    let mut m: Map<Str, Int> = Map()
    m.insert("a", 1)
    print(m.contains("b"))
}
// output: true
// output: true
// output: false
```

[builtins.method.starts_with]
`s.starts_with(prefix: Str) -> Bool` and `s.ends_with(suffix: Str) -> Bool` on a Str; a non-Str
argument is R006.

[builtins.method.split]
`s.split(sep: Str) -> List<Str>` splits at every occurrence of `sep`, keeping empty pieces. An empty
or non-Str separator is R006.

```drics
fn main() uses Io {
    print("a,,b".split(","))
    print("a".split("")) // runtime error: R006
}
// output: ["a", "", "b"]
```

[builtins.method.parse_int]
`s.parse_int() -> Result<Int, Str>` on a Str. Surrounding whitespace is ignored; the rest must be an
optional `+` or `-` followed by decimal digits (no `_`) that fit in an Int. Otherwise it returns
`Err("not an integer: \"s\"")` with the original text quoted.

[builtins.method.push]
`xs.push(v) -> Unit` appends `v` to a List stored in a mutable place ([expr.method.mutating]). A
non-List receiver is R006.

[builtins.method.pop]
`xs.pop() -> Option` removes the last element of a List in a mutable place and gives `Some` of it, or
`None` if the list is empty.

[builtins.method.insert]
`xs.insert(i: Int, v) -> Unit` on a List in a mutable place inserts `v` before position `i`, where
`0 <= i <= len`; another Int is R005, a non-Int R006. `m.insert(k, v) -> Unit` on a Map in a mutable
place sets the value for `k`, adding the key if it is new ([types.map.keys]).

[builtins.method.remove]
`xs.remove(i: Int)` on a List in a mutable place removes and gives element `i`; an index out of bounds
is R005, a non-Int R006. `m.remove(k) -> Option` on a Map in a mutable place removes the entry and gives
`Some` of its value, or `None` if `k` is not a key.

[builtins.method.get]
`xs.get(i: Int) -> Option` on a List: `Some(element)` if `0 <= i < len`, else `None`. A non-Int index
is R006. `m.get(k) -> Option` on a Map: `Some(value)` if `k` is a key, else `None`; a key of the wrong
type is R006 ([types.map.keys]).

[builtins.method.keys-values]
`m.keys() -> List` and `m.values() -> List` on a Map give its keys, or its values, in key order.

[builtins.method.first-last]
`xs.first()` and `xs.last()` on a List give `Some` of the first or last element, or `None` if the list
is empty.

```drics
fn main() uses Io {
    let e: List<Int> = []
    print([1, 2, 3].first())
    print([1, 2, 3].last())
    print(e.last())
}
// output: Some(1)
// output: Some(3)
// output: None
```

[builtins.method.reverse]
`v.reverse()` on a List gives the elements in reverse order; on a Str, the scalar values in reverse
order.

```drics
fn main() uses Io {
    print([1, 2, 3].reverse())
    print("héy".reverse())
}
// output: [3, 2, 1]
// output: yéh
```

[builtins.method.sort]
`xs.sort() -> List` gives the elements of a List in ascending order. The element type must be `Ord`
([types.bound.ord]): Ints, Floats, Strs, Bools (`false` before `true`), BigInts (since 0.9.1), or
tuples and records of them, ordered as in [types.ord.derived], or (since 0.9.1) lists of them, ordered
as in [types.ord.list]; otherwise it is E105 (R006 at run time). Floats are ordered by the
IEEE total order. The receiver is not changed.

[builtins.method.sum]
`xs.sum()` on a List of only Ints gives their Int sum, checked for overflow (R003). On a List of only
Floats it gives the Float sum. The empty list sums to the Int `0`. A list with any other mix is R006.

[builtins.method.join]
`xs.join(sep: Str) -> Str` on a List joins the printed forms of the elements ([builtins.show]) with
`sep`. A non-Str separator is R006.

[builtins.method.tests]
`r.is_ok()` and `r.is_err()` on a Result, and `o.is_some()` and `o.is_none()` on an Option, give a
Bool.

[builtins.method.unwrap_or]
`v.unwrap_or(default)` on `Ok(x)` or `Some(x)` gives `x`; on `Err(_)` or `None` it gives `default`.
The type of `default` is not checked.

## 7.4 String methods added in v0.2

[builtins.method.chars]
`s.chars() -> List<Str>` gives the Unicode scalar values of a Str, each as a one-character Str.

[builtins.method.slice]
`v.slice(start: Int, end: Int)` on a Str gives the characters from `start` up to, not including, `end`,
counting Unicode scalar values; on a List it gives those elements. Unless
`0 <= start <= end <= len`, it is R005 ("slice(S, E) is out of bounds for length N"), with a fix. A
non-Int argument is R006.

[builtins.method.replace]
`s.replace(from: Str, to: Str) -> Str` replaces every occurrence of `from`. An empty `from` is R006.

[builtins.method.index_of]
`s.index_of(sub: Str) -> Option<Int>` gives `Some` of the character position of the first occurrence
of `sub` (`Some(0)` for an empty `sub`), or `None`. `xs.index_of(v) -> Option<Int>` on a List gives
the position of the first element equal to `v` structurally, or `None`.

[builtins.method.repeat]
`s.repeat(n: Int) -> Str` gives `s` written `n` times. If `n` is negative or the result would have more
than 10,000,000 bytes, it is R010. A non-Int count is R006.

[builtins.method.classify]
`s.is_digit()`, `s.is_alpha()` and `s.is_space()` give `true` if the Str is not empty and every
character is an ASCII digit, a Unicode alphabetic character, or Unicode whitespace, respectively.
They are `false` for `""`.

[builtins.method.code]
`s.code() -> Int` gives the Unicode scalar value of a Str of exactly one character: `"a".code()` is
97. Any other Str is R006.

[builtins.method.words-lines]
`s.words() -> List<Str>` splits a Str at runs of Unicode whitespace, with no empty pieces.
`s.lines() -> List<Str>` splits it at line ends (`\n`, with a `\r` before it removed), with no final
empty line.

## 7.5 Methods that take a function

[builtins.method.fn-args]
`map`, `filter`, `fold`, `any`, `all`, `find`, `count` and `sort_by` work only on a List; another
receiver is R006 (E104 when the program is checked). The function argument must be a function value
(otherwise R006); it is called as a function value ([expr.lambda.call], [fn.value]) and its effects
are needed ([effects.fn-methods]). A function that must give a Bool (`filter`, `any`, `all`, `find`,
`count`) and gives anything else is R006 (E101 when checked).

```drics
fn main() uses Io {
    print([1, 2, 3].map(fn(x) { x * 2 }))
    print("abc".map(fn(c) { c })) // error: E104
    print([1, 2].filter(fn(x) { x + 1 })) // error: E101
}
```

[builtins.method.map]
`xs.map(f) -> List` gives `[f(x1), f(x2), ...]`, calling `f` on the elements in order.

[builtins.method.filter]
`xs.filter(f) -> List` gives the elements for which `f` gives `true`, in order.

[builtins.method.fold]
`xs.fold(init, f)` starts with `acc = init` and, for each element `x` in order, sets
`acc = f(acc, x)`; it gives the final `acc`. `[1, 2, 3].fold(0, fn(a, x) { a + x })` is 6.

[builtins.method.any-all]
`xs.any(f) -> Bool` is `true` if `f` gives `true` for some element, and `xs.all(f) -> Bool` is `true`
if it gives `true` for every element. Both stop calling `f` as soon as the answer is known. On an
empty list `any` is `false` and `all` is `true`.

[builtins.method.find]
`xs.find(f) -> Option` gives `Some` of the first element for which `f` gives `true`, or `None`.

[builtins.method.count]
`xs.count(f) -> Int` gives the number of elements for which `f` gives `true`.

[builtins.method.sort_by]
`xs.sort_by(f) -> List` sorts the elements by the key `f` gives for each. The keys follow the rule of
[builtins.method.sort]. The sort is stable: elements with equal keys keep their order.

## 7.6 Added in 0.9.1

[builtins.method.bigint]
On a BigInt ([types.bigint]), `b.to_int() -> Option<Int>` gives `Some(n)` when the value fits in an
Int, from -2^63 to 2^63 - 1, and `None` otherwise; `b.to_str() -> Str` gives its digits
([builtins.show]), as interpolation does. These are a BigInt's only methods: any other, such as
`.abs()`, `.len()`, `.sum()` or `.to_float()`, is E104, with the note "the methods of `BigInt` are
`.to_int()`, `.to_str()`".

[builtins.method.parse_big]
`s.parse_big() -> Result<BigInt, Str>` on a Str reads an integer of any size, by the rule of
[builtins.method.parse_int]: surrounding whitespace is ignored, then an optional `+` or `-` and at
least one decimal digit, and leading zeros are allowed. Otherwise it returns
`Err("not an integer: \"s\"")` with the original text quoted.

[builtins.method.split_once]
`s.split_once(sep: Str) -> Option<(Str, Str)>` on a Str gives `Some((before, after))` around the first
occurrence of `sep`, or `None` if there is none: `"key=val=more".split_once("=")` is
`Some(("key", "val=more"))`. An empty separator is R006 ("`.split_once()` needs a non-empty Str
separator").

[builtins.method.slice_from]
`v.slice_from(start: Int)` on a Str gives the characters from `start` to the end, counting Unicode
scalar values (`"héllo".slice_from(1)` is `"éllo"`); on a List it gives those elements. Unless
`0 <= start <= len`, it is R005, "slice_from(S) is out of bounds for length N", with the fix "the
start must satisfy 0 <= start <= length". `v.slice_from(v.len())` is empty.

[builtins.method.minmax]
`xs.min() -> Option<T>` and `xs.max() -> Option<T>` on a List give `Some` of its smallest or largest
element, or `None` if the list is empty. The element type must be `Ord` ([types.bound.ord]), or it is
E105. On a tie, the first such element is given. They are not the functions `min(a, b)` and
`max(a, b)` ([builtins.fn.minmax]), and a user function `min` does not change them.

[builtins.method.or_err]
`r.or_err(e) -> Result<T, F>` on a `Result<T, E>` gives `r` unchanged if it is `Ok`, and `Err(e)` if it
is an `Err`, whatever its error: it replaces the error, as in `s.parse_int().or_err(400)?`. It is a
method of Result only: `.or_err()` on an Option is E104 with "did you mean `.ok_or()`?" and the edit
`rename`, and `.ok_or()` on a Result is E104 with "did you mean `.or_err()`?" and the same edit.

[builtins.method.or_else]
`o.or_else(f) -> Option<T>` on an `Option<T>` gives `o` if it is `Some`, and otherwise calls `f()`, which
takes no argument and must return an `Option<T>`, and gives its result. `f` is called only for `None`,
and `or_else` has the effects of `f` ([effects.fn-methods]): `o.or_else(fn() { print(1) ... })` in a pure
function is E003. It is a method of Option only (E104 on a Result).

[builtins.method.heap]
On a `Heap<T>` ([types.heap]), `h.peek() -> Option<T>` gives `Some` of the smallest item, or `None` if
the heap is empty, and does not change it; `h.push(x) -> Unit` adds `x`; and `h.pop() -> Option<T>`
removes the smallest item and gives `Some` of it, or `None` if the heap is empty. Items are ordered as
by `<` ([expr.compare.order]), so a heap of `(priority, item)` tuples pops the lowest priority first.
`push` and `pop` change the heap, which must be in a mutable place (E004, [expr.method.mutating]).
`len` and `is_empty` work on a heap; other list methods, such as `.first()`, are E104.

## 7.7 Added in 0.9.10 (RFC 0011, 4 and 9.3)

[builtins.type.set]
`Set<T>` holds items of a `Key` type ([types.map.keys]), each once, in the order of `<`. It prints as
`Set([1, 2])`; two sets are `==` when they hold the same items; `for x in s` visits them in order. It
is a value: `let t = s` is not changed by `s.insert(x)`. Methods: `len()`, `is_empty()`,
`contains(x) -> Bool`, `union(t)`, `intersection(t)`, `difference(t) -> Set<T>`, `to_list() ->
List<T>`; changing it (needs a mutable place): `insert(x) -> Unit` and `remove(x) -> Bool`, whether
`x` was there. `insert` takes one argument on a Set and two on a List or a Map: the wrong count is
E002 "`.insert()` on a `T` takes N argument(s), but M were given".

```drics
fn main() uses Io {
    let mut s: Set<Int> = Set()
    s.insert(3)
    s.insert(1)
    s.insert(3)
    let t = s
    print(s)
    print(s.remove(3))
    print(t.len())
    print(s.union(t).to_list())
    for x in t {
        print(x)
    }
}
// output: Set([1, 3])
// output: true
// output: 2
// output: [1, 3]
// output: 1
// output: 3
```

[builtins.type.bytes]
`Bytes` is a sequence of bytes. It prints as `b"68 69"` (two lowercase hex digits a byte); `+` joins
two, `==` and `<` compare them byte by byte, and it is `Ord`. `s.bytes() -> Bytes` gives a Str's
UTF-8. Methods: `len()`, `is_empty()`, `get(i) -> Option<Int>`, `slice(start, end) -> Bytes` (R005
out of bounds), `utf8() -> Result<Str, Str>` (`Err("invalid UTF-8 at byte N")`). In a trace a value
of Bytes is `{"Bytes": [104, 105]}`, and a set `{"Set": [...]}`.

```drics
fn main() uses Io {
    let b = "hi".bytes()
    print(b)
    print(b + "!".bytes())
    print(b.get(0))
    print(b.utf8())
    print(Bytes.from_list([255]).utf8())
}
// output: b"68 69"
// output: b"68 69 21"
// output: Some(104)
// output: Ok("hi")
// output: Err("invalid UTF-8 at byte 0")
```

[builtins.method.str.0910]
On a Str: `parse_float() -> Result<Float, Str>` reads an optional sign, digits with an optional
fraction (`.5` and `5.` are allowed) and an optional exponent, with whitespace around; anything else,
`inf` and `NaN` included, is `Err("not a number: \"s\"")`. `trim_start()` and `trim_end()` remove
whitespace at one end. `strip_prefix(p)` and `strip_suffix(p) -> Option<Str>` give the rest, or
`None`. `pad_start(n, fill)` and `pad_end(n, fill)` add `fill`, which must be one character (R006),
until the Str has `n` characters; a longer Str is unchanged, and `n` above 10000000 is R010.

```drics
fn main() uses Io {
    print("1.5e2".parse_float())
    print("inf".parse_float())
    print("x".pad_start(3, "."))
    print("pre-x".strip_prefix("pre-"))
    print("  a ".trim_end() + "|")
    print("x".pad_end(3, "ab")) // runtime error: R006
}
// output: Ok(150.0)
// output: Err("not a number: \"inf\"")
// output: ..x
// output: Some("x")
// output:   a|
```

[builtins.method.num.0910]
On an Int: `pow(e: Int)` (`e` below 0 is R006; a result that does not fit is R003, "integer
overflow: N.pow(E) does not fit in Int") and `clamp(lo, hi)` (`lo > hi` is R006, "`.clamp(lo, hi)`
needs the lower bound first"). On a Float: `floor()`, `ceil()`, `round()` (a tie away from zero),
`sqrt()`, `pow(x: Float)`, `ln()`, `exp()`, `sin()`, `cos()`, which follow IEEE 754 as the platform's
`libm` does (`(-1.0).sqrt()` is NaN), and `fixed(digits: Int) -> Str`, the number with exactly
`digits` digits after the point, 0 to 20 (R006 otherwise), rounded to the nearest with a tie to even
as `printf` does (`2.5.fixed(0)` is `"2"`).

```drics
fn main() uses Io {
    print(2.pow(10))
    print(15.clamp(0, 10))
    print(2.5.round())
    print(2.5.fixed(0))
    print((-1.0).sqrt())
    print(2.pow(70)) // runtime error: R003
}
// output: 1024
// output: 10
// output: 3.0
// output: 2
// output: NaN
```

[builtins.method.list.0910]
On a List: `zip(ys) -> List<(T, U)>` (as long as the shorter), `enumerate() -> List<(Int, T)>`,
`take(n)` and `drop(n)` (the first `n` items, or all but them; `n` below 0 is R006), `chunks(n)` and
`windows(n) -> List<List<T>>` (pieces of `n`, the last maybe shorter; every run of `n` in a row; `n`
below 1 is R006), `unique()` (the first of each, items `Eq`), `concat()` (a list of lists joined;
E104 on other lists), `flat_map(f)` (`f` gives a List), `filter_map(f)` (`f` gives an Option),
`group_by(f) -> Map<K, List<T>>` (`f` gives a `Key`; each group keeps the order of the list) and
`sum_by(f)` (`f` gives an Int or a Float; an empty Float sum is `0.0`; Int overflow is R003). The
last four take a function and have its effects ([effects.fn-methods]).

```drics
fn main() uses Io {
    print([1, 2, 3].zip(["a", "b"]))
    print(["a", "b"].enumerate())
    print([1, 2, 3, 4, 5].chunks(2))
    print([1, 2, 3].windows(2))
    print([1, 2, 1, 3].unique())
    print([[1], [2, 3]].concat())
    print(["ab", "c"].flat_map(fn(w) { w.chars() }))
    print(["1", "x", "3"].filter_map(fn(w) { w.parse_int().ok() }))
    print([1, 2, 3, 4].group_by(fn(n) { n % 2 }))
    print([1, 2, 3].sum_by(fn(n) { n * n }))
    print([1].take(-1)) // runtime error: R006
}
// output: [(1, "a"), (2, "b")]
// output: [(0, "a"), (1, "b")]
// output: [[1, 2], [3, 4], [5]]
// output: [[1, 2], [2, 3]]
// output: [1, 2, 3]
// output: [1, 2, 3]
// output: ["a", "b", "c"]
// output: [1, 3]
// output: {0: [2, 4], 1: [1, 3]}
// output: 14
```

[builtins.method.map.0910]
On a Map: `entries() -> List<(K, V)>`, in key order.

```drics
fn main() uses Io {
    let mut m: Map<Str, Int> = Map()
    m.insert("b", 2)
    m.insert("a", 1)
    print(m.entries())
}
// output: [("a", 1), ("b", 2)]
```

## 7.8 The standard modules of 0.9.11 (RFC 0011, 4 and 9.4)

These are not built-ins: they are Drics modules embedded in the binary (`src/std/*.drc`), loaded by
`import std.json` and used qualified (`json.decode`, `json.Value`). None of their names is in the
prelude. Their pure functions run the same on the tree-walker, the VM and, where `drics build`
supports the types (not `Bytes` or `Set`, E651), native code.

[std.json]
`std.json` (RFC 8259): `decode<T: Data>(text: Str) -> Result<T, Str>`, `encode<T: Data>(value: T) ->
Str` (compact), `pretty<T: Data>(value: T) -> Str` (two-space indent), `to_value<T: Data>(value: T)
-> Value`, `from_value<T: Data>(v: Value) -> Result<T, Str>`, `pointer(v: Value, path: Str) ->
Option<Value>` (RFC 6901, `~0` and `~1` escapes; in an object with a key twice, the first), and `pub
enum Value { Null, Bool(Bool), Int(Int), Big(BigInt), Float(Float), Str(Str), Arr(List<Value>),
Obj(List<(Str, Value)>) }` (0.9.13; it was `Obj(Map<Str, Value>)` without `Big`). The
mapping is RFC 0011's table 4.3; [types.bound.data] gives the types. Decoding rejects a duplicate key,
nesting deeper than 128 arrays and objects, text after the value, a control character in a string, a
lone surrogate, a number that is not JSON's grammar (`01`, `1.`, `.5`, `+1`) and one too large for a
Float (`1e999`). An integer token that fits is `Int` in a `Value`, another integer token `Big`
(exact), any other number `Float`. An object's members keep the order of the text; `decode` never
gives an `Obj` with a key twice, and never a `Big` within the Int range (a `Value` built in code
may have either; it encodes as written, so it may not decode back to itself). Errors
read `at POINTER: WHAT (line L, column C)`, with the pointer empty for the whole text (`at : ...`),
lines and columns counted in characters; `from_value` has no line or column. `encode` writes Floats
as `Float.to_str` does when that is at most 24 characters, and otherwise in exponent form with the
fewest digits that read back (`1.0e300`, `5.0e-324`); a NaN or an infinity is R701. A BigInt is
exact at any size: an integer token outside the Int range decodes into it digit for digit, and one
outside the range encodes as its digits (`to_value` gives a `Big`, or an `Int` within the range). A
`Big` decodes into a Float as the nearest Float to its digits (an error if that is an infinity) and
into an Int not at all (the range error). Strings escape `"`, `\` and control characters (`\n`,
`\t`, `\r`, `\b`, `\f`, otherwise `\u00XX`) and nothing else. Since 0.9.13 an object is written
with its members in order: a `Value`'s as they are, a record's fields in declaration order (`type_`
as `"type"`), a `Map`'s keys in key order (Int keys by value: `-1` before `3`), and a variant as one
member. (0.9.11 and 0.9.12 sorted every object's keys.)

<!-- ref: as=json.drc -->
```drics
import std.json

type Item {
    name: Str
    qty: Int
    type_: Str
}

fn main() -> Result<Unit, Str> uses Io {
    let it: Item = json.decode("{\"name\": \"pen\", \"qty\": 2, \"type\": \"tool\"}")?
    print(it)
    print(json.encode(it))
    let bad: Result<Item, Str> = json.decode("{\"name\": \"pen\"} x")
    print(bad)
    print(json.pointer(json.to_value([1, 2]), "/1"))
    let big: json.Value = json.decode("123456789012345678901234567890")?
    print(big)
    Ok(())
}
// output: Item { name: "pen", qty: 2, type_: "tool" }
// output: {"name":"pen","qty":2,"type":"tool"}
// output: Err("at : text after the value: `x` (line 1, column 17)")
// output: Some(Int(2))
// output: Big(123456789012345678901234567890)
```

[std.json.fast]
On the tree-walker and the VM, the reading and writing of text are Rust (`src/stdjson.rs`, the pure
intrinsics `__json_parse` and `__json_write`); the Drics functions `parse_reference` and
`write_text_reference` of `src/std/json.drc` are the reference, and give the same `Value`, the same
text and the same error message for every input. Native code (`drics build`) runs the reference, and
`DRICS_JSON=reference` makes `drics run` and `drics test` run it too. `tests/json_diff.rs` checks the
agreement on 3,000 fuzzed texts, valid and invalid, on both engines, and runs the laws of
`tests/json/laws.drc` under `--props` both ways. R701 comes from the same place either way.

```console
$ DRICS_JSON=reference drics run json.drc
Item { name: "pen", qty: 2, type_: "tool" }
{"name":"pen","qty":2,"type":"tool"}
Err("at : text after the value: `x` (line 1, column 17)")
Some(Int(2))
Big(123456789012345678901234567890)
```

[std.csv]
`std.csv` (RFC 4180): `parse(text: Str) -> Result<List<List<Str>>, Str>` (fields may be quoted,
with `""` for a quote and line ends inside; lines end with LF or CRLF; a last line end is optional; a
blank line is one empty field), `decode<T: Data>(text: Str) -> Result<List<T>, Str>` (the first row
names the fields, trimmed; blank lines are skipped; every row must be as wide as the header; a missing
column is allowed only for an `Option` field), `format(rows: List<List<Str>>) -> Str` (quotes a field
only when it holds `,`, `"`, CR or LF; each line ends with LF) and `encode<T: Data>(rows: List<T>) ->
Str` (a header of the field names, then the rows). A row type is a record whose fields are Int, Float,
Bool (`true`/`false`), Str, BigInt, or an `Option` of one (an empty cell is `None`); anything else is
E704 at the call. Errors read `line L, column C: WHAT` from `parse`, and `line L, column NAME: expected
Int, found "abc"` from `decode`. A field's trailing `_` is dropped from its column name, as in JSON.

```drics
import std.csv

type Row {
    name: Str
    qty: Int
    note: Option<Str>
}

fn main() -> Result<Unit, Str> uses Io {
    print(csv.parse("a,\"b,c\"\n1,2\n")?)
    let good: List<Row> = csv.decode("name,qty,note\npen,2,\nink,3,blue\n")?
    print(good)
    let bad: Result<List<Row>, Str> = csv.decode("name,qty,note\nink,x,\n")
    print(bad)
    Ok(())
}
// output: [["a", "b,c"], ["1", "2"]]
// output: [Row { name: "pen", qty: 2, note: None }, Row { name: "ink", qty: 3, note: Some("blue") }]
// output: Err("line 2, column qty: expected Int, found \"x\"")
```

[std.base64]
`std.base64` (RFC 4648, 4 and 5): `encode(b: Bytes) -> Str` and `decode(s: Str) -> Result<Bytes,
Str>` use the standard alphabet with `=` padding, and `decode` accepts only that: groups of four, no
line ends or spaces, padding only at the end, and no bits set after the data. `encode_url` and
`decode_url` use the URL-safe alphabet (`-` and `_`) without padding; `decode_url` also accepts
padded text.

```drics
import std.base64

fn main() uses Io {
    print(base64.encode("hi".bytes()))
    print(base64.decode("aGk="))
    print(base64.decode("aGk"))
    print(base64.encode_url(Bytes.from_list([251, 255])))
}
// output: aGk=
// output: Ok(b"68 69")
// output: Err("base64: 3 characters, but base64 comes in groups of 4")
// output: -_8
```

## 7.9 `std.path` and `std.fs` (0.9.12, RFC 0011, 2.1, 3.3 and Appendix A)

[std.path]
`std.path` is pure Drics on `/`-separated text; it never reads the file system, so it does not
resolve symbolic links. `join(a: Str, b: Str) -> Str`: `b` after `a` with one `/` between; an
absolute `b`, or an empty `a`, gives `b`; an empty `b` gives `a`; not normalized (`join("a", "../b")`
is `a/../b`). `parent(p: Str) -> Str`: trailing `/`s ignored, then everything before the last `/`
(itself without trailing `/`s); `.` when there is no `/`, `/` for `/a` and `/`. `name(p: Str) -> Str`:
the last part, trailing `/`s ignored; `""` for `/` and `""`. `ext(p: Str) -> Str`: from the last `.`
of the name, the dot included, unless that `.` is the name's first character (`ext(".bashrc")` is
`""`, `ext("a.")` is `.`); `stem(p: Str) -> Str` is the rest, so `stem(p) + ext(p) == name(p)`.
`normalize(p: Str) -> Str`: drops empty and `.` parts and the final `/`, and each `..` removes the
part before it; a relative path keeps the `..`s that climb above it, an absolute one drops them; the
result is `.` rather than empty. `glob_match(pattern: Str, path: Str) -> Bool`: both are split at
`/`; a pattern part `**` matches any number of whole parts, none included, and any other part matches
one part, where `*` is any run of characters (also a leading `.`), `?` one character, `[abc]`,
`[a-z]` and `[!...]` one character of (or not of) a class, and a `[` with no closing `]` itself. There
are no braces. Laws, tested with `--props` in `tests/fs/path_props.drc`: `normalize` is idempotent
and its result has no `//`, `/./` or final `/`; `stem(p) + ext(p) == name(p)`; and, for a path with
no `.` and a name, `normalize(join(parent(p), name(p))) == normalize(p)`.

[std.fs]
`std.fs` has thirteen functions, all `uses File`; each is one call of an intrinsic with the same name
(`__fs_list` for `list`, in `builtins::FUNCTIONS` with the label `File`), so each is checked by
`--allow` ([effects.sandbox.access]) and is one journal event named `fs.list` and so on
([effects.journal.complete]). `list(dir) -> Result<List<Str>, Str>`: the names in `dir`, sorted by
their UTF-8 bytes, without `.` and `..`. `walk(dir) -> Result<List<Result<Str, Str>>, Str>`: every
entry under `dir`, as `Ok` of `dir` joined with its relative path, depth first, each directory's
entries sorted and a directory just before its contents; `dir` itself is left out; a symbolic link
is listed and never followed. Since 0.9.13 (programs/DOGFOOD.md, F18) a directory below `dir` that
cannot be listed is `Ok(path)` followed by one `Err("PATH: WHAT")` where its entries would be, and
the walk goes on; only `dir` itself (missing, not a directory, unreadable) is the outer `Err`. (In
0.9.12 the first unreadable directory made the whole result an `Err`, and the list held `Str`s.) `stat(p) ->
Result<Option<fs.Stat>, Str>`: `Ok(None)` if nothing is at `p`, else `Stat { is_file: Bool, is_dir:
Bool, is_link: Bool, size: Int, modified_ms: Int }`, where for a link `is_link` is true and the rest
describe its target (a broken link: neither file nor directory, size 0). `exists(p) -> Bool`: true if
anything is at `p`, a broken link included. `make_dir(p)`: creates `p` and missing parents; `Ok` if
it is already a directory. `remove(p)`: a file, a link (not its target) or an empty directory.
`remove_tree(p)`: a directory and everything in it, links removed and never followed; a file or a
link alone is removed too. `rename(from, to)` and `copy(from, to)` (a file only) replace a file at
`to`. `read_bytes(p) -> Result<Bytes, Str>`, `write_bytes(p, data: Bytes)` (replaces the file),
`append(p, text: Str)` (creates it if missing). `temp_dir() -> Result<Str, Str>` creates a new empty
directory `drics-R-N` in the system's temporary directory and gives its path (`R` is 16 hex digits
from the operating system's randomness, since 0.9.15; it was the process id and the clock); it is not
removed. The system's temporary directory is `TMPDIR` only when the run may read that variable (no
`--allow`, `Env` or `Env:TMPDIR`), else `/tmp` (since 0.9.15).
The functions without another result type return `Result<Unit, Str>`. Text is read and written with
`read_file` and `write_file`, which are unchanged (their errors keep the system's text).

[std.fs.errors]
An `Err` is `"PATH: WHAT"`, where WHAT is `not found`, `permission denied`, `already exists`, `is a
directory`, `is not a directory`, `the directory is not empty`, `the name is not valid UTF-8`, or, for
anything else, the system's message without its `(os error N)`, starting in lower case. `rename` and
`copy` give `"FROM -> TO: WHAT"`. A path that the run's `--allow` does not grant is not an `Err`:
the run stops with R015 before the file system is asked ([effects.sandbox.runtime]). Native code
(`drics build`) refuses every `std.fs` call with E651, because it has no sandbox; `std.path` builds.

<!-- ref: run="--allow Io,File:./no-such-dir,File:./no-such-file,File:./b" -->
```drics
import std.fs

fn main() uses Io, File {
    print(fs.list("no-such-dir"))
    print(fs.rename("no-such-file", "b"))
    let p = "out" + "side"
    print(fs.list(p)) // runtime error: R015
}
// output: Err("no-such-dir: not found")
// output: Err("no-such-file -> b: not found")
```

## 7.10 `std.regex` (0.9.13, RFC 0011, 5)

[std.regex]
`std.regex` is pure, on the vendored `regex` crate (1.13.2) through seven intrinsics (`__regex_new`
and the others, in `builtins::FUNCTIONS` with no effect; `src/stdregex.rs`). Every search takes time
linear in the text (the crate's "worst case O(m * n)"); iterating over all matches (`find_all`,
`replace_all`, `split`) can take O(m * n²) in the worst case, as the crate documents.

- `new(pattern: Str) -> Result<Regex, Str>`: the syntax is RE2's (the crate's): literals, `.`,
  classes (`[a-z]`, `[^0-9]`, `[[:alpha:]]`, `[a-z&&[^aeiou]]`), `\d \w \s \b \B \A \z` and their
  negations, Unicode classes (`\pL`, `\p{Greek}`), `\x{1F600}`, repetition (`* + ? {n} {n,} {n,m}`,
  lazy with `?`), groups (`(...)`, `(?:...)`, `(?P<name>...)`), and flags inside the pattern (`(?i)`,
  `(?m)`, `(?s)`, `(?U)`, `(?x)`, also scoped: `(?i:...)`). Classes and case folding are Unicode-aware.
  There are no backreferences and no look-around. A pattern longer than 4,096 bytes, or one that
  compiles to more than 1 MiB, is an `Err`. The `Err` reads `the regex `PATTERN` is invalid: WHY`,
  where WHY is the engine's reason (`unclosed group`, `invalid character class range, the start must
  be <= the end`, ...); for a backreference or look-around it names the part (`` `\1` (a
  backreference) is not supported ``) and ends `: Drics regexes run in linear time; capture the part
  and compare it in code`. A pattern of more than 60 characters is shown cut, with `...`.
- `is_match(re: Regex, text: Str) -> Bool`.
- `find(re: Regex, text: Str) -> Option<Match>`: the leftmost match; alternation is leftmost-first
  (`a|ab` finds `a` in `ab`), as in Perl. `find_all(re, text) -> List<Match>`: every match, left to
  right, not overlapping; an empty match is not taken right after the previous match.
- `type Match { text: Str, start: Int, end: Int, groups: List<Option<Str>>, named: Map<Str, Str> }`:
  `start` and `end` count characters (`text.slice(start, end)` is the match); `groups` holds groups 1,
  2, ... in order, `None` for one that took no part; `named` holds the named groups that took part.
  (RFC 0011's open question 8, as approved: `find` always fills the groups, and there is no
  `captures`.)
- `replace_all(re: Regex, text: Str, with: Str) -> Str`: in `with`, `$1` or `${1}` is a group, `$name`
  or `${name}` a named group, `$0` the match and `$$` a `$`; a name runs as far as letters, digits and
  `_` go, so `$1a` is the group `1a` (empty), and `${1}a` is needed. In a string literal `${` starts an
  interpolation, so write `"\${1}"`.
- `split(re: Regex, text: Str) -> List<Str>`: the text between matches, empty parts included
  (`split(new(",")?, "a,,b,")` is `["a", "", "b", ""]`; `""` gives `[""]`).
- `escape(text: Str) -> Str`: a pattern that matches exactly `text`.

[std.regex.opaque]
`Regex` is an opaque type (`builtins::OPAQUE`): a value can be held, passed and stored, but only
`new` makes one: `regex.Regex {}` is E705. It is not `Eq`, `Ord`, `Key` or `Data`, so `==` on it is
E105, a map key E028, and `json.encode` of a value that holds one E105. It prints as `<regex
"PATTERN">`, with the pattern as a Drics string literal. `--props` has no generator for it (W500).

```drics
import std.regex

fn main() -> Result<Unit, Str> uses Io {
    let re = regex.new("a+")?
    print(re == re) // error: E105
    let r2 = regex.Regex {} // error: E705
    Ok(())
}
```

[std.regex.check]
A call `regex.new("...")` whose argument is a string literal with no interpolation is compiled when
the program is checked, and an invalid one is E700, with the `Err` text without its last sentence;
the fix is the linear-time sentence for a backreference or look-around, and otherwise a note points
here. A pattern made at run time is checked when `new` runs. Native code (`drics build`) refuses
every call of `std.regex` with E651, since `drics_rt` does not link the crate yet.

```drics
import std.regex

fn main() -> Result<Unit, Str> uses Io {
    let re = regex.new("a+")?
    print(re)
    print(regex.find_all(re, "baa a").map(fn(m) { m.text }))
    let p = "(a" + "\\1)"
    print(regex.new(p))
    Ok(())
}
// output: <regex "a+">
// output: ["aa", "a"]
// output: Err("the regex `(a\\1)` is invalid: `\\1` (a backreference) is not supported: Drics regexes run in linear time; capture the part and compare it in code")
```

## 7.11 `std.time` (0.9.14, RFC 0011, 6)

[std.time]
`std.time` is Drics code over eleven intrinsics (`__time_now` and the others, in `builtins::FUNCTIONS`;
`src/stdtime.rs`). Four have an effect and are journal events under their library names: `time.now`,
`time.monotonic` and `time.sleep` (`Clock`), and `time.local_zone` (`Env`). The other seven are pure.
The types are public records: `Instant { ns: Int }`, nanoseconds since 1970-01-01T00:00:00Z, which an
Int holds from 1677-09-21T00:12:43.145224192Z to 2262-04-11T23:47:16.854775807Z; `Duration { ns: Int }`,
negative when it goes back; `Date { year: Int, month: Int, day: Int }` in the proleptic Gregorian
calendar, years -9999 to 9999 (as jiff and Temporal); and `DateTime { date: Date, hour: Int, minute:
Int, second: Int, ns: Int }`, a wall time with no zone. There are no leap seconds.

- `now() -> Instant uses Clock`: the system clock, or the fake clock of `--clock` ([tool.clock]).
  `now_ms()` is `time.now().ns / 1000000`, rounded down. `monotonic() -> Duration uses Clock`: time
  since an arbitrary start (the start of the process), never going back. `sleep(d: Duration) uses
  Clock`: waits `d`; a negative `d` waits nothing; under `--clock` and in a replay it does not wait.
- `ms(n)`, `seconds(n)`, `minutes(n)`, `hours(n)`, `days(n)`, each `(n: Int) -> Duration` (a day is 24
  hours; for calendar days use `add_days`); `add(t: Instant, d: Duration) -> Instant`;
  `since(earlier: Instant, later: Instant) -> Duration`, `later - earlier`. An overflow is R003.
- `local_zone() -> Str uses Env`: `TZ` without a leading `:` (a path is cut after `zoneinfo/`), then
  the target of `/etc/localtime`, then `/etc/timezone`, else `"UTC"`. It is the only way to learn the
  machine's zone: no other function has an implicit local zone. Under `Env:KEY` grants it needs
  `Env:TZ`, and since 0.9.15 reads only `TZ` there: with `TZ` unset, the system's files need all of
  `Env` (R015, [effects.sandbox.env]).

[std.time.dates]
`date(year, month, day) -> Result<Date, Str>` gives the date or an `Err`: `"2026-13-01 is not a date:
the month must be 1 to 12"`, `"2026-02-30 is not a date: February 2026 has 28 days"`, `"the year 10000
is outside the years -9999 to 9999"`. `add_days(d: Date, n: Int) -> Date`, `weekday(d: Date) -> Int`
(ISO 8601: 1 is Monday, 7 is Sunday) and `days_between(a: Date, b: Date) -> Int` (`b - a` in days)
return no `Result`: given a `Date` that is not one (the record can be written with any fields), or
reaching beyond the years -9999 to 9999, they stop the run with R006, `time: ` and the same text (or
`time: the day N after 1970-01-01 is outside the years -9999 to 9999`), reported at the program's call
of the `std.time` function.

```drics
import std.time

fn main() -> Result<Unit, Str> uses Io {
    let d = time.date(2026, 2, 27)?
    print(time.add_days(d, 2))
    print(time.weekday(d))
    print(time.days_between(d, time.date(2027, 1, 1)?))
    print(time.date(2026, 2, 30))
    print(time.date(2026, 13, 1))
    print(time.weekday(time.Date { year: 2026, month: 2, day: 30 })) // runtime error: R006
    Ok(())
}
// output: Date { year: 2026, month: 3, day: 1 }
// output: 5
// output: 308
// output: Err("2026-02-30 is not a date: February 2026 has 28 days")
// output: Err("2026-13-01 is not a date: the month must be 1 to 12")
```

[std.time.zones]
Zones are IANA names (`"Europe/Berlin"`, `"America/New_York"`, `"UTC"`, `"Etc/GMT+5"`), found without
regard to case, in the IANA tz database **2026f**, which is embedded in the toolchain through the
vendored `jiff` crate (0.2.46, `jiff-tzdb` 0.1.10) and never read from the machine; so conversion is
pure, the same on every machine, engine and replay, and the version is the trace's `tzdb`
([effects.journal.seed]). `utc(t: Instant) -> DateTime`; `in_zone(t: Instant, zone: Str) ->
Result<DateTime, Str>`, the wall time there (with the zone's whole history: local mean time before
standard time, double summer time, and the last rule extended to every later year); `from_zone(dt:
DateTime, zone: Str) -> Result<Instant, Str>`, the instant when the zone's clocks show `dt`. A wall time
in a **gap** (clocks went forward over it) or a **fold** (clocks went back, so it happened twice) gives
the **earlier** of the two instants it could be: jiff's and Temporal's `earlier`. So in Berlin,
2026-03-29 02:30 (a gap) is 00:30Z, which is 01:30 there, and 2026-10-25 02:30 (a fold) is 00:30Z.
`from_zone` gives an `Err` for an invalid `dt` (as `date`, or "`25:00:00 is not a time of day: the
hour must be 0 to 23`"), an unknown zone (`"the time zone `Europe/Berln` is not in the tz database
(2026f); did you mean `Europe/Berlin`?"`), or an instant outside the Int range ("`2262-04-12T00:00:00
in UTC is outside the range of an Instant (...)`"). tests/std/tz_cross.txt holds 2,700 conversions
both ways (20 zones, 1900 to 2049) from Python's `zoneinfo` on the same tz data, which both engines
reproduce.

```drics
import std.time

fn main() -> Result<Unit, Str> uses Io {
    let t = time.parse_rfc3339("2026-03-29T00:30:00Z")?
    print(time.in_zone(t, "Europe/Berlin")?)
    let wall = time.DateTime {
        date: time.date(2026, 3, 29)?,
        hour: 2,
        minute: 30,
        second: 0,
        ns: 0,
    }
    print(time.format_rfc3339(time.from_zone(wall, "Europe/Berlin")?))
    print(time.from_zone(wall, "Europe/Berln"))
    Ok(())
}
// output: DateTime { date: Date { year: 2026, month: 3, day: 29 }, hour: 1, minute: 30, second: 0, ns: 0 }
// output: 2026-03-29T00:30:00Z
// output: Err("the time zone `Europe/Berln` is not in the tz database (2026f); did you mean `Europe/Berlin`?")
```

[std.time.rfc3339]
`format_rfc3339(t: Instant) -> Str` writes UTC with `Z`, and a fraction of a second only when it is not
zero, with only the digits needed: `"2026-12-23T09:30:00Z"`, `"2026-12-23T09:30:00.25Z"`; a year
before 0 or after 9999 cannot occur. `parse_rfc3339(s: Str) -> Result<Instant, Str>` reads RFC 3339,
section 5.6, strictly: `YYYY-MM-DDTHH:MM:SS`, an optional `.` and 1 to 9 digits, then `Z` or an offset
`+HH:MM` or `-HH:MM` (at most 23:59; `-00:00` is UTC); `T` and `Z` may be lower case. Anything else is
an `Err` that starts with the text: a space for the `T`, missing seconds or offset, a leap second
(`:60`), a date that is not one, ten fraction digits, or an instant outside the Int range. The law
`parse_rfc3339(format_rfc3339(t)) == Ok(t)` holds for every Int, and is tested with `--props=extreme`
(tests/std/time_props.drc, with the laws of the calendar, of zone round trips and of `format`).

```drics
import std.time

fn main() -> Result<Unit, Str> uses Io {
    let t = time.parse_rfc3339("2026-12-23T09:30:00Z")?
    print(time.format_rfc3339(t))
    print(time.format_rfc3339(time.add(t, time.ms(250))))
    print(time.parse_rfc3339("2026-12-23 09:30:00Z").is_err())
    print(time.parse_rfc3339("2026-12-23T09:30:00+01:00") == Ok(time.add(t, time.hours(-1))))
    Ok(())
}
// output: 2026-12-23T09:30:00Z
// output: 2026-12-23T09:30:00.25Z
// output: true
// output: true
```

[std.time.format]
`format(dt: DateTime, pattern: Str) -> Result<Str, Str>`: the pattern's text with `%Y` (the year, at
least 4 digits, `-0044` before year 0), `%m`, `%d`, `%H`, `%M`, `%S` (2 digits), `%a` (`Mon` to
`Sun`), `%b` (`Jan` to `Dec`), `%j` (the day of the year, 3 digits) and `%%` replaced. Any other
letter after `%` is an `Err` ("``time.format: `%q` in the pattern `%q` is not one of %Y %m %d %H %M %S
%a %b %j %%``"), and so is a final `%` and a `dt` that is not a wall time. Names are English; there is
no locale. Native code (`drics build`) refuses every call of `std.time` with E651.

```drics
import std.time

fn main() -> Result<Unit, Str> uses Io {
    let wall = time.DateTime {
        date: time.date(2026, 3, 29)?,
        hour: 2,
        minute: 30,
        second: 0,
        ns: 0,
    }
    print(time.format(wall, "%Y-%m-%d %H:%M %a %b %j %%"))
    print(time.format(wall, "%q"))
    Ok(())
}
// output: Ok("2026-03-29 02:30 Sun Mar 088 %")
// output: Err("time.format: `%q` in the pattern `%q` is not one of %Y %m %d %H %M %S %a %b %j %%")
```

## 7.12 `std.random` (0.9.14, RFC 0011, 9.5)

[std.random]
`std.random` is Drics code over ten intrinsics (`src/stdrandom.rs`). Seven are draws, each with the
label `Random` in `builtins::FUNCTIONS` and one journal event under its library name: `int(lo: Int,
hi: Int) -> Int` (`requires lo < hi`, so `random.int(3, 3)` is R001 at the call; `lo <= n < hi`,
uniform, with no modulo bias), `float() -> Float` (uniform in `[0, 1)`, 53 random bits),
`bytes(n: Int) -> Bytes` (`requires n >= 0`; at most 16 MiB, else R006), `shuffle<T>(xs: List<T>) ->
List<T>` (Fisher-Yates; the event is `random.shuffle(n)` with the permutation of `0..n` as its
result), `pick<T>(xs: List<T>) -> Option<T>` (`None`, and no draw, for an empty list; the event is
`random.pick(n)` with the index), `uuid() -> Str` (version 4 and variant bits of RFC 9562, lower-case
hex, `8-4-4-4-12`), and `token(n_bytes: Int) -> Str` (`requires n_bytes >= 0`; that many bytes as
URL-safe base64 without padding, RFC 4648, 5: 16 bytes give 22 characters).

Two sources give the words the draws are made from. **Without a seed** (since 0.9.16), every draw
comes from the operating system's CSPRNG through the vendored `ring` crate (`ring::rand::SystemRandom`,
the `getrandom` system call on Linux), read 256 bytes at a time; if the OS gives nothing the call
stops with R006, "the operating system's random source failed". (In 0.9.14 and 0.9.15 an unseeded
run keyed the ChaCha20 stream below from `/dev/urandom`.) **With a seed**, `--seed N` ([tool.seed])
or `drics test`'s default 1, the source is ChaCha20 (RFC 8439: 20 rounds, a 256-bit key, a 64-bit
block counter, a zero nonce), written in the toolchain with `std` only, checked against RFC 8439's
block test vector, and keyed by four SplitMix64 outputs of `N`. **A seeded stream is not for
secrets**: the seed repeats it, and the code has had no cryptographic review. The draws are exact and
the same on every machine and engine for one seed: `int` takes 64 bits per try and draws again below
`2^64 mod (hi - lo)`; `bytes` takes each 32-bit word low byte first.

[std.random.secrets]
Since 0.9.16 `token` is **for secrets** (RFC 0011, 9.5: "URL-safe base64, for secrets"), and a secret
is never seeded: outside `drics test`, `random.token` takes its bytes from the OS even under `--seed`
(and says so at each call, [tool.seed]), and the salt of `crypto.password_hash` ([std.crypto]) too.
`drics test` is hermetic (RFC 0011, 3.5): there, and only there, both come from the test's seed, so
a test that makes a token or a password hash gives the same result on every run; no secret made by
a test is kept. A trace keeps the result of `random.token` only as its SHA-256
([effects.journal.secrets]). Tested by `secrets_are_never_seeded_outside_drics_test`,
`drics_test_draws_secrets_from_its_seed` and `a_trace_keeps_secrets_only_as_their_sha_256`
(tests/crypto.rs).

[std.random.rng]
`seeded(seed: Int) -> Rng`, `next_int(g: Rng, lo: Int, hi: Int) -> (Int, Rng)` (`requires lo < hi`)
and `next_float(g: Rng) -> (Float, Rng)` are pure: a generator is a value, each draw gives the next
generator back, and the same seed gives the same numbers everywhere, so `let (n, g2) =
random.next_int(g, 0, 6)` works in a pure function, a contract or `--props`. `seeded(N)` draws exactly
what a run with `--seed N` draws (a negative `N` is read as its two's complement, so `seeded(-1)` is
`--seed 18446744073709551615`). `Rng` is an opaque type (`builtins::OPAQUE`), like `regex.Regex`
([std.regex.opaque]): `random.Rng {}` is E705, it is not `Eq`, `Ord`, `Key` or `Data`, it prints as
`<random.Rng>`, and `--props` has no generator for it (W500). `drics test --props` does not test the
standard modules' own contracts ([tool.props]). Native code (`drics build`) refuses every call of
`std.random` with E651.

```drics
import std.random

fn roll(g: random.Rng) -> (Int, random.Rng) {
    random.next_int(g, 1, 7)
}

fn main() uses Io {
    let g = random.seeded(42)
    let (a, g2) = roll(g)
    let (b, _) = roll(g)
    print(a == b)
    print(g2)
    let r = random.Rng {} // error: E705
}
```

## 7.13 `std.hash` and `std.crypto` (0.9.16, RFC 0011, 2.5 and 9.5)

[std.hash]
`std.hash` is pure, over three intrinsics (`src/stdcrypto.rs`) that call the vendored `ring` crate
0.17.14: `sha256(data: Bytes) -> Bytes` (32 bytes) and `sha512(data: Bytes) -> Bytes` (64 bytes),
FIPS 180-4, and `legacy_sha1(data: Bytes) -> Bytes` (20 bytes; SHA-1 collisions can be made, so it is
for git and old protocols, not for security). RFC 0011's `legacy_md5` is not provided: neither ring
nor any vendored crate has MD5, and no hash is written in the toolchain; `hash.legacy_md5` is an
unknown function. `hex.encode(hash.sha256(s.bytes()))` gives the usual lower-case text.

[std.crypto]
`std.crypto` has four functions, each a thin call into a vendored crate; no cryptography is written
in the toolchain, and there are no raw primitives (RFC 0011, 9.5 and 11).

- `hmac_sha256(key: Bytes, message: Bytes) -> Bytes`: HMAC-SHA256 (RFC 2104), a 32-byte tag, from
  `ring::hmac`. Pure.
- `equal(a: Bytes, b: Bytes) -> Bool`: true when the two are the same bytes, in a time that depends
  on their lengths but not on where they differ. ring's slice comparison is deprecated, so `equal`
  compares them as HMAC tags under a key made once per process from the OS, with ring's
  constant-time `hmac::verify(k, a, HMAC(k, b))`, which succeeds exactly when `a == b` (but for an
  HMAC-SHA256 collision). Pure and deterministic. Compare MACs, tokens and hashes with it, never
  with `==`.
- `password_hash(password: Str) -> Str uses Random`: Argon2id (RFC 9106) from the vendored `argon2`
  crate 0.5.3, version 0x13, with the OWASP Password Storage Cheat Sheet's parameters, m = 19456 KiB
  (19 MiB), t = 2, p = 1, a 16-byte salt (RFC 9106, 3.1) and a 32-byte tag, as a PHC string
  `$argon2id$v=19$m=19456,t=2,p=1$SALT$TAG` (unpadded base64). The salt is the only draw, so the
  function is `Random`; it is a secret's salt ([std.random.secrets]): from the OS, never from
  `--seed`, except in `drics test`. The call is one journal event, `crypto.password_hash`, whose
  argument and result are redacted ([effects.journal.secrets]).
- `password_verify(password: Str, hash: Str) -> Bool`: true when `hash` is an Argon2id PHC string of
  `password`, with the tag compared in constant time (the `password-hash` crate). Pure. Anything
  else is `false`: a string that is not PHC, another algorithm (`$argon2i$`, `$argon2d$`), a
  changed tag, or parameters above m = 262144 KiB (256 MiB), t = 16 or p = 16, so that a stored
  hash cannot make one call take gigabytes or minutes.

Known answers are tested on both engines (tests/std/crypto_suite.drc, src/stdcrypto.rs): FIPS 180-4's
examples for SHA-1, SHA-256 and SHA-512, the seven HMAC-SHA256 cases of RFC 4231, RFC 9106's Argon2id
vector (through the crate's API, with the RFC's secret and associated data) and the reference
implementation's Argon2id strings. Native code (`drics build`) refuses every call of both modules
with E651: `drics_rt` does not link ring or argon2.

## 7.14 `std.url` (0.9.19, RFC 0011, 7.2)

[std.url]
`std.url` is pure. `parse(s: Str) -> Result<Url, Str>` follows the WHATWG URL Standard's basic URL
parser for the special schemes it accepts, `http`, `https`, `ws`, `wss` and `ftp` (in any case):
leading and trailing C0 controls and spaces are removed, tabs and newlines inside are removed, `\`
counts as `/`, the host is lowercased and percent-decoded, an IPv4 host is read in every form the
standard allows (`0x7f.1`, `2130706433`, `127.1`) and printed as dotted decimal, an IPv6 host is
printed compressed in brackets, the scheme's default port is dropped (`port` is `None`), `.` and
`..` segments (and their percent-encoded forms) are folded, and the path, query and fragment are
percent-encoded with the standard's sets. It is one intrinsic, `__url_parse`, the Rust parser of
`src/stdurl.rs`, which the `Net` sandbox also uses, so the host a grant is checked against is the
host the client connects to. `Url { scheme, host, port: Option<Int>, path, query: List<(Str, Str)>,
fragment: Option<Str> }` holds the parts; `query` is decoded as
`application/x-www-form-urlencoded` (a `+` is a space; bytes that are not UTF-8 become U+FFFD).

`parse` is an `Err` (it does not guess) for another scheme, a URL with a user name or password
("credentials in a URL end up in logs"), a host that is not ASCII (there is no IDNA: write the
`xn--` form), a forbidden host code point, an invalid IPv4 or IPv6 address, a port above 65535, or
an empty host.

`format(u: Url) -> Str` builds the text: `parse(format(u))` is `Ok(u)` for every `u` that `parse`
gave, and `format` of a parse is the parse's own serialization. `query(s: Str)` decodes the query of
`s`, which may be `a=1&b=2`, `?a=1`, `/p?a=1` or a whole URL. `encode_query(pairs)` is the standard's
`application/x-www-form-urlencoded` serializer (`A-Z a-z 0-9 * - . _` kept, a space as `+`, the rest
as `%XX`), and `query(encode_query(p)) == p`. `escape(s)` percent-encodes every byte but RFC 3986's
unreserved characters (`A-Z a-z 0-9 - . _ ~`), for a path segment or a value; `unescape(s)` is its
inverse, strict: `%` not followed by two hex digits, or bytes that are not UTF-8, are an `Err`.

The laws are property tests (tests/std/url_suite.drc, `drics test --props`): `parse` is idempotent
through `format`, built URLs and queries round-trip, and `unescape(escape(s)) == Ok(s)`; the Rust
parser is tested against the standard's examples and 20000 random inputs (src/stdurl.rs). Native
code refuses `std.url` with E651.

## 7.15 `std.http` (0.9.19, RFC 0011, 7.1, 3.3 to 3.5 and 11)

[std.http]
A client for HTTP/1.1 over TLS, `uses Net`. `request(method: Str, url: Str) -> Request` makes
`Request { method, url, headers: List<(Str, Str)>, body: Bytes, timeout_ms: Int }` with no headers,
an empty body and a timeout of 30000 ms; `with_json<T: Data>(r, value)` sets the body to
`json.encode(value)` and `content-type: application/json` (replacing any `content-type`).
`send(r) -> Result<Response, Str>` sends it; `send_all(rs) -> List<Result<Response, Str>>` sends a
list, at most 16 at a time, the results in the order of the requests, as one journal event.
`get(url)` is `send(request("GET", url))`. `Response { status: Int, headers: List<(Str, Str)>, body:
Bytes }` has the header names lowercased and the values as UTF-8 (lossy). `json<T: Data>(body)`
decodes a body; `header(headers, name)` finds the first header of that name, in any case. Since
0.9.20, `text(resp: Response) -> Result<Str, Str>` gives the body as text, strict UTF-8 (pure):
`Err("http: the body is not text: invalid UTF-8 at byte N")` names the first byte that is not
(`Bytes.to_str()` shows the bytes, `b"..."`, not the text). It ignores `content-type`'s `charset`.

Any status, 404 and 500 included, is an `Ok`. An `Err` is a failure to talk to the server: a name
that does not resolve, a refused connection, a TLS error (an untrusted, expired or wrong-name
certificate), a timeout ("timed out after N ms"), a malformed response, or a response that has both
`transfer-encoding` and `content-length` (request smuggling). A stop is a rule broken, which no
`match` can catch, as for every sandbox denial (RFC 0011, 3.3): R015, R703 to R708 below.

[std.http.tls]
Every connection is HTTPS unless the URL is `http://` and a `Net:HOST` or `Net:HOST:PORT` grant names
the host (R708 otherwise; the whole of `Net` does not name a host). TLS is `rustls` 0.23 (TLS 1.3
and 1.2, `ring`) with the roots of `webpki-roots` 1.0.12 (Mozilla's); the operating system's store
is never read, and there is no way to turn verification off. Only `http` and `https` URLs are sent.
Tested by `grants_and_denial` (tests/http.rs; R708).

[std.http.ssrf]
Before every connection, the first and each redirect, the client checks the URL against the `Net`
grants (R015), resolves the name (an IP literal is not resolved) and checks every address it gets.
It refuses (R703), for IPv4: 0/8 (unspecified), 10/8, 172.16/12 and 192.168/16 (private), 100.64/10
(shared), 127/8 (loopback), 169.254/16 (link-local; 169.254.169.254 is named as the cloud metadata
service), 224/4 (multicast), and 240/4 with 255.255.255.255 (reserved); for IPv6: `::` and `::1`,
`fc00::/7` (unique local), `fe80::/10` and `fec0::/10` (link-local and site-local), `ff00::/8`
(multicast), `100::/64` (discard) and `2001::/32` (Teredo); an IPv4-mapped (`::ffff:a.b.c.d`), NAT64 (`64:ff9b::/96`) or 6to4 (`2002::/16`)
address by the IPv4 address inside it, and `64:ff9b:1::/48` and IPv4-compatible addresses
(`::a.b.c.d`) always. A name with any refused address is refused. The client then connects to the
address it checked, never resolving again, so DNS rebinding cannot swap it. The one exemption is a
grant of that exact host and port: `Net:127.0.0.1:8080` lets `http://127.0.0.1:8080` through, and
`Net:localhost:8080` lets `localhost:8080` reach a loopback address; `Net:10.0.0.0`, `Net:localhost`
or the whole of `Net` do not. The rules apply with or without `--allow`.
Tested by `every_kind_of_internal_address_is_refused_before_connecting` (tests/http.rs).

[std.http.redirects]
301, 302, 303, 307 and 308 with a `location` are followed, the location resolved against the URL,
each hop checked as above. A 303, and a 301 or 302 of a `POST`, become a `GET` without a body or
`content-type`. When the host or port changes, `authorization`, `proxy-authorization` and `cookie`
are dropped. A sixth redirect, or a redirect from `https` to `http`, is R706.
Tested by `redirects_are_checked_at_every_hop_and_capped` (tests/http.rs).

[std.http.limits]
The response head is at most 64 KiB and 256 header lines (R705); a body at most 64 MiB, by its
`content-length`, its chunks or what is read before the end (R704). Every request has `timeout_ms`
(at least 1; 0 or less is an `Err`) for the whole exchange: resolving, connecting, TLS, sending and
reading. The client sends `accept-encoding: identity` unless the request sets it, never
decompresses, sends `connection: close`, and reads one response per connection.
Tested by `limits_and_timeouts` (tests/http.rs).

[std.http.requests]
The client writes the request line, `host`, `user-agent: drics/VERSION` (unless set),
`accept-encoding`, `connection` and `content-length` (for a body, and for every `POST`, `PUT` and
`PATCH`) itself. R707 stops a request whose method or a header name is not an RFC 9110 token, whose
header value has a CR, LF or NUL, or that sets `host`, `content-length`, `transfer-encoding` or
`connection`. Tested by `header_injection_is_refused` (tests/http.rs).

[std.http.journal]
`http.send` and `http.send_all` are `Net` journal events (`--record`, `drics replay`, `--fakes`). In a
trace, the values of `authorization`, `proxy-authorization` and `cookie` request headers and of
`set-cookie` response headers are `{"$redacted":"sha256:HEX"}`; so is a whole URL that has a user
name or password. Recording a response with `set-cookie` is W701, and a replay or fake that needs it
is R700. `--fakes` looks a call up by its method, URL and body, without the headers, so a trace
answers a test whatever credentials it sends. `drics test` grants `Net` only through `--allow`: a test
that needs it without `--allow` or `--fakes` is E440 before it runs, and an `http.send` reached
there anyway (through a function value) is R015. A literal URL given to `http.get` or `http.request`
that the grants do not cover is E443 before the run. Tested by
`a_trace_records_and_replays_without_the_credentials` and `tests_deny_net_unless_granted_or_faked`
(tests/http.rs).

The safety rules are tested without the network (src/stdhttp/tests.rs, tests/http.rs): local servers
on 127.0.0.1, plain and TLS with a certificate made at test time, a resolver that answers what the
test says (rebinding), and a recording connector that proves a refusal happens before any
connection. Native code refuses `std.http` with E651.

## 7.16 `std.proc` (0.9.20, RFC 0011, 8, 3.3 to 3.5 and 11)

[std.proc]
Running a program and waiting for it, `uses Proc`. `command(program: Str, args: List<Str>) ->
Command` (pure) makes `Command { program, args: List<Str>, env: List<(Str, Str)>, inherit_path:
Bool, dir: Option<Str>, stdin: Bytes, timeout_ms: Int, max_output: Int, secret: List<Str> }` with an
empty `env`, `inherit_path: false`, `dir: None` (the current directory), an empty stdin, a timeout of
30000 ms, `max_output` 16777216 (16 MiB per stream) and no secrets; a program changes the fields
it needs (`let mut c = proc.command(...)`, `c.env.push(...)`). `run(c) -> Result<Output, Str>` runs
it; `Output { code: Int, signal: Option<Int>, stdout: Str, stderr: Str, timed_out: Bool, lossy:
Bool }`. Any exit is an `Ok`, a non-zero code included; an `Err` means the program did not start:
not found on `PATH` ("proc: `P` was not found on PATH"), a file that cannot be executed ("proc:
cannot start `P`: WHY"), or a `timeout_ms` outside 1 to 86400000 or a `max_output` outside 0 to
1073741824. A stop is a rule broken: R015, R709 and R710.

[std.proc.no-shell]
`program` and `args` go to the operating system as a list (`execve` through Rust's
`std::process::Command`), with no shell: `;`, `|`, `&&`, `$()`, backticks, quotes, `*`, `$VAR` and
newlines in an argument reach the program as those characters. No function of `std.proc` takes a
command line. `program` is an absolute path, or a bare name (no `/`) looked up on the absolute
entries of `PATH` in order (an empty or relative entry, `.` among them, is skipped; the file must be
executable). A relative path (`./tool`, `bin/tool`), an empty program, or a NUL byte in the program,
an argument or `dir` stops the run with R710, as does an `env` name that is empty or has `=` or a
NUL, or an `env` value with a NUL. Tested by `arguments_reach_the_program_as_bytes_without_a_shell` and
`bare_names_resolve_on_absolute_path_entries_once` (tests/proc.rs).

[std.proc.env]
The child's environment is exactly `env` (later pairs win), plus the parent's `PATH` when
`inherit_path` is true and `env` sets no `PATH`. Nothing else of the parent's environment reaches
it. In a sandboxed run `inherit_path` reads `PATH`, so it needs `Env` or `Env:PATH` (R015
otherwise). Tested by `the_child_gets_only_the_environment_it_is_given` (tests/proc.rs).

[std.proc.limits]
The child leads a new process group. After `timeout_ms` the whole group is killed with SIGKILL, and
`run` gives the output read so far with `timed_out: true`, `code` 137 and `signal: Some(9)`. When the
program exits while something it started still holds stdout or stderr open, the group is killed
after 100 ms; a process that left the group (`setsid`) and keeps them open is waited for at most one
more second, and the call then returns what it read. Each of stdout and stderr is kept up to
`max_output` bytes; one byte more and the group is killed and the run stops with R709. `code` is the
exit code, or 128 + the signal that ended the program (`signal`). stdin is written in full and then
closed; a program that does not read it is not an error. Output is decoded as UTF-8, with U+FFFD for
invalid bytes and `lossy: true`. Tested by `a_timeout_kills_the_program_and_what_it_started`,
`a_program_that_exits_does_not_leave_a_holder_of_its_output`, `output_limits_stop_the_run` and
`exit_codes_signals_stdin_and_text` (tests/proc.rs).

[std.proc.journal]
`proc.run` is a `Proc` journal event with the whole command (its nine fields) and output. An
argument or an `env` value that contains a value of `secret`, the value of an `env` variable whose
name contains `KEY`, `TOKEN`, `SECRET`, `PASS`, `CREDENTIAL`, `AUTH`, `COOKIE`, `SESSION` or
`PRIVATE` (in any case), and stdin that contains such a value, are `{"$redacted":"sha256:HEX"}`;
every value of `secret` is `{"$redacted":"withheld"}`; and stdout or stderr that contains one of
those values is a hash too, which is W701 when recorded and R700 when a replay or fake needs it.
`--fakes` looks a call up by its program and arguments (as the trace keeps them). `drics test`
grants `Proc` only through `--allow`: a test that needs it without `--allow` or `--fakes` is E440
before it runs, and a `proc.run` reached there anyway is R015. Native code refuses `std.proc` with
E651. Tested by `a_trace_records_and_replays_without_the_secrets` and
`tests_deny_proc_unless_granted_or_faked` (tests/proc.rs).

## 7.17 `http.serve` (0.9.21, RFC 0011, 7.3, 3.3 to 3.5 and 11)

[std.http.serve]
`serve(addr: Str, handler: Fn(Request) -> Response uses e) -> Result<Unit, Str> uses Net, e` listens
on `addr` and calls `handler` for each request, **one request at a time**, in the order they
arrived. `serve_state<S>(addr, init: S, handler: Fn(S, Request) -> (S, Response) uses e)` threads
a state: each call gets the state the previous one returned, starting from `init`. `serve_with` and
`serve_state_with` take a `Limits` after the address. The handler's effects are checked as for any
function value ([effects.var]): a handler with no effects makes `serve` need only `Net`. A
server request is `Request { method, url, headers, body, timeout_ms }` with `url` the request target
(`/items/7?x=1`, which `url.path` and `url.query` take apart), header names lowercased in the order
received, and `timeout_ms` 0. `respond(status, text) -> Response` sets `content-type: text/plain;
charset=utf-8`; `respond_json<T: Data>(status, value) -> Response` sets `content-type:
application/json` and encodes the value as `json.encode` does. `serve` returns `Err` when it
cannot listen (the address is taken, or is not `PORT`, `:PORT`, `localhost:PORT`, `IPV4:PORT` or
`[IPV6]:PORT`), or a limit is out of its range; and `Ok(())` after `max_requests` exchanges, if it
is not 0. Otherwise it runs until the process ends. A failure inside the handler stops the run, as
it would anywhere. Tested by `a_server_keeps_state_across_requests_on_both_engines` (tests/serve.rs).

<!-- ref: covers=std.http.serve -->
```drics
import std.http

fn hello(req: http.Request) -> http.Response {
    http.respond(200, "hi ${req.url}")
}

fn noisy(req: http.Request) -> http.Response uses Io {
    print(req.url)
    http.respond(200, "ok")
}

fn quiet() -> Result<Unit, Str> uses Net {
    http.serve(":0", hello)
}

fn loud() -> Result<Unit, Str> uses Net {
    http.serve(":0", noisy) // error: E003
}
```

```drics
import std.http
import std.url

fn count(n: Int, req: http.Request) -> (Int, http.Response) {
    (n + 1, http.respond(200, "${url.path(req.url)} ${n + 1}"))
}

test "a handler is a pure function of the state and the request" {
    let (n, resp) = count(4, http.request("GET", "/items/7?x=1"))
    expect n == 5
    expect resp.status == 200
    expect http.text(resp) == Ok("/items/7 5")
    expect http.header(resp.headers, "Content-Type") == Some("text/plain; charset=utf-8")
}
```

[std.http.serve.listen]
An address with no host is `127.0.0.1`; `localhost` is `127.0.0.1`; port 0 lets the system choose.
Listening on an address that is not loopback (`0.0.0.0`, `[::]`, any other) stops the run with
R711 unless a `Net.listen:ADDR:PORT` grant names that address and port, with or without `--allow`
([effects.sandbox.listen]). On success the run writes `http.serve: listening on http://ADDR` to
stderr, with the port the system chose; that line is not output and not in the trace.
Tested by `listening_needs_its_grant_and_loopback_unless_an_address_is_named` (tests/serve.rs).

[std.http.serve.model]
Each accepted connection gets a thread, at most `max_conns`; a connection over that number is
answered `503` at once and closed. The thread reads one request, checks it ([std.http.serve.parse]),
hands it to the program through a queue of at most `max_conns` requests, waits for the response,
writes it within `write_timeout_ms`, and goes on with the next request on the connection
(keep-alive) for at most `max_keep_alive` requests, waiting at most `idle_timeout_ms` for each.
HTTP/1.0 requests and `connection: close` close after the response. The handler never runs on these
threads. Tested in-process by `connections_over_the_cap_get_503_at_once` and
`keep_alive_serves_several_requests_on_one_connection_and_pipelines` (src/stdserve/tests.rs).

[std.http.serve.limits]
`limits()` gives `Limits { max_line: 8192, max_head: 65536, max_headers: 256, max_body: 67108864,
read_timeout_ms: 30000, write_timeout_ms: 30000, idle_timeout_ms: 5000, max_conns: 128,
max_keep_alive: 100, max_requests: 0 }`. Each must be in its range (`max_line` 64 to 1 MiB,
`max_head` 256 to 1 MiB, `max_headers` 1 to 1024, `max_body` 0 to 64 MiB, the timeouts 1 ms to an
hour, `max_conns` 1 to 1024, `max_keep_alive` 1 to 1,000,000, `max_requests` 0 or more), else
`serve` is an `Err` naming it. A request line longer than `max_line` is `414`; a head longer than
`max_head`, or with more than `max_headers` header lines, `431`; a body longer than `max_body`
(by `content-length`, before it is read, or as chunks arrive) `413`; a request not whole within
`read_timeout_ms` of its first byte `408`. A connection that sends nothing within `read_timeout_ms`,
or nothing more within `idle_timeout_ms` after a response, is closed without a word. Tested by `a_slow_request_is_cut_off_and_the_server_goes_on` (tests/serve.rs; 408), and in-process
by `each_limit_is_refused_with_its_status` and `the_limits_are_checked` (src/stdserve/tests.rs).

[std.http.serve.parse]
The head is parsed by `httparse` and must be HTTP/1.0 or 1.1, with every line ended by CR LF: a bare
CR or LF, obsolete line folding, a space before a colon or a header name that is not a token is
`400`. HTTP/1.1 needs exactly one `host`, HTTP/1.0 at most one (`400`). The target must start with
`/` (`400`). **Framing** (no request smuggling): `content-length` with `transfer-encoding`, more than
one `content-length` header (equal or not), a `content-length` that is not 1 to 19 ASCII digits,
`transfer-encoding` on HTTP/1.0, or `chunked` given twice is `400`; a coding other than `chunked` is
`501`. A chunked body is read strictly: each size line is 1 to 15 hex digits, then an optional
`;extension` without CR or LF, then CR LF; each chunk's data is followed by CR LF; the trailers are
lines of the form `name: value` up to an empty line, at most `max_head` bytes, and are dropped; any
other byte is `400`. `expect: 100-continue` gets `HTTP/1.1 100 Continue` before the body is read;
another `expect` is `417`. Each refusal is a short `text/plain` response with `connection: close`,
after which the connection is closed; the handler never sees the request. Tested in-process by `request_smuggling_is_refused`, `a_smuggled_second_request_never_reaches_the_handler`
and `a_chunked_body_is_read_and_its_trailers_dropped` (src/stdserve/tests.rs).

[std.http.serve.respond]
The response is checked before anything is written: a status from 200 to 599, header names that
are tokens, values with no CR, LF or NUL, and no `content-length`, `transfer-encoding` or
`connection` header, which the server writes. A response that fails is not sent: the client gets
`500` with `connection: close`, the run writes "warning: http.serve: WHY; the client was sent 500
instead" to stderr, and `http.reply` is `Err(WHY)` in the trace. The server writes the status line
with a reason phrase, the handler's headers in order, `content-length` (not for 204 and 304),
`connection: close` when the connection ends, and the body (not for `HEAD`, nor for 204 and 304).
It writes no `date` header. Tested by `a_response_that_could_inject_a_header_is_not_sent` (tests/serve.rs).

[std.http.serve.journal]
A server is three kinds of `Net` events: `http.listen` (the address and the ten limits, giving a
handle `{"$handle":["http.Server",N]}`), `http.next` (giving the next request as `(id, method,
target, headers, body)`, or `None` when the server is done) and `http.reply` (the exchange's id and
the response's status, headers and body). `drics replay` feeds the recorded requests to the handler
and compares each `http.reply` with the recorded one: a different response is R016 at that call. The
values of `authorization`, `proxy-authorization`, `cookie` and `set-cookie` headers, in requests and
in responses, are `{"$redacted":"sha256:HEX"}`: a request that carried one is W701 when recorded
and R700 when a replay or `--fakes` needs it. `--fakes` answers `http.listen` by its address,
`http.next` in order (and `None` when the recorded requests run out, so the server ends), and
`http.reply` by its exchange. `drics test` grants `Net` only through `--allow` (E440, R015). Tested by `a_recorded_session_replays_with_no_socket` and
`credentials_in_requests_are_kept_only_as_their_hash` (tests/serve.rs).

[std.http.serve.stop]
The standard library of Rust cannot handle SIGINT or SIGTERM without `unsafe` code, so a signal ends
the process at once with the operating system's default action: the requests in flight are dropped
and a `--record` trace is not written. `max_requests` is the clean end: after that many exchanges,
the last response closes its connection, `serve` waits (at most `write_timeout_ms`) for the
responses to be written, and returns `Ok(())`. There is no TLS: a server that must speak HTTPS
stands behind a proxy that terminates it. Native code refuses the server with E651. Tested by
`a_server_keeps_state_across_requests_on_both_engines` (tests/serve.rs; each run ends after
`max_requests`), and in-process by `max_requests_ends_the_server_after_writing_the_last_response`
(src/stdserve/tests.rs).

## 7.18 `std.tcp` (0.9.21, RFC 0011, 7.4)

[std.tcp]
Byte streams, `uses Net`. `Conn` and `Listener` are opaque, as `regex.Regex` is ([std.regex.opaque]): a copy names the same
socket; the last copy dropped closes it; `tcp.Conn {}` is E705. `connect(host: Str, port: Int) ->
Result<Conn, Str>`, `connect_tls(host, port)` (TLS 1.2 or 1.3 over rustls, the certificate checked
against webpki-roots for `host`), `connect_timeout(host, port, tls: Bool, timeout_ms: Int)`;
`read(c, max) -> Result<Bytes, Str>` gives what arrived, at most `max` (1 to 16 MiB, else `Err`),
empty when the peer closed; `read_timeout(c, max, timeout_ms)`; `write(c, data: Bytes) ->
Result<Unit, Str>` sends all of `data` (at most 64 MiB); `write_timeout(c, data, timeout_ms)`;
`close(c)` closes it for every copy (a later read or write is `Err`, a second close nothing);
`listen(addr) -> Result<Listener, Str>`; `accept(l) -> Result<Conn, Str>`; `accept_timeout(l,
timeout_ms)`; `local_addr(l) -> Str` (`127.0.0.1:41234`, the port the system chose for 0). The
calls without `_timeout` wait at most 30000 ms; a timeout is 1 ms to an hour, else `Err`; a timeout
reached is `Err("timed out after N ms")`. A run holds at most 1,024 open connections, listeners and
servers; one more is an `Err`. Tested by `tcp_connects_by_the_ssrf_rules_and_reads_and_writes` and `tcp_listens_accepts_and_replays`
(tests/serve.rs).

```drics
import std.tcp

fn conn() -> tcp.Conn {
    tcp.Conn {} // error: E705
}
```

[std.tcp.connect]
`connect` checks as `http.send` does, with the same code ([std.http.ssrf]): in a sandboxed run the
host and port must be granted (R015, before any lookup); the name is resolved once, and every
address it gives must be public unless a `Net:HOST:PORT` grant names that address (or `localhost`,
for loopback) and port (R703); the connection goes to those addresses. A host is a name, an IPv4
address, or an IPv6 address with or without brackets. Tested by `tcp_connects_by_the_ssrf_rules_and_reads_and_writes` (tests/serve.rs).

[std.tcp.listen]
`listen` follows [std.http.serve.listen]: loopback by default, R711 off loopback without a grant
that names the address, and `Net.listen:` grants in a sandboxed run. Tested by `tcp_listens_accepts_and_replays` (tests/serve.rs).

[std.tcp.journal]
Every call is one `Net` event (`tcp.connect`, `tcp.read`, `tcp.write`, `tcp.close`, `tcp.listen`,
`tcp.accept`, `tcp.local_addr`). A handle is written `{"$handle":["tcp.Conn",N]}`, numbered from 1
in the order the run made handles, so a replay hands out the same ones and needs no socket. The
bytes are kept as they are, with nothing redacted. `--fakes` answers `tcp.connect` by host, port
and TLS, `tcp.listen` by address, and the other calls by handle, in order; a `tcp.read` past the
recorded ones is the peer closing (empty Bytes) and a `tcp.accept` past them an `Err`. Native code
refuses `std.tcp` with E651. Tested by `tcp_listens_accepts_and_replays` (tests/serve.rs).

## 7.19 `std.cli` (0.9.24, RFC 0011, 9.2)

[std.cli.decode]
`std.cli` is pure and written in Drics over `std.json`; the effect is only in `args()`.
`decode<T: Data>(args: List<Str>) -> Result<T, Str>` maps the arguments onto the record type `T`.
`--name=v` or `--name v` sets the field `name`, with `-` read as `_` (`--max-count` and
`--max_count` set `max_count`; a field's trailing `_` is dropped, so `--type` sets `type_`). A field
is a Str, Int, Float, Bool or BigInt, or an `Option` of one, and the value is read as that type
(`parse_int`, `parse_float`, `parse_big`, `true`/`false`). A `Bool` field is a switch: `--x` sets
it, `--x=true` and `--x=false` too, and it is false when left out; a switch never takes the next
argument. An `Option` field left out is `None`; another field left out is an `Err`. The **last**
field, if it is a `List<Str>`, takes the positional arguments; every other `Str` field that no flag
sets is positional, in the order of the fields, before the list. An argument that does not start
with `-`, the argument `-`, and every argument after `--` is positional. Errors start with `cli: `:
an unknown flag names the closest known one when it is at most two edits away ("did you mean") and
lists the flags; a short flag (`-v`), a flag given twice, a missing value, a value of the wrong type,
a missing field and an extra positional argument each say so. `--help` and `-h` give `Err` with the
text of `cli.usage`, unless the record has a field `help`. A `T` that is not a record, or has another
field type, gives an `Err` that names it. Tested by `std_cli_suite_passes_and_agrees_on_every_engine`,
`std_cli_round_trip_law_holds_under_props` and `std_cli_reads_the_arguments_of_drics_run_and_help_after_the_dashes_is_the_programs`
(tests/std.rs), and fuzzed by `fuzz_std_cli_decode` (tests/parser_fuzz.rs).

```drics
import std.cli

type Opts {
    pattern: Str
    max_count: Option<Int>
    ignore_case: Bool
    files: List<Str>
}

fn main() uses Io {
    let ok: Result<Opts, Str> = cli.decode(["--max-count=5", "--ignore-case", "ERR", "a.log"])
    print(ok)
    let typo: Result<Opts, Str> = cli.decode(["--max-cout", "5", "ERR"])
    print(typo)
    let missing: Result<Opts, Str> = cli.decode([])
    print(missing)
}
// output: Ok(Opts { pattern: "ERR", max_count: Some(5), ignore_case: true, files: ["a.log"] })
// output: Err("cli: unknown flag `--max-cout`; did you mean `--max-count`? The flags are --pattern, --max-count, --ignore-case.")
// output: Err("cli: missing <pattern>: give it as an argument or as `--pattern=...`")
```

[std.cli.usage]
`usage<T: Data>(example: T) -> Str` gives the usage text of the record type of `example`, whose
value is not read (RFC 0011, open question 9: there are no type arguments at call sites yet, so the
type comes from a value). Its first line is `usage: [flags]`, then `<field>` for each positional
`Str` field and `[field...]` for a last `List<Str>`; then one line per flag, two spaces in:
`--flag <Type>`, followed by `  (or the Nth positional argument)` for a positional `Str` field,
`  (optional)` for an `Option` field, and for a switch only `--flag  (a switch)`; each line,
the last one included, ends with a line end. Tested by
`std_cli_suite_passes_and_agrees_on_every_engine` (tests/std.rs).

```drics
import std.cli

type Copy {
    from: Str
    to: Str
    dry_run: Bool
    level: Option<Int>
}

fn main() uses Io {
    print(cli.usage(Copy { from: "", to: "", dry_run: false, level: None }).trim_end())
}
// output: usage: [flags] <from> <to>
// output:   --from <Str>  (or the 1st positional argument)
// output:   --to <Str>  (or the 2nd positional argument)
// output:   --dry-run  (a switch)
// output:   --level <Int>  (optional)
```

## 7.20 `std.hashmap` (RFC 0013, stage 2)

[std.hashmap]
`std.hashmap` (`import std.hashmap`) has one type, `hashmap.HashMap<K, V>`, a map found by hashing
that keeps its keys in the order they were first inserted, and one function. The type is not in the
prelude: without the import, `hashmap.HashMap()` is E703 and the type `hashmap.HashMap<K, V>` E005.
`hashmap.HashMap()` makes an empty map, pure, whose key and value types are inferred as for `Map()`
([builtins.fn.map]). A `HashMap` has exactly the methods and indexing of `Map` ([types.map]): `m[k]`
(R013 "key K is not in the map" when `k` is missing), `m[k] = v` and the compound forms (`m[k] += 1`,
`m[k].push(x)`), `get`, `get_or`, `contains`, `insert`, `remove`, `len`, `is_empty`, `keys`,
`values` and `entries`; and one more, `to_map() -> Map<K, V>`, the same entries in a sorted `Map`.
`hashmap.from_map(m: Map<K, V>) -> HashMap<K, V>` goes the other way, in `m`'s sorted order.
Iterating (`for k in m`), `keys()`, `values()`, `entries()` and printing follow insertion order: a
new key goes at the end, assigning to a key already there keeps its place, and a key removed and
inserted again goes to the end, as in Python's `dict`. The order never depends on the hash, so a
program's output is the same on every run and every engine. A `HashMap` prints as a `Map` does,
`{k: v, ...}`. Keys are `Key` ([types.map.keys]): a written key type that is not is E028, an
inferred one E105. Values are copied, never shared ([types.dynamic]). A `HashMap` is a different
type from `Map`: one where the other is expected is E101.

```drics
import std.hashmap

fn main() uses Io {
    let mut m = hashmap.HashMap()
    m["pear"] = 1
    m["apple"] = 2
    m["fig"] = 3
    m["pear"] += 10
    m.remove("apple")
    m["apple"] = 4
    print(m)
    print(m.keys())
    print(m.to_map())
    let c = m
    m["fig"] = 0
    print(c["fig"])
}
// output: {"pear": 11, "fig": 3, "apple": 4}
// output: ["pear", "fig", "apple"]
// output: {"apple": 4, "fig": 3, "pear": 11}
// output: 3
```

[std.hashmap.eq]
Two `HashMap`s are equal when they hold the same keys with equal values, in any order. A
`HashMap<K, V>` is `Eq` when `V` is ([types.bound.eq]); it is not `Ord`, `Key` or `Data`, so `<` and
`.sort()` on it are E105, a `HashMap` as a map key E028 (written) or E105 (inferred), as a set item
E105, and `json.encode` of a value that holds one E105 (convert it with `to_map()` first).
`--props` generates `HashMap` values like `Map` values. A record or enum that holds a `HashMap` keeps
the positions of its type arguments for the positivity check ([types.positive]).

```drics
import std.hashmap

fn main() uses Io {
    let mut a = hashmap.HashMap()
    a[1] = "one"
    a[2] = "two"
    let mut b = hashmap.HashMap()
    b[2] = "two"
    b[1] = "one"
    print(a == b)
    print(a.keys() == b.keys())
    print(a < b) // error: E105
}
```

[std.hashmap.engines]
Every engine runs `HashMap`, `drics build` too. The tree-walker and the VM keep the entries in an
array in insertion order and an index from each key to its place (CPython's compact dict layout),
hashed with a seed that is random for each process. Native code uses the same layout in C: an
open-addressing index of a power-of-two size, at most half full, with linear probing and
backward-shift deletion, into the array of entries, where a removed entry leaves a hole that the next
growth closes up; its hash seed is fixed. The seed is never visible, since every walk follows the
entries. On `bench/perf/progs/hashmap.drc` (`map.drc` with a `HashMap`) native code is about as fast
as Go's built-in map. Tested by `hashmap_agrees_on_every_engine` (tests/engines.rs) and
`hashmaps_agree_with_the_vm` (tests/native_regress.rs).
