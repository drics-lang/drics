# 3. Expressions

*The Drics Reference, v0.5 (paragraphs affected by static types revised, [expr.match.arm-stmt] for
v0.6, 3.15, typed holes, new in v0.8, and [expr.match.exhaustive] and [expr.match.exhaustive.partial]
revised for 0.8.1; [expr.precedence], [expr.unary.not] and the new [expr.not.after-compare] (`a == not b`,
P011) for 0.9.0, and the new [expr.match.option-result] (E101 for an Option matched as a Result, and the
other way) for 0.9.0; BigInt ([expr.binary.bigint]), the order of lists and heaps ([expr.compare.order],
[expr.compare.eq]) for 0.9.1; and the shadowing of built-in functions ([expr.var], [expr.call],
[expr.call.unknown]) for 0.9.2, checked against `target/release/drics` 0.9.3; the rest as in v0.2). Ground truth: `src/parser.rs`
(expressions), `src/interp.rs` (`eval`, `binary`, `call_value`, `make_closure`), `src/checker.rs`
(`expr`, `call`, `lambda`, `exhaustive`), and for holes `src/lexer.rs` (`Tok::Hole`) and
`src/types.rs` (`hole`, `report_holes`, `hole_diag`, `produces`, `fill_args`).*

## 3.1 Precedence and evaluation order

[expr.precedence]
From lowest to highest precedence:

| Level | Operators | Associativity |
|---|---|---|
| 1 | `or` | left |
| 2 | `and` | left |
| 3 | `not` (prefix) | right (nests: `not not x`) |
| 4 | `==` `!=` `<` `<=` `>` `>=` | none: cannot be chained ([expr.compare.chain]) |
| 5 | `+` `-` | left |
| 6 | `*` `/` `%` | left |
| 7 | `-` (prefix) | right |
| 8 | `.field`, `.method(...)`, `(args)`, `[index]`, `?` (postfix) | left |
| 9 | literals, names, calls, struct literals, lists, `( )`, `if`, `match`, blocks, function literals | |

[syntax.nesting]
Since 0.9.15 the syntax tree may be at most 1000 levels deep: each expression inside another, each
block, `else if`, type argument and sub-pattern is one level, and so is each operand of a chain of
binary operators or postfix operations (`1 + 1 + ...`, `x.f().g()...`), since such a chain is a tree
as deep as it is long. Deeper code is error P012 ("the code nests more than 1000 levels deep here"),
at the place where the limit is passed. Every command then stops normally: none overflows its stack
(0.9.14 aborted at about 3,000 nested parentheses).

So `not a == b` is `not (a == b)`, `a or b and c` is `a or (b and c)`, and `-x.abs()` is
`-(x.abs())`. The one exception to the table, since 0.9.0, is a `not` right after `==` or `!=`, which
covers only the next operand ([expr.not.after-compare]): `a == not b` is `a == (not b)`.

[expr.eval-order]
Operands are evaluated left to right: the left operand of a binary operator before the right,
function arguments in order, list elements in order, struct literal fields in the order written, a
method call's receiver before its arguments ([expr.method]), and a called expression before its
arguments ([expr.apply]). Since 0.8.1 that includes a mutating method, whose receiver's index
expressions come before its arguments ([expr.method.mutating]). The one exception is that an
assignment evaluates its right-hand side before its target ([stmt.assign.order]).

[expr.type-error]
Since v0.5, operand types are checked before the program runs ([types.static]): an operator applied
to types it does not accept is E101, or E105 when the type lacks a bound ([types.bounds]). The
interpreter keeps the v0.2 check as a second line of defense: at run time such an operator is R006,
whose message names the operator and both types.

```drics
fn f(n: Int, s: Str) -> Int {
    let x = n + s     // error: E101
    let z = [n] < [s] // error: E101
    n
}
```

## 3.2 Literals, names and lists

[expr.literal]
Integer, float, Bool and string literals evaluate to the value they denote ([lex.int], [lex.float],
[lex.bool], [lex.str]).

[expr.str.interp]
A string with interpolations evaluates each `${expr}` left to right and inserts the result. A `Str`
value is inserted as its text; any other value is inserted in its printed form ([builtins.show]),
so `"${[1, 2]}"` is `[1, 2]` and `"${1.0}"` is `1.0`. Any expression may be interpolated, including,
since 0.9.15, one that contains a string literal ([lex.str.interp.nested]); until 0.9.14 that was
L004.

```drics
fn main() uses Io {
    let n = 2
    print("1 + ${n} = ${1 + n}") // output: 1 + 2 = 3
    print("${[1, 2]} ${1.0}")    // output: [1, 2] 1.0
    print("${"nested"}")         // output: nested
}
```

[expr.var]
A name evaluates to a copy of the value of the innermost variable with that name in scope
([stmt.let.scope]). If there is no such variable, a name of a top-level function evaluates to that
function as a value ([fn.value]), and the name of a variant with no payload evaluates to that variant
([enum.unit]). Any other name is error E001, with a "did you mean" fix. A built-in function's name is
E001 with a fix to wrap it in a function literal: built-in functions are not values. Since 0.9.2, a
top-level function with the name of a built-in function shadows it ([fn.decl.unique]), so its name is
that function as a value: after `fn range(n: Int) -> List<Int>`, `let f = range` is the user's
function.

[expr.none]
`None` evaluates to the empty `Option` value. It needs no declaration.

[expr.list]
`[e1, e2, ...]` evaluates to a list of the element values. A trailing comma is allowed. `[]` is the
empty list. Elements are not required to have the same type.

## 3.3 Calls

[expr.call]
`name(args)` evaluates the arguments left to right, then calls, in this order of precedence: the
function value in a local variable `name` ([expr.call.value]); the variant `name` ([enum.ctor]); the
top-level function `name` ([functions.md](functions.md)); the built-in function `name`
([builtins.md](builtins.md)). A function and a variant cannot share a name (E011), so the order of
those two does not matter. Since 0.9.2, a top-level function comes before a built-in function of the
same name, in the checker, the interpreter, the sandbox's call graph and the journal alike: after
`fn print(s: Str) -> Str`, `print(s)` is the user's pure function, with the user's signature, arity
and effects, and needs no `uses Io` ([fn.decl.unique]). In a program of several modules, a module's
own function shadows the built-in in that module ([mod.builtins]). A trailing comma is allowed.

[expr.call.value]
Calling a local variable or another function value is checked statically: a value that is not a
function is E103 ("`Int` is not a function"), and a wrong number of arguments is E002 ([types.fn.call]).
The run-time checks remain: a value that is not a function is R006 ("`x` is Int, not a function"), and
a wrong number of arguments is R006 ([expr.lambda.call], [fn.value]). Its effects are checked as in
[effects.fn-value.call].

[expr.apply]
Any expression followed by `(` on the same line ([lex.newline]) is a call of the value it evaluates
to, as in `make_adder(1)(2)` or `(h.run)(x)`. The callee is evaluated first, then the arguments. A
value that is not a function is R006 ("Int is not a function"). Note that `h.run(x)` is a method call
([expr.method]), not a call of the field `run`.

[expr.call.unknown]
Calling a name that is not a local variable, a declared function, a variant or a built-in function
(and, in a program of several modules, not a qualified name `m.f`, [mod.qualified]) is error E014, with a "did you mean" fix (candidates include variants), or a hint to use struct-literal syntax if the name is a type, or method syntax if
it is a method.

[expr.call.arity]
Calling a top-level or built-in function with the wrong number of arguments is error E002, with a note
showing the signature.

## 3.4 Unary operators

[expr.unary.neg]
`-x` negates an Int, a Float or, since 0.9.1, a BigInt. Negating the minimum Int is R003; a BigInt
never overflows. Negating any other type is R006.

[expr.unary.not]
`not x` requires a Bool and gives its negation. Any other type is R006.

[expr.not.after-compare]
Since 0.9.0, a `not` right after `==` or `!=` negates only the operand that follows, up to the next
operator of precedence level 4 or lower ([expr.precedence]): `a == not b` is `a == (not b)`,
`a == not b and c` is `(a == (not b)) and c`, and `a != not not b` is `a != (not (not b))`. The operand
is an additive expression (level 5), so `a == not b + 1` is `a == (not (b + 1))`. `drics fmt` writes
the parentheses ([tool.fmt.keep]). A `not` right after `<`, `<=`, `>` or `>=` is parse error P011,
"`not` cannot follow `<` without parentheses", with the fix "put the `not` in parentheses:
`a < (not b)`" and the edit `parenthesize-not`, which adds them ([diag.edit.ids]). (In 0.8.1 both forms
were P001.)

```drics
fn same(xs: List<Int>) -> Bool
    ensures result == not xs.is_empty() // `result == (not xs.is_empty())`
{
    xs.len() > 0
}

fn before(a: Bool, b: Bool) -> Bool {
    a < not b // error: P011
}
```

## 3.5 Arithmetic

[expr.binary.arith]
`+`, `-`, `*`, `/` and `%` accept two Ints (giving an Int), two Floats (giving a Float) or, since 0.9.1,
two BigInts (giving a BigInt, [expr.binary.bigint]).

[expr.binary.bigint]
Since 0.9.1, BigInt `+`, `-`, `*`, `/` and `%` give the exact result, of any size; they never overflow.
`/` truncates toward zero and the sign of `%` follows the left operand, as for Int
([expr.binary.div-trunc]): `-big(7) / big(2)` is `-3`, and `big(-7) % big(2)` is `-1`. On values whose
result fits in an Int, every operator and comparison gives what Int gives. Both operands must be
BigInt: a BigInt with an Int is E101 ([types.bigint]).

[expr.binary.overflow]
Int `+`, `-`, `*`, `/` and `%` are checked. If the mathematical result does not fit in a 64-bit signed
integer, evaluation stops with runtime error R003 ("integer overflow: a op b does not fit in Int").
This includes `-9223372036854775807 - 1 - 1` and the minimum Int divided by `-1`.

```drics
fn fact(n: Int) -> Int {
    if n == 0 { 1 } else { n * fact(n - 1) } // runtime error: R003
}

fn main() uses Io {
    print(fact(30))
}
```

[expr.binary.div-zero]
Int, Float or BigInt `/` or `%` with a right operand equal to zero is runtime error R004. For Floats
this replaces the IEEE result (infinity or NaN). The Int form has a fix suggesting
`requires divisor != 0`, and the BigInt form "check the divisor first, or add
`requires divisor != big(0)`".

[expr.binary.div-trunc]
Int `/` truncates toward zero, and the sign of `%` follows the left operand: `-7 / 2` is `-3` and
`-7 % 3` is `-1`.

[expr.binary.float]
Float arithmetic other than division by zero follows IEEE 754 and is not checked: overflow gives
infinity, which prints as `inf`.

[expr.binary.concat]
`+` on two Strs concatenates them, and `+` on two Lists gives a new list of the left elements followed
by the right. No other operator applies to Str or List.

<!-- ref: covers=expr.binary.div-trunc,expr.binary.float -->
```drics
fn main() uses Io {
    print(-7 / 2) // output: -3
    print(-7 % 3) // output: -1
    let mut f = 10.0
    for i in range(0, 400) {
        f = f * 10.0
    }
    print(f)            // output: inf
    print("ab" + "cd")  // output: abcd
    print([1] + [2, 3]) // output: [1, 2, 3]
}
```

[expr.binary.mixed]
There are no implicit conversions. Arithmetic on mixed types, such as Int and Float or Str and Int,
is E101 before the program runs ([expr.type-error]), and R006 at run time. For Int with Float the
fix says to use `.to_float()`; for Str the fix says to use interpolation.

```drics
test "mixed" {
    expect 1 + 1.5 > 0.0 // error: E101
}
```

## 3.6 Comparison

[expr.compare.eq]
`==` and `!=` require both operands to have the same type name (the record or enum name for records
and enum values, `List`, `Map`, `Option` or `Result` for those families). Otherwise they are R006; `1 == 1.0` is R006. Values of the
same type name are compared structurally and deeply: lists element by element, records field by
field, maps entry by entry, enum values and `Ok`, `Err`, `Some`, `None` by variant and contents. Inside a structure, values of
different types are simply unequal (`[1] == ["a"]` is `false`, not an error). Since 0.9.1, two BigInts
are equal when they have the same value, and two heaps when they hold the same items, whatever order
they were pushed in ([types.heap]).

[expr.compare.fn]
Function types are not `Eq` ([types.bound.eq]), so `==` or `!=` on two function values, or on values
that hold them, such as `[double] == [double]` or `expect double == double`, is E105 before the program
runs. At run time, comparing two function values anywhere, including inside a structure and in
`expect`, is R006 ("functions cannot be compared"). Since 0.9.8, which applies the enum rule decided on
December 23, 2026 ([types.bound.eq.enum]), a checked program no longer reaches it; before, it did
through the earlier enum rule.

[expr.compare.order]
`<`, `<=`, `>` and `>=` accept two values of one `Ord` type ([types.bound.ord]): Ints, Floats, Strs,
Bools, BigInts (since 0.9.1, by value), and tuples and records of `Ord` types, compared as in
[types.ord.derived], and, since 0.9.1, lists of an `Ord` type, compared as in [types.ord.list]. Strs
compare lexicographically by Unicode scalar value, and `false` is before `true`. Any other type,
including Options, Heaps, enums and lists of a type that is not `Ord`, is E105 before running, and
R006 at run time. A comparison
involving a Float NaN is `false`.

[expr.compare.chain]
Comparisons cannot be chained: `a < b < c` and `a == b == c` are syntax error P006, with a fix to
split the comparison with `and`. Parenthesized `(a < b) < c` parses, and fails at run time with R006.

## 3.7 Logical operators

[expr.logic]
`and` and `or` require Bool operands and give a Bool. They short-circuit: `a and b` does not evaluate
`b` when `a` is `false`, and `a or b` does not evaluate `b` when `a` is `true`. A non-Bool operand that
is evaluated is E101 before the program runs, and R006 at run time; an operand that is skipped is
not checked.

```drics
fn starts_with_one(xs: List<Int>) -> Bool {
    xs.len() > 0 and xs[0] == 1 // xs[0] is not evaluated if xs is empty
}

test "and and or short-circuit" {
    expect not starts_with_one([])
    expect starts_with_one([1])
    expect true or 1 / 0 == 1
}
```

## 3.8 Indexing, fields and methods

[expr.index]
`list[i]` requires a List and an Int index, and gives a copy of element `i`, counting from 0. A
negative index or an index not less than the length is runtime error R005, with a fix suggesting
`.get(i)`, which returns an Option. A non-Int index is R006.

```drics
test "bounds" {
    let xs = [1]
    expect xs[3] == 0 // runtime error: R005
}
```

[expr.index.str]
`s[i]` on a Str with an Int index gives character `i`, counting Unicode scalar values from 0, as a
one-character Str: `"héllo"[1]` is `"é"`. A negative index or one not less than `s.len()` is R005
("index I is out of bounds for a string of length N"), with a fix. A non-Int index is R006 ("cannot
index into Str"). A Str cannot be assigned through an index: `s[0] = "x"` is R006 at run time, even on
a `let mut` variable.

[expr.index.map]
`m[k]` on a Map gives a copy of the value stored for key `k`. A key that is not in the map is runtime
error R013 ("key K is not in the map"), with a fix suggesting `.contains(key)` or `.get(key)`. A key of
the wrong type is R006 ([types.map.keys]).

[expr.index.non-list]
Indexing anything other than a List, a Str or a Map, such as an Int or a record, is E101 before the
program runs ("expected `List`, `Str` or `Map`, found `Int`"), and R006 at run time ("cannot index
into Int").

```drics
fn f(n: Int) -> Int {
    n[0] // error: E101
}
```

[expr.field]
`value.name` gives a copy of field `name` of a record value. Field names are not checked statically. A
record without that field, or a value that is not a record, is runtime error R011.

[expr.method]
`value.name(args)` calls the built-in method `name` ([builtins.method]). v0.2 has no user-defined
methods. The receiver is evaluated first, then the arguments, left to right.

[expr.method.unknown]
A method name that is not a built-in method is error E015, with a "did you mean" fix, or a hint to
use call syntax if a function with that name exists. A wrong number of arguments is E002.

```drics
fn f(s: Str) -> Int {
    let a = s.len(1) // error: E002
    s.lenght()       // error: E015
}
```

[expr.method.receiver]
A built-in method applied to a receiver type it does not support, such as `1.len()`, is error E104
before the program runs ("`Int` has no method `.len()`"), and R006 at run time.

```drics
fn f(n: Int) -> Int {
    n.len() // error: E104
}
```

[expr.method.mutating]
`push`, `pop`, `insert` and `remove` change their receiver. Their receiver must be a place rooted in a
`let mut` variable (a variable, field, list element or map entry): an immutable root, or a variable
captured by a function literal, is E004, and any other receiver, such as `[1].push(2)`, is E016. In a
contract they are E006 ([fn.contract.pure]). At run time the index expressions of the receiver are
evaluated first, left to right and once, then the arguments: `xs[i()].push(a())` calls `i()`, then
`a()`. (Since 0.8.1, errata E8, fixed; before, the arguments came first.)

## 3.9 The `?` operator

[expr.try]
`e?` evaluates `e`. If it is `Ok(v)` or `Some(v)`, the result is `v`. If it is `Err(x)`, the
enclosing function returns `Err(x)` at once; if it is `None`, the function returns `None`. Any other
value is R006.

```drics
fn parse_sum(a: Str, b: Str) -> Result<Int, Str> {
    Ok(a.parse_int()? + b.parse_int()?)
}

test "parse_sum" {
    expect parse_sum("1", "2") == Ok(3)
    expect parse_sum("1", "x").is_err()
}
```

[expr.try.context]
`?` is allowed only in the body of a function whose written return type is named `Result` or
`Option`, and in the body of a function literal whose return type is one of those or is not written.
Elsewhere, including in a function with any other return type or none, in a contract, and directly in
a test, it is error E007. In a function literal, the early return leaves the literal.

[expr.try.no-convert]
`?` never converts. Using `?` on an Option inside a function that returns Result (or the reverse)
is E101 before the program runs, with the note "`?` on an Option returns `None`, but this function
returns a Result" and the fix "turn the Option into a Result first: `.ok_or(error)?`" (or the same
with the kinds swapped and `.ok()?`). At run time, the return-type check would fail with R006
([fn.return.check]).

```drics
fn half(n: Int) -> Option<Int> {
    if n % 2 == 0 { Some(n / 2) } else { None }
}

fn quarter(n: Int) -> Result<Int, Str> {
    let h = half(n)? // error: E101
    Ok(h / 2)
}
```

[expr.try.ensures]
An early return through `?` is an ordinary return: the return value is type-checked and the
function's `ensures` clauses are evaluated on it.

```drics
fn parse(s: Str) -> Result<Int, Str>
    ensures result.is_ok() // runtime error: R002
{
    let n = s.parse_int()?
    Ok(n)
}

fn main() uses Io {
    print(parse("x"))
}
```

## 3.10 `if`

[expr.if]
`if c { ... } else { ... }` evaluates `c`, which must be a Bool (otherwise R006), then evaluates one
block and gives its value. `else if` chains are allowed. Without `else`, the value is the then-block's
value when `c` is true and Unit when it is false.

[expr.if.branches]
Since v0.5, when the value of an `if` with `else` is used, the two branches must have the same type
([types.static]); otherwise the second is E101. (In v0.2 they were not required to,
[types.dynamic].)

```drics
fn f(b: Bool) -> Int {
    let x = if b { 1 } else { "one" } // error: E101
    0
}
```

## 3.11 `match`

[expr.match]
`match e { pattern => body, ... }` evaluates `e` once, then tries the arms in order and evaluates the
body of the first arm whose pattern matches. The comma after an arm is optional; the line rule
[lex.newline] applies between arms. An arm body is one expression, or one of the statements in
[expr.match.arm-stmt]; use a block `{ ... }` for several statements. Variables bound by the pattern
are immutable and visible only in that arm.

[expr.match.arm-stmt]
An arm body may be one statement instead of an expression: a `return`, `break`, `continue`,
`expect`, `for` or `while` statement, an assignment, or, since v0.6, a compound assignment
(`+=`, `-=`, `*=`, `/=`, [stmt.assign.compound]), as in `Err(e) => return Err(e)`,
`0 => best = Some(x)` or `Ok(n) => total += n`. The statement follows its usual rules ([stmt.return],
[stmt.break], [stmt.continue], [stmt.expect], [stmt.for], [stmt.while], [stmt.assign]). Such an arm
has the value Unit when it finishes normally, so in a `match` whose value is used, its other arms
must be Unit too (otherwise E101). A `let` is not an arm body (P001): use a block.

```drics
fn tally(xs: List<Int>) -> (Int, Int) {
    let mut pos = 0
    let mut neg = 0
    for x in xs {
        match x > 0 { true => pos += 1, false => neg -= 1 }
    }
    (pos, neg)
}
```

[expr.match.pattern]
The patterns are: an integer literal, optionally negative (`-1`); `true`; `false`; a string literal
without interpolation (with interpolation: P007); `_`, which matches anything; a name that does not
start with an uppercase letter, which matches anything and binds it; `None`; `Ok(p)`, `Err(p)`,
`Some(p)` for a nested pattern `p`; and a variant pattern `V(p1, ...)` or `V` for any other name that
starts with an uppercase letter ([enum.pattern]). There are no float, list, record or range
patterns, and no guards; since 0.4, alternatives may be joined with `|` ([expr.match.or]).

[expr.match.or]
(Since 0.4, specified in 0.9.15.) `p1 | p2 | ...` matches a value that any of the alternatives
matches, tried from left to right. The alternatives cannot bind names: a name bound in an alternative
(at any depth, as in `Some(x) | None`) is error E029, "`x` is bound in one alternative of a `|`
pattern", reported for the first such name, with the fix "alternatives joined by `|` cannot bind
names: use `_`, or write a separate arm". Each alternative is checked against the type of the
value as a pattern of its own ([expr.match.pattern]).

[expr.match.pattern.semantics]
A literal pattern matches only a value of the same type that is equal to it: the pattern `1` does
not match `1.0`, and `true` does not match `1`. `Ok(p)`, `Err(p)` and `Some(p)` match the variant whose
contents match `p`. A pattern binding named `result` is E022 ([stmt.result-reserved]).

[expr.match.option-result]
Since 0.9.0, a `match` on a `Result` with an arm `Some(...)` or `None`, or on an `Option` with an arm
`Ok(...)` or `Err(...)`, is one E101 at the first such arm, instead of one per arm, and no E009. The
message names the real type: "this value is a `Result<Int, Str>`, not an `Option`, so it is never
`Some` or `None`", with the fix "match it with `Ok(x) =>` and `Err(e) =>`, or turn it into an Option
first with `.ok()`"; or "this value is an `Option<Int>`, not a `Result`, so it is never `Ok` or
`Err`", with the fix "match it with `Some(x) =>` and `None =>`, or turn it into a Result first with
`.ok_or(error)`". When the scrutinee is a method call or a call, a note says what returns it
("`.parse_int()` returns `Result<Int, Str>`"). The arms are still checked, with the patterns read as
the right kind. When the rewrite is certain, E101 carries an edit, `result-patterns` (`Some` becomes
`Ok` and `None` becomes `Err(_)`) or `option-patterns` (`Ok` becomes `Some` and `Err(_)` becomes
`None`): every arm is of the wrong kind, `_` or a name, there is at most one arm of each wrong
pattern, and an `Err` arm binds nothing, since `Err(e)` cannot become `None`. `if let` is not covered:
`if let Some(n) = s.parse_int()` gets the ordinary E101s. Where a whole Option is given for a Result
or the other way, as in a function returning `Result` whose body is `xs.first()`, the E101 fix is "this
is an `Option`, but a `Result` is needed: write `Ok(x)` for `Some(x)`, or convert it with
`.ok_or(error)`" (or the same with the kinds swapped and `.ok()`).

```drics
fn f(s: Str) -> Int {
    match s.parse_int() {
        Some(n) => n, // error: E101
        None => 0,    // `drics fix` makes these `Ok(n)` and `Err(_)`
    }
}
```

[expr.match.exhaustive]
The checker requires every `match` to have one of the following, or reports error E009 naming one
missing case, with a fix to add an arm for it. The rules look only at the patterns, never at the type
of the scrutinee:
1. An arm whose whole pattern is **irrefutable**: `_`, a name, or a tuple whose parts are all
   irrefutable, such as `(a, _)` or `((a, b), c)` (tuples came in 0.4). Then the match is exhaustive.
2. Otherwise, if any arm is a variant pattern of a declared variant: the rule of [enum.exhaustive].
   If every variant pattern names an unknown variant (E024), nothing more is reported.
3. Otherwise, if any arm is `Ok(...)` or `Err(...)`: there must be an `Ok(x)` and an `Err(x)` arm,
   where each `x` is irrefutable (rule 1). The first missing one is reported (`Ok(_)` before `Err(_)`).
4. Otherwise, if any arm is `Some(...)` or `None`: there must be a `Some(x)` arm (with `x` as above)
   and a `None` arm.
5. Otherwise, if any arm is `true` or `false`: both must be present.
6. Otherwise (only Int or Str literal patterns, or no arms): `_` is reported missing.

```drics
fn f(r: Result<Int, Str>) -> Int {
    match r { Ok(n) => n } // error: E009
}

fn g(n: Int) -> Int {
    match n { 1 => 1 } // error: E009
}
```

```drics
fn pair() -> Result<(Int, Str), Str> {
    Ok((1, "a"))
}

fn main() uses Io {
    match pair() {
        Ok((n, s)) => print("${n} ${s}"), // covers `Ok` since 0.8.1
        Err(e) => print(e),
    }
}
```

[expr.match.exhaustive.partial]
An arm with a refutable nested pattern, such as `Ok(0)`, `Some("a")` or `Ok((0, s))`, does not count
toward rules 2 to 4, and E009 names the whole variant (`Ok(_)` is missing). Nested patterns are not
otherwise analyzed: `Ok(Some(x))` covers nothing. A tuple of names and `_`, at any depth, is
irrefutable and does count: `Ok((n, s))`, `Some(((n, _), _))` and `Seg((x, _), _)` each cover their
variant (test `an_irrefutable_tuple_inside_a_variant_covers_it`). (Since 0.8.1; in 0.8.0 a tuple
sub-pattern covered nothing, so `Ok((n, s))` with `Err(e)` was E009 "`Ok(_)` is missing".)

[expr.match.exhaustive.family]
Only the first applicable rule is used. A match that mixes families, such as `Ok(n)` and `None`, is
judged by rule 3 alone; a match on an Int with arms `true` and `false` passes rule 5. Since v0.5 the
type checker sees such a match first: a pattern that cannot match the scrutinee's type is E101
([expr.match.option-result]), and no E009 is reported, so these rules decide only for programs that
are not type-checked.

```drics
fn f(r: Result<Int, Str>) -> Int {
    match r { Ok(n) => n, None => 0, Err(e) => 1 } // error: E101
}
```

[expr.match.nomatch]
If no arm matches at run time, which rules 2 to 5 allow when the scrutinee's type differs from the
patterns, evaluation stops with runtime error R007 ("no `match` arm matched v"). A type-checked
program cannot reach it. Tested by `unchecked_programs_fail_the_same_way_on_both_engines`
(tests/engines.rs).

## 3.12 Blocks

[expr.block]
`{ stmt ... }` is an expression. It opens a new scope ([stmt.let.scope]) and runs its statements in
order. Its value is the value of its last statement if that is an expression statement ([stmt.expr]),
and Unit otherwise, including when the last statement is a discarded expression ([stmt.discard]). An
empty block's value is Unit.

[expr.block.semicolon]
A `;` after the last expression discards its value: `{ 5; }` evaluates to Unit, and `{ 5 }` to `5`.

## 3.13 Struct literals

[expr.struct]
`Name { field: expr, ... }` builds a record value of the declared type `Name`. Fields are separated by
`,`; a trailing comma is allowed. It is parsed as a struct literal only when `Name` starts with an
uppercase letter and the parser is not in a no-struct context ([expr.struct.no-struct]).

```drics
type Point {
    x: Int
    y: Int
}

fn main() uses Io {
    let p = Point { x: 1, y: 2 }
    print(p.x + p.y) // output: 3
}
```

[expr.struct.fields]
The checker reports E005 for an unknown type name (with a "did you mean" fix, or a hint when the name
is a variant, [enum.no-struct]), for a field the type does not have (with a "did you mean" fix), and
for any missing field (Drics has no default values). A field given twice is E011. A function value
given for a field of function type must fit its effects (E025, [effects.fn-type.fit]).

[expr.struct.check]
At run time the fields are evaluated in the order written, each is checked against its declared type
(mismatch: R006), and the value stores them in declaration order.

```drics
type Point {
    x: Int
    y: Int
}

fn main() uses Io {
    print(Point { y: 2, x: 1 }) // output: Point { x: 1, y: 2 }
}
```

[expr.struct.no-struct]
Where a `{` must start a block, `Name {` is not a struct literal. These no-struct contexts are the
condition of `if` and `while`, the collection of `for`, the scrutinee of `match`, and `requires` and
`ensures` clauses. Inside parentheses, brackets, call arguments or a block within them, struct
literals are allowed again.

```drics
type Point {
    x: Int
    y: Int
}

fn at_origin(p: Point) -> Bool {
    if p == Point { x: 0, y: 0 } { true } else { false } // error: P001
}
```

```drics
type Point {
    x: Int
    y: Int
}

fn at_origin(p: Point) -> Bool {
    if p == (Point { x: 0, y: 0 }) { true } else { false }
}
```

## 3.14 Function literals

[expr.lambda]
`fn(p1: T1, p2) -> R uses E { body }` is a function literal. Parameter types, the return type and
`uses` are each optional. It evaluates to a function value ([fn.value]). Two parameters with the same
name is E011, and a parameter named `result` is E022. `fn name(` inside a block or expression is P008
([fn.decl.nested]).

```drics
fn main() uses Io {
    let double = fn(x: Int) -> Int { x * 2 }
    print(double(4))                      // output: 8
    print([1, 2, 3].map(fn(x) { x + 1 })) // output: [2, 3, 4]
}
```

[expr.lambda.capture]
When a function literal is evaluated, it captures a copy of the current value of every variable in
scope that its body names. Later changes to those variables are not seen by the function value, and
the body cannot change them: assigning to a captured variable, or calling a mutating method on it, is
E004 ("a function literal gets a copy of it, which cannot change").

```drics
fn main() uses Io {
    let mut base = 10
    let add = fn(x: Int) -> Int { x + base }
    base = 99
    print(add(1)) // output: 11
}
```

[expr.lambda.call]
Calling a function value made from a literal with the wrong number of arguments is R006. Otherwise each
argument is checked against its parameter's type, if written (R006, reported at the call), and the
body runs in a new scope holding the captured variables and the parameters. `return` in the body
leaves the literal. If a return type is written, the result is checked against it (R006, reported at
the literal). If no return type is written, the body's value is the result.

[expr.lambda.rules]
A function literal's body is checked as its own function: `return` with a value is allowed without a
return type, `?` follows [expr.try.context], and `break` and `continue` must be inside a loop that is
itself inside the literal (E019). Its effects follow [effects.lambda]. Since 0.9.17 (F-17) a written
return type holds its result as a named function's does: a function returned, as the last line or
by `return`, must not use effects the written function type does not allow (E025, "the return value
has type `Fn(Unit) -> Int`, which does not allow effect `Io`"), and one held in a returned list,
option, tuple or record may be pure where the type allows effects, never the other way (E033, "the
return type `T` of this function literal does not allow effect `E`, ..."). The literal's own type
is its written type, read again, so a result that later meets more effectful functions (another
branch of an `if`) has their effects, as the result of a call of a named function does.

## 3.15 Typed holes

Since v0.8, code that is not written yet can be left as a **hole**, and the checker says what fits
there (docs/research/PLAN-TO-RANK-1.md, section 5, "typed holes"). A hole is for asking, not for
running: a program with a hole never runs.

[expr.hole]
A hole is the token `?name` ([lex.hole]), or `_` where an expression is expected
([lex.ident.underscore]). It can stand wherever an expression can: as a value, an operand, an
argument, the receiver of a method, a callee (`?g(n)`), a statement on its own line, or inside a
contract. `_` stays the wildcard in patterns and a name after `let`; `_ = v` is P005, since a hole is
not a place. Every hole is error E031, so `drics check` fails ([tool.check]), and no other diagnostic
is reported for the hole itself: it takes whatever type the code around it needs. The formatter
prints holes as written ([tool.fmt.keep]).

[expr.hole.type]
The **expected type** of a hole is the type the checker expects at that place, after inference of the
whole declaration (function or test) that contains it: from a written type (`let n: Int = ?x`), a
parameter, a return type, an operator (`?x / 2` in a function that returns `Int`), a method or a later
use of a variable. The message is "hole `?x` needs a value of type `T`" when the type is known; "hole
`?x`: a value is missing here; nothing fixes its type yet" when nothing fixes it; and "hole `?x`:
code is missing here; its value is not used" when its value is thrown away, as for a statement that
is not the last of its block. A hole that is used as a function, as in `?g(n) + 1`, needs a function
type (`Fn(Int) -> Int`).

[expr.hole.effects]
The note "effects allowed here: E, F" lists the effects that code at the hole may use: those of the
innermost enclosing function literal, function or test, as declared with `uses` or, for a literal,
inferred ([effects.lambda]). In pure code and inside a contract the note is "effects allowed here:
none (this code is pure)" ([effects.contract]).

[expr.hole.scope]
The note "in scope, best fit first: `n: T`, ..." lists the names visible at the hole with their
types: `result` first inside an `ensures` clause, then the variables and parameters from the
innermost scope outward, each scope in alphabetical order, a shadowed name only once; then, when the
type is known and the value is used, every top-level function other than `main` and the enclosing
function whose result has the expected type, in the order declared. A binding named `_` (from `let _ =
x`) and the hidden item of a `for` over tuples ([stmt.for.tuple]) are left out, since neither can be
written as a value (since 0.8.1, errata E46, fixed: 0.8.0 offered `_`). The list is then ordered by fit,
keeping that order within each group: **exact** (the name's type is the expected type), **produces**
(it can give a value of that type: a record with a field of that type, a tuple with such an element,
an `Option`, `Result` or `List` of it, a `Map` with values of it, or a function, or function value,
that returns it), then **other**. The text form shows the first 8 and then "and N more"; the JSON
form has them all ([tool.hole.json]).

[expr.hole.suggest]
The **candidates** are expressions of exactly the expected type built from the names in scope, in
this order: each name of exactly that type; each field `v.f` of a record variable and each element
`v.0` of a tuple variable that has the type; then each call `g(a, b)` of a function value in scope or
a top-level function from [expr.hole.scope] whose result has the type, whose effects are all allowed
at the hole and include no effect variable, and whose every argument can be filled with a name in
scope of exactly the parameter's type (the first such name, in the order of [expr.hole.scope]).
Duplicates are dropped. The fix is "fill it with `c`" or "fill it with one of `a`, `b`, ..." for up
to 5 candidates; with none, "replace it with an expression of type `T`", "replace it with an
expression" or, for a value not used, "write the missing statement, or remove the hole". When there
is exactly one candidate, the diagnostic has the edit `fill-hole`, which replaces the hole with it;
`drics fix` applies it only with `--code E031` ([tool.fix]). Looking for candidates changes nothing
that the checker inferred.

<!-- ref: as=label.drc -->
```drics
type Order {
    id: Int
    total: Int
}

fn tax(o: Order) -> Int {
    o.total / 10
}

fn label(o: Order, extra: Int) -> Str uses Io {
    let n: Int = ?count // error: E031
    "${n} ${extra}"
}
```

```
error[E031]: hole `?count` needs a value of type `Int`
  --> label.drc:11:18
   |
11 |     let n: Int = ?count
   |                  ^
   = note: effects allowed here: Io
   = note: in scope, best fit first: `extra: Int`, `o: Order`, `tax: Fn(Order) -> Int`
   = note: a program with a hole does not run
   = fix: fill it with one of `extra`, `o.id`, `o.total`, `tax(o)`
```

[expr.hole.report]
Holes are reported when the checker has finished the declaration that contains them, one E031 per
hole in source order, at the hole, with its span covering the whole token. Every E031 has the notes of
[expr.hole.effects] and [expr.hole.scope], then the note "a program with a hole does not run".
Other errors of the same declaration are reported as usual.

[expr.hole.no-run]
A program with a hole has an error, so `drics run`, `drics test`, `drics replay` and
`drics capabilities` stop after the check and run nothing ([tool.run]), and `drics check --prove`
proves nothing ([tool.prove]).

[expr.hole.guard]
If the interpreter ever evaluated a hole, which a checked program cannot do, it would stop with
R018, "the hole `?x` has no value: fill it before running" (`_` for a bare `_`), and the fix "fill the
hole: `drics check` says what fits there". This is a second line of defense, like the run-time type
checks of [types.checked-points]. (Before the 0.8.1 fixes this was R006.)
