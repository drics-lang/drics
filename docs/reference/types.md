# 2. Types

*The Drics Reference, v0.5, with [types.after-errors] and [types.bound.decl] revised for v0.6
(`src/lib.rs`, `check`), and BigInt, `Heap<T>` and the order of lists added for 0.9.1 ([types.bigint],
[types.heap], [types.ord.list]; [types.builtin], [types.map.keys], [types.no-conversions],
[types.bound.eq], [types.bound.ord], [types.bound.key] and [types.no-generics] revised), checked
against `target/release/drics` 0.9.3. Ground truth: `src/types.rs` (static types, inference, generics and
bounds, RFC 0001), `src/builtins.rs` (`TYPES`), `src/parser.rs` (`type_ref`, type parameters),
`src/checker.rs` (`check_type`, `type_params`, `no_effect_vars`), `src/interp.rs` (`matches_type`,
`Value`). Enum types are in [enums.md](enums.md). Revised for prototype 0.5, which implements
[RFC 0001](../../rfcs/0001-static-types.md) with the decisions recorded in its Status section.*

## 2.1 Static types

[types.dynamic]
*Retired in v0.5.* v0.2 had no static type checking. The ID is kept and not reused;
see [types.static].

[types.static]
Every expression has a type, and every type is checked before the program runs. A type error is
reported by `drics check` (and by `run` and `test`, which check first) as one of E101 to E106
([diagnostics.md](diagnostics.md)), not when the code runs. For example, `let x: Int = "a"` is E101.

```drics
fn g(s: Str) -> Int {
    s.len() + "1" // error: E101
}
```

[types.written]
These types are always written out and never inferred: parameter types, return types, record field
types, enum payload types and type parameters ([types.generic.params]). A function with no `->` returns
`Unit` ([fn.return.none]).

```drics
fn f(x) -> Int { // error: P003
    1
}
```

[types.inferred]
Inside one function, test or contract, the checker infers: the type of a `let` binding without an
annotation; the parameter types of a function literal where a function type is expected (in
`items.map(fn(i) { i.price })`, `i` is the list's element type), or else from the literal's later uses;
the element type of `[]` and the key and value types of `Map()` from how they are used later
([types.empty]); and the type arguments of each call to a generic function ([types.generic.call]).

```drics
type Item {
    name: Str
    price: Int
}

fn total(items: List<Item>) -> Int {
    let prices = items.map(fn(i) { i.price }) // i: Item, prices: List<Int>
    prices.sum()
}
```

[types.infer.local]
Inference is bidirectional and local to one function: the expected type flows down from signatures,
annotations and parameters, and the actual type flows up from expressions. There is no
let-generalization: a function literal bound to a local variable has one type, fixed by its uses.
`let add = fn(a, b) { a + b }` then `add(1, 2)` makes `add` a `Fn(Int, Int) -> Int`, and a later
`add(1, "2")` is E101.

[types.no-conversions]
There are no implicit conversions. An operator or a place that expects one type and is given another
is E101 ("expected `X`, found `Y`"), with a fix specific to the pair where there is one: `.to_float()`
or `.to_int()` between Int and Float, `.to_str()` or interpolation to make a Str, `.parse_int()` from a
Str, `Some(x)` or `Ok(x)` to wrap a value, `.unwrap_or(default)` to unwrap an Option, and `?` to unwrap
a Result. Since 0.9.1, an Int where a BigInt is expected gets "convert the Int with `big(n)`: Drics has
no implicit conversions" (an operand) or "convert it with `big(n)`" (a value), and a BigInt where an
Int is expected gets "convert it with `.to_int()`, which returns an `Option<Int>` (`None` if it does
not fit)" ([types.bigint]).

```drics
fn half(x: Float) -> Bool {
    x > 1 // error: E101
}
```

[types.empty]
When nothing in the function says what `[]` holds, it is a `List<Unit>`, with warning W006 and the fix
"add a type: `let xs: List<Int> = []`". The program still checks and runs. When nothing says what the
keys and values of `Map()` are, it is error E102 ("cannot infer the type of `m`"), with the fix "add a
type: `let m: Map<Str, Int> = Map()`". A later use, the return type or an annotation fixes the type:
`let mut xs = []` then `xs.push(1)` makes `xs` a `List<Int>`, and a later `xs.push("a")` is E101.

```drics
fn count() -> Int {
    let xs = [] // warning: W006
    xs.len()
}
```

[types.try]
`?` keeps the error type: in a function returning `Result<T, E>`, `?` needs a `Result<_, E>` with the
same `E`, and otherwise it is E101, reported at the `?`, with the fix `.map_err(...)`. `?` on an
Option in a function returning a Result is E101 with the fix `.ok_or(e)`, and `?` on a Result in a
function returning an Option is E101 with the fix `.ok()`. In a test, `?` takes any Option or Result
([test.try]).

[types.discarded]
A value that is thrown away is not type-checked against anything: the arms of a `match` used as a
statement may have different types, and a function literal passed where `Fn(...) -> Unit` is expected
may end in a value of any type. A function with no return type may end in a value; that is W004
([stmt.unused]).

[types.after-errors]
Since v0.6, a type error is left out only when it is about the same code as an error the checker
already reported: when the innermost expression being type-checked at the type error contains the
place of a checker error. So `print(n) == n` in a contract is E006 only, not also `Unit == Int`. Every
other type error is reported, so independent mistakes in one function all show up in one run: a
function with an E004 on one line and an E101 on another gets both. (In v0.5, one checker error hid
every type error in the same function, test or contract.) Finally, the same diagnostic (code,
place and message) is never reported twice.

[types.fallback]
Where prototype 0.5 cannot infer a type, it treats the type as unknown, which fits every type and
reports nothing; a missed error is preferred to a false one. This happens for a method call or a `for`
loop on a value whose type is still unknown at that point, such as a parameter of a function literal
that nothing has fixed yet. A function value whose type is unknown is the one remaining case of W003
([effects.unknown-call]). The checks of [types.checked-points] still catch such a mistake at run time.

```drics
fn main() uses Io {
    let f = fn(x) { x.len() } // runtime error: R006
    print(f(5))
}
```

Nothing fixes `x` when `x.len()` is checked, so the checker reports nothing; the run stops with R006,
"Int has no method `.len()`".

[types.checked-points]
The interpreter keeps the v0.2 run-time checks as a second line of defense: values are checked against
written types at function arguments ([fn.param.check]) and return values ([fn.return.check]), the
parameters and return value of a function literal that has those types written ([expr.lambda.call]),
`let` with a type annotation ([stmt.let.annot]), assignment to a whole variable that has a declared
type ([stmt.assign.declared]), struct literal fields ([expr.struct.check]) and enum variant payloads
([enum.ctor]). A mismatch is R006. A program that `drics check` accepts reaches these checks only
through [types.fallback] or [types.bound.eq.enum].

## 2.2 Built-in types

[types.builtin]
The built-in types and their number of type arguments are: `Int` (0), `Float` (0), `Bool` (0),
`Str` (0), `Unit` (0), `List` (1), `Option` (1), `Result` (2), `Map` (2), since 0.9.1 `BigInt`
(0) and `Heap` (1), and since 0.9.10 `Set` (1) and `Bytes` (0) ([builtins.fn.set]). Function types are written with `Fn` ([types.fn]). Tuple types are written
`(A, B)`; tuples (added in 0.4) are not yet specified in this Reference.

[types.int]
`Int` is a 64-bit signed integer. Arithmetic on it is checked: a result outside the range is R003
([expr.binary.overflow]), never a wrapped value.

```drics
fn main() uses Io {
    let x = 9223372036854775807
    print(x + 1) // runtime error: R003
}
```

[types.float]
`Float` is an IEEE 754 64-bit float. It is never converted to or from `Int` implicitly
([types.no-conversions]).

```drics
fn main() {
    let x: Float = 1 // error: E101
}
```

[types.bool]
`Bool` has the values `true` and `false`.

```drics
fn main() uses Io {
    let b: Bool = 1 < 2
    print(b == true) // output: true
}
```

[types.bigint]
Since 0.9.1, `BigInt` is an integer of any size, limited only by memory. It is built with `big(n)` from
an Int ([builtins.fn.big]) or with `.parse_big()` from a Str ([builtins.method.parse_big]), and has the
operators `+`, `-`, `*`, `/`, `%` and unary `-` ([expr.binary.bigint]), `==`, `!=`, `<`, `<=`, `>` and
`>=`, and the methods `to_int` and `to_str` ([builtins.method.bigint]). It never overflows. It is
never mixed with Int: both operands of an operator must be BigInt, so `b + 1` is E101 with the fix
"convert the Int with `big(n)`" ([types.no-conversions]). BigInt is `Eq`, `Ord` and `Key`
([types.bounds]). It prints as its decimal digits, with a `-` if it is negative ([builtins.show]).

```drics
fn f(b: BigInt) -> BigInt {
    b + 1 // error: E101
}
```

[types.str]
`Str` is an immutable sequence of Unicode scalar values. Its `len()` counts scalar values, not bytes
([builtins.method.len]).

```drics
fn main() uses Io {
    print("héllo".len()) // output: 5
}
```

[types.unit]
`Unit` has one value, written `()` when printed. It has no literal. It is the value of a function with
no return type, of `print`, of an `if` without `else` whose condition is false, of `return` with no
value, and of a block whose last statement is not an expression statement ([expr.block]).

[types.list]
`List<T>` is an ordered, growable sequence. A list literal is `[a, b, c]` ([expr.list]); its elements
must all have one type (E101).

```drics
fn main() {
    let xs = [1, "a"] // error: E101
}
```

[types.heap]
Since 0.9.1, `Heap<T>` is a priority queue of `T`s: `pop` and `peek` give the smallest item
([builtins.method.heap]). It is built empty with `Heap()` ([builtins.fn.heap]). Its item type must be
`Ord`: a written `Heap<T>` whose `T` is not `Ord`, or a heap that is given an item of such a type, is
E105, "`C` does not support heap items: it is not `Ord`", with the fix "add the bound: `<T: Ord>`"
when `T` is a type parameter ([types.bound.fix]). Like the other collections it is a value
([stmt.assign.value-semantics]): `let copy = h` is not changed by a later `h.pop()`. A heap is `Eq`
when its item type is, and two heaps are equal when they hold the same items, whatever order they
were pushed in; it is not `Ord` and not `Key`. `Heap` alone is E012, and so is `Heap<A, B>`.

[types.option]
`Option<T>` is `Some(x)` or `None`. There is no null.

```drics
fn main() uses Io {
    let o: Option<Int> = None
    print(o)                  // output: None
    print(Some(1) == Some(1)) // output: true
}
```

```drics
fn main() {
    let n: Option<Int> = null // error: E001
}
```

[types.result]
`Result<T, E>` is `Ok(x)` or `Err(e)`. There are no exceptions; errors are values.

```drics
fn main() uses Io {
    let r: Result<Int, Str> = Err("no")
    print(r)              // output: Err("no")
    print(r.unwrap_or(0)) // output: 0
}
```

[types.map]
`Map<K, V>` maps keys to values. A map is built with `Map()` ([builtins.fn.map]) and changed with
`m[k] = v` ([stmt.assign.map]) or the methods `insert` and `remove`. The entries are kept sorted by
key, so two maps with the same entries are equal and print the same.

[types.map.keys]
`K` must be `Key` ([types.bound.key]): Int, Str, Bool or, since 0.9.1, BigInt, or a type parameter
with the bound `Key`. A written key type that is not, as in `Map<Float, Int>` or `Map<List<Int>, Int>`,
is E028, "map keys must be Int, Str, Bool or BigInt, not `Float`". A key type that is inferred, as from
`m[1.5] = 1` on a `Map()`, and a type argument for `K` that lacks `Key`, is E105. At run time a key of
another type is R006, which a checked program does not reach.

[types.fn]
A function type is written `Fn(A, B) -> R uses E1, E2`. `-> R` is optional and defaults to `Unit`;
`uses` is optional and means no effects. `Fn()` takes no arguments. `Fn` without `(` is error E012
("`Fn` needs its parameter types"). A value of a function type is a named function or a function
literal ([fn.value], [expr.lambda]). Its effects are part of its type ([effects.fn-value.known]).

```drics
fn twice(f: Fn(Int) -> Int, x: Int) -> Int {
    f(f(x))
}
```

[types.fn.uses-comma]
In a function type's `uses` list, a `,` continues the list only if the token after it is a name that
is not followed by `:`. So in `fn f(g: Fn(Int) uses Io, Clock, x: Int)`, `g` uses `Io` and `Clock`,
and `x` is the next parameter. A parenthesized type `(T)` means `T`, which can end a `uses` list
explicitly: `(Fn(Int) uses Io)`.

```drics
fn twice(g: Fn(Int) uses Io, Clock, x: Int) uses Io, Clock {
    g(x)
    g(x)
}

fn main() uses Io, Clock {
    twice(fn(n) { print(n) }, 3)
}
```

[types.fn.effects]
The names in a function type's `uses` are effect labels ([effects.labels]) or effect variables
([effects.var]). An unknown name that starts with an uppercase letter is E010. In a record field or an
enum variant payload, an effect variable is E023 ([effects.var.where]).

[types.fn.call]
Calling a value that is not a function is E103 ("`Int` is not a function"). Calling a function value
with the wrong number of arguments is E002 ([expr.call.value]).

[types.args]
A built-in type must be given exactly its number of type arguments, as in `List<Int>`,
`Result<Int, Str>` or `Map<Str, Int>`. A wrong count is error E012, with a fix showing the right form.
`List` alone is E012. For a generic record or enum, a wrong count is E106 ([types.generic.args]).

```drics
fn f() -> List { // error: E012
    []
}
```

[types.unknown]
A type name that is neither built-in, nor declared with `type` or `enum`, nor a type parameter in
scope, is error E005, with a "did you mean" fix when a close name exists, and a hint for common names
from other languages (`String` → `Str`, `i64` → `Int`, `HashMap` → `Map<K, V>`).

[types.where-checked]
Type names are checked in parameter types, return types, `let` annotations, record field types, enum
variant payload types, the parameter and return types of function literals, and inside function types
and type arguments.

```drics
fn main() {
    let a: Strr = "x"        // error: E005
    let f = fn(x: Itn) { x } // error: E005
    let xs: List<Flot> = []  // error: E005
}
```

[types.methods]
A built-in method that the receiver's type does not have, such as `5.len()` or `o.is_ok()` on an
Option, is E104 ("`Int` has no method `.len()`"), with a "did you mean" among that type's methods. A
name that is not a method of any type stays E015 ([expr.method.unknown]). `to_str()` works on every type.

[types.no-generics]
v0.5 has generic functions, records and enums with built-in bounds ([types.generic.params]), but no
user-defined traits, no type aliases, and no sized numeric types (`I32`, `U8`, ...). These are in the
plan (docs/PLAN.md section 4.1) but not in this prototype; the prototype still has none of them
(BigInt, [types.bigint], is not a sized type). `Set<T>` is built in since 0.9.10 ([types.builtin]).

```drics
fn f(s: Set<Int>, n: I32) -> Int { // error: E005
    s.len()
}
```

## 2.3 Record types

[types.record]
`type Name { field: Type ... }` declares a record type with named fields. Fields are separated by
whitespace or an optional `,`. A record type may have no fields, and may have type parameters
([types.generic.params]).

```drics
type Item {
    name: Str
    price: Int
}
```

[types.record.toplevel]
Record types are declared only at the top level, in any order relative to functions and tests. A type
may be used before its declaration.

```drics
fn main() uses Io {
    let p = P { x: 1 }
    print(p.x) // output: 1
}

type P {
    x: Int
}
```

```drics
fn main() {
    type Q { x: Int } // error: P001
}
```

[types.record.no-args]
A record type without type parameters takes no type arguments; `P<Int>` is E012.

```drics
type P {
    x: Int
}

fn f(p: P<Int>) -> Int { // error: E012
    p.x
}
```

[types.record.redefine]
Declaring a type whose name is a built-in type or `Fn`, declaring the same type twice, or giving a
record the same field name twice, is error E011. An enum may not share a name with a record type
([enum.decl.names]).

```drics
type Int { // error: E011
    x: Int
}

type Q {
    a: Int
    a: Str // error: E011
}

type Q { // error: E011
    b: Int
}

type Fn { // error: E011
    c: Int
}
```

[types.positive]
Since 0.9.25 (F-11, option 1): a record or enum type may not occur inside a function **argument**
within its own definition (strict positivity), which is error E107. This covers the types of its
recursion cycle (types that refer to one another) and a generic type that puts its parameter in a
function argument. A function that returns the type is allowed, and so is ordinary recursion, as in
`List<Tree>` or an enum payload. Without the rule, a function held in such a value could be given
that same value and loop forever with no recursive call, so no `Div` would mark it.

```drics
type Loop {
    f: Fn(Loop) -> Bool // error: E107
}

type Wrap<T> {
    g: Fn(T) -> Bool
}

type Knot {
    w: Wrap<Knot> // error: E107
}

type State {
    next: Fn(Int) -> State
}

type Tree {
    kids: List<Tree>
}
```

[types.record.nominal]
Record types are nominal: two types with the same fields are different types, and a value of one is
not a value of the other (E101).

```drics
type A {
    n: Int
}

type B {
    n: Int
}

fn f(a: A) -> B {
    a // error: E101
}
```

[types.record.field]
Reading a field that a record type does not have, as in `r.duraton_ms`, is E005 ("type `R` has no field
`duraton_ms`"), with a "did you mean" fix or a note listing the fields. A tuple element that does not
exist, as `.2` on a pair, is E005 too, and so is a field read on a value that is neither a record nor a
tuple.

## 2.4 Generics

[types.generic.params]
A function, a record type or an enum may take type parameters, written in `<...>` right after its
name: `fn first<T>(xs: List<T>) -> Option<T>`, `type Pair<A, B> { first: A, second: B }`,
`enum Tree<T> { Leaf, Node(Tree<T>, T, Tree<T>) }`. A type parameter is an uppercase name, in scope in
the declaration's signature, fields or payloads, and, for a function, its contracts and body. A type
parameter with the name of a type (`fn f<Int>`), or two type parameters with one name, is E011.

```drics
type Pair<A, B> {
    first: A
    second: B
}

fn swap<A, B>(p: Pair<A, B>) -> Pair<B, A> {
    Pair { first: p.second, second: p.first }
}
```

[types.generic.check-once]
A generic function is checked once, against its signature and bounds, not once per use. Inside it, a
type parameter `T` is a type that equals only itself, and has only what its bounds give
([types.bounds]): `fn first<T>(xs: List<T>) -> T { xs.len() }` is E101, and `a == b` on two `T`s is
E105 unless `T: Eq`. The interpreter runs a generic function unchanged.

[types.generic.call]
Each call of a generic function infers its own type arguments from the arguments and the expected
type; calls are independent. Type arguments cannot be written at a call site (`id<Int>(1)` does not
parse as a call). A generic record or enum value takes its type arguments from its fields or payload
and from the expected type.

```drics
fn id<T>(x: T) -> T {
    x
}

fn both() -> Str {
    let n = id(1) + 1    // T = Int
    id("a") + n.to_str() // T = Str
}
```

[types.generic.invariant]
Since 0.9.17 (proofs/FINDINGS.md F-17), the type arguments of a record or enum are **invariant**:
`R<τ>` is related only to `R<τ>`, with every function type in `τ` the same, effects included, as in
the core (CORE_CALCULUS.md, B6; the Lean model's `FTy.sub`). The rule is the same for every type
parameter, whatever its variance in the fields and payloads (covariant, contravariant, both or
unused): a function type written in a type argument of a record or enum is fixed like one in
argument position ([effects.fn-value.join]), wherever the record or enum type is written (a
parameter, a result, a field, a payload, a `let` annotation, a function type). A value whose type
argument has other effects is E033, "the type argument `Fn(Unit) -> Int` of `R<Fn(Unit) -> Int>`
does not allow effect `Io`, but here it meets a function type that uses it", with the note "the
type arguments of a record or enum must match exactly, effects included: ..." and the fix "write the
same `uses` in both type arguments, or build the value where it is used, so its type arguments are
inferred there". `List`, `Option`, `Result`, tuples and the values of `Map` keep their covariance
(B6), so `Some(inc)` may go where an `Option<Fn(Int) -> Int uses Io>` is expected, but `Box { v: inc
}` returned as a `Box<Fn(Int) -> Int>` may not go where a `Box<Fn(Int) -> Int uses Io>` is. The type
arguments of a record or enum value whose type is not written are inferred from its fields and from
its uses ([types.generic.call]): built where a `Box<Fn(Int) -> Int uses Io>` is expected, or given
that type by a `let`, `Box { v: inc }` has it. Before 0.9.17 the prototype related type arguments
covariantly, which is unsound where a parameter occurs in a function argument: with
`type R<A> { f: Fn(A) -> Int }`, an `R<Fn(Unit) -> Int>` could be used as an
`R<Fn(Unit) -> Int uses Io>`, and a pure function printed (only R012 stopped it at run time).

```drics
type R<A> {
    f: Fn(A) -> Int
}

fn mk() -> R<Fn(Unit) -> Int> {
    R { f: fn(g: Fn(Unit) -> Int) -> Int { g(()) } }
}

fn use_io(r: R<(Fn(Unit) -> Int uses Io)>) -> Int {
    0
}

fn main() {
    let n = use_io(mk()) // error: E033
}
```

[types.generic.args]
A generic record or enum named with the wrong number of type arguments, as `Pair<Int>` for
`Pair<A, B>` or `Pair` alone, is E106, with a fix showing the right form ("write it like
`Pair<Int, Str>`"). A type parameter given type arguments, as `T<Int>`, is E106 too. A type without
type parameters, and a built-in type, keep E012 ([types.args]).

[types.generic.effects]
Type parameters and effect variables ([effects.var]) can be used together. Effect variables are
instantiated at each call in the same way as type parameters.

```drics
fn top_n<T>(xs: List<T>, n: Int, key: Fn(T) -> Int uses e) -> List<T> uses e
    requires n >= 0
{
    xs.sort_by(fn(x) { 0 - key(x) }).slice(0, min(n, xs.len()))
}
```

## 2.5 Bounds

[types.bounds]
A type parameter's bounds are written after a `:`, joined with `+`: `<T: Ord>`, `<T: Eq + Ord>`. The
bounds come from a fixed, built-in set, `Eq`, `Ord`, `Key` and, since 0.9.11, `Data`
([types.bound.data]); there are no user-defined traits. Any
other name is E005 ("unknown bound `Hash`"), with a note listing the bounds and a "did you mean" fix.
`Key` implies `Ord`, and `Ord` implies `Eq`, so `<K: Key>` allows `<` and `==`; `Data` implies `Eq`.

[types.bound.eq]
`Eq` allows `==` and `!=`, and `.contains(x)` and `.index_of(x)` on a `List<T>`. Every type is `Eq`
except function types and the types that hold them: a `List`, `Option`, `Map`, `Result`, tuple or
record, and since 0.9.1 a `Heap`, is `Eq` when the types it holds are; a `hashmap.HashMap<K, V>` of
`std.hashmap` is `Eq` when `V` is, and equal maps hold the same entries in any order ([std.hashmap.eq]). BigInt is `Eq`. Comparing values whose type is not `Eq`, as
`[double] == [double]`, is E105 ("`List<Fn(Int) -> Int>` does not support `==`: it is not `Eq`").

[types.bound.eq.enum]
An enum is `Eq` when every variant's payload types are `Eq`, so an enum with a function anywhere in a
payload is not `Eq`, and `==` on it is E105. This was decided on December 23, 2026
(docs/CORE_CALCULUS.md, (Eq-Enum), decision 2A), and reverses the earlier rule (RFC 0001) that an enum
is `Eq` when at least one of its variants holds no function. Since 0.9.8 the prototype checks it:
`==`, `!=`, `.contains()`, `.index_of()` and a `T: Eq` bound on such an enum are E105, with the fix "a
variant of `E` holds a function: tell the variants apart with `match` or `if let` instead". Before
0.9.8 the prototype accepted `==` on such an enum unless all variants held a function, and comparing
two values whose payloads held functions stopped the program with R006 ([expr.compare.fn]), which an
unchecked program can still reach.

```drics
enum Handler {
    Quiet,
    Call(Fn(Int) -> Int),
}

fn same(a: Handler, b: Handler) -> Bool {
    a == b // error: E105
}
```

[types.bound.ord]
`Ord` allows `<`, `<=`, `>` and `>=`, `.sort()` on a `List<T>`, `min` and `max`, and, since 0.9.1,
`.min()` and `.max()` on a `List<T>` ([builtins.method.minmax]) and the items of a `Heap<T>`
([types.heap]). The `Ord` types are Int, Float, Str, Bool and, since 0.9.1, BigInt; tuples and records
whose element or field types are all `Ord` ([types.ord.derived]); and, since 0.9.1, `List<T>` when `T`
is `Ord` ([types.ord.list]). Unit, Option, Result, Map, Heap, enums and function types are not `Ord`,
and neither is a list of them, nor a generic record whose type parameter is not bounded `Ord`. Using
`<` or `.sort()` on such a type is E105, with the note "the `Ord` types are Int, Float, Str, Bool and
BigInt, and lists, tuples and records of them; to sort by part of a value, use
`.sort_by(fn(x) { ... })`".

```drics
enum Color { Red, Green }

fn before(a: Color, b: Color) -> Bool {
    a < b // error: E105
}
```

[types.ord.derived]
Tuples and records have a derived order (RFC 0001, as decided): they compare element by element, or
field by field in the order the fields are declared, and the first pair that differs decides. Bool
orders `false` before `true`. So `type Name { last: Str, first: Str }` sorts by `last`, then `first`;
to sort by something else, use `sort_by` with a key such as `fn(p) { (p.first, p.last) }`.

```drics
type Name {
    last: Str
    first: Str
}

fn firsts(ns: List<Name>) -> List<Str> {
    ns.sort().map(fn(n) { n.first }) // ordered by last, then first
}
```

[types.ord.list]
Since 0.9.1, lists have a derived order too: two lists compare element by element, and the first pair
that differs decides; when one list is a prefix of the other, the shorter comes first. So
`[1, 2] < [1, 3]`, `[1, 2] < [1, 2, 0]`, `[] < [0]` and `[2] > [1, 9, 9]` are all `true`, and
`[[3], [1, 2], [], [1]].sort()` is `[[], [1], [1, 2], [3]]`. A `List<T>` is `Ord` only when `T` is,
so a `List<Option<Int>>` or a list of functions is not (E105); inside a generic function, a
`List<T>` is `Ord` when `T` has the bound `Ord` (`<T: Eq>` is not enough). Strs keep their own order
([expr.compare.order]); `s.chars()` gives the list of a Str's characters, which orders the same way.

```drics
fn f(words: List<Str>) -> List<Str> {
    words.sort_by(fn(w) { w.chars() }) // ordered as lists of one-character Strs
}
```

[types.bound.key]
`Key` allows a type to be the key type of a `Map` ([types.map.keys]). The `Key` types are Int, Str,
Bool and, since 0.9.1, BigInt, and type parameters bounded `Key`. Enums are not `Key`, and neither are
lists, although since 0.9.1 they can be `Ord` (`f([1])` for `fn f<K: Key>(k: K)` is E105).

[types.bound.data]
Since 0.9.11 (RFC 0011, 4.1), `Data` allows a type to be read and written by `std.json` and
`std.csv`. The `Data` types are Int, Float, Bool, Str, Unit, Bytes and BigInt; `List<T>`, `Set<T>` and
`Option<T>` when `T` is; tuples, and records and enums (with their type arguments) whose fields and
payloads all are; `Map<K, V>` when `K` is Int or Str and `V` is `Data`; and type parameters bounded
`Data`. Function types, `Heap`, `Result` and maps with other keys are not. `Data` implies `Eq`. A
type that lacks it is E105, with the note "the `Data` types are ..." and, for a record or enum, a note
that names the innermost field or variant that is not: "`Order.callback` has type `Fn() -> Unit`,
which has no JSON form". A recursive type is `Data` when its other parts are. A generic function whose
type parameter is bounded `Data` is copied for each type it is called with after checking (the
derive pass, `src/derive.rs`), so every engine runs a function per type. Its type argument may come
only from the expected type of the result, through `?` too: in `let o: Order = json.decode(t)?` the
expected `Order` fixes the `Ok` type of the call's `Result<T, Str>`. When nothing fixes it, it is E102,
"cannot infer the type `T` of `json.decode`", with the fix "add a type: `let order: Order =
json.decode(text)?`".

[types.bound.rec]
Since 0.9.17 (F-17, as F-05 for enums), a bound of a record or enum type is decided on the
instantiated type, field by field and payload by payload, with the type arguments substituted:
`R<τ̄> : B` holds when every field (every payload of every variant, for an enum) of `R` at `τ̄` has
`B`. It is decided **coinductively**, as the Lean checker's `Check.chk` does with its assumption
list: while `R<τ̄> : B` is being decided it is assumed, so a recursive type that meets the same
instantiated type again (`type Rose<A> { label: A, kids: List<Rose<A>> }`) has the bound when its
other parts do; meeting the same type at other arguments is a new question, so
`type R<A> { a: A, b: Option<R<Fn(Int) -> Int>> }` makes `R<Int>` neither `Eq` nor `Ord` nor
`Data`. A recursive type whose arguments grow at each level (`type D<A> { a: A, n: Option<D<(A,
Int)>> }`) never meets itself again: the checker answers no after 64 records and enums inside one
another, 20000 in all, or type arguments of more than 2000 types, and E105 then has the note
"deciding it meets ever larger type arguments of a recursive type: ..." and the fix "where the type
refers to itself, give it the same type arguments, such as `R<A>` inside `R<A>`". The rule covers
`Eq`, `Ord` and `Data`; `Key` holds for no record or enum. Before 0.9.17 a record or enum met a
second time was taken to have the bound whatever its arguments, so `R<Int>` above was `Eq` and `==`
on it stopped with R006 at run time.

[types.bound.call]
At a call of a generic function, each type argument must have the bounds of its type parameter.
Otherwise it is E105, and the message names the instantiated type, the parameter, its bound and the
function: "`Fn(Int) -> Int` does not support `T: Eq` in `same`: it is not `Eq`" (RFC 0001: call-site
errors show the instantiated types).

[types.bound.fix]
When the type that lacks a bound is a type parameter of the function being checked, E105 has the fix
"add the bound: `<T: Ord>`". When the same missing bound is found from two places, such as the
signature and a `Map()` in the body, it is reported once.

[types.bound.decl]
Since v0.6, bounds on the type parameters of a record or enum, as in `type Box<T: Ord> { x: T }`, are
enforced wherever the type is used with arguments: in a written type (a parameter, a return type, a
`let` annotation, a field of another record or enum) and in a struct literal or variant whose type
arguments are inferred. A type argument that lacks the bound is E105, "`Option<Int>` does not support
`T: Ord` in `Box`: it is not `Ord`", at the argument, with the note or fix of [types.bound.fix]. A
type parameter of the enclosing function or type passed as the argument must have the bound itself, as
in `fn f<T: Ord>(b: Box<T>)` or `type W<T: Ord> { b: Box<T> }`. The bound does not flow the other
way: inside `fn h<T>(b: Box<T>, ...)`, `b.x` has only the bounds of `h`'s own `T`, and `h` itself is
E105 for `Box<T>`. This closes errata E36.

```drics
type Box<T: Ord> {
    x: T
}

fn f(b: Box<Option<Int>>) -> Int { // error: E105
    1
}

fn g<T: Ord>(b: Box<T>, c: Box<T>) -> Bool {
    b.x < c.x
}
```

## 2.6 Matching a value against a type at run time

These checks remain in the interpreter for [types.checked-points]; a checked program reaches them
only as described there.

[types.match.scalar]
At run time a value matches `Int`, `Float`, `Bool`, `Str` or `Unit` only if it is a value of that
type.

```drics
fn main() {
    let size = fn(x) { x.len() }
    let n: Str = size([1]) // runtime error: R006
}
```

Nothing fixes the type of `size`'s result, so the checker accepts the `let`, and the run stops with
R006, "`n` is declared as Str, but its value is Int (1)" ([types.fallback]).

[types.match.map]
A value matches `Map<K, V>` if it is a map and every key matches `K` and every value matches `V`.

[types.match.list]
A value matches `List<T>` if it is a list and every element matches `T`. The check is deep and visits
every element.

```drics
fn main() {
    let head = fn(x) { x.slice(0, 1) }
    let a: List<Str> = head([1, 2]) // runtime error: R006
}
```

[types.match.option-result]
`None` matches every `Option<T>`. `Some(x)` matches `Option<T>` if `x` matches `T`. `Ok(x)` matches
`Result<T, E>` if `x` matches `T`; `Err(e)` matches it if `e` matches `E`.

```drics
fn main() uses Io {
    let first = fn(x) { x.get(0) }
    let a: Option<Int> = first([7])
    print(a)                        // output: Some(7)
    let b: Option<Str> = first([8]) // runtime error: R006
}
```

```drics
fn main() uses Io {
    let first = fn(x) { x.get(0).ok_or("empty") }
    let a: Result<Int, Str> = first([7])
    print(a)                             // output: Ok(7)
    let b: Result<Str, Str> = first([8]) // runtime error: R006
}
```

[types.match.record]
A record value matches a record type if the type names are equal. Its fields are not re-checked, since
they were checked when the value was built ([expr.struct.check]).

```drics
type A {
    n: Int
}

type B {
    n: Int
}

fn main() uses Io {
    let first = fn(x) { x.get(0) }
    let a: Option<A> = first([A { n: 1 }])
    print(a)                               // output: Some(A { n: 1 })
    let b: Option<B> = first([A { n: 2 }]) // runtime error: R006
}
```

[types.match.fn]
A value matches a function type `Fn(A1, ..., An) -> R uses E` if it is a function value that takes
`n` parameters and, unless `E` contains an effect variable, every effect the value may use
([effects.runtime]) is listed in `E`. The parameter and return types are not compared; they are checked
when the function is called.

[types.match.enum]
An enum value matches an enum type if the enum names are equal. Its payload is not re-checked, since it
was checked when the value was built ([enum.ctor]).

[types.match.param]
A type parameter matches every value at run time; the static check of [types.generic.check-once] is
what makes a generic function's uses of it safe.
