# 4. Statements

*The Drics Reference, v0.2, with [stmt.result-reserved] revised and [stmt.assign.compound] and
[stmt.dropped-result] added for v0.6, [stmt.assign.compound] revised for v0.7 (errata E43), and
[stmt.lost-update] added for v0.7 (`src/lost.rs`), and [stmt.for] revised and [stmt.for.tuple] added
for 0.8.1 (P010), [stmt.toplevel] revised for 0.9.0 (`import` and `pub`), and [stmt.dropped-result]
revised for 0.9.1 (the warning W007 became the error E032), checked against `target/release/drics`
0.9.3. Ground truth: `src/parser.rs` (`stmt`, `block`, `arm_body`,
`assign_or_expr`), `src/interp.rs` (`exec`, `lvalue`, `same_kind`), `src/checker.rs` (`block`, `stmt`,
`assign_target`, `result_dropped`, `result_rename`).*

## 4.1 General

[stmt.kinds]
The statements are `let`, assignment, `return`, `break`, `continue`, `while`, `for`, `expect`, the
expression statement and the discarded expression. Statements appear only inside blocks: function
bodies, test bodies, function literal bodies and block expressions. Some may also be a `match` arm
([expr.match.arm-stmt]).

```drics
fn main() uses Io {
    let mut n = 0
    while n < 3 {
        n += 1
    }
    for c in "ab" {
        if c == "b" { break } else { continue }
    }
    expect n == 3
    print(n) // output: 3
    let (a, (b, _)) = (1, (2, 3))
    print(a + b) // output: 3
}
```

[stmt.separator]
A statement may be followed by an optional `;`. A statement also ends where the next token cannot
continue it, including at a line break before `-`, `(` or `[` ([lex.newline]). A `;` after an
expression statement makes it a discarded expression ([stmt.discard]).

[stmt.toplevel]
Only `fn`, `type`, `enum` and `test` may appear at the top level, and, since 0.9.0, `import` lines
before them ([mod.import]) and `pub` before `fn`, `type` or `enum` ([mod.pub]). A top-level `let` is
error P002 (Drics has no global variables), with a fix. Any other top-level token is P001 ("expected
`fn`, `type`, `enum` or `test`, found `while`"). An `import` after a declaration is E604, and `pub` on
a `test` or on `main` is E614 ([modules.md](modules.md)).

## 4.2 `let`

[stmt.let]
`let name = expr` evaluates `expr` and binds an immutable variable. `let mut name = expr` binds a
mutable one. With the tuples of 0.3 and 0.4, `let` may also bind a tuple pattern, `let (a, b) = pair`, which must always
match (E030, [stmt.let.pattern]).

[stmt.let.pattern]
(Since 0.4, specified in 0.9.15.) `let P = expr`, where `P` is a parenthesized pattern, evaluates
`expr` and binds the names of `P`. `P` must be irrefutable: built only of names, `_` and tuples of
them, as in `let (a, (b, _)) = t`. Any other pattern (a literal, `Some(x)`, `Ok(x)`, a variant, `|`)
could fail to match, and is error E030, "a `let` pattern must always match", with the fix "use `if let`
or `match` for a pattern that may not match". Each name is an immutable variable; a tuple pattern
must have as many parts as the value ([types.tuple]). It is also the meaning of [stmt.for.tuple].

```drics
fn second(t: (Int, Int)) -> Int {
    let (0, b) = t // error: E030
    b
}
```

[stmt.let.annot]
`let name: Type = expr` checks the type name statically ([types.unknown], [types.args]), and, since
v0.5, checks the value against it statically too: a mismatch is E101 ([types.static]). The run-time
check of [types.match.list] stays as a second line of defense (R006). If the type is a function type,
a function value whose effects are known must fit it (E025, [effects.fn-type.fit]).

```drics
fn main() uses Io {
    let x: Int = "a" // error: E101
}
```

[stmt.let.scope]
A variable is visible from the statement after its `let` to the end of the enclosing block. The
initializer is evaluated before the name is bound, so `let x = x + 1` refers to an outer `x`. A `let`
may reuse a name already in scope, in the same block or an inner one; the new variable shadows the
old one, and may have a different type and mutability.

```drics
fn main() uses Io {
    let x = 1
    let x = x + 1
    {
        let x = "inner"
        print(x) // output: inner
    }
    print(x) // output: 2
    let mut x = [x]
    x.push(3)
    print(x) // output: [2, 3]
}
```

[stmt.result-reserved]
`result` cannot be declared: a `let`, a function or function literal parameter, a `for` variable or a
pattern binding named `result` is error E022, "`result` cannot be a variable name: it is reserved for
`ensures`, where it names the function's return value", at the name (for a `for` variable, at the
`for`), with the fix "choose another name, such as `res` or `out`". For a `let result`, the
diagnostic also carries the edit `rename-result` ([diag.edit]), which renames the `let` and every use of
it after it in the same block to `res`, or to `out` if `res` is used there. There is no edit when both
names are used there, when `result` is bound again in that code, or when a use is a field shorthand
`R { result }`, which would rename the field too.

## 4.3 Assignment

[stmt.assign]
`target = expr` replaces the value stored at `target`. The target must be a variable, a field
(`p.x`), a list element (`xs[i]`), or a chain of these (`ps[0].y`). Any other target, such as
`1 = 2`, is parse error P005.

[stmt.assign.mut]
The root variable of the target must be declared with `let mut`. Otherwise it is error E004, with a
fix to declare it with `let mut`. Function parameters, `for` variables and pattern bindings are
immutable. Inside a function literal, a variable captured from outside is E004 with a different
message and fix ([expr.lambda.capture]).

```drics
fn main() uses Io {
    let count = 0
    count = count + 1 // error: E004
}
```

[stmt.assign.unknown]
If the root variable does not exist, the error is E001 ([expr.var]).

[stmt.assign.root]
A target whose root is not a variable, such as `g().x = 2`, is error E016, with a fix to store the
value in a `let mut` variable first.

<!-- ref: covers=stmt.assign.unknown -->
```drics
type P {
    x: Int
}

fn g() -> P {
    P { x: 1 }
}

fn main() uses Io {
    count = 1 // error: E001
    g().x = 2 // error: E016
}
```

[stmt.assign.order]
At run time the right-hand side is evaluated first. Then the target's index expressions are evaluated
left to right as written: in `m[i][j] = v`, `v` is evaluated, then `i`, then `j`. An index out of
bounds is R005, a non-Int list index is R006, a missing field is R011, and indexing anything other
than a List or a Map is R006.

```drics
fn say(s: Str, n: Int) -> Int uses Io {
    print(s)
    n
}

fn main() uses Io {
    let mut m = [[0, 0], [0, 0]]
    m[say("i", 1)][say("j", 0)] = say("v", 7) // output: v
    // output: i
    // output: j
    print(m) // output: [[0, 0], [7, 0]]
}
```

[stmt.assign.type]
Since v0.5 the checker requires the new value to have the place's type (E101, [types.static]);
at run time, as a second line of defense, an assignment is R006 ("cannot assign T to a place that
holds U") if the new value is of a different kind from the old one: a different scalar type, a different record or enum type, or a different
family (List, Map, Option, Result, function). `Some` may replace `None` and `Err` may replace `Ok`.
The check is shallow: a list element of type `List<Int>` can be given a list of Strs. A place that
holds Unit accepts any value (see [errata](index.md#errata), E28).

```drics
fn main() uses Io {
    let mut n = 1
    n = "s" // error: E101
}
```

[stmt.assign.declared]
Assigning a whole variable that was declared with a type (`let mut x: T = ...`) checks the new value
deeply against `T` first; a mismatch is R006 ("`x` is declared as T, so it cannot hold ..."). Assigning
an element, field or map entry of such a variable does not check `T` (see
[errata](index.md#errata), E7).

```drics
fn main() uses Io {
    let mut xs: List<Int> = [1]
    xs = ["a"] // error: E101
}
```

[stmt.assign.map]
`m[k] = v` on a Map replaces the value for key `k`, or adds the entry if `k` is not in the map, keeping
the keys sorted. The key follows [types.map.keys]. If `k` is new, the kind check of
[stmt.assign.type] does not apply.

[stmt.assign.compound]
`target += expr`, `-=`, `*=` and `/=` mean `target = target + expr` (and `-`, `*`, `/`), with the same
targets and rules as [stmt.assign]: the root must be `let mut` (E004), and the operator follows
[expr.binary.arith]. There is no `%=`. Since v0.7, the index expressions of the target are
evaluated once, left to right, and the same index values are used both to read the old value and to
assign the new one, so in `xs[i()] += 1` the function `i` is called once (errata E43, fixed). A
compound assignment may be a `match` arm body ([expr.match.arm-stmt]): `Ok(n) => total += n,`.

```drics
fn main() uses Io {
    let mut total = 0
    total += 5
    let mut s = "a"
    s += "b"               // `+` joins strings
    print("${total} ${s}") // output: 5 ab
}
```

[stmt.assign.value-semantics]
Assignment changes only the place assigned. No other variable observes the change
([fn.value-semantics]).

```drics
fn main() uses Io {
    let a = [1, 2]
    let mut b = a
    b[0] = 9
    print(a) // output: [1, 2]
    print(b) // output: [9, 2]
}
```

## 4.4 `return`

[stmt.return]
`return expr` ends the enclosing function or function literal and makes `expr` its return value.
`return` with no expression returns Unit; there is no expression when `return` is directly followed by
`}`, `;`, `,` or a line break. The return value is then checked as in [fn.return.check].

```drics
fn f() {
    return
    5 // warning: W004
}
```

[stmt.return.no-type]
`return expr` in a top-level function with no return type is error E021, with a fix. A bare `return`
is allowed there. In a function literal, `return expr` is always allowed.

[stmt.return.test]
`return` in a test is error E017 ([test.return]).

```drics
test "no return" {
    return // error: E017
}
```

[stmt.return.contract]
`return` inside a contract is error E020, with a fix. (A `return` inside a function literal in a
contract leaves the literal and is allowed.)

## 4.5 `while`

[stmt.while]
`while c { body }` evaluates `c`; if it is `true` it runs the body and repeats, and if it is `false` it
stops. A non-Bool condition is R006. The statement's value is Unit. `break` and `continue` work as in
[stmt.break] and [stmt.continue].

[stmt.loop.none]
(Since 0.4, specified in 0.9.15.) Drics has one unconditional loop, `while true { ... }`. A statement
that starts with the name `loop` followed by `{` is error P009, "Drics has no `loop` statement", with
the fix "write `while true { ... }`, and leave it with `break` or `return`". `loop` is not a keyword:
it may name a variable or a function, and `loop(x)` or `loop + 1` is an ordinary expression.

[stmt.break]
`break` ends the innermost enclosing `for` or `while` loop at once. It takes no value.

[stmt.continue]
`continue` ends the current iteration of the innermost enclosing loop; a `while` loop then evaluates
its condition again, and a `for` loop goes on to the next item.

[stmt.break.outside]
`break` or `continue` that is not inside a `for` or `while` body is error E019, with a fix. A loop
outside a function literal does not count for a `break` inside it.

```drics
fn f() {
    break // error: E019
}

fn g() {
    for i in [1] {
        let h = fn() { break } // error: E019
    }
}
```

## 4.6 `for`

[stmt.for]
`for x in e { body }` evaluates `e` once, then runs the body once for each item, with `x` bound to the
item as a new immutable variable in its own scope. Since 0.8.1 the loop variable may also be a tuple
of names ([stmt.for.tuple]).

[stmt.for.tuple]
`for (a, b) in e { body }`, where the pattern is a tuple whose parts are names, `_` or such tuples
(at any depth, as in `for ((a, _), c) in e`), means `for item in e { let (a, b) = item; body }`,
with `item` a hidden name that code cannot write or see (a hole does not suggest it). Each name is
immutable (E004), `result` is E022 at the pattern, and a name used twice is bound twice, the later
one shadowing. The items must be tuples of that shape: `for (a, b) in [1, 2]`, a Map (whose items are
its keys) or a Str is E101 ("expected `Int`, found `(_, _)`"). Any other pattern, which could fail to
match an item, such as `(0, s)`, `Some(s)` or `(Some(s), t)`, is parse error **P010**, "a `for` loop
variable must be a name or a tuple of names and `_`: this pattern may not match every item", at the
pattern, with the fix "loop over the items and `match` each one: `for item in items { match item {
... } }`". `for _ in e` is allowed and binds nothing; `for (x) in e` is P007, "a tuple pattern needs at
least two parts". Tests: `for_takes_a_tuple_of_names`.

```drics
fn main() uses Io {
    let pairs = [(1, "a"), (2, "b")]
    for (n, s) in pairs {
        print("${n}${s}") // 1a, 2b
    }
    let mut total = 0
    for (n, _) in pairs {
        total += n
    }
    print(total) // 3
}
```

[stmt.for.list]
If `e` is a List, the items are its elements in order. The loop iterates over a copy: pushing to the
list inside the loop does not change the number of iterations.

[stmt.for.str]
If `e` is a Str, the items are its Unicode scalar values, each as a one-character Str.

```drics
fn main() uses Io {
    for c in "héy" {
        print(c) // output: h
        // output: é
        // output: y
    }
}
```

[stmt.for.map]
If `e` is a Map, the items are its keys, in sorted order. The loop iterates over a copy of the keys.

```drics
fn main() uses Io {
    let mut m = Map()
    m["b"] = 2
    m["a"] = 1
    for k in m {
        print(k) // output: a
        // output: b
    }
}
```

[stmt.for.other]
Any other value is E101 before the program runs ("expected `List`, `Str`, `Map` or `Set`, found
`Int`", with a note on what `for` loops over), and R006 at run time ("`for` can loop over a List, a
Str or a Map"). To loop over numbers, use `range` ([builtins.fn.range]).

```drics
fn main() uses Io {
    for x in 5 { // error: E101
        print(x)
    }
}
```

## 4.7 `expect`

[stmt.expect]
`expect e` evaluates `e`. If `e` is `true`, nothing happens; if it is `false`, evaluation stops with
R008 ("expect failed: *source text*"). If `e` is not a Bool, it is R006. `expect` may be used in any
function, not only in tests.

[stmt.expect.eq]
When `e` is written as `left == right` at its top level, both sides are evaluated, compared
structurally, and on failure R008 carries two notes, `left: ...` and `right: ...`, with each value's
printed form. In this form, values of different types are unequal (R008), not R006, and function values are
compared by identity ([expr.compare.fn]).

```drics
test "sum" {
    expect 1 + 1 == 3 // runtime error: R008
}
```

```
error[R008]: expect failed: 1 + 1 == 3
  = note: left:  2
  = note: right: 3
```

## 4.8 Expression statements

[stmt.expr]
Any expression can be a statement. Its value becomes the block's value if it is the last statement
([expr.block]), and is otherwise discarded.

[stmt.discard]
An expression statement followed by `;` is a discarded expression: it is evaluated and its value is
thrown away, even when it is the last statement of a block ([expr.block.semicolon]).

[stmt.unused]
A literal, name, unary or binary operation, field access, index, list literal or function literal
used as a statement that is not the last of its block, or followed by `;`, is warning W004 ("this
value is computed but never used"), with a fix. Calls, method calls, blocks, `if`, `match` and struct
literals are not reported.

```drics
fn f(a: Int) -> Int {
    let b = a
    -1 // warning: W004
    b
}
```

[stmt.dropped-result]
Since 0.9.1, a call whose result is thrown away, when the call does nothing else, is **error E032**,
so the program does not run (from v0.6 to 0.9.0 it was warning W007, which is now retired and never
reported, [diag.unused-codes]). It applies to an expression statement that is not the last of its block, is followed by `;`, or is the
last statement of a `for` or `while` body, when the statement is:
1. a call of a built-in method that does not change its receiver (not `push`, `pop`, `insert`,
   `remove`), such as `rows.reverse()`, `s.trim()`, `xs.len()` or, since 0.9.1, `h.peek()` and
   `s.split_once(",")`; for a method that takes a function, only if that function is pure, so
   `xs.map(fn(x) { print(x) })` is not reported. The message is
   "the result of `.m()` is thrown away: it returns a new value and changes nothing";
2. a call of a top-level function with no `uses` and a return type other than Unit, unless a local
   variable of that name holds the function called: "the result of `f` is thrown away: a function
   without `uses` only returns a value".

For `.reverse()`, `.sort()`, `.sort_by()`, `.filter()`, `.trim()`, `.upper()`, `.lower()`,
`.replace()` and `.slice()` on a variable `v`, the fix is "assign it: `v = v.m(...)`", and, when `v`
is a local `let` of the enclosing function or test (not a parameter or a captured variable), the
diagnostic carries the edit `assign-result`, which inserts `v = ` and, if needed, the `mut` of its `let`.
Otherwise the fix is "use the result, as in `let x = ...`, or remove the line", with no edit. The last
statement of a function body, an `if` branch or a `match` arm is not reported. Because E032 is an
error, `drics fix` counts it like any other ([tool.fix.helps]), and a file with one fails
`drics check`.

```drics
fn f() -> List<Int> {
    let rows = [3, 1]
    rows.reverse() // error: E032 (`drics fix` makes it `let mut rows` and `rows = rows.reverse()`)
    rows
}
```

[stmt.lost-update]
Since v0.7, a change to a copy that nothing reads afterwards is warning W008. Values are copies
([fn.value-semantics]), so after `let mut t = out[0]`, changing `t` does not change `out[0]`; code
written with reference semantics in mind expects it to. The rule, for each function, test and
function literal body: a **change** to a variable is an assignment to it, to one of its fields or
elements (`t.status = v`, `t[i] = v`, a compound assignment), or a mutating method call on it as a
statement (`t.push(x)`). A change is **lost** when no path from it reads the variable again before the
body returns or the variable goes out of scope; returning the variable, passing it, or capturing it
in a function literal reads it, and loops are followed to a fixed point, so a change that a later
iteration reads is not lost. W008 is reported only for a variable declared `let mut v = E`, where E
is a variable, a field or an element (`out[0]`, `r.items`, `xs`), not a fresh value (a change to a
fresh value that nothing reads is dead code, not a lost update). It is reported once per variable, at
its last lost change: "`t` is changed at line N but never used afterwards: Drics values are copies,
so this change is lost". When E is a variable, a field path or an element with a simple index, the fix
is "write it back: `out[0] = t`"; and when that is the only lost change of the variable, the root of E
is a `let mut` and no variable in E changes in between, the diagnostic carries the edit
`write-back`, which inserts the line `out[0] = t` after the change. Otherwise the fix is "use `t`
after changing it, or change the original directly".

```drics
type Ticket {
    id: Int
    status: Str
}

fn close_first(tickets: List<Ticket>) -> List<Ticket> {
    let mut out = tickets
    let mut t = out[0]
    t.status = "closed" // warning: W008 (`drics fix` adds `out[0] = t` on the next line)
    out
}
```
