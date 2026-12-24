# 6. Effects

*The Drics Reference, v0.8 (6.9, the effect journal, new in v0.7; [effects.pending] revised; the rest
as in v0.6), with [effects.builtin], [effects.fn-methods] and [effects.pending] revised for 0.9.x
(shadowed built-in functions, `or_else`, and the effect budgets of modules, which are specified in
[modules.md](modules.md)), checked against `target/release/drics` 0.9.3. Ground truth: `src/builtins.rs` (`EFFECTS`, `FUNCTIONS`, `FN_METHODS`,
`is_effect_var`), `src/types.rs` (the effect sets of function types, `merge_fx`, `Facts`),
`src/checker.rs` (`check_uses`, `need_effect`, `function`, `lambda`, `fx_of`,
`fits_fn_type`, `call`), `src/interp.rs` (`allow`, `granted`, `enter`, `func_effects`, `make_closure`,
`call_user`, `eval_contract`, `effect_call`), for sandboxed runs (6.8) `src/sandbox.rs`, and for the
effect journal (6.9) `src/journal.rs`. The formal model is
[docs/CORE_CALCULUS.md](../CORE_CALCULUS.md).*

Effects are Drics's main promise: a function's signature shows everything it can touch outside its own
values. The checker enforces effects statically. Since v0.5 every function value has a static type that
carries its effects ([effects.fn-value.known]); the interpreter still checks effects at run time as a
second line of defense ([effects.runtime]). Since v0.6, `--allow` turns effects into a sandbox for a
single run ([effects.sandbox]), and since v0.7 the effect journal records and replays them
([effects.journal]). Since 0.9.0, `drics.toml` can also give each module of a program an **effect
budget**, which the checker enforces (E610, [mod.budget.rule]).

## 6.1 Effect labels

[effects.labels]
The effects are exactly these seven labels (`drics effects` lists them); `Random` is new in 0.9.14
(RFC 0011, 3.1, approved by Hardik with its open question 2), and `Proc` in 0.9.20 (RFC 0011, 3.1):

| Effect | Meaning | Built-ins that need it |
|---|---|---|
| `Io` | the terminal: printing, reading standard input, ending the run | `print`, `eprint`; since 0.9.10 `read_line`, `read_stdin`, `exit` |
| `File` | reading and writing files | `read_file`, `write_file`; since 0.9.12 the thirteen functions of `std.fs` |
| `Clock` | reading the current time | `now_ms`; since 0.9.14 `time.now`, `time.monotonic`, `time.sleep` |
| `Env` | reading environment variables, the arguments and the current directory | `env_var`; since 0.9.10 `args`, `env_vars`, `cwd`; since 0.9.14 `time.local_zone` |
| `Net` | network access | since 0.9.19 `http.send` and `http.send_all` of `std.http` (and `http.get`, which calls `send`); `std.url` is pure |
| `Proc` | starting programs | since 0.9.20 `proc.run` of `std.proc` (`proc.command` is pure) |
| `Random` | random numbers | since 0.9.14 `random.int`, `random.float`, `random.bytes`, `random.shuffle`, `random.pick`, `random.uuid`, `random.token` (not `random.seeded` and the `Rng` functions, which are pure); since 0.9.16 `crypto.password_hash`, for its salt (`std.hash` and the other functions of `std.crypto` are pure) |

`Db` and `Unsafe` from docs/PLAN.md section 4.2 are not labels yet, and nor are the internal effects
`Panic` and `Div` of the core calculus. The labels of the standard modules' intrinsics are listed in
`builtins::FUNCTIONS`, which is the trusted list ([std.intrinsic]).

```console
$ drics effects
Io     the terminal: printing, reading standard input, ending the run
File   reading and writing files
Clock  reading the current time
Env    reading environment variables, the arguments and the current directory
Net    network access: the HTTP client of std.http (narrowed with Net:HOST and Net:HOST:PORT)
Proc   starting programs: std.proc (narrowed with Proc:PROGRAM; no shell, an explicit environment)
Random random numbers: std.random, and the salt of crypto.password_hash (seeded with --seed and in drics test; tokens and salts only in drics test)
```

[effects.unknown]
A name in a `uses` clause that is neither an effect label nor an effect variable allowed at that place
([effects.var.where]) is error E010, with a note listing the labels and a "did you mean" fix (or
"remove it", or, for a lowercase name, a note explaining effect variables).

[effects.duplicate]
A label listed twice in one `uses` clause is warning W002.

```drics
fn main() uses Io, Io { // warning: W002
    print("hi")
}
```

## 6.2 Declaring effects

[effects.uses]
A function, function literal or test declares its effects with `uses E1, E2, ...` after the return
type (or, for a test, after the name). A function without `uses` is pure: it cannot call anything that
has an effect.

```drics
fn main() uses Io {
    print("hi") // output: hi
}
```

[effects.builtin]
Calling a built-in function needs that function's effect ([builtins.md](builtins.md)). All built-in
methods are pure in themselves; a method that takes a function needs that function's effects
([effects.fn-methods]). Since 0.9.2, a call of a user function that shadows a built-in function
([fn.decl.unique]) is a call of a user function ([effects.propagate]): after a pure
`fn print(s: Str) -> Str`, `print(s)` needs no effect, the sandbox's call graph
([effects.sandbox.needs]) does not count it, and the journal does not record it.

[effects.propagate]
Calling a user function needs every effect label in the callee's `uses` clause, whether or not the
callee actually uses it, and, for each effect variable in it, the effects of the arguments bound to it
([effects.var.call]). Effects are taken from declarations, not inferred.

```drics
fn log(msg: Str) uses Io {
    print(msg)
}

fn work() {
    log("x") // error: E003
}
```

`work` calls `log`, which uses effect `Io`, so `work` must declare it.

[effects.missing]
A call that needs an effect that the enclosing function or test does not declare is error E003, with
a fix that adds the effect to the `uses` clause. E003 is reported once per effect per function or test,
at the first such call.

[effects.unused]
A function that declares an effect that nothing in its body needs is warning W001, with a fix to
remove it. W001 is not reported for tests or function literals, nor for a function in which a
function value with unknown effects is called (W003, [effects.unknown-call]), and it is not reported at
all when the program has any error, since a missing `uses` in a callee can make a caller's `uses` look
unneeded.

[effects.net]
Since 0.9.19 `std.http`'s client needs `Net` ([std.http]). Until then no built-in needed it, and a
function declaring `uses Net` was W001 unless it called a function that declares `Net`; it still is
W001 when nothing in it reaches `std.http` or such a function.

Since 0.9.21 `http.serve` and its forms ([std.http.serve]) and every function of `std.tcp`
([std.tcp]) need `Net` too: listening is the same label as connecting, and the grants tell them
apart ([effects.sandbox.listen]).

```drics
fn fetch() -> Int uses Net { // warning: W001
    1
}

fn main() uses Io, Net {
    print(fetch())
}
```

[effects.proc]
Since 0.9.20 `std.proc`'s `run` needs `Proc` ([std.proc]). A function declaring `uses Proc` that
reaches no such call is W001, as for any label.

```drics
fn tool() -> Int uses Proc { // warning: W001
    0
}

fn main() uses Io, Proc {
    print(tool())
}
```

[effects.everywhere]
Effect checking covers every call in a body, including calls inside string interpolations, `match`
arms, conditions and nested blocks. The body of a function literal is checked against the literal's own
`uses`, not the enclosing function's ([effects.lambda]).

```drics
fn shout(s: Str) -> Str uses Io {
    print(s)
    s
}

fn greet(name: Str) -> Str {
    "hello ${shout(name)}" // error: E003
}
```

## 6.3 Effect variables

[effects.var]
A name in a `uses` list that starts with a lowercase letter, such as `e`, is an effect variable. It
stands for the effects of the function values passed in for it, so a function like `apply_all` is pure
when given a pure function and uses `Io` when given one that prints.

```drics
fn apply_all(xs: List<Int>, f: Fn(Int) -> Int uses e) -> List<Int> uses e {
    xs.map(f)
}

fn main() uses Io {
    print(apply_all([1, 2], fn(x: Int) -> Int { x * 10 })) // output: [10, 20]
}
```

[effects.var.where]
An effect variable in a function's `uses` must appear in the `uses` of a function type somewhere in one
of its parameter types; otherwise it is E023 ("effect variable `e` is not used by any parameter"), with
a note and a fix. An effect variable in a function type in a record field or an enum payload is E023
("can only be used in a function's signature"). A function literal's `uses` may name only effect
variables of the enclosing function's `uses`. A test's `uses` may not name any. In those two places an
effect variable that is not allowed is E010.

[effects.var.call]
When a function whose `uses` has an effect variable `e` is called, the call needs, for every
parameter whose type mentions `e`, the effects of the argument passed for it ([effects.fn-value.known]),
including the effects of the function values held inside the argument, at any depth: in a `List`, a
`Map`, an `Option`, a `Result` or a tuple, or a nesting of these such as
`List<Option<Fn() -> Unit uses e>>`. The effects come from the argument's static type, so they are
the same whether the argument is a literal such as `run_all([fn() uses Io { print(1) }])` or a variable
that holds such a value. (Records and enums cannot hold a function type with an effect variable,
[effects.var.where], so they need no rule.) Since v0.6 this closes errata E37.

```drics
fn run_opt(o: Option<(Fn() -> Unit uses e)>) uses e {
    if let Some(f) = o {
        f()
    }
}

fn quiet() {
    run_opt(Some(fn() uses Io { print(1) })) // error: E003
}
```

`quiet` calls the function passed to `run_opt`, which uses `Io`. (The formatter writes a function
type that is a type argument in parentheses, `Option<(Fn() -> Unit uses e)>`.)

[effects.var.body]
Inside the function, calling a parameter whose type is `Fn(...) uses e` needs `e`, which the
function's own `uses e` provides.

## 6.4 Function values

[effects.fn-value.known]
Every function value has a static type `Fn(...) -> R uses E` ([types.fn]), and the effects of calling
it are the effects in that type. This holds for literals, named functions, parameters, `let` and
`let mut` variables, `for` and pattern variables, fields, list elements and the results of calls: the
type checker infers the function type and hands its effects to the effect checker. A function literal
whose `uses` is not written gets the effects its body needs. The one exception is a function value
whose type the prototype cannot infer at all ([types.fallback]); its effects are unknown
([effects.unknown-call]).

[effects.fn-value.join]
When two function types are unified, their effect sets are joined: both get every effect of either.
So the branches of an `if`, the elements of a list, and a variable assigned several function values
have one function type whose effects are the union. This over-approximates ("may use"): calling an
element of `[quiet, log]` needs `Io` even when the element is `quiet`.

The join applies only outside argument positions. A function type that is the parameter type of
another function type is invariant: there the two effect sets must be equal, and otherwise the types
do not unify. So `fn(h: Fn(Int) -> Int) -> Int` and `fn(h: Fn(Int) -> Int uses Io) -> Int` have no
common type: joining them would let a caller pass a printing function to a function that promised to
call only pure ones. This was decided on December 23, 2026 (docs/CORE_CALCULUS.md, Section 2.2,
decision 3A). Since 0.9.8 the prototype checks it: a function type in argument position, at any depth,
whose effect set would grow is E033 ("the type `Fn(Int) -> Int` of parameter `h` of `pure_apply` does
not allow effect `Io`, but here it meets a function type that uses it"), in a list, a map, the branches
of an `if` or `match`, a record field, an enum payload, a return type, an annotation, a generic call or
a function literal's parameter. The type of a parameter, a record field, a variant's payload or a
function's result, where a value is given, is checked the same way: a list (option, map, tuple...) of
functions given to `fs: List<Fn(Int) -> Int>` may not hold one that uses `Io`, while a list of pure
functions may go to `List<Fn(Int) -> Int uses Io>` (Amendment B, B6, covariance of immutable
containers). Since 0.9.17 the type arguments of a record or enum are not covariant: a function type in them is fixed as in argument position ([types.generic.invariant], F-17). 0.9.8 does not yet check this for the type written on a `let`. The run-time check of [effects.runtime.fn-type] (R006) stays as a second line of defense.

```drics
fn quiet(n: Int) {}

fn log(n: Int) uses Io {
    print(n)
}

fn pick(c: Bool) {
    let f = if c { quiet } else { log }
    f(1) // error: E003
}

fn first() {
    let fs = [quiet, log]
    fs[0](1) // error: E003
}
```

`f` uses `Io`, since one branch does, and `fs[0]` uses it, since one element does.

[effects.fn-value.call]
Calling a function value needs its effects, as E003 if they are not declared (E006 in a contract).
Calling one whose effects are unknown is warning W003 ([effects.unknown-call]).

[effects.unknown-call]
W003 ("cannot tell which effects ... has, so they are checked only when the program runs") is retired
by RFC 0001 as the normal outcome ([diag.w003]). Prototype 0.5 still reports it, with a fix suggesting
a function type, at a call of a function value whose type it could not infer ([types.fallback]), such
as an element reached by a `for` loop over an untyped function-literal parameter. Such a call is
checked at run time ([effects.runtime]). Since 0.8.1 such a call gets one W003, "cannot tell which
effects this function value has, so they are checked only when the program runs"; 0.8.0 also
reported "the value passed as a function value" at the same place (errata E38, fixed).

[effects.fn-type.fit]
Where a function value whose effects are known is given for a written function type that has no effect
variable, every one of its effects must be listed in the type; otherwise it is E025, with a fix. This
is checked for arguments of top-level functions and of function values, annotated `let`, struct
literal fields, enum variant payloads and return values (including `return`). A function type with an
effect variable accepts any effects.

```drics
fn twice(f: Fn(Int) -> Int, x: Int) -> Int {
    f(f(x))
}

fn main() uses Io {
    let n = twice(
        fn(x: Int) -> Int uses Io { // error: E025
            print(x)
            x
        },
        1,
    )
    print(n)
}
```

[effects.fn-methods]
The methods `map`, `filter`, `fold`, `any`, `all`, `find`, `count` and `sort_by` on a List, `map`
and `and_then` on an Option or a Result, `map_err` on a Result, and, since 0.9.1, `or_else` on an Option
([builtins.method.or_else]) need the known effects of the function value passed to them (`FN_METHODS`
in `src/builtins.rs`).

[effects.lambda]
A function literal is checked as its own function, named "this function literal" in messages: calls in
its body need effects in the literal's own `uses`. Creating a function literal needs no effects;
calling it does ([effects.fn-value.call]).

[effects.lambda.var]
At run time, an effect variable in a function literal's `uses` stands for every effect the call that
creates the literal may use.

```drics
fn twice(f: Fn(Int) -> Int uses e) -> Int uses e {
    let g = fn() -> Int uses e { f(1) + f(2) }
    g()
}

fn show(n: Int) -> Int uses Io {
    print(n)
    n
}

fn main() uses Io {
    print(twice(show))
}
// output: 1
// output: 2
// output: 3
```

## 6.5 Contracts are pure

[effects.contract]
`requires` and `ensures` clauses must be pure. A call there to a function or function value with any
known effect, including an effect variable, is error E006 (not E003), even if the enclosing function
declares that effect. Such a call does not count as a use of the effect for W001.

```drics
fn checked(n: Int) -> Int
    requires print(n) == n // error: E006
{
    n
}
```

## 6.6 Checking effects at run time

[effects.runtime]
The interpreter keeps, for each active call, the list of effects it may use. `main` and each test start
with their declared effects. A call of a top-level function may use its effect labels plus, for each
effect variable, the effects of the function values passed for parameters whose type lists that
variable, including function values held inside the argument, such as the elements of a list. A call of a function value made from a literal
may use the literal's effects ([effects.lambda.var]). Contracts run with no effects allowed.

[effects.runtime.check]
Entering a call whose effects are not all allowed by the running call, or calling a built-in function
whose effect is not allowed, stops the program with R012 ("... uses effect `E`, which the running code
did not declare"), with a fix. The checker's rules are intended to make R012 unreachable in a program
with no W003 warning; this is not proved (docs/CORE_CALCULUS.md, theorem 3). No case is known in v0.6:
errata E37, the last known one, is fixed.

```drics
fn log(n: Int) uses Io {
    print(n)
}

fn quiet() -> Int {
    let run = fn(h) {
        for g in h {
            g(1) // warning: W003 // runtime error: R012
        }
    }
    run([log])
    0
}

fn main() uses Io {
    print(quiet())
}
```

The type of `h` is not inferred, so the checker cannot tell the effects of `g` (W003); when it runs,
`log` needs `Io`, which `quiet` does not declare.

[effects.runtime.fn-type]
When a function value is checked against a function type at run time ([types.match.fn]), its effects
must be listed in the type unless the type has an effect variable; otherwise the check fails with
R006.

```drics
fn log(n: Int) -> Int uses Io {
    print(n)
    n
}

fn take(f: Fn(Int) -> Int) -> Int {
    1
}

fn quiet() -> Int {
    let run = fn(h) {
        for g in h {
            let n = take(g) // warning: W003 // runtime error: R006
        }
    }
    run([log])
    0
}

fn main() uses Io {
    print(quiet())
}
```

The checker cannot tell the effects of `g` (W003); at run time `log` uses `Io`, which the parameter
type `Fn(Int) -> Int` does not list.

## 6.7 What 0.9.3 does not have

[effects.pending]
0.9.3, like v0.8, has no capability passing, no declared test fakes (`with Db = ...`; the only fakes are answers
recorded in a trace, [effects.journal.fakes]), and no `#[total]` or `#[never_panics]`. Effect
variables ([effects.var]) address design review finding L1 (see docs/REVIEW.md, L1 "No effect
polymorphism") for function parameters; finding L2 is open. Contracts are pure in the sense of E006
only: they have no user-visible effect, but they may abort, and in the surface language they may not
terminate. That is the rule of the core calculus too since December 23, 2026 (docs/CORE_CALCULUS.md,
Theorem 4(a), decision 4A): a panic inside a contract is reported as a contract failure, and a step
limit stops a contract that does not terminate. Prototype 0.9.8 does both ([fn.contract.errors]).

```drics
fn ratio(n: Int) -> Int
    requires 10 / n > 0
{
    10 / n
}

fn main() uses Io {
    print(ratio(0)) // runtime error: R001
}
```

The division by zero inside the contract is reported as the contract failing (R001, with the note
"inside the contract: error[R004]: division by zero"), not as R004 of the program.

## 6.8 Sandboxed runs

Since v0.6, `drics run --allow ...` and `drics test --allow ...` run a program with only the effects
granted (RFC 0007, section 4). The command line is specified in [tooling.md 12.4](tooling.md#124---allow-sandboxed-runs);
this section gives the rules. A sandbox is a property of one run, not of the program: the same file
checks and runs as before without `--allow`.

[effects.sandbox]
A sandboxed run has two layers. The **static layer** runs after a clean check and before anything
runs: it computes what the program needs ([effects.sandbox.needs]) and rejects the run if a needed
effect is not granted (E440, [effects.sandbox.static]) or a literal path is outside a narrow `File`
grant (E442, [effects.sandbox.literal-paths]). The **run-time layer** checks every call of a built-in
that has an effect against the grants, and stops the program if it is denied (R015,
[effects.sandbox.runtime]). The run-time layer is what enforces narrow grants (`File:./data`,
`Env:PORT`), whose paths and keys are usually known only when the program runs.

[effects.sandbox.roots]
The roots are `main`, for `drics run`, and every test, for `drics test`. Each root is checked on its
own needs: a test that needs nothing runs under `--allow ""`, but if another test needs an effect that
is not granted, the whole `drics test` run is rejected and no test runs.

[effects.sandbox.needs]
What a root needs is computed from the checked program, without running it. Starting from the root's
body, it follows every reference to a top-level function, whether called or named as a value (as in
`each(xs, log)`), into that function's body and contracts, and so on; the body of a function literal
counts where the literal is written. Every reference to a built-in with an effect ([effects.labels])
in that code is a use of the effect. Only effects that the root declares are kept, since the checker
has already proved that the root uses no other ([effects.missing]); so an effect that the root
declares but that nothing reachable uses (W001) is not needed. Reachability is syntactic: a call in
code that never runs, such as `if false { ... }`, counts. For each effect, the call path kept is a
shortest one (breadth first), as in `main → load (line 10) → read_file (line 2)`.

[effects.sandbox.static]
For each root, each needed effect with no grant at all is error E440, "this program needs `E`, which
this run does not grant", at the root's first call on the path, with the notes "`E` is used by: PATH"
and "granted: GRANTS" (or "granted: nothing"), and the fix "re-run with `--allow GRANTS,E`, or remove
the call to `B` at line N", where `B` is the built-in at the end of the path. A narrow grant counts as a
grant of its effect for this rule; its narrowing is checked later. Two roots that need the same
missing effect give two E440s; one root gives one E440 per missing effect.

```
error[E440]: this program needs `Env`, which this run does not grant
  --> agent.drc:11:11
   |
11 |     print(port())
   |           ^
   = note: `Env` is used by: main → port (line 11) → env_var (line 6)
   = note: granted: Io
   = fix: re-run with `--allow Io,Env`, or remove the call to `env_var` at line 6
```

[effects.sandbox.literal-paths]
When `File` is granted only narrowly and no E440 was reported, every call of `read_file`,
`write_file` or a function of `std.fs` (since 0.9.12) with a path argument that is a plain string
literal (with no interpolation), in a root or in any function it reaches ([effects.sandbox.needs]),
is checked against the grant for the access that argument gets ([effects.sandbox.access],
[effects.sandbox.path]). A path outside it is error E442, "the path `P` at line N is outside the
granted `File` paths `G`", at the literal, with the note "`read_file` would be denied at run time
(R015)" and the fix "change the path, or grant it with `--allow File:REAL`". When the path leads
somewhere other than it says, the message adds "(which leads to `REAL`)", and `REAL` is always the
resolved path, so the fix never suggests granting a path spelled with `..`. With a `File.read:` or
`File.write:` grant in the run, `G` lists every `File` grant in its full form (`File.read:docs`), the
message ends " (reading)" or " (writing)", and the fix is `--allow File.read:REAL` or
`--allow File.write:REAL`. A path that is not a literal at the call, such as a parameter of a helper
function, is left to [effects.sandbox.runtime].

```
error[E442]: the path `data/../secret.txt` (which leads to `secret.txt`) at line 4 is outside the granted `File` paths `./data`
error[E442]: the path `out.txt` at line 5 is outside the granted `File` paths `File.read:.` (writing)
```

[effects.sandbox.runtime]
In a sandboxed run, each call of a built-in that has an effect is checked before it acts. If its
effect has no grant, or it is `read_file`, `write_file` or a function of `std.fs` with a path outside
the narrow `File` grants for its access ([effects.sandbox.access]; the reason then ends " (reading)" or
" (writing)" as in E442), or `env_var` with a key outside a narrow `Env` grant, the program stops with
R015, "`B` was denied: WHY", at the call (for `std.fs`, the program's call of `fs.list` and so on,
which is also the name `B`), with a fix that names the grant that would allow it (for a path, its resolved form,
as in [effects.sandbox.literal-paths]). The built-in does not return an `Err` or `None`: a denial
cannot be handled by the program. This holds for `std.fs` too, whose functions return `Err` only for
what the file system refuses: RFC 0011, 3.3 gives every grant's run-time check as R015. In `drics test`, R015 fails the test, like any run-time error.

```
error[R015]: `env_var` was denied: `HOME` is not one of the granted keys `PORT`
  = fix: grant it with `--allow Env:HOME`
```

[effects.sandbox.path]
A path, in a grant or given to a built-in, is resolved in this order: a relative path is joined to the
current directory of the `drics` process (not the directory of the source file); then `.` and `..`
components are removed as text, each `..` dropping the component before it; then symbolic links are
resolved in the longest leading part of the path that exists, and the rest is appended unchanged. A
path is inside a grant if its resolved form starts with the grant's resolved form, component by
component, so `data/../secret.txt` is not inside `data`, nor is `database/x`, and a symbolic link
`data/out` to `/etc` does not make `data/out/passwd` inside `data`. A trailing `/` on a grant or a
path changes nothing. Since 0.9.12, a link that does not lead to anything yet is resolved too, to
what it names: writing through `data/new`, a link to `/tmp/x`, would create `/tmp/x`, so the path is
judged to be `/tmp/x` (before, it was judged inside `data`). A `File:` grant covers reading and
writing alike.

[effects.sandbox.access]
Since 0.9.12 (RFC 0011, 3.3), `File.read:PATH` grants only reading under `PATH`, and `File.write:PATH`
only changing; `File:PATH` grants both, and the whole `File` grants everything. Each needs a path
(`File.read` alone is E444, fix "name a path after `File.read:`, as in `File.read:./data`; to grant
every path, write `File.read:/`"). Reading is the path of `read_file`, `fs.read_bytes`, `fs.list`,
`fs.walk`, `fs.stat` and `fs.exists`, and the first path of `fs.copy`; changing is the path of
`write_file`, `fs.write_bytes`, `fs.append`, `fs.make_dir`, `fs.remove` and `fs.remove_tree`, both
paths of `fs.rename` (moving a file away changes the directory it was in), and the second path of
`fs.copy`. `fs.temp_dir` changes the system's temporary directory (`std::env::temp_dir`, usually
`/tmp`), which must be granted for writing. Since 0.9.15 (proofs/FINDINGS.md, F-16, M1) it reads
`TMPDIR` only when the run may read it (no `--allow`, or a grant of `Env` or `Env:TMPDIR`); otherwise
the directory is `/tmp`. The new name is unique by 64 random bits from the operating system, not the
clock. Grants add up, and a narrow grant counts as a grant of
`File` for E440. `drics capabilities` prints, under the `File` line of `main` and of each test,
"reading", "writing" or "reading and writing", and the narrowest grants that would do
(`File.read:PATH`); with `--json`, `"file_access": ["read", "write"]`.

<!-- ref: as=save.drc -->
```drics
fn save(path: Str) -> Bool uses File {
    write_file(path, "x").is_ok()
}

fn main() uses Io, File {
    print(read_file("save.drc").is_ok())
    print(save("out.txt"))
}
```

<!-- ref: covers=effects.sandbox.guarantee -->
```console
$ drics run save.drc --allow Io,File.read:.
true
error[R015]: `write_file` was denied: `out.txt` is outside the granted paths `File.read:.` (writing)
 --> save.drc:2:5
  |
2 |     write_file(path, "x").is_ok()
  |     ^
  = fix: change the path, or grant it with `--allow File.write:out.txt`
stack (innermost first):
  save at save.drc:2:5
  main at save.drc:7:11
$ drics run save.drc --allow Io,File.read
error[E444]: the sandbox policy has an unknown key or effect `File.read`
 --> the --allow option
  = fix: name a path after `File.read:`, as in `File.read:./data`; to grant every path, write `File.read:/`
```

The read is allowed and the write is not, so the run stops at the write, and nothing is written.
This also shows [effects.sandbox.guarantee]: the denied `write_file` does not act.

[effects.sandbox.path.dotdot-link]
A `..` applies to the real location of what comes before it, as in the operating system: links before
a `..` are resolved first. So `data/link/../passwd`, where `data/link` is a link to `/etc/ssl`, is
judged to be `/etc/passwd` and is outside a `data` grant (E442 before the run, R015 during it). This
was erratum E39 in 0.6, fixed on December 22, 2026; the regression test is
`a_link_followed_by_dot_dot_cannot_escape_a_file_grant` in `tests/tooling.rs`.

[effects.sandbox.env]
`Env:KEY` grants reading exactly the variable `KEY`, compared with case: `Env:PORT` does not grant
`port` or `PORT2`. Since 0.9.10 (RFC 0011, 9.1): any `Env` grant, narrow or not, allows `args()`;
under narrow grants `env_vars()` gives only the granted keys that are set (and valid Unicode); and
`cwd()` needs all of `Env`, so under narrow grants it stops the run with R015, "`cwd` was denied:
this run grants only the keys `G` of `Env`, and the current directory is not one", fix "grant all of
it with `--allow Env`". Since 0.9.14, `time.local_zone()` reads `TZ` and then the system setting, so a
narrow grant allows it only if it names `TZ`; otherwise R015, "`time.local_zone` was denied: this run
grants only the keys `G` of `Env`, and the zone is read from `TZ`", fix "grant it with `--allow
Env:TZ`". Since 0.9.15 (proofs/FINDINGS.md, F-16, M2), under a narrow grant it reads only `TZ`: the
system's zone files are not a key, so when `TZ` is unset or empty the call stops with R015, "`time.local_zone`
was denied: `TZ` is not set, and this run grants only the keys `G` of `Env`; the system's zone files
need all of `Env`", fix "set `TZ`, or grant all of `Env` with `--allow Env`". `drics mcp` never grants `Env` (E448), so through it a program that reads its
arguments does not start (E440).

[effects.sandbox.random]
Since 0.9.14, `--allow Random` grants every draw of `std.random`, and since 0.9.16
`crypto.password_hash`; like `Io` and `Clock`, `Random` cannot be narrowed (E444). The seed is not a
grant: `--seed N` ([tool.seed]) only fixes the draws, and never a secret's ([std.random.secrets]).
The hashes of `std.hash` and the pure functions of `std.crypto` need no grant.

```console
$ drics run save.drc --allow Io,Random:x
error[E444]: the sandbox policy has an unknown key or effect `Random:x`
 --> the --allow option
  = fix: `Random` cannot be narrowed; only `File:path`, `File.read:path`, `File.write:path`, `Net:host`, `Net:host:port`, `Net.listen:port`, `Net.listen:addr:port`, `Env:key` and `Proc:program` can: write `Random`
```

[effects.sandbox.net]
`Net:HOST` grants the host `HOST` and its subdomains on any port, compared without case:
`Net:example.com` allows `api.example.com` but not `example.com.evil.org` or `notexample.com`. Since
0.9.19 (RFC 0011, 3.3) `Net:HOST:PORT` grants them on that port only, `HOST` may be an IPv4 address
or a bracketed IPv6 address (`Net:[::1]:8080`), and an IP address grants only itself. The host is
read as a URL's host ([std.url]): lowercased, and `0x7f.1` is `127.0.0.1`. A host or port that
cannot be read (`Net:h:99999`, `Net:[::1`, `Net:a b`) is E444. `http.send` checks the host and port of
the URL, and of every redirect, before it resolves or connects (R015, "`H:P` is not one of the
granted hosts `G`"); a literal URL outside the grants is E443 before the run
([effects.sandbox.literal-urls]). A grant is not an exemption from the address rules: only a grant
of the exact host and port lets a connection reach a loopback or private address ([std.http.ssrf]).

Since 0.9.21 `tcp.connect` and `tcp.connect_tls` are checked the same way, against their host and
port ([std.tcp.connect]). `Net` and `Net:HOST` grants are for connecting only: they grant no
listening.

[effects.sandbox.listen]
Since 0.9.21 (RFC 0011, 3.3), listening (`http.serve` and its forms, `tcp.listen`) needs its own
grant. `Net.listen:PORT` grants listening on that port on a loopback address (`127.0.0.1`, any of
`127.0.0.0/8`, `::1`), and `Net.listen:ADDR:PORT` on that address only, where `ADDR` is an IPv4
address, a bracketed IPv6 address or `localhost` (which is loopback). Port 0 is a grant of a port
the system chooses, and only that. A scope that is not one of these (`Net.listen:example.com:80`,
`Net.listen:99999`, `Net.listen:`) is E444. Either grant makes `Net` granted for E440, and neither
grants a connection. In a sandboxed run, listening on an address no grant covers is R015
("`http.serve` was denied: `A` is not one of the granted listen addresses `G`", or "this run does
not grant listening (`Net.listen:`), and `Net` grants are for connecting only"). **Off loopback**,
with or without `--allow`, only a `Net.listen:ADDR:PORT` grant that names the address lets a
program listen: otherwise the run stops with R711 before anything binds, so a server reachable from
other machines is always written out (`--allow Net.listen:0.0.0.0:8080`). A literal address given
to `http.serve`, `serve_with`, `serve_state`, `serve_state_with` or `tcp.listen` outside the
grants is E443 before the run ([effects.sandbox.literal-urls]).

```console
$ drics run save.drc --allow Io,Net.listen:99999
error[E444]: the sandbox policy has an unknown key or effect `Net.listen:99999`
 --> the --allow option
  = fix: the port `99999` is not a number from 0 to 65535; write `Net.listen:PORT` for loopback, or `Net.listen:ADDR:PORT` for one address, as in `Net.listen:8080` or `Net.listen:0.0.0.0:8080`
```

[effects.sandbox.proc]
Since 0.9.20 (RFC 0011, 3.3), `Proc:PROGRAM` grants running one program. `PROGRAM` is an absolute
path to an executable file, or a bare name looked up on the absolute entries of `PATH` when the
grants are read, and fixed there: the run says which file on stderr (``note: `Proc:git` runs
`/usr/bin/git` ``), and a later call of `git` runs that file whatever `PATH` says then. A program
that is not found, is not executable, or is a relative path (`Proc:./tool`) is E444. A call is
allowed when its program is a grant as written, or resolves (on `PATH`, at the call) to a granted
file; otherwise R015, "`proc.run` was denied: `P` is not one of the granted programs `G`". The
whole of `Proc` grants every program and is W700, "`Proc` is granted for every program: the sandbox
does not apply inside child processes". In a sandboxed run the working directory of the call
(`dir`, or the current directory) must be inside a `File` grant for both reading and writing, and
`inherit_path` needs `Env:PATH` (R015). A grant cannot reach into the child: what the program does
is outside every rule of Drics, which is why `Proc` is its own label and never implied.

```console
$ drics run save.drc --allow Io,Proc:./tool
error[E444]: the sandbox policy has an unknown key or effect `Proc:./tool`
 --> the --allow option
  = fix: the program `./tool` is a relative path, which would depend on the current directory; write `Proc:NAME` for a program on PATH, or `Proc:/absolute/path`, as in `Proc:git` or `Proc:/usr/bin/git`
```

[effects.sandbox.literal-programs]
Since 0.9.20, with `Proc:` grants, a string literal given as the program of `proc.command`, in code
that `main` (or a test) reaches, is checked before the run; if no grant covers it, it is E702, "the
program `P` at line N is not one of the granted programs `G`".

<!-- ref: as=prog.drc -->
```drics
import std.proc

fn main() uses Io, Proc {
    match proc.run(proc.command("ls", [])) {
        Ok(out) => print(out.code),
        Err(e) => print(e),
    }
}
```

```console
$ drics run prog.drc --allow Io,Proc:/bin/true
note: `Proc:/bin/true` runs `/bin/true`
error[E702]: the program `ls` at line 4 is not one of the granted programs `/bin/true`
 --> prog.drc:4:33
  |
4 |     match proc.run(proc.command("ls", [])) {
  |                                 ^
  = note: `proc.run` would be denied at run time (R015)
  = fix: grant it with `--allow Proc:ls`, or change the call
```

[effects.sandbox.literal-urls]
Since 0.9.19, with `Net:` grants, a string literal given to `http.get`, or as the URL of
`http.request`, in code that `main` (or a test) reaches, is parsed before the run; if the grants do
not cover its host and port it is E443, "the URL at line N goes to `H:P`, which is outside the granted
`Net` hosts `G`". A URL made at run time is checked when it is sent (R015). Since 0.9.21, with any
`Net` grant, a string literal given as the address of `http.serve` (or `serve_with`, `serve_state`,
`serve_state_with`) or `tcp.listen` that no `Net.listen:` grant covers is E443 too: "the listen
address `A` at line N is outside the granted `Net.listen` addresses `G`", or, with no such grant,
"the listen address `A` at line N needs a `Net.listen:` grant, and this run grants none"; the fix
names the grant.

<!-- ref: as=url.drc -->
```drics
import std.http

fn main() uses Io, Net {
    match http.get("https://other.example.org/") {
        Ok(r) => print(r.status),
        Err(e) => print(e),
    }
}
```

<!-- ref: as=listen.drc -->
```drics
import std.http

fn hello(req: http.Request) -> http.Response {
    http.respond(200, "hi")
}

fn main() uses Io, Net {
    match http.serve("127.0.0.1:8080", hello) {
        Ok(_) => print("done"),
        Err(e) => print(e),
    }
}
```

```console
$ drics run url.drc --allow Io,Net:example.com
error[E443]: the URL at line 4 goes to `other.example.org:443`, which is outside the granted `Net` hosts `example.com`
 --> url.drc:4:20
  |
4 |     match http.get("https://other.example.org/") {
  |                    ^
  = note: `http.get` would be denied at run time (R015)
  = fix: change the URL, or grant it with `--allow Net:other.example.org:443`
$ drics run listen.drc --allow Io,Net.listen:9000
error[E443]: the listen address `127.0.0.1:8080` at line 8 is outside the granted `Net.listen` addresses `Net.listen:9000`
...
  = fix: change the address, or grant it with `--allow Net.listen:8080`
$ drics run listen.drc --allow Io,Net:example.com
error[E443]: the listen address `127.0.0.1:8080` at line 8 needs a `Net.listen:` grant, and this run grants none
...
```

Neither run sends a request or listens: E443 is reported before the program starts. A `Net.listen:`
grant also stops the listen in `listen.drc` before it binds; see [effects.sandbox.listen].

[effects.sandbox.guarantee]
What the sandbox guarantees, in the prototype's own terms: a sandboxed run that is not rejected calls
no built-in whose effect is not granted, and, except as [effects.sandbox.path.dotdot-link] says, no
`read_file`, `write_file` or `std.fs` function on a path outside the grants for its access, and no
`env_var` of a key that is not granted. `fs.walk` and `fs.remove_tree` never follow a symbolic link
inside the tree, so they stay inside a granted directory.
The static layer rests on effect safety (docs/CORE_CALCULUS.md, theorem 3, not yet proved); the
run-time layer checks each built-in call whatever the static layer concluded.

[effects.sandbox.limits]
What it does not guarantee. The sandbox is a check of Drics's own rules inside the interpreter, **not
an operating-system sandbox**: a bug in the interpreter or in the path checks is a way out, so code that
may be hostile should also run inside a container or VM (RFC 0007, "defense in depth"). It checks a path
when the built-in is called, so a symbolic link changed by another process between the check and the
open is not seen, and a hard link inside a granted directory to a file outside it is allowed. It
does not limit time or memory, beyond the depth and size limits R009 and R010: a program that loops
forever runs forever. `File:./data` allows reading and writing alike (only `File.read:` and
`File.write:` tell them apart), and `Io`
and `Clock` cannot be narrowed at all, so a grant of `Io` allows both `print` and `eprint`. Without `--allow`,
there is no sandbox at all. Compared with RFC 0007, v0.6 has no policy file (`--policy`), no
`--limits`, no E441 or E443, and denial stops the program (R015) rather than returning an `Err`;
separate read and write grants came in 0.9.12. A native binary (`drics build`) has no sandbox, which
is why it refuses `std.fs`, `read_file` and `write_file` (E651).

<!-- ref: as=both.drc -->
```drics
fn main() uses Io {
    print("to stdout")
    eprint("to stderr")
}
```

```console
$ drics run both.drc --allow Io
to stdout
to stderr
$ drics run both.drc --allow Io:stdout
error[E444]: the sandbox policy has an unknown key or effect `Io:stdout`
 --> the --allow option
  = fix: `Io` cannot be narrowed; only `File:path`, `File.read:path`, `File.write:path`, `Net:host`, `Net:host:port`, `Net.listen:port`, `Net.listen:addr:port`, `Env:key` and `Proc:program` can: write `Io`
```

## 6.9 The effect journal

Since v0.7, a run can be recorded and played back (RFC 0006, "the effect journal"). The command line
is specified in [tooling.md 12.3](tooling.md#123-drics-run-and-drics-test),
[12.7](tooling.md#127-drics-replay) and [12.8](tooling.md#128-the-trace-format); this section gives
the rules and why a recording is complete.

[effects.journal]
The **journal** is the list of calls of built-in functions that have an effect, in the order they are
made, each with its name, its effect label, its arguments and its result. In a run, every effect
reaches the journal at one point, after the run-time effect check (R012, [effects.runtime.check]) and
the sandbox check (R015, [effects.sandbox.runtime]) and before the built-in acts. There, depending on
the command, the call is performed as usual (`drics run`), performed and recorded (`--record`),
answered from a trace in order (`drics replay`), or answered from a trace by its arguments
(`drics test --fakes`).

[effects.journal.complete]
A trace is a complete record of what the program saw of the outside world and did to it. The
argument: (1) the only built-ins with an effect are `print`, `eprint`, and since 0.9.10 `read_line`,
`read_stdin` and `exit` (`Io`), `read_file`, `write_file` (`File`), `now_ms` (`Clock`), and `env_var`,
and since 0.9.10 `args`, `env_vars` and `cwd` (`Env`), and since 0.9.12 the thirteen intrinsics of
`std.fs` (`File`), each recorded under its library name (`fs.list`, `fs.walk`, `fs.stat`,
`fs.exists`, `fs.make_dir`, `fs.remove`, `fs.remove_tree`, `fs.rename`, `fs.copy`, `fs.read_bytes`,
`fs.write_bytes`, `fs.append`, `fs.temp_dir`; RFC 0011, Appendix A), and since 0.9.14 the clock and
zone intrinsics of `std.time` (`time.now`, `time.monotonic`, `time.sleep`: `Clock`;
`time.local_zone`: `Env`) and the seven draws of `std.random` (`random.int`, `random.float`,
`random.bytes`, `random.shuffle`, `random.pick`, `random.uuid`, `random.token`: `Random`), and
since 0.9.16 `crypto.password_hash` (`Random`) ([effects.labels]); (2) every other
built-in function and every built-in method is pure: a method that changes its receiver (`push`,
`insert`, ...) changes only a local value ([fn.value-semantics]), and a method that takes a function
only calls it ([effects.fn-methods]); (3) user code has no effect of its own: a user function can only
reach an effect by calling a built-in that has one, directly or through other functions and function
values, as the effect rules require ([effects.builtin], [effects.propagate]); and (4) every other
part of evaluation is deterministic: no randomness outside `Random`'s calls (a `random.Rng` is a
value, and the same seed gives the same numbers on every machine and engine), zone conversion
uses only the embedded tz database ([std.time.zones]), maps iterate in key order ([stmt.for.map]),
and the limits (R003, R009, R010) do not depend on the machine. So a run is a function of the
results of its effect calls, and giving the same results in the same order gives the same run. This
holds whatever the effect annotations say about where the calls are: it rests only on (1) to (4),
which the interpreter enforces, not on the checker.

[effects.journal.record]
With `--record`, each call is performed and then appended to the journal with its result. For
`print` and `eprint`, the argument kept is the text printed ([tool.trace.print]). A call that the
sandbox denies (R015) or that the run-time check stops (R012) is not performed and is not recorded.
The trace is written even when the run stops with an error.

[effects.journal.replay]
In `drics replay`, the `k`th effect call is answered with the result of the `k`th event, without
performing it: no file is read or written, no environment variable or clock is read, and `print` and
`eprint` show the recorded text (only without `--check` or `--diff`). The call must match the event:
the same built-in and, after [effects.journal.record]'s rule for `print`, equal arguments. Otherwise,
and when the program makes a call after the last event, the run stops with R016, "the replay
diverged at effect call K: ...", at the call, with the note "called from: PATH" (the chain of user
function calls, as in `main → load (line 6) → read_file (line 2)`) and the fix "if the program
changed on purpose, record a new trace with `drics run <file.drc> --record <trace.json>`". If `main`
finishes with events left over, R016 is reported at `main`: "the program finished, but the trace has
N more call(s), starting with `CALL`", with the note "the program made fewer effect calls than the
recorded run". The messages show each call as source text, with a long argument cut to 56
characters.

```
error[R016]: the replay diverged at effect call 2: the program called `print("count: 2")` with different arguments; the trace has `print("lines: 2")`
 --> app.drc:7:5
  = note: called from: main → print (line 7)
```

[effects.journal.replay.diff]
With `drics replay --diff`, the `Io` events are taken out of the trace before the run, the `Io` calls
of the run are collected without being matched, and the two lists of printed lines are compared when
the run ends ([tool.replay.diff]). The other effects are matched as in [effects.journal.replay].

[effects.journal.fakes]
In `drics test --fakes`, the trace is turned into answers, grouped by built-in and arguments
(`write_file`, and since 0.9.12 `fs.write_bytes` and `fs.append`, by its path alone, so a write with
other contents still gets its recorded result; `fs.rename` and `fs.copy` by both paths; since 0.9.14
every `random.*` call and `time.sleep` by its name alone, so each is one sequence, RFC 0011, 3.5), and
each group keeps its results in the order recorded. `Io` events are ignored, and `Io` calls are
performed as usual (test output is hidden anyway, [test.output]). Every other effect call gets the
next result of its group, and the last result again when the group runs out; every test starts again
from the first result of each group. A call with no group stops the test with R017, "the fakes have
no recorded answer for `CALL`", with the call path, the note "with --fakes, effects are answered only
from the trace, and nothing touches the outside world" and the fix "record a trace that makes this
call, with `drics run <file.drc> --record <trace.json>`". So, except for `Io`, a test under `--fakes`
touches nothing outside the program, and gives the same result on every machine.

Since 0.9.21 three calls are not answered again when their results run out, because a loop calls
them until they end: `http.next` then gives `Ok(None)` (the server is done), `tcp.read` gives empty
Bytes (the peer closed), and `tcp.accept` gives `Err("the fakes have no more connections")`. The
server's and `std.tcp`'s calls are grouped as [std.http.serve.journal] and [std.tcp.journal] say.

A trace recorded from a run that read `data.txt`:

<!-- ref: as=trace.json -->
```json
{"drics_trace":1,"drics":"0.9.23","program":"journal.drc","seed":null,"tzdb":"2026f","events":[
  {"call":"read_file","effect":"File","args":["data.txt"],"result":{"Ok":"one\ntwo\n"}},
  {"call":"print","effect":"Io","args":["2"],"result":null}
]}
```

<!-- ref: as=journal.drc test="--fakes trace.json" -->
```drics
fn load(path: Str) -> Result<Str, Str> uses File {
    read_file(path)
}

test "reads the data" uses File {
    let text = load("data.txt")?
    expect text.lines().len() == 2
}
```

`drics test journal.drc --fakes trace.json` passes this test without a `data.txt`; a test that reads
`other.txt` fails with R017.

[effects.journal.sandbox]
The journal does not replace the sandbox: `drics replay` and `drics test --fakes` apply `--allow` as
a real run does, with E440 and E442 before the run and R015 at a denied call, even though the call
would only be answered from the trace. So a replay is rejected exactly when the real run would be.

[effects.journal.secrets]
A trace holds what the program read and wrote: the contents of every file read or written and the
value of every environment variable read, which may be secrets such as an API key. Drics writes it
with no filtering, except for the secrets it makes itself. A trace should be treated like the data it
records.

Since 0.9.16 (RFC 0011, 3.4, brought forward from the HTTP stage for these two calls), the result of
`random.token` and of `crypto.password_hash` is recorded as `{"$redacted":"sha256:HEX"}`, the
SHA-256 of the value's text in lower-case hex, and the argument of `crypto.password_hash` as
`{"$redacted":"withheld"}` (no hash, since an unsalted hash of a password can be guessed). The
recording run warns once with W701, "the trace redacted the result of `C`: a replay stops at the
first such call (R700)", at the trace's path. In `drics replay` and `drics test --fakes`, a call
whose recorded result is redacted is matched as usual (R016 if it diverges) and then stops with
R700, "the replay needs a value the trace redacted: `CALL`" (or "the fakes need ..."), with the note
"a trace keeps a secret (`random.token`, `crypto.password_hash`) only as its SHA-256, never in
clear". Unlike RFC 0011's design there is no `--record-secrets`: no trace keeps these secrets in
clear. Output is not redacted: a program that prints a token records the line it printed.

<!-- ref: as=secret.drc -->
```drics
import std.random

fn main() uses Io, Random {
    let t = random.token(16)
    print(t.len() > 0)
}
```

```console
$ drics run secret.drc --record secret.json
true
recorded 2 effect call(s) to secret.json
warning[W701]: the trace redacted the result of `random.token`: a replay stops at the first such call (R700)
 --> secret.json
  = fix: a trace never keeps a secret in clear; test the code that makes it with `drics test`, where `Random` is seeded
$ drics replay secret.drc secret.json
error[R700]: the replay needs a value the trace redacted: `random.token(16)`
 --> secret.drc:4:13
...
  = note: a trace keeps a secret (`random.token`, `crypto.password_hash`) only as its SHA-256, never in clear
  = fix: test the code that makes the secret with `drics test`, where `Random` is seeded
```

[effects.journal.limits]
A trace records effects, not the program: replaying a changed program is reported only where the
change alters an effect call, its arguments or the number of calls; a change with no visible effect
replays cleanly. Only `drics run` records, and only `main` is replayed: there is no recording of a
test run, and `--fakes` does not check that a test makes the same calls as the recorded run. Since
0.9.19 `http.send` and `http.send_all` are events, with credential headers redacted
([std.http.journal]), and since 0.9.20 `proc.run`, with the command's secrets redacted
([std.proc.journal]).

<!-- ref: as=bye.drc -->
```drics
fn main() uses Io {
    print("bye")
    exit(3)
}
```

<!-- ref: as=bye2.drc -->
```drics
fn main() uses Io {
    let message = "bye"
    print(message)
    exit(3)
}
```

```console
$ drics run bye.drc --record bye.json
bye
recorded 2 effect call(s) to bye.json
$ drics replay bye2.drc bye.json --check
replay: matches the trace (2 of 2 effect call(s))
```

`bye2.drc` is a different program with the same effect calls, so it replays cleanly.

[effects.journal.exit]
Since 0.9.10, `exit(n)` is an event like the others, with its status as its argument and `()` as its
result; it is recorded before the run ends. In `drics replay` it is answered like any call, and the
replay then ends with status `n`; a program that calls `exit` with another status, or where the trace
has another call, is R016. `args()`, `read_line()` and `read_stdin()` are recorded with their results,
so a replay needs neither the arguments nor standard input, and `drics test --fakes` answers them
from a recording. The trace format stays version 1: none of these calls takes or gives a value that
version 1 cannot write (RFC 0011's version 2 adds blobs, redaction and a header, which later stages
need).

The trace of `bye.drc` above records `exit` as an event, and its replay ends with status 3, as the
run did:

<!-- ref: matches=bye.json -->
```json
{"drics_trace":1,"drics":"0.9.23","program":"bye.drc","seed":null,"tzdb":"2026f","events":[
  {"call":"print","effect":"Io","args":["bye"],"result":null},
  {"call":"exit","effect":"Io","args":[3],"result":null}
]}
```

The result `()` is written `null`, as in every event whose result is Unit.

[effects.journal.seed]
Since 0.9.14 the header of a trace has two more keys, which a version-1 reader ignores as it ignores
`module`: `seed`, the `--seed` the run was recorded with, or `null`, and `tzdb`, the version of the
embedded tz database (`"2026f"`). A seeded run's trace is the same byte for byte on every run and
engine: the draws are fixed by the seed, and nothing else in the header changes. `time.sleep` is
recorded with its argument and answered at once in a replay, which never waits. Since 0.9.16
`random.token` results are redacted ([effects.journal.secrets]).

<!-- ref: as=die.drc -->
```drics
import std.random

fn main() uses Io, Random {
    print(random.int(1, 6))
}
```

```console
$ drics run die.drc --seed 7 --record die.json
Random is seeded (--seed 7): not for secrets
1
recorded 2 effect call(s) to die.json
```

<!-- ref: matches=die.json -->
```json
{"drics_trace":1,"drics":"0.9.23","program":"die.drc","seed":7,"tzdb":"2026f","events":[
  {"call":"random.int","effect":"Random","args":[1,6],"result":1,"module":"die"},
  {"call":"print","effect":"Io","args":["1"],"result":null,"module":"die"}
]}
```
