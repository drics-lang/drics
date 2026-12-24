# 5. Functions and contracts

*The Drics Reference, v0.5 (paragraphs affected by static types revised), with [fn.contract.always]
revised and 5.9, checking contracts before running, new in v0.7 and v0.8, and [fn.decl.unique] revised
for 0.9.2 (a function may shadow a built-in function), checked against `target/release/drics` 0.9.3;
the rest as in v0.2. Ground
truth: `src/parser.rs` (`fn_decl`, `lambda`), `src/checker.rs` (`program`, `function`, `call`),
`src/interp.rs` (`call_user`, `call_value`, `run_main`, `probe`), and for 5.9 `src/props.rs`,
`src/prove.rs` and `src/prove/encode.rs`. RFC 0008 parts A and C give the design.*

## 5.1 Declarations

[fn.decl]
A function is declared at the top level:
`fn name(param: Type, ...) -> ReturnType uses Effect, ... requires P ensures Q { body }`.
The return type, `uses` clause and contracts are optional, and appear in that order; any number of
`requires` and `ensures` clauses may follow `uses`, interleaved in any order.

```drics
type Item {
    price: Int
    qty: Int
}

fn line_total(item: Item) -> Int
    requires item.price >= 0 and item.qty > 0
    ensures result >= 0
{
    item.price * item.qty
}

test "line_total" {
    expect line_total(Item { price: 3, qty: 2 }) == 6
}
```

[fn.decl.order]
Functions may be called before their declaration and may be recursive or mutually recursive.

```drics
fn is_even(n: Int) -> Bool {
    if n == 0 { true } else { is_odd(n - 1) }
}

fn is_odd(n: Int) -> Bool {
    if n == 0 { false } else { is_even(n - 1) }
}

test "mutual recursion, used before it is declared" {
    expect is_even(10)
    expect is_odd(7)
}
```

[fn.decl.unique]
Two functions with the same name, or a function with the name of an enum variant, is error E011.
Drics has no overloading. A function may not have the name of a constructor of a built-in type,
`Ok`, `Err`, `Some`, `Map` or `Heap` (E011, "`Ok` is a built-in function and cannot be redefined",
with the fix "choose another name"). Since 0.9.2, a function with the name of any other built-in
function, such as `print`, `range`, `min` or `big`, **shadows** it in the whole program (in a program
of several modules, in its module, [mod.builtins]): every call `name(...)` and every use of `name` as a
value is the user's function, with its own signature, arity and effects ([expr.call], [expr.var]), so
a pure `fn print(s: Str) -> Str` needs no `Io`, and a later version of Drics that adds a built-in of
that name does not change the program. (Until 0.9.1, such a function was E011.) Built-in types,
methods and keywords cannot be shadowed: `type Int { ... }` is E011, and a function named `len` does
not change `xs.len()`. A variant named like a built-in constructor or `None`, such as
`enum G { Ok }`, is E011 ([enum.decl.names]).

[fn.decl.reserved]
Since 0.9.15, a function whose name starts with `__` is error E034 ("`__x` is a reserved name: names
that start with `__` belong to the standard library's intrinsics", fix "rename the function, for
example to `x`"), in every module of the program: those names are the standard library's
intrinsics, and shadowing one changed what a `std.` function does (proofs/FINDINGS.md, F-16, N1).
Inside a `std.` module a call of a built-in intrinsic always means the built-in.

[fn.decl.no-generics]
Since v0.5 a function may have type parameters with bounds ([types.generic.params], [types.bounds]),
as well as effect variables ([effects.var]). There are still no methods on user types. Functions can be passed as values ([fn.value]) and written as literals
([expr.lambda]).

[fn.decl.nested]
A named function cannot be declared inside a block: `fn name(` where an expression is expected is
error P008, with a fix to move it to the top level or write `let name = fn(...) { ... }`.

```drics
fn main() uses Io {
    fn helper(x: Int) -> Int { // error: P008
        x
    }
}
```

## 5.2 Parameters

[fn.param]
Each parameter is `name: Type`. A parameter without a type is error P003, with a fix. A trailing
comma is allowed. Two parameters with the same name is E011, and a parameter named `result` is E022
([stmt.result-reserved]). For a parameter of function type, a function value passed for it must fit
the type's effects (E025, [effects.fn-type.fit]).

```drics
fn f(a, b: Int) -> Int { // error: P003
    b
}
```

```drics
fn f(a: Int, a: Int, result: Int) -> Int { // error: E011 // error: E022
    a
}
```

[fn.param.immutable]
Parameters are immutable variables ([stmt.assign.mut]). To change one, copy it: `let mut n = n`.

```drics
fn g(n: Int) -> Int {
    n = n + 1 // error: E004
    n
}

fn h(n: Int) -> Int {
    let mut n = n
    n += 1
    n
}
```

[fn.param.check]
Since v0.5 each argument is checked against its parameter's type before the program runs: a
mismatch is E101 at the argument ([types.static]). As a second line of defense, when a function is
called, each argument is checked against its parameter's type ([types.match.scalar] to
[types.match.record]), in order, before the `requires` clauses run; a mismatch is R006, reported at
the call site, naming the function, the parameter, the expected type and the actual value.

```drics
fn f(n: Int) -> Int {
    n
}

fn main() uses Io {
    print(f("a")) // error: E101
}
```

## 5.3 Return values

[fn.return.value]
A function's return value is the value of its body block ([expr.block]), or the value given to
`return` ([stmt.return]) or produced by `?` ([expr.try]).

[fn.return.check]
If the function has a return type, the return value is checked against it, since v0.5 before the
program runs: a mismatch is E101, and a body that produces no value for a function with a non-Unit
return type, such as `fn f() -> Int {}`, is E101 at the declaration ("expected `Int`, found `Unit`").
As a second line of defense the run-time check stays: after the body finishes, a mismatch is R006,
reported at the function's declaration.

```drics
fn g() -> Int {} // error: E101
```

[fn.return.none]
If the function has no return type, its return value is Unit, whatever its body produced:
`fn f() { 5 }` returns Unit, with no diagnostic (see [errata](index.md#errata), E4). `return` with a
value in such a function is E021 ([stmt.return.no-type]).

## 5.4 `main`

[fn.main]
`drics run` calls the function named `main`. If there is none, it is runtime error R000, with a fix.

[fn.main.params]
`main` cannot have parameters (error E013, with a fix).

```drics
fn main(args: List<Str>) uses Io { // error: E013
    print(1)
}
```

[fn.main.call]
`main` cannot be called by name from code (error E013). Calling it through a function value is not
caught (see [errata](index.md#errata), E33).

```drics
fn helper() uses Io {
    main() // error: E013
}

fn main() uses Io {
    print(1)
}
```

[fn.main.result]
`main` may have any return type and any `uses` clause. If `main` returns an `Err(e)`, `drics run`
prints `main returned Err(e)` to standard error and exits with failure. Any other return value is
ignored.

<!-- ref: as=boom.drc -->
```drics
fn main() -> Result<Unit, Str> {
    Err("boom")
}
```

```console
$ drics run boom.drc
main returned Err("boom")
```

## 5.5 Contracts

[fn.requires]
A `requires` clause is a precondition. Each one is evaluated, in order, after the argument types are
checked and before the body runs, with the parameters in scope. The first one that is `false` stops
evaluation with runtime error R001.

[fn.requires.blame]
R001 blames the caller. It is reported at the call site, with the note "the caller broke this
precondition", the clause's source text, and a note listing the argument values.

<!-- ref: as=avg.drc -->
```drics
fn avg(xs: List<Int>) -> Int
    requires xs.len() > 0
{
    xs.sum() / xs.len()
}

fn main() uses Io {
    print(avg([])) // runtime error: R001
}
```

```
error[R001]: contract broken: `avg` requires `xs.len() > 0`
 --> avg.drc:8:11
  |
8 |     print(avg([]))
  |           ^
  = note: the caller broke this precondition
  = note: called with xs = []
```

[fn.ensures]
An `ensures` clause is a postcondition. Each one is evaluated, in order, after the return value has
passed [fn.return.check], with the parameters (holding the argument values) and `result` in scope.
The first one that is `false` stops evaluation with runtime error R002.

[fn.ensures.blame]
R002 blames the function. It is reported at the clause, with the note "the function itself is wrong:
it returned v" and a note listing the argument values.

<!-- ref: as=bad_abs.drc -->
```drics
fn bad_abs(n: Int) -> Int
    ensures result >= 0 // runtime error: R002
{
    n
}

fn main() uses Io {
    print(bad_abs(-1))
}
```

```
error[R002]: contract broken: `bad_abs` ensures `result >= 0`
 --> bad_abs.drc:2:13
  |
2 |     ensures result >= 0
  |             ^
  = note: the function itself is wrong: it returned -1
  = note: called with n = -1
```

[fn.contract.text]
A message that quotes a contract, an R001 or R002 here, an R008 of `expect` ([stmt.expect]), and the
clauses that `--props` and `--prove` report ([tool.props.report], [tool.prove.output]), quotes its
source text **on one line**: every run of whitespace outside a string literal, line breaks included,
becomes one space, and a `//` comment is left out; string literals are kept exactly as written. So a
clause that `drics fmt` splits over several lines is quoted as if it were written on one, and
`requires a > 0` followed by a line `and b > 0` is quoted as `` `a > 0 and b > 0` ``. (This is one of
the 0.8.1 fixes, present in the build checked; before it, the line break and indentation were quoted
as written.)

[fn.ensures.result]
In an `ensures` clause, `result` names the function's return value. Using `result` anywhere else,
including in a `requires` clause, is error E008. No variable or parameter can be named `result`
([stmt.result-reserved]), so `result` in `ensures` always means the return value.

[fn.ensures.return-type]
An `ensures` clause on a function with no return type is error E018, with a fix.

```drics
fn f(n: Int)
    ensures n > 0 // error: E018
{
}
```

[fn.contract.bool]
A contract must be a Bool: since v0.5 any other type is E101 before the program runs, and a contract
that evaluates to a value other than a Bool at run time is R006.

```drics
fn g(n: Int) -> Int
    requires n // error: E101
{
    n
}
```

[fn.contract.pure]
Contracts must be pure: calling a built-in or user function that has an effect, or a function value
whose known effects ([effects.fn-value.call]) include one, is error E006, and so is calling a mutating
method (`push`, `pop`, `insert`, `remove`). `?` in a contract is E007 ([expr.try.context]) and `return`
is E020 ([stmt.return.contract]). At run time contracts run with no effects allowed
([effects.runtime]). See [effects.contract].

[fn.contract.errors]
A contract is ordinary code, and evaluating it may fail. Since 0.9.8 (docs/CORE_CALCULUS.md, Theorem
4(a), decision 4A, proofs/FINDINGS.md F-06), a failure while a contract is evaluated (for example
R003, R004, R005, R006 or R009, or a broken contract of a function it calls) is reported as a failure
of that contract: R001 for `requires`, R002 for `ensures`, with the message "contract failed: `f`
requires `P`, but the contract itself stopped with an error", the error's first line as a note
("inside the contract: error[R004]: division by zero"), then the result (for `ensures`) and the
arguments, and the fix "a contract must give `true` or `false` for every argument: guard the part
that can fail, as in `d != 0 and n / d > 1`". The contracts checked for one call may take 1000000
steps in all (a step is a call of a function of the program or a loop iteration); a contract that
takes more is stopped, with the message "contract failed: `f` requires `P`, but the contract itself
did not finish within 1000000 steps". The `--props` budget R501 is not a contract failure. Before
0.9.8 the inner error was reported instead of R001 or R002, and only R009 stopped a loop. The tree-walker, the VM
and native code report all of these byte for byte alike.

```drics
fn ratio(n: Int, d: Int) -> Int
    requires n / d > 1
{
    n / d
}

fn main() uses Io {
    print(ratio(4, 0)) // runtime error: R001
}
```

[fn.contract.always]
Every contract is checked on every call, including calls through a function value. There are no
build profiles yet. Since v0.7 and v0.8, `drics test --props` and `drics check --prove` can find
broken contracts before the program runs ([fn.contract.props], [fn.contract.prove]), but neither
removes or weakens a run-time check ([fn.contract.prove.runtime-kept]).

## 5.6 Calls and recursion

[fn.call.order]
A call evaluates its arguments left to right, then checks argument types ([fn.param.check]), then
evaluates `requires`, then checks that the call's effects are allowed where it is made (R012,
[effects.runtime]) and the recursion limit ([fn.recursion.limit]), then runs the body, then checks the
return type, then evaluates `ensures`.

```drics
fn say(s: Str, n: Int) -> Int uses Io {
    print(s)
    n
}

fn check(a: Int, b: Int) -> Int uses Io
    requires b != 0
    ensures result > 100 // runtime error: R002
{
    print("body")
    a / b
}

fn main() uses Io {
    print(check(say("a", 1), say("b", 1))) // output: a
    // output: b
    // output: body
}
```

[fn.recursion.limit]
At most 10,000 calls to user functions and function values may be active at once, counting `main`. The call that would
exceed this is runtime error R009, reported at the call site, with a fix about the base case. In
`drics run`, a function called from `main` can therefore recurse 9,999 levels deep; in a test, which is
not a function call, 10,000.

```drics
fn down(n: Int) -> Int {
    if n == 0 { 0 } else { 1 + down(n - 1) } // runtime error: R009
}

fn main() uses Io {
    print(down(50000))
}
```

## 5.7 Functions as values

[fn.value]
The name of a top-level function, used without calling it, is a function value ([expr.var]). Calling
that value calls the function as usual, with its type checks and contracts. A wrong number of
arguments is R006 at run time ("`f` takes N argument(s), but M were given"). A function value prints
as `<fn name>`, and a value made from a function literal as `<fn>`.

```drics
fn double(x: Int) -> Int {
    x * 2
}

fn main() uses Io {
    print([1, 2].map(double)) // output: [2, 4]
    print(double)             // output: <fn double>
}
```

[fn.value.return]
A function's return type may be a function type, and it may return a function literal, which keeps
the values it captured after the function returns.

```drics
fn make_adder(n: Int) -> Fn(Int) -> Int {
    fn(x: Int) -> Int { x + n }
}

fn main() uses Io {
    print(make_adder(2)(3)) // output: 5
}
```

## 5.8 Value semantics

[fn.value-semantics]
All values are copied, never shared. Reading a variable, passing an argument, returning a value,
storing into a list, field or map, binding in `for` or `match`, and capturing in a function literal
([expr.lambda.capture]) all copy. Changing one copy never
changes another.

```drics
fn main() uses Io {
    let mut a = [1, 2]
    let b = a
    a.push(3)
    print(a) // output: [1, 2, 3]
    print(b) // output: [1, 2]
}
```

[fn.value-semantics.callee]
A function cannot change its caller's variables: arguments are copies, and parameters are immutable.

```drics
fn grow(xs: List<Int>) -> List<Int> {
    let mut ys = xs
    ys.push(0)
    ys
}

fn main() uses Io {
    let xs = [1]
    let ys = grow(xs)
    print(xs) // output: [1]
    print(ys) // output: [1, 0]
}
```

## 5.9 Checking contracts before running

A contract is checked when the function is called, so a wrong `requires` or `ensures` is found only
if some run calls the function with the wrong values. Two tools look for those values before any
run. `--props` (v0.7, RFC 0008 part A) tests: it runs the function on many generated inputs.
`--prove` (v0.8, RFC 0008 part C, tier 1) proves: it asks an SMT solver whether any input can break
the contract. Their command lines are in [tooling.md 12.9](tooling.md#129-drics-test---props) and
[12.10](tooling.md#1210-drics-check---prove).

<!-- ref: as=clamp.drc -->
```drics
fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if n < lo { lo } else { n } // forgets `hi`: both tools report it
}
```

### Property tests: `--props`

[fn.contract.props]
`drics test FILE --props` tests every top-level function other than `main` that has at least one
`requires` or `ensures`, in the order written (or only the one named by `--only`). For each, it draws
argument tuples from the parameters' types ([fn.contract.props.gen]), runs the `requires` clauses on
them, and keeps a tuple only if every clause is `true`; a tuple for which a clause is `false` or fails
to evaluate is discarded. It calls the function on each kept tuple, as a normal call with every
run-time check, until 200 tuples (`--cases`) have been kept or `25 × cases` (at least 1,000) have been
tried. A call **fails** if it stops with any run-time error: R002 (its own `ensures`, or a callee's),
R001 (the `requires` of a function it calls), R003, R004, R005, R013 and the others, or R501. The
first failure is shrunk ([fn.contract.props.shrink]) and reported with its own code
([tool.props.report]); the function then counts as failed and the next one is tested.

[fn.contract.props.gen]
Values are generated from the type, with a size that grows from 1 to 10 over the cases. The first
tuple tried is the simplest value of each type: 0 (or the lowest value a hint allows), `""` (or `"a"`
repeated to a minimum length), `false`, `[]`, an empty Map, `None`, `Ok` of the simplest value, and
the first variant of an enum. After that: an **Int** is one of the edge values `0, 1, -1, 2, -2, 10,
-10, 100, -100, 1000, 1000000, -1000000` (3 times in 10), a small number that grows with the size,
at most 4,096 from 0 (5 in 10), or any value within 1,000,000 of 0 (2 in 10). So, since 0.8.1, an
Int stays within 1,000,000 of 0 unless a hint ([fn.contract.props.hints]) needs one farther away, and
an overflow is reported only when ordinary inputs cause it. With **`--props=extreme`**, a third of
the edge values drawn are the smallest and largest Int and their neighbours, and the 2 in 10 are any
64-bit value; this is what 0.8.0 always did, so `n + 1` with `ensures result > n` passes `--props`
and fails `--props=extreme` with R003 at the largest Int (test `ints_are_ordinary_unless_props_extreme`).
A **Float** is an edge value (`0.0`,
`-0.0`, `1.0`, `-1.0`, `0.5`, `-2.5`, `1e9`, `-1e9`, `1e-9`) or a random one; a **Str** is an edge
value (`""`, `" "`, `"a"`, `"0"`, `"abc"`, `"a b"`, `"é"`, `"日本"`, `"-1"`, `"42"`, and since 0.9.9
`"\""`, `"\\"`, `"\n"`, `"\r\n"`, `"\t"`, `"\${x}"`, `"a\"b\\c"`, `"😀"`) a quarter
of the time, otherwise random characters including letters, digits, spaces and non-ASCII letters,
and since 0.9.9, one character in six from the characters that break printers and parsers: `"`, `\`,
line ends (`\n`, `\r`, U+0085, U+2028), tab, other control characters (U+0000, U+0001, U+001B,
U+007F), `$`, `{`, `}`, `'`, `/`, spaces and marks outside ASCII (U+00A0, U+200B, U+FEFF, U+FFFD),
and letters outside ASCII and outside the Basic Multilingual Plane (`ß`, `Ω`, `😀`, `𝄞`, U+10FFFF); a
**List**, **Map** (with sorted, distinct keys), **Option**, **Result**, tuple, record or enum is built
from generated parts, with at most 32 elements and at most four levels of nesting (a recursive enum
takes a variant without a payload when it reaches the limit). A **type parameter** is `Int` for the
first half of the cases and `Str` for the second. Each function's values come from the seed and the
function's name, so a run is the same every time and `--only` reproduces it ([tool.props.options]).

[fn.contract.props.hints]
Simple `requires` clauses guide the generator, so that fewer tuples are discarded: a comparison of a
parameter with an Int constant (`n >= 0`, `n < 10`, `0 < n`, `n == 3`) bounds that parameter, and a
quarter of the time its value is taken at or next to the bound; `xs.len() > c`, `xs.len() >= c`,
`xs.len() != 0` and `not xs.is_empty()` give a list or string a minimum length; and `a <= b` or `a < b`
between two Int parameters puts the two values in order. Clauses joined by `and` are read one by
one. Other clauses are only filtered on. The hints change which tuples are tried, never which are
kept: every kept tuple satisfies every `requires`.

<!-- ref: as=far.drc -->
```drics
fn far(n: Int) -> Int
    requires n > 2000000
    ensures result > 0
{
    n - 2000000
}
```

<!-- ref: as=far2.drc -->
```drics
fn far(n: Int) -> Int
    requires n * 1 > 2000000
    ensures result > 0
{
    n - 2000000
}
```

`n > 2000000` is a hint, so `--props` draws values above the bound; `n * 1 > 2000000` is not, and no
generated Int is that far from 0:

```console
$ drics test far.drc --props
props (seed 1): 1 passed, 0 failed, 0 skipped
$ drics test far2.drc --props
props far ... skipped (W501)
warning[W501]: no generated input satisfies the `requires` of `far`
...
props (seed 1): 0 passed, 0 failed, 1 skipped
```

[fn.contract.props.shrink]
A failure is **shrunk** before it is reported: for each argument in turn, simpler values are tried
in its place (for an Int, 0, then `-n`, then values ever closer to `n`; for a Str, `""`, halves, the
string without one character, one character replaced by `a`; for a list, shorter lists and simpler
elements; and the like for the other types), and a simpler tuple is kept when the call still fails
**with the same code**, after `requires` still holds. This repeats until no simpler value fails, or
after 2,000 tries (12 for R501, which is slow to confirm). The report shows the shrunk arguments and
the ones first found ([tool.props.report]).

[fn.contract.props.fuel]
Each call has a budget of 200,000 steps, where a step is a call of a user function or a loop
iteration. A call that runs out stops with R501, "`f` did not finish within 200000 steps (calls and
loop iterations) for these arguments", at the function, with the note "it may loop forever for these
arguments, or need a tighter `requires`". R501 exists only under `--props`; a normal run has no step
limit ([effects.sandbox.limits]).

[fn.contract.props.skip]
A function is not tested, and is reported as skipped with a warning, when: a parameter's type, or a
type inside it, is a function type, which has no generator (W500, "`f` was not property-tested:
parameter `p` has type `T`, which has no generator", at the parameter); the function has a `uses`
clause (W502, "`f` was not property-tested: it uses `Io`, which `--props` does not fake yet", with the
fix "move the logic into a function without `uses`, or test the effectful part with
`drics test --fakes <trace.json>`"); or no generated tuple satisfies its `requires` (W501, "no
generated input satisfies the `requires` of `f`", with the number of inputs tried and the fix "check
the precondition; it may be impossible"). W500 is checked first, then W502. A skip does not make
`drics test` fail.

[fn.contract.props.meaning]
A passed function is evidence, not proof: no input among those tried broke a contract or a run-time
check. `--props` adds no rule to the language: everything it reports would be reported by an ordinary
call with the same arguments. For `clamp` above, `--props` reports the shrunk call `clamp(1, 0, 0)`,
and an ordinary call with those arguments stops with the same R002:

```console
$ drics test clamp.drc --props
props clamp ... FAILED
error[R002]: contract broken: `clamp` ensures `result >= lo and result <= hi`
...
  = note: arguments: n = 1, lo = 0, hi = 0; result = 1
...
props (seed 1): 0 passed, 1 failed, 0 skipped
```

```drics
fn clamp(n: Int, lo: Int, hi: Int) -> Int
    requires lo <= hi
    ensures result >= lo and result <= hi // runtime error: R002
{
    if n < lo { lo } else { n }
}

test "the call that --props found" {
    expect clamp(1, 0, 0) == 0
}
```

### Proofs: `--prove`

[fn.contract.prove]
`drics check FILE --prove` turns each contract into **obligations** ([fn.contract.prove.obligations]),
translates each function body into the language of the SMT solver z3 ([fn.contract.prove.fragment]),
and asks whether an obligation can be broken. Each obligation gets one result
([fn.contract.prove.results]): **proved**, **counterexample**, **unknown** or **unsupported**.

[fn.contract.prove.obligations]
For each function, in the order written (or only the one named by `--only`), that has a `requires`
clause, an `ensures` clause, or a call of a function that has a `requires` clause, or, with
`--prove=safety`, for every function, the obligations are:

1. the satisfiability of its `requires` clauses, when it has any: if the solver shows that no input
   satisfies them all, that is E512, "the `requires` clauses of `f` can never all hold", at the first
   clause, and the function's `ensures` clauses are then `unknown` ("its `requires` can never hold
   (E512)");
2. at each call of a function `g` that has `requires`, each clause of `g` with `g`'s parameters bound
   to the arguments, given the function's `requires`, the path to the call (the `if` and `match`
   branches taken) and everything known before it: a counterexample is E511, "this call can break the
   precondition `P` of `g`", at the call;
3. each `ensures` clause, given the `requires`, the body and the earlier `ensures` clauses: a
   counterexample is E510, "`f` does not always ensure `Q`", at the clause;
4. with `--prove=safety`, the divisor of each `/` and `%` in the body, which must not be 0, given the
   path to it: a counterexample is E513, "this may fail at run time: division by zero", at the
   division.

Since 0.8.1, a function with only `requires` is looked at for E512, and `--prove=safety` looks at the
divisions of every function (errata E44, fixed; test `errata_e44_e45_and_the_real_reason_for_an_unknown`).
In 0.8.0, a function with neither an `ensures` clause nor a call of a function with `requires` got no
obligations at all, so `fn ratio(a: Int, b: Int) -> Int { a % b }` gave no E513 under
`--prove=safety`.

[fn.contract.prove.fragment]
The translation covers this fragment:

- **Types**: `Int`, `Bool`, `Str`, `Unit`, `Option<T>`, `Result<T, E>`, `List<T>`, and the program's
  records and enums that are not generic and whose fields have these types.
- **Expressions**: literals (an interpolated string is a Str about which nothing is known), variables,
  `+ - * / %` on Int, `+` on Str and List, comparisons, `and`, `or`, `not`, unary `-`, `if`/`else`,
  `if let`, `match` (on literals, names, `_`, variants, `Some`, `None`, `Ok`, `Err`, and `|` that
  binds nothing), blocks, struct literals, fields, list literals, `xs[i]`, `?`, and calls of
  `Some`, `Ok`, `Err`, `min`, `max`, of the built-ins with an effect ([fn.contract.prove.effects]),
  and of the program's non-generic functions, with or without `uses`.
- **Methods**: `len`, `is_empty`, `contains`, `first`, `last`, `get` on lists; `len`, `is_empty`,
  `contains`, `starts_with`, `ends_with` on strings; `abs` on Int; `is_some`, `is_none`, `unwrap_or`
  on Option; `is_ok`, `is_err` on Result. These are modelled exactly. A few others (such as `trim`,
  `upper`, `split`, `parse_int`, `slice`, `sum`, `join`, `to_str`) and the function `range` are
  **opaque**: their result is a value of the right type about which nothing else is known.
- **Statements**: `let` (not with a pattern), assignment to a variable or to a field of a record
  variable, `return`, and expression statements.

What is outside it does not stop the translation; it makes only what **depends** on it
unsupported, with the reason and its place ("a `for` loop (no loop is proved yet, and the bounded
search of RFC 0008 is not built) at 33:5"):

- A **statement** outside the fragment (a `for` or `while` loop, `expect`, `let` with a pattern,
  `break`, `continue`, or one that uses something below) is skipped: every variable it assigns has,
  after it, a value about which nothing is known; a variable it declares is **lost**; the `requires`
  of the calls inside it are unsupported obligations; and if it can `return`, the function's result is
  lost. A `for` loop's list is still evaluated before the loop.
- A **parameter** of a type outside the fragment (`Float`, `Map`, a tuple, a function type, a generic
  record or enum) is lost too, and so is a function that is generic, or calling one.
- An **expression** that uses a lost value or something else outside the fragment (a Float, a tuple,
  a function literal, a call of a function value, `?` or `return` in a contract) makes the statement
  that contains it fall under the first rule, or, in a contract, makes that clause unsupported.

An obligation is unsupported when its goal uses a lost value, or when the solver finds a
counterexample whose replay fails and the goal depends on a value from a skipped statement. Anything
else is still proved: in a function with a loop, the clauses that do not depend on what the loop
changes are proved as usual.

[fn.contract.prove.effects]
Since 0.8.1, a function with `uses` is translated like any other. `print` and `eprint` are evaluated
for their argument and give `()`; `read_file`, `write_file`, `env_var` and `now_ms` give a value of
their result type about which nothing is known, as if any file, variable or clock could answer. A
call of a user function with `uses` is translated by its contract, as for a pure one
([fn.contract.prove.model]). The replay of a counterexample performs no effect
([fn.contract.prove.replay]). (In 0.8.0, a function with `uses`, or a call of one, was unsupported.)

[fn.contract.prove.model]
Inside the fragment, the translation follows the interpreter. Int is translated as mathematical
integers, with each parameter (and each Int inside a parameter) between the smallest and largest
Int; `/` rounds toward zero and `%` has the sign of the dividend ([expr.binary.div-trunc]). Each `if`
and `match` splits the path. What every normally finishing run satisfies is assumed as a **fact**,
guarded by the path where it holds: a divisor is not 0 (or the run would stop with R004), an index
is within bounds (R005), a callee's `requires` held (R001), and the callee's `ensures` held of its
result (R002). A call is translated **by its contract only**: the callee's body is not looked at,
and its result is any value of its return type that satisfies its `ensures`. A callee without
`ensures` gives a result about which nothing is known. Recursion needs no special rule.

[fn.contract.prove.results]
**Proved** (`unsat`): no input breaks the obligation. A goal that is `true` as written, such as
`ensures true`, or a callee's `requires true`, is proved without asking the solver (since 0.8.1,
errata E45, fixed; in 0.8.0 it was `unknown`, with a replay that "did not break this clause"). **Counterexample**: the solver found inputs
that break it, and the interpreter confirmed them ([fn.contract.prove.replay]); this is E510, E511 or
E513, an error, and `drics check --prove` exits with 1. **Unknown**: the solver timed out, gave up,
failed, was not found (W512), the file's 30-second budget ran out, or its counterexample did not
replay. **Unsupported**: outside the fragment. With `--prove=verbose`, each unknown or unsupported
obligation is also warning W510, "`P` was not proved (unknown) / (outside what --prove handles), so
it is checked at run time", with the reason as a note.

[fn.contract.prove.replay]
**Every counterexample is replayed.** Before E510, E511 or E513 is reported, the function is called
in the interpreter with the solver's arguments, with every run-time check and a budget of 200,000
steps. A function with `uses` is run against an **empty trace**, as `drics replay` would run it
([effects.journal]): its `print` and `eprint` output is thrown away, and any other effect finds no
recorded answer and stops the replay before it happens, so `--prove` never reads or writes a file,
the environment or the clock. The counterexample is reported only if the call stops with the same failure at the same
place: R002 at the `ensures` clause for E510, R001 naming the same clause at the same call for E511,
and R004 at the same division for E513. Otherwise the obligation is unknown, with the reason "the
solver suggested `f(...)`, but running it did not break this clause (WHAT), so it is not reported (a
callee without `ensures`, or something --prove does not model)", where WHAT is that the arguments do
not satisfy `requires` or that it returned a value and broke nothing; or, since 0.8.1, "the solver
suggested `f(...)`, but running it stopped with CODE first (MESSAGE), so it is not reported", such as
R003 for an overflow, which the integer model does not see; or "not replayed: the function has effects (running `f(...)` reached an effect
other than printing, and --prove performs none)"; or "not replayed: --prove cannot make a value for
the parameter `p`" when a parameter is lost. So a reported counterexample is a real input that
breaks the contract.

[fn.contract.prove.shrink]
Since 0.8.1, a counterexample is made small before it is reported. The solver is asked again with
every Int argument between -10 and 10 and every Str and List argument at most 10 long, then with
1,000, then with 2^31, and the first answer that replays is kept (else the first answer). Then each
argument is shrunk as in [fn.contract.props.shrink], keeping a simpler value only if the replay still
breaks the same clause in the same place, for at most 200 replays; the path is then asked again for
the shrunk arguments. So `double(n)` with `ensures result >= n` is reported as `double(-1)`, not with
the smallest Int. (In 0.8.0 the solver's first answer was reported as it was.)

[fn.contract.prove.report]
The diagnostic has the notes "found by --prove (z3), and confirmed by running `f(...)`", "arguments:
p = v, ...; result = v" (the result only when the function returned one), "path: ..." (the branches
the counterexample takes, such as "5:8 `n < lo` is false" or "7:9 arm `Some(x)`") and, for E511 and
E513, "in `f`; replay with `drics check FILE --prove --only f`", which for E510 is the fix.

[fn.contract.prove.soundness]
What "proved" means. An `ensures` clause that is proved holds for **every call that returns
normally** with arguments that satisfy the `requires`: this is partial correctness. It says nothing
about a call that stops with a run-time error or never returns. The argument, given that z3 answers
correctly and the translation matches the interpreter: (1) a call that returns normally had no
overflow (R003 would have stopped it), so each Int operation computed the same value as in the
integers, and the solver's model of the computation is exact; (2) it divided by no zero and indexed
within bounds, so the facts of [fn.contract.prove.model] hold on it; (3) each callee that returned
had its `requires` and `ensures` checked at run time, so assuming the callee's `ensures` is true of
every such call, whatever the callee's body does, including when it is the function itself; (4) an
opaque method, a callee without `ensures`, an effect's result and a variable after a skipped statement
([fn.contract.prove.fragment]) are values that the solver may choose freely, which can only add runs,
never remove one, so a proof over the larger set covers the real runs; and a fact that the
translation could not see, such as one inside a loop, is simply not assumed. The same
argument holds for a callee's `requires` at a call (E511) and for a divisor (E513), on every run that
reaches it normally. A counterexample, in the other direction, is never a guess: it has been run
([fn.contract.prove.replay]).

[fn.contract.prove.runtime-kept]
**No result removes a run-time check.** A proved clause is still checked on every call, and the
proofs depend on it: step (3) of [fn.contract.prove.soundness] assumes that a callee's contract is
checked when the program runs, and step (1) that overflow is. The output says so
("every contract is still checked at run time"). `--prove` is also not a formal proof in the sense of
docs/CORE_CALCULUS.md: the translation, the replay and z3 are trusted, not verified.
