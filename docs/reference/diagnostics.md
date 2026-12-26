# 9. Diagnostics

*The Drics Reference, 0.9.15 (this chapter; it was last revised as a whole for 0.9.3, and each release since has updated its rows). Ground truth: every `Diag::error` and `Diag::warning` call in `src/`
(lexer.rs, parser.rs, checker.rs, types.rs, lost.rs, interp.rs, sandbox.rs, journal.rs, props.rs,
prove.rs, modules.rs, manifest.rs, main.rs), rendered by `src/diag.rs`, with the edits of
`Diag::with_edit`; commands in `src/main.rs`, `src/fix.rs`, `src/fmt.rs` and `src/prove.rs`
([tooling.md](tooling.md)). The table in 9.2 lists every code that prototype 0.9.15 reports (first checked
against `target/release/drics` 0.9.3, then for each release's new codes): since 0.9.0, P011, E600 to E616, W600 and W601, and since 0.9.1
E032, which replaces the retired W007. Since 0.9.10 (RFC 0011, stage 1) it also lists E701, E703 and
R702, and the new messages of E002, E101, E102, E600, E613, R006 and R015 are noted in their rows. Since 0.9.11 (RFC 0011, std.json and std.csv) it also lists E704 and R701, and the new texts of E005, E102, E105 and E600. 0.9.12 (std.path and std.fs) adds no code; the new texts of E442, E444, E447, E651 and R015 are noted in their rows. 0.9.13 (std.regex, the JSON decisions) adds E700 and E705; the new texts of E009, E105 and E651 are noted in their rows. 0.9.14 (std.time, std.random and the `Random` label) adds no code; the new texts of E445, E448, E651, E705, R006 and R015 are noted in their rows. 0.9.15 adds P012 (nesting deeper than 1000 levels) and E034 (a function named `__...`, an intrinsic's name), retires L004 (string literals are allowed inside `${...}`), specifies P009, E029 and E030 ([stmt.loop.none], [expr.match.or], [stmt.let.pattern]), and notes the new texts of R015 in its row. 0.9.16 (std.hash and std.crypto) adds W701 and R700, RFC 0011's codes for redacted secrets, brought forward from the HTTP stage for `random.token` and `crypto.password_hash`, and notes the new texts of E651 and R006; `drics mcp`'s `explain` reads this table for every code. 0.9.20 (std.proc and the `Proc` label) adds E702, W700, R709 and R710, and notes the new texts of E440, E444, E651, W701, R015 and R700 in their rows. 0.9.21 (the HTTP server and std.tcp) adds R711, and notes the new texts of E443, E444, E651, E705, W701, R015 and R700 in their rows. Codes added in 0.3 and 0.4 (E027, E028, R014)
are listed, but their chapters are not yet revised; their "Paragraph" column says so.*

Diagnostics are part of the specification (docs/PRODUCTION.md section 2.2): a code's meaning, message
and fix are normative, and a conforming implementation reports the same code for the same mistake.

## 9.1 Form

[diag.form]
Every diagnostic has a severity (error or warning), a stable code, a message, a source position (byte
offset, shown as 1-based line and column, columns counted in characters), zero or more notes, at
most one fix (advice in words) and, since v0.6, at most one machine-applicable edit ([diag.edit]). The
human form shows the fix but not the edit.

<!-- ref: as=form.drc -->
```drics
fn main() {
    let n = 1
    n = 2 // error: E004
}
```

```console
$ drics check form.drc --json
{"diagnostics":[{"severity":"error","code":"E004","message":"cannot assign to `n`: it is not mutable","file":"form.drc","line":3,"column":5,"fix":"declare it with `let mut n = ...`","notes":[],"edit":{"fix_id":"let-mut","edits":[{"line":2,"column":8,"end_line":2,"end_column":8,"replacement":" mut"}]}}]}
```

[diag.human]
The human form is `error[CODE]: message`, then `--> file:line:col`, the source line with a `^` under
the column, then `= note: ...` lines and a `= fix: ...` line.

```console
$ drics check form.drc
error[E004]: cannot assign to `n`: it is not mutable
 --> form.drc:3:5
  |
3 |     n = 2 // error: E004
  |     ^
  = fix: declare it with `let mut n = ...`
```

[diag.json]
With `--json`, diagnostics are one JSON object `{"diagnostics":[...]}`; each item has the keys, in this
order, `severity` (`"error"` or `"warning"`), `code`, `message`, `file`, `line`, `column`, `fix` (the
advice in words, a string or `null`), `notes` (an array of strings) and, since v0.6, `edit` (an object
or `null`, [diag.edit]). In a program of several modules, `file` is the file of the module the
diagnostic is in, as shown under the root ([modules.md](modules.md)). `check --json` prints it to standard output; `run` and `test` print
diagnostics to standard error ([tool.channels]). The two diagnostics about the command line, E444 and
E445, have `null` for `file`, `line` and `column`, and, since v0.7, `"edit":null` like the others
([tool.allow.errors.json]). Some diagnostics have one more key after `edit`: `counterexample` for a
failure found by `--props` or `--prove` ([tool.props.json], [tool.prove.json]), and, since v0.8,
`hole` for E031 ([tool.hole.json]). `drics check --prove --json` adds a key `prove` to the outer
object, after `diagnostics`. A tool should ignore keys it does not know.

[diag.edit]
A diagnostic carries an edit only when the change is mechanical and certain; otherwise `edit` is
`null`, and `fix` alone gives advice. An edit is `{"fix_id":ID,"edits":[...]}`, and each element of
`edits` is `{"line":L,"column":C,"end_line":EL,"end_column":EC,"replacement":TEXT}`: replace the text
from (`line`, `column`) up to, not including, (`end_line`, `end_column`) with `replacement`. Lines and
columns count from 1, columns in characters; an insertion has the end equal to the start. The edits of
one fix do not overlap and are applied together or not at all. `drics fix` applies them
([tool.fix]).

```json
{"fix_id":"let-mut","edits":[{"line":2,"column":6,"end_line":2,"end_column":6,"replacement":" mut"}]}
```

Since 0.9.0, when the program has more than one file (several modules, or one module and its
`drics.toml`), each element of `edits` starts with a key `file`, the file the edit is in, before
`line`; one fix may then edit several files. And an edit that is good but not certain, because it
changes the `pub` signature of a module other than the entry (an E003 `add-uses` there,
[mod.effects.fix]), ends with `"applicability":"likely"`, after `edits`, and the diagnostic gets the
note "the edit changes a `pub` signature of module `M`, so `drics fix` makes it only with `--likely`".
An edit without `applicability` is certain ("machine"). A tool should apply a `likely` edit only when
asked to, as `drics fix --likely` does.

```json
{"fix_id":"add-uses","edits":[{"file":"catalog.drc","line":1,"column":27,"end_line":1,"end_column":27,"replacement":" uses File"}],"applicability":"likely"}
```

[diag.edit.ids]
A `fix_id` names the kind of change and is stable. The ids in 0.9.3 are:

| `fix_id` | Codes | Change | No edit when |
|---|---|---|---|
| `let-mut` | E004 | insert ` mut` after the variable's `let` | the variable is a parameter, a `for` or pattern variable, or a copy captured by a function literal |
| `rename` | E001, E014, E015, E104, E005 | replace a misspelled variable, function, method, type or field name with the one "did you mean" names; for E015, `.set()`, `.put()`, `.add()` or `.store()` with two arguments becomes `.insert()`, and `.add()`, `.append()` or `.push_back()` with one becomes `.push()`; for E104, `.is_ok()` on an Option becomes `.is_some()` (and the like) | two names are equally close, or the name is a field shorthand `R { nme }`, which would rename the field too |
| `add-uses` | E003; since 0.9.1 also E610 in a test | insert ` uses E` after the signature, or `, E` at the end of the `uses` list; for E610, on the test that uses the effect without declaring it ([test.uses], [mod.budget.tests]); since 0.9.0 `likely` when it changes the `pub` signature of a module other than the entry ([mod.effects.fix]); an E003 whose edit would go past a budget is E610 with no edit instead ([mod.budget.calls]) | the return type is a function type, where a new `uses` would belong to it; E610 in a function, whose budget no tool widens |
| `to-float` | E101 | append `.to_float()` to an Int expression where a Float is expected | which side of an operator to convert is a choice, as in `total * n` |
| `float-literal` | E101 | write an Int literal where a Float is expected as a Float literal: `2` becomes `2.0` | |
| `and-operator` | L007 | replace `&&` with `and` | |
| `or-operator` | L007 | replace `\|\|` with `or` | |
| `not-operator` | L007 | since 0.9.0, replace `!` with `not `, with a space before it after a letter, digit or `_` ([lex.punct.rejected]) | |
| `parenthesize-not` | P011 | since 0.9.0, put parentheses around `not x` after `<`, `<=`, `>` or `>=` ([expr.not.after-compare]) | the operand after `not` does not parse |
| `result-patterns` | E101 | since 0.9.0, in a `match` on a Result written with Option patterns, `Some` becomes `Ok` and `None` becomes `Err(_)` ([expr.match.option-result]) | an arm has another pattern, or there are two arms of one kind |
| `option-patterns` | E101 | since 0.9.0, in a `match` on an Option written with Result patterns, `Ok` becomes `Some` and `Err(_)` becomes `None` | as `result-patterns`, or an `Err` arm binds a name |
| `rename-result` | E022 | rename `let result` and its later uses in the block to `res`, or `out` ([stmt.result-reserved]) | both names are taken, `result` is bound again, or a use is a field shorthand |
| `assign-result` | E032 (W007 until 0.9.1) | insert `v = ` before `v.m(...)`, and ` mut` after `v`'s `let` if needed ([stmt.dropped-result]) | the method does not return the receiver's type, or `v` is not a local `let` |
| `write-back` | W008 | since v0.7, insert a line `place = v` after the lost change, where `place` is what `v` was copied from ([stmt.lost-update]) | the variable has more than one lost change, the place's root is not `let mut`, a variable in the place changes in between, or the place is not a variable, field path or simple element |
| `fill-hole` | E031 | since v0.8, replace the hole with the one expression that fits it ([expr.hole.suggest]); `drics fix` applies it only with `--code E031` ([tool.fix]) | there are no candidates, or more than one |
| `move-import` | E604 | since 0.9.0: move the import's line after the last import above it, or to the start of the line of the first declaration ([mod.import]) | the import shares its line with other text |
| `remove-pub` | E614 | since 0.9.0: delete `pub` and the spaces after it ([mod.pub]) | |
| `remove-import` | W600 | since 0.9.0: delete the line of the unused import ([mod.import.unused]) | the import shares its line with other text |
| `rename-import` | E606 | since 0.9.1: insert ` as N_mod` after the import, and rename its uses as a module in the file to `N_mod` ([mod.shadow]) | the import already has `as`, or `N_mod` appears in the file or is an import name |
| `module-name` | E615 | since 0.9.0: replace the full path `shop.cart` before `.x` with the import's name `cart` ([mod.qualified.full]) | |
| `own-module-name` | E616 | since 0.9.0: delete the module's own name and its `.` before one of its items ([mod.qualified.unimported]) | |
| `add-import` | E616 | since 0.9.0: insert the line `import P` after the last import, or at the start of the line of the first declaration ([mod.qualified.unimported]) | no module `P` exists under the root |
| `call-std-function` | E015 | since 0.9.15: rewrite `x.f(a, ...)` as `M.f(x, a, ...)`, where `M` is the name the call's module binds to the standard module that has a public function `f` whose first parameter has `x`'s type | the module is not imported by the call's module, two imported modules have `f`, or the text between `x` and the arguments is not exactly `.f(` (parentheses, spaces) |

Diagnostics whose fix needs a choice, such as the value of a missing `match` arm (E009) or the type of
an empty `Map()` (E102), never carry an edit.

[diag.prefix]
The first letter of a code gives its phase: `L` lexing, `P` parsing, `E` checking (error), `W`
checking (warning), `R` running.

```drics
fn main() {
    let a = 1 & 2 // error: L008
}
```

```drics
fn main() {
    let x = (1
} // error: P001
```

```drics
fn g() -> Int {
    "a" // error: E101
}
```

```drics
fn f() -> Int uses Io { // warning: W001
    1
}
```

```drics
fn main() uses Io {
    let xs = [1]
    print(xs[5]) // runtime error: R005
}
```

[diag.phases]
Lexing and parsing stop at the first error, and then no `E` or `W` diagnostics are reported. The
checker reports all `E` and `W` diagnostics it finds, except that a type error (E101 to E106, and the
type forms of E005) about the same code as an error the checker already reported is left out, and the
same diagnostic is never reported twice ([types.after-errors]). Since v0.6, one error no longer hides
the others in the same function. W001 is not reported when there is any error, and W008
([stmt.lost-update]) is looked for only when there is none. If there is any error, including a hole
(E031), the program does not run. A sandboxed run then reports E440 or E442 before running
([effects.sandbox.static]). A run stops at the first `R` diagnostic. The later phases run only on a
program with no error: `--prove` adds E510 to E513 and W510, W512 and W513 after the check's
diagnostics; `--props` reports one diagnostic per function it fails or skips, after the tests. E444
and E445, about the command line, come before everything, and stop the command. Since 0.9.0, a
program of several modules is checked in three steps, each only if the ones before found no error
([mod.check]): loading (L- and P-codes of every file, and E600, E603, E604, E608, E609, E612, E613 and
E614; E604 and E614 are E-codes that the parser reports, and they stop the parsing of their file like
a P-code), resolving (E601, E602, E605, E606, E607, E615, E616 and W600), and the checker on the
merged program, followed by the budgets (E610, E611, W601). So one error in loading or resolving
hides every type and effect error of every module.

[diag.exit]
`check`, `run`, `test`, `replay` and `capabilities` exit with status 0 on success and 1 on any error,
runtime error, failed test or property, sandbox rejection (E440, E442), `main` returning `Err`, or,
for `check --prove`, a counterexample or impossible `requires` (E510 to E513). Warnings alone do not
cause failure. Bad command-line usage, an unreadable grant (E444), an unusable trace (E445) or an
unreadable file exits with 2. `drics fix` and `drics fmt` have their own rules ([tool.fix.write],
[tool.fix.check], [tool.fmt.check], [tool.fmt.safe]); all are listed in [tool.exit].

## 9.2 Every code

"Fix" says whether the diagnostic carries a machine-readable `fix` (always, sometimes, or never).
Codes with more than one distinct meaning are marked **multi** and discussed in 9.3.

| Code | Sev. | Paragraph | Message (as in the source) | Fix |
|---|---|---|---|---|
| L001 | error | [lex.int.range] | integer literal `N` does not fit in Int (64-bit signed) | never |
| L002 | error | [lex.str], [lex.str.interp.unterminated] | unterminated string / unterminated `{` in string (**multi**) | always |
| L003 | error | [lex.str.escape] | unknown escape `\c` | always |
| L004 | retired | [lex.str.interp.nested] | (until 0.9.14: a string literal cannot appear inside `${...}` interpolation; since 0.9.15 a string literal is allowed there, so L004 is never reported; the code is not reused) | — |
| L005 | error | [lex.str.interp.empty] | empty `{}` in string | always |
| L006 | retired | [lex.str.brace] | (v0.2: unmatched `}` in string; never reported since v0.3, and the code is not reused) | — |
| L007 | error | [lex.punct.rejected] | Drics uses `and`/`or`/`not`, not `&&`/`\|\|`/`!` | always; edit `and-operator`, `or-operator` or, since 0.9.0, `not-operator` |
| L008 | error | [lex.punct.unknown] | unexpected character `c` | never |
| L009 | error | [lex.float] | since 0.9.9: exponents are not supported in Float literals: `N` | when the value fits ("write V", or "write the number out in full, without `e`" for more than 40 characters); else the note "the value does not fit in a Float" |
| P001 | error | [stmt.toplevel], [lex.unit], [test.decl] and every other syntax error | expected X, found Y | never, except since 0.9.9 for a missing `,` between enum variants ("expected `,` or `}` after the variant, found `B`"; fix "add `,` after `A(Int)`") |
| P002 | error | [stmt.toplevel] | `let` is not allowed at the top level: ... no global variables | always |
| P003 | error | [fn.param] | parameter `p` needs a type | always |
| P004 | error | [test.decl] | a test name cannot use `{...}` interpolation | never |
| P005 | error | [stmt.assign] | can only assign to a variable, a field or a list element | never |
| P006 | error | [expr.compare.chain] | comparisons cannot be chained | always |
| P007 | error | [expr.match.pattern] | a string pattern cannot use `{...}` interpolation | never |
| P008 | error | [fn.decl.nested], [expr.lambda] | a named function `f` cannot be declared inside a block | always |
| P009 | error | [stmt.loop.none] | Drics has no `loop` statement | always ("write `while true { ... }`, and leave it with `break` or `return`") |
| P010 | error | [stmt.for.tuple] | since 0.8.1: a `for` loop variable must be a name or a tuple of names and `_`: this pattern may not match every item | always ("loop over the items and `match` each one: ...") |
| P011 | error | [expr.not.after-compare] | since 0.9.0: `not` cannot follow `<` without parentheses (also `<=`, `>`, `>=`) | always ("put the `not` in parentheses: `a < (not b)`"); edit `parenthesize-not` |
| P012 | error | [syntax.nesting] | since 0.9.15: the code nests more than 1000 levels deep here | always ("give the inner parts names with `let`, or move them into functions; a long chain such as `a + b + ...` counts one level for each operand: add up a list instead") |
| E001 | error | [expr.var], [stmt.assign.unknown], [builtins.fn.not-values] | unknown variable `x` | sometimes ("did you mean", or "built-in functions are not values"); edit `rename` when one name is closest |
| E002 | error | [expr.call.arity], [expr.method.unknown], [enum.ctor], [enum.unit], [enum.pattern] | `f` takes N argument(s), but M were given / variant `V` holds N value(s) ... (**multi**) | sometimes (bare variant only; functions carry a signature note) |
| E003 | error | [effects.missing], [effects.fn-value.call], [effects.fn-methods], [effects.var.call] | OWNER calls F, which uses effect `E`, but OWNER does not declare it | always; edit `add-uses` unless the return type is a function type |
| E004 | error | [stmt.assign.mut], [stmt.assign.compound], [expr.method.mutating], [expr.lambda.capture] | cannot assign to / call `.m()` on `x`: it is not mutable / a function literal gets a copy of it, which cannot change | always; edit `let-mut` for a `let` variable |
| E005 | error | [types.unknown], [types.bounds], [types.record.field], [expr.struct.fields], [enum.no-struct] | unknown type `T` / unknown bound `B` / type `T` has no field `f` / a tuple of N values has no element `.i` / `X` has no field `f` / missing field(s) ... in `T` (**multi**) | sometimes ("did you mean", or "`f` is a method: write `.f()`"); edit `rename` for a type or field name when one is closest |
| E006 | error | [fn.contract.pure], [effects.contract] | contracts must be pure, but F uses effect `E` / `.m()` changes its value | sometimes (effect form only) |
| E007 | error | [expr.try.context], [test.try] | `?` can only be used in a function that returns Result or Option, not in ... | always |
| E008 | error | [fn.ensures.result] | `result` can only be used in an `ensures` clause | never |
| E009 | error | [expr.match.exhaustive], [enum.exhaustive] | this `match` does not cover every case: `P` is missing; since 0.9.13 the check covers nested patterns (a pattern matrix: `Ok(Some(x))`, `Ok(None)` and `Err(_)` cover a `Result<Option<T>, E>`, programs/DOGFOOD.md F17), and `P` is the first missing case in declaration order, nested where it must be (`Ok(None)`, `(true, Some(Dot))`), with `_` for the rest and a tuple of `_` shown as `_` | always |
| E010 | error | [effects.unknown], [types.fn.effects], [effects.var.where] | unknown effect `E` | sometimes (the `uses` form always has a note listing effects) |
| E011 | error | [types.record.redefine], [fn.decl.unique], [fn.param], [test.unique], [expr.struct.fields], [enum.decl.names], [enum.variant.global], [expr.lambda] | defined twice / built-in cannot be redefined / appears twice / given twice / already defined in enum ... (**multi**); since 0.9.2 a function may shadow a built-in function other than `Ok`, `Err`, `Some`, `Map` and `Heap`, and that is not E011; since 0.9.0 the duplicates are counted within one module | sometimes |
| E012 | error | [types.args], [types.record.no-args], [types.fn], [enum.decl.names] | `T` takes N type argument(s), but M were given / type `T` does not take type arguments / `Fn` needs its parameter types (**multi**) | sometimes (built-in and `Fn` forms) |
| E013 | error | [fn.main.params], [fn.main.call] | `main` cannot take parameters / `main` cannot be called from code (**multi**) | sometimes (parameter form only) |
| E014 | error | [expr.call.unknown] | unknown function `f` | sometimes; edit `rename` when one name is closest |
| E015 | error | [expr.method.unknown] | unknown method `.m()` | sometimes: "did you mean `.m()`?"; since v0.6, for `.set()`, `.put()`, `.add()` or `.store()` with two arguments "did you mean `.insert()`? `.insert(key, value)` adds to a Map", and for `.add()`, `.append()` or `.push_back()` with one "did you mean `.push()`? `.push(value)` adds to the end of a List"; or "`f` is a function: call it as `f(value, ...)`"; edit `rename`; since 0.9.15, when a standard module has a public function `f` whose first parameter has the receiver's type: "`f` is a function of `std.M`, not a method: call `M.f(x, ...)`" (with "(after `import std.M`)" for a module the file does not import, and every such module named), edit `call-std-function` |
| E016 | error | [stmt.assign.root], [expr.method.mutating] | cannot assign to / call `.m()` on this expression | always |
| E017 | error | [test.return] | `return` cannot be used in a test | never |
| E018 | error | [fn.ensures.return-type] | OWNER has an `ensures` clause but no return type | always |
| E019 | error | [stmt.break.outside], [expr.lambda.rules] | `break` / `continue` can only be used inside a `for` or `while` loop | always |
| E020 | error | [stmt.return.contract], [fn.contract.pure] | `return` cannot be used in a contract | always |
| E021 | error | [stmt.return.no-type], [fn.return.none] | OWNER has no return type, so `return` cannot give a value | always |
| E022 | error | [stmt.result-reserved], [fn.ensures.result] | since v0.6: `result` cannot be a variable name: it is reserved for `ensures`, where it names the function's return value | always ("choose another name, such as `res` or `out`"); edit `rename-result` for a `let` |
| E023 | error | [effects.var.where], [types.fn.effects], [enum.decl.payload] | effect variable `e` is not used by any parameter / can only be used in a function's signature (**multi**) | always |
| E024 | error | [enum.pattern] | unknown variant `V` | sometimes (otherwise a note) |
| E025 | error | [effects.fn-type.fit], [enum.ctor.fn] | WHAT has type `T`, which does not allow effect `E` | always |
| E026 | error | [enum.decl.empty] | enum `E` has no variants | always |
| E027 | error | [enum.variant.case] (0.3; paragraph not yet revised) | variant `x` must start with an uppercase letter | always |
| E028 | error | [types.map.keys] | map keys must be Int, Str, Bool or BigInt, not `T` (BigInt since 0.9.1) | always ("use a Str or Int key, such as the value's name or id") |
| E029 | error | [expr.match.or] | `x` is bound in one alternative of a `\|` pattern | always ("alternatives joined by `\|` cannot bind names: use `_`, or write a separate arm") |
| E030 | error | [stmt.let.pattern] | a `let` pattern must always match | always ("use `if let` or `match` for a pattern that may not match") |
| E031 | error | [expr.hole], [expr.hole.type], [expr.hole.suggest] | since v0.8: hole `?x` needs a value of type `T` / hole `?x`: a value is missing here; nothing fixes its type yet / hole `?x`: code is missing here; its value is not used (`_` for a bare `_`) | always ("fill it with `c`", "fill it with one of ...", or "replace it with an expression ..."); notes: the effects allowed, the names in scope, "a program with a hole does not run"; the JSON `hole` object; edit `fill-hole` when there is exactly one candidate |
| E032 | error | [stmt.dropped-result] | since 0.9.1 (it was W007): the result of `.m()` is thrown away: it returns a new value and changes nothing / the result of `f` is thrown away: a function without `uses` only returns a value | always ("assign it: `v = v.m(...)`" or "use the result, as in `let x = ...`, or remove the line"); edit `assign-result` for `v.m()` on a local `let` when `m` returns the receiver's type |
| E033 | error | [effects.fn-value.join] | since 0.9.8 (decision 3A, F-07): WHAT does not allow effect `E`, but here it meets a function type that uses it (WHAT is "the type `T` of parameter `p` of `f`", "the type `T` of parameter `p` of this function literal", "the parameter type `T` in `U`", "the return type `T` of `f`", "the type `T` of field `x` of `R`", "the type `T` in variant `V`", since 0.9.17 "the type argument `T` of `R<T>`" ([types.generic.invariant], F-17) or "the return type `T` of this function literal") | always (in a type argument of a record or enum, since 0.9.17: note "the type arguments of a record or enum must match exactly, effects included: ...", fix "write the same `uses` in both type arguments, or build the value where it is used, so its type arguments are inferred there"; in argument position: "write the same `uses` on both function types, or keep these functions apart: one list, map, branch, field or variable holds values of one type"; in the type of a parameter, a field, a variant's payload or a function's result, where a value is given: "add `uses E` to the function type there, or give it only functions without effect `E`") |
| E034 | error | [fn.decl.reserved] | since 0.9.15: `__x` is a reserved name: names that start with `__` belong to the standard library's intrinsics | always ("rename the function, for example to `x`") |
| E101 | error | [types.static], [types.no-conversions], [types.try], [types.empty], [types.generic.check-once] and every place a type is expected | expected `X`, found `Y` / expected `Int` or `Float`, found `Y` / since 0.9.0, for a `match` that mixes up Option and Result ([expr.match.option-result]), this value is a `Result<T, E>`, not an `Option`, so it is never `Some` or `None` (and the converse) | sometimes (`.to_float()`, `.to_int()`, `.to_str()`, `.parse_int()`, `Some(x)`, `Ok(x)`, `.unwrap_or(...)`, `?`, `.map_err(...)`, `.ok_or(...)`, `.ok()`, and since 0.9.1 `big(n)`); edit `to-float` or `float-literal` where a Float is expected, and since 0.9.0 `result-patterns` or `option-patterns` |
| E102 | error | [types.empty], [builtins.fn.heap], [types.bound.data] | cannot infer the type of `m` (a `Map()`, or since 0.9.1 a `Heap()`, or since 0.9.10 a `Set()`); since 0.9.11 also cannot infer the type `T` of `json.decode` (note "`decode` gives a value of any `Data` type, and nothing here says which") | always (add a type; for `json.decode`, "add a type: `let order: Order = json.decode(text)?`") |
| E103 | error | [types.fn.call], [expr.call.value] | `T` is not a function | never (a note) |
| E104 | error | [types.methods], [builtins.method.bigint], [builtins.method.or_err] | `T` has no method `.m()` | sometimes ("did you mean" among that type's methods; since 0.9.1, `.or_err()` on an Option suggests `.ok_or()`, and `.ok_or()` on a Result `.or_err()`); edit `rename` when one is closest |
| E105 | error | [types.bound.eq], [types.bound.eq.enum], [types.bound.ord], [types.bound.key], [types.bound.call], [types.bound.decl], [types.bound.rec], [types.map.keys] | since 0.9.17 a bound of a record or enum is decided on its instantiated type, coinductively ([types.bound.rec], F-17), and when that meets ever larger type arguments the note is "deciding it meets ever larger type arguments of a recursive type: the checker expands at most 64 records and enums inside one another (20000 in all, with at most 2000 types in their arguments), and answers no past that", with the fix "where the type refers to itself, give it the same type arguments, such as `R<A>` inside `R<A>`"; `T` does not support OP: it is not `B` / `T` does not support `P: B` in `f`: it is not `B`; since v0.6 also for a type argument of a record or enum, `T` does not support `P: B` in `Box`: it is not `B`; since 0.9.1 also `T` does not support heap items: it is not `Ord` ([types.heap]); since 0.9.8 for an enum with a variant that holds a function (decision 2A); since 0.9.11 `T` does not support `T: Data` in `json.decode`: it is not `Data` ([types.bound.data]), with the notes "the `Data` types are ..." and "`R.f` has type `X`, which has no JSON form"; since 0.9.13 an opaque type (`regex.Regex`) has none of `Eq`, `Ord`, `Key` and `Data`, and the note on `==` reads "functions, values that hold functions, and opaque values such as `regex.Regex` cannot be compared" (it read "functions, and values that hold functions, cannot be compared") | sometimes ("add the bound" for a type parameter; for such an enum, "a variant of `E` holds a function: tell the variants apart with `match` or `if let` instead"; otherwise a note) |
| E106 | error | [types.generic.args] | wrong number of type arguments for `T`: it takes N, but M were given / a type parameter takes none | sometimes ("write it like ...") |
| E107 | error | [types.positive] | since 0.9.25 (F-11, option 1): `T` refers to itself inside a function argument (`f: Fn(T) -> Bool`), so a call through `f` could loop forever without `Div`; note on strict positivity | always ("pass an id or a smaller type instead of `T`, or make it a generic parameter") |
| W001 | warning | [effects.unused], [effects.net] | OWNER declares `uses E` but nothing in it needs E | always |
| W002 | warning | [effects.duplicate] | effect `E` is listed twice | never |
| W003 | warning, **retired except as a fallback** ([diag.w003]) | [effects.unknown-call] | cannot tell which effects F has, so they are checked only when the program runs | always |
| W004 | warning | [stmt.unused] | this value is computed but never used | always |
| W005 | warning | [lex.str.old-interp] | `{x}` is plain text: interpolation is written `${x}` | always |
| W006 | warning | [types.empty] | nothing says what `xs` holds, so it is a `List<Unit>` | always (add a type) |
| W007 | retired | [stmt.dropped-result] | (v0.6 to 0.9.0: the result of a call is thrown away; since 0.9.1 that is the error E032, and W007 is never reported; the code is not reused) | — |
| W008 | warning | [stmt.lost-update] | since v0.7: `v` is changed at line N but never used afterwards: Drics values are copies, so this change is lost | always ("write it back: `place = v`", or "use `v` after changing it, or change the original directly"); edit `write-back` when certain |
| E270 | error | [mod.grant], [mod.grant.check] | since 0.9.25: dependency `K` uses `E` in fn `f` (module `M`), but drics.toml grants it nothing / only `A` (or `P`'s drics.toml); the grant of `K` allows `E`, which the package's `effects` does not (drics.toml, line N) | always, no edit ("choose another package, or, after reviewing it, add `E` to `\"K\"` in [grants] yourself: no tool widens a grant" / "remove `E` from the grant, or add it to `[package] effects`") |
| E271 | error | [mod.lock.e271] | since 0.9.25: `K` V uses `E`, which it did not when drics.lock was written / which W did not | always, no edit ("keep the code drics.lock was written for, or review the change and run `drics update <file.drc> K`, which records it"); notes: the new function and its call path, what the lock records |
| E274 | error | [mod.grant] | since 0.9.25: drics.toml: the grant `\"K\"` names no dependency / the grant of `K` names an unknown effect `E` / the grant `G` of `K` is narrowed, which is not supported yet / the grant of `K` must be a list of effects | always ("did you mean ...") |
| E275 | error | [mod.vendor], [mod.vendor.check], [mod.git.cache] | since 0.9.25: `K@V`: vendor/K@V does not match its hash in vendor/drics-vendor.lock / vendor/drics-vendor.lock cannot be read: WHY / vendor/ does not match drics.lock: WHAT / `K@V`: the copy of URL at REV in the cache does not match its hash in drics.lock ("delete that directory and run the command again to fetch it; if it repeats, report it") | always ("run `drics vendor` again from the sources, and review the difference") |
| E276 | error | [mod.lock.locked] | since 0.9.25: `--locked`: drics.lock is missing / would change (CHANGES) | always ("run the command without `--locked`, review drics.lock and commit it") |
| E278 | error | [mod.audit] | since 0.9.25: `K@V` is blocked (ID): REASON (`K@V (COMMIT7)` for a git package), at the advisory in the advisory file; note "a blocked version is malware or leaks a secret: do not build or run it"; `drics audit` exits 1 | always ("move `K` to F or later, or remove the dependency", or "remove the dependency `K`") |
| E280 | error | [mod.vendor], [mod.offline] | since 0.9.25: `K` is not in vendor/, which builds read dependencies from / `K` (URL at REV) is not in the cache, and this command does not use the network ("run `drics fetch FILE` with the network, or `drics vendor`") | always ("run `drics vendor` to copy it in, or remove vendor/ to read it from its `path`") |
| E281 | error | [mod.grant] | since 0.9.25: dependency `K` has no entry in `[grants]` | always, with the edit `add-grant` (adds `\"K\" = []`, which grants nothing) |
| E282 | error | [mod.dep], [mod.dep.source] | since 0.9.25: drics.toml: malformed version `V` for `K` / the dependency `K` has no source / has more than one source / unknown key `k` in the dependency `K` / the dependency `K` must be a version or an inline table / the `path` of the dependency `K` must be a non-empty string; the package at `D` is named `N`, not `K`; the git URL `U` of the dependency `K` is refused: WHY / `rev` in the dependency `K` goes with `git` / `K` comes from git, so its dependency `L` must come from git too, not from a `path` ([mod.git]) | always |
| E284 | error | [mod.git] | since 0.9.25: drics.toml: the git dependency `K` must name a full 40-digit commit in `rev`: `rev = "R"` is not a full commit: tags and branches can be moved, and a short commit can match more than one / a `tag` can be moved / a `branch` can be moved / it has no `rev` | always ("find the commit with `git ls-remote URL`, and write `rev = \"<40 hex digits>\"`") |
| E286 | error | [mod.dep] | since 0.9.25: the package at `D` is imported under two names, `A` and `B` | always ("use one name for it") |
| E288 | error | [mod.semver] | since 0.9.25: version V is too small: CHANGE is a major/minor/patch change, which needs N or later (for 0.y.z, the minor counts as the major); note "C change(s) since NAME OLD; `drics semver` lists them all" | always (`version = "N"`) |
| E289 | error | [mod.lock.archive] | since 0.9.25: cannot pack the package `K` at `D`: WHY (a symbolic link, a bad path, two names differing by case, over the size limit) | always ("rename or remove the file") |
| E440 | error | [effects.sandbox.static] | this program needs `E`, which this run does not grant | always (re-run with the grant, or remove the call); notes: the call path and the grants Since 0.9.19 also `drics test` without `--allow` or `--fakes`, for a test that reaches `Net`: "this test needs `Net`, which `drics test` does not grant unless asked" (notes: "`Net` is used by: PATH" and "`drics test` is hermetic: a test that passes only while a live service answers is a flaky test"; fix "answer the calls from a recorded trace with `--fakes <trace.json>`, or grant the hosts with `--allow`, as in `--allow Io,Net:127.0.0.1:8080`") Since 0.9.20 also a test that reaches `Proc`: "this test needs `Proc`, which `drics test` does not grant unless asked" (notes "`Proc` is used by: PATH" and "`drics test` is hermetic: a test that passes only where a program is installed is a flaky test"; fix "answer the calls from a recorded trace with `--fakes <trace.json>`, or grant the programs with `--allow`, as in `--allow Proc:git,File:.`") |
| E442 | error | [effects.sandbox.literal-paths] | the path `P` at line N is outside the granted `File` paths `G`; since 0.9.12 also for the path arguments of `std.fs`, and with `File.read:` or `File.write:` grants `G` lists every grant in full and the message ends " (reading)" or " (writing)" | always (change the path, or grant its resolved form; `File.read:REAL` or `File.write:REAL` with narrow grants) |
| E443 | error | [effects.sandbox.literal-urls] (RFC 0007, RFC 0011 3.3) | since 0.9.19: the URL at line N goes to `H:P`, which is outside the granted `Net` hosts `G` (a literal URL given to `http.get`, or as the second argument of `http.request`); note "`http.get` would be denied at run time (R015)" | always ("change the URL, or grant it with `--allow Net:H:P`") Since 0.9.21 also a literal listen address given to `http.serve` (or `serve_with`, `serve_state`, `serve_state_with`) or `tcp.listen` that no `Net.listen:` grant covers ([effects.sandbox.listen]): "the listen address `A` at line N is outside the granted `Net.listen` addresses `G`", or with no such grant "the listen address `A` at line N needs a `Net.listen:` grant, and this run grants none"; note "`F` would be denied at run time (R015)"; fix "change the address, or grant it with `--allow Net.listen:PORT`" (or `Net.listen:ADDR:PORT` off loopback) |
| E444 | error | [tool.allow.errors] | the sandbox policy has an unknown key or effect `X` | always ("did you mean", the list of effects, or how to narrow; since 0.9.12, for `File.read` or `File.write` without a path, "name a path after `File.read:`, as in `File.read:./data`; to grant every path, write `File.read:/`") Since 0.9.19 the narrowing list reads "only `File:path`, `File.read:path`, `File.write:path`, `Net:host`, `Net:host:port` and `Env:key` can", and a `Net:` grant whose host or port cannot be read is E444 with the fix "...; write `Net:HOST` or `Net:HOST:PORT`, as in `Net:api.example.com:443` or `Net:[::1]:8080`" Since 0.9.20 the narrowing list reads "only `File:path`, `File.read:path`, `File.write:path`, `Net:host`, `Net:host:port`, `Env:key` and `Proc:program` can", and a `Proc:` grant whose program is not found on `PATH` ("`P` was not found on PATH"), is not an executable file ("`P` is not an executable file") or is a relative path ("the program `P` is a relative path, which would depend on the current directory") is E444 with the fix "WHY; write `Proc:NAME` for a program on PATH, or `Proc:/absolute/path`, as in `Proc:git` or `Proc:/usr/bin/git`" Since 0.9.21 also a `Net.listen:` grant whose scope is not `PORT` or `ADDR:PORT` (an IP address or `localhost`; port 0 to 65535); the fix says "write `Net.listen:PORT` for loopback, or `Net.listen:ADDR:PORT` for one address" |
| E445 | error | [tool.trace.errors] | since v0.7: cannot use the trace `P`: WHY; since 0.9.14 WHY may be "its `seed` is `X`, and a seed is a whole number from 0", "its `seed` is not a number or null", or, for `drics replay --seed N`, "it was recorded with --seed K, and this replay asks for --seed N" ("without --seed" when it had none) | always ("give the path of a file written by `drics run --record`", or "record it again with ...") |
| E446 | error | (RFC 0012) | since 0.9.5: MCP: `P` is outside the server's root `R` (after `..` and symbolic links are resolved) | none |
| E447 | error | (RFC 0012) | since 0.9.5: MCP: `T` would change files; the server was started read-only. Since 0.9.12 also for a program that calls a `std.fs` function that changes files (note "the program calls `fs.make_dir` at FILE:LINE"), and for a `File.write` grant | always (restart with `--write`, or use the returned diff) |
| E448 | error | (RFC 0012) | since 0.9.5: MCP: `E` cannot be granted through the MCP server (`Net`, `Env`, `Unsafe` never; nothing beyond `Io` and `File` under the root, and since 0.9.14 `Random`, always seeded; the fix says "the MCP server grants only `Io` (captured), `File` under its root and `Random` (seeded)") | always (a person can run it with `drics run --allow`) |
| E510 | error | [fn.contract.prove.obligations], [fn.contract.prove.replay] | since v0.8 (`--prove`): `f` does not always ensure `Q` | always ("replay with `drics check FILE --prove --only f`"); notes: confirmed by running, the arguments and result, the path; JSON `counterexample` |
| E511 | error | [fn.contract.prove.obligations] | since v0.8 (`--prove`): this call can break the precondition `P` of `g` | always ("check that the arguments satisfy `P` before the call (here `p` is `a`), or require it of `f`"); notes as E510, and the replay command; JSON `counterexample` |
| E512 | error | [fn.contract.prove.obligations] | since v0.8 (`--prove`): the `requires` clauses of `f` can never all hold | always ("remove or weaken one") |
| E513 | error | [fn.contract.prove.obligations] | since v0.8 (`--prove=safety`): this may fail at run time: division by zero | always ("check that `d` is not 0 first, or add `requires d != 0`"); notes as E511; JSON `counterexample` |
| W277 | warning | [mod.audit] | since 0.9.25: drics.lock uses yanked `K@V` (ID): REASON | always ("run `drics update` for `K`", with ", to F or later" when the advisory names the fix) |
| W278 | warning | [mod.audit] | since 0.9.25: `K@V` has a known vulnerability `ID`: REASON | always (as W277) |
| W279 | warning | [mod.grant.unused] | since 0.9.25: the grant of `K` allows `E`, which it does not use | always ("narrow the grant to `\"K\" = [...]`") |
| W500 | warning | [fn.contract.props.skip] | since v0.7 (`--props`): `f` was not property-tested: parameter `p` has type `T`, which has no generator | always |
| W501 | warning | [fn.contract.props.skip] | since v0.7 (`--props`): no generated input satisfies the `requires` of `f` | always ("check the precondition; it may be impossible") |
| W502 | warning | [fn.contract.props.skip] | since v0.7 (`--props`): `f` was not property-tested: it uses `E`, which `--props` does not fake yet | always |
| W510 | warning | [fn.contract.prove.results] | since v0.8 (`--prove=verbose`): `P` was not proved (unknown / outside what --prove handles), so it is checked at run time | never (a note gives the reason) |
| W512 | warning | [tool.prove.no-solver] | since v0.8 (`--prove`): z3 was not found, so no contract was proved; since 0.8.1 at the first obligation, not at 1:1 | always ("install z3, or set `DRICS_Z3` to the solver's path") |
| W513 | warning | [tool.prove.no-solver] | since v0.8 (`--prove`): the solver failed on N obligation(s), so they are checked at run time; since 0.8.1 at the first obligation, not at 1:1 | always ("check that `DRICS_Z3` or `z3` on PATH is z3 4.8 or later") |
| E600 | error | [mod.import.missing] | since 0.9.0: cannot find module `P`: there is no file `F` under `ROOT`; since 0.9.10 also cannot find module `std.x`: the standard library has no module `x` (fix "did you mean `import std.M`?", note "the standard modules are `std.hex`"; since 0.9.11 "`std.base64`, `std.csv`, `std.hex`, `std.json`") Since 0.9.25 also cannot find the package `K`: there is no directory `D` / `D` has no drics.toml, so it is not a package, and cannot find module `K`: the package `K` has no `lib.drc`, which `import K` loads ([mod.dep]); cannot fetch the package `K` from URL at REV: WHY ([mod.git.cache]). | always ("did you mean `import M`?", or for an item "write `import M`, and use `m.item`" with the note "an import names a module, never an item of one", or a note listing the modules under the root); never an edit |
| E601 | error | [mod.resolve] | since 0.9.0: module `P` has no `X` | sometimes ("did you mean `m.Y`?" among its public items; otherwise a note listing them, or that it has none of this kind; for `m.import.x`, the note "a module's imports are not re-exported: ..."); never an edit |
| E602 | error | [mod.pub.private-use] | since 0.9.0: fn / type / enum / variant `X` is private to module `P` | always ("make it public: `pub KIND NAME` in FILE, line N"); never an edit |
| E603 | error | [mod.cycle] | since 0.9.0: these modules import each other: a → b → a | always ("move what both need (here `X`) into a new module, such as `model`, and import it from both"); notes: the other imports of the ring; never an edit |
| E604 | error | [mod.import] | since 0.9.0: `import` must come before the first declaration (reported by the parser) | always ("move `import P` to the top of the file"); edit `move-import` when the import is alone on its line |
| E605 | error | [mod.import.name] | since 0.9.0: two imports bind the name `N`: `P1` and `P2` / module `P` is imported twice | always ("add `as NAME` to one of them, as in `import P2 as S_N`" / "delete the repeated line"); never an edit |
| E606 | error | [mod.shadow] | since 0.9.0: `N` is the imported module `P`, and also a function / type / parameter of fn `f` / variable of fn `f` / loop variable of ... / pattern variable of ... in this file; since 0.9.1 for a local only where it is used with `.` | always ("rename the parameter, or `import P as N_mod`"); notes "an import name has one meaning in its whole file, so `m.x` always reads the same" and, for a local, "`N.…` is used where both are visible, so it could mean either; ..."; since 0.9.1 edit `rename-import` when the import has no `as` and `N_mod` is not in the file |
| E607 | error | [mod.pub.leak] | since 0.9.0: `pub KIND NAME` mentions the private KIND2 `X` in its PLACE (parameter `p` / return type / `requires` / `ensures` / field `f` / variant `V`) | always ("make `X` public: `pub KIND2 X`"); note "code that imports `P` must be able to name everything in the interface of `NAME`"; never an edit |
| E608 | error | [mod.import.bad-name] | since 0.9.0: `S.drc` is not a valid module name: names are lowercase letters, digits and `_`, and not a keyword | always ("rename it to `s.drc`, and import it as `s`"); never an edit |
| E609 | error | [mod.entry] | since 0.9.0: module `P` declares `main`, so it is a program and cannot be imported | always ("move the code you need into a module without `main`, and import that module from both"); note "`fn main` is at FILE line N" |
| E610 | error | [mod.budget.rule], [mod.budget.calls], [mod.budget.tests] | since 0.9.0: module `P` may not use effects (drics.toml, line N) / may only use `A`, `B` (drics.toml, line N) / ... (the package's `effects`, drics.toml line N), but WHAT uses `E` (WHAT: fn `f`, the parameter `p` of fn `f`, the return type of fn `f`, a function literal in fn `f`, a `let` in fn `f`, the field `x` of type `T`, the variant `V` of enum `E`) / but fn `f` calls `g`, which uses effect `E` / but test "t" calls `g`, which uses effect `E` | always ("keep the `E` code out of `P`: do it in a module that may use `E` (here ...) and pass the value in. Changing the budget is a change to drics.toml, which the owner of the package reviews"; note "`E` is used by: CHAIN" for a function); no edit, except, since 0.9.1, in a test: fix "add `uses E` to the test: tests may use effects their module may not, but must declare them" and edit `add-uses` |
| E611 | error | [mod.budget.ceiling] | since 0.9.0: the budget of `PAT` allows `E`, which the package's `effects` does not | always ("remove `E` from the budget, or add it to `[package] effects`") |
| E612 | error | [mod.manifest] | since 0.9.0: drics.toml: unknown table `[t]` / unknown key `k` in `[package]` / there is no `[package]` table / `[package]` has no `name` (`version`) / bad package name `s`: ... / bad version `v` / bad module pattern `p` / unknown effect `E` / `k` is given twice / `k` must be under a table, such as `[package]` / the value of `k` must be a string or a list of strings / `name` must be a string / `effects` must be a list, such as ["Io", "File"] / the budget of `p` must be a list of effects, such as [] or ["File"] / expected `key = value` / expected `=` after `k` / unexpected text after the value / since 0.9.9, TOML syntax error in the value of `k`: expected `,` or `]` after a list item, found `c` (the list is not closed / the string is not closed on its line / the inline table is not closed on its line / unexpected `c` in a list / unexpected `c` / there is no value after `=`), which before was "the value of `k` must be a string or a list of strings" / cannot read F: WHY / dependencies are not supported yet (`d`) (**multi**, one meaning) Since 0.9.25 the `[dependencies]` entry is read ([mod.dep.source]): registry dependencies / git dependencies are not supported yet (`K`) until the fifth step ([mod.git]); bad dependency name `K`; two different packages are imported as `K`. | sometimes ("did you mean", "write a semantic version, such as \"0.1.0\"", always for a TOML syntax error ("remove the stray `\"`", "add `,` between the items of the list", "add `]` at the end of the list", "add a closing `\"`", ...), "write a module path ...", "add `[package]` ...", "remove the entry, or copy the module's files under the root") |
| E613 | error | [mod.builtins] | since 0.9.0: `N` is both a local module and a standard-library module / `N` is a standard-library module, which this prototype does not have yet; since 0.9.10 also `std` is both a local module and the standard library (a `std` directory or `std.drc` under the root) Since 0.9.25 also `K` is both a dependency and a local module ([mod.dep]). | sometimes ("rename the local module, such as `my_N`, so `import N` has one meaning"; otherwise the note "the names http, sql and ui are reserved for the standard library (RFC 0003)") |
| E614 | error | [mod.pub] | since 0.9.0: `pub` cannot be used on a test / `pub` cannot be used on `main` (reported by the parser) | always ("remove `pub`"); edit `remove-pub` |
| E615 | error | [mod.qualified.full] | since 0.9.0: after `import P`, the module is called `N` | always ("write `N.x`"); edit `module-name` |
| E616 | error | [mod.qualified.unimported] | since 0.9.0: `P` is not an imported module / `P` is this module: write `x` without the module name | always ("add `import P` at the top of the file" / "write `x`"); edit `add-import` when the module's file exists under the root, `own-module-name` |
| E617 | error | [mod.budget.tests] | since 0.9.4: test `t` uses `E`, which the package's `effects` does not allow (drics.toml, line N) | always ("remove `E` from the test's `uses`, or add it to `[package] effects` in drics.toml"); no edit |
| E650 | error | (RFC 0010) | since 0.9.5: `drics build` needs a C compiler, and none was found | always (install steps per system; `DRICS_CC`; `drics run` needs none); no edit; exit 2 |
| E651 | error | (RFC 0010) | since 0.9.5: `drics build` does not support CONSTRUCT yet; since 0.9.9, one E651 names every construct outside the subset, in the order of the text: the first in the message, the next ten in notes ("CONSTRUCT, at FILE:LINE:COL", after "it also does not support N more construct(s) of this program:"), then "and N more". Since 0.9.12, each call of a `std.fs` function is the construct "`fs.F` (std.fs needs the `File` sandbox, which native code does not have)", at the call; since 0.9.13 each call of a `std.regex` function is "`regex.F` (std.regex needs the `regex` crate, which native code does not link)"; since 0.9.14 each call of a `std.time` function is "`time.F` (std.time needs the `jiff` crate and the clock's journal, which native code does not have)" and of a `std.random` function "`random.F` (std.random needs the `Random` journal and `--seed`, which native code does not have)"; since 0.9.16 of a `std.hash` function "`hash.F` (std.hash needs the `ring` crate, which native code does not link)" and of a `std.crypto` function "`crypto.F` (std.crypto needs the `ring` and `argon2` crates, which native code does not link)"; since 0.9.19 of a `std.http` function "`http.F` (std.http needs the `Net` sandbox, the `rustls` crate and the journal, which native code does not have)" and of a `std.url` function "`url.F` (std.url's parser is the Rust one that the `Net` sandbox uses, which native code does not link)" | always ("run the program with `drics run`"); no edit Since 0.9.20 each call of a `std.proc` function is "`proc.F` (std.proc needs the `Proc` sandbox and the journal, which native code does not have)" Since 0.9.21 each call of a `std.tcp` function is "`tcp.F` (std.tcp needs the `Net` sandbox, `rustls` and the journal, which native code does not have)", and the server functions of `std.http` are refused as `http.F` like the client |
| E652 | error | (RFC 0010) | since 0.9.5: the C compiler failed on the C that `drics build` made: this is a bug in Drics | none; the note has the compiler's output; exit 2 |
| E653 | error | (RFC 0010) | since 0.9.6: `drics build`'s run-time library `libdrics_rt.a` was not found (`DRICS_RT`, next to the executable, or where cargo built it) | none; the note lists where it looked; exit 2 |
| E654 | error | (RFC 0010), [tool.build.wasi] | since 0.9.29: `drics build --target wasi`: this `drics` was built without the WebAssembly run-time library | always ("build `drics` again after `rustup target add wasm32-wasip1`, or use a release of `drics` that has it"); exit 2 |
| E700 | error | [std.regex.check] (RFC 0011, 5.1) | since 0.9.13: the regex `PATTERN` is invalid: WHY (for `regex.new` of a string literal; WHY is the engine's reason, or "`\1` (a backreference) is not supported" / "`(?=` (look-around) is not supported"; RFC 0011's text "at line N" is left out, since the location gives the line) | for a backreference or look-around ("Drics regexes run in linear time; capture the part and compare it in code"); otherwise a note pointing to builtins.md 7.10; no edit |
| E701 | error | (RFC 0011, 2.3) | since 0.9.10: `intrinsic` can only be used in the standard library | always ("remove it, and call the standard function that wraps it"); no edit |
| E702 | error | [effects.sandbox.literal-programs] (RFC 0011, 3.3 and 12) | since 0.9.20: the program `P` at line N is not one of the granted programs `G` (a literal program given to `proc.command`, with `Proc:` grants and not the whole of `Proc`); note "`proc.run` would be denied at run time (R015)" | always ("grant it with `--allow Proc:P`, or change the call") |
| E703 | error | (RFC 0011, 2.1) | since 0.9.10: `M` is a standard module but is not imported (a call `M.f(...)` where `std.M` exists and `M` is no variable, function or variant) | always ("add `import std.M` at the top of the file"); edit `add-import` |
| E704 | error | (RFC 0011, 9.4) | since 0.9.11: `csv.decode` needs a record type for its rows, not `T` / `csv.decode` (or `csv.encode`) cannot put the field `R.f` in a CSV cell: its type is `T`; note "a CSV row is a record whose fields are Int, Float, Bool, Str or BigInt, or an Option of one (an empty cell is None)" | always ("read the rows with `csv.parse`, which gives every cell as a Str, or change the field's type"); no edit |
| E705 | error | [std.regex.opaque] (RFC 0011, 5.2), [std.random.rng] | since 0.9.13: `regex.Regex` is opaque: only `regex.new` makes one; since 0.9.14 also `random.Rng` (only `random.seeded` makes one) (a record literal of an opaque type of the standard library, `builtins::OPAQUE`) | always ("call `regex.new(...)`, and handle its `Err`"); no edit Since 0.9.21 also `tcp.Conn {}` ("only `tcp.connect` makes one") and `tcp.Listener {}` ("only `tcp.listen` makes one") |
| W600 | warning | [mod.import.unused] | since 0.9.0: the import of `P` is not used | always ("delete the line"; since 0.9.15, when an E015 `call-std-function` edit needs the import, "delete the line, unless you call its function as E015's fix says, which needs it", and no edit); edit `remove-import` when the import is alone on its line |
| W601 | warning | [mod.budget.stale] | since 0.9.0: drics.toml gives a budget to `PAT`, which matches no module | always ("remove the entry, or fix the module path") |
| W700 | warning | [effects.sandbox.proc] (RFC 0011, 3.3 and 12) | since 0.9.20 (`--allow Proc`): `Proc` is granted for every program: the sandbox does not apply inside child processes; reported at the --allow option | always ("grant only the programs needed, as in `--allow Proc:git`") |
| W701 | warning | [effects.journal.secrets] (RFC 0011, 3.4) | since 0.9.16 (`drics run --record`): the trace redacted the result of `C` (and `C2`): a replay stops at the first such call (R700); `C` is `random.token` or `crypto.password_hash`; reported at the trace's path | always ("a trace never keeps a secret in clear; test the code that makes it with `drics test`, where `Random` is seeded") Since 0.9.19 `C` may be `http.send`, whose response set a cookie (the `set-cookie` value is kept as its SHA-256); the fix is then "a trace never keeps a `set-cookie` value in clear; answer the call in tests with `--fakes` and a trace whose response sets no cookie" Since 0.9.20 `C` may be `proc.run`, whose stdout or stderr held a secret of the command; the fix is then "a trace never keeps a secret of a command in clear; record with a program that does not print it, or with a stand-in secret" Since 0.9.21 `C` may be `http.next`, a request to `http.serve` that carried `authorization`, `cookie` or `proxy-authorization`; the fix is then "a trace never keeps a credential header (`authorization`, `cookie`) of a request in clear; record a session whose requests carry none, and test the handler by calling it" |
| R000 | error | [fn.main] | this program has no `fn main()` | always |
| R001 | error | [fn.requires], [fn.requires.blame], [fn.contract.errors] | contract broken: `f` requires `P` (`P` on one line since 0.8.1, [fn.contract.text]); since 0.9.8 also contract failed: `f` requires `P`, but the contract itself stopped with an error / did not finish within 1000000 steps | never for a broken contract (notes: caller's fault, arguments); always for a failed one (notes: the inner error, arguments) |
| R002 | error | [fn.ensures], [fn.ensures.blame], [fn.contract.errors] | contract broken: `f` ensures `Q` (`Q` on one line since 0.8.1); since 0.9.8 also contract failed: `f` ensures `Q`, but the contract itself stopped with an error / did not finish within 1000000 steps | never for a broken contract (notes: function's fault, result, arguments); always for a failed one (notes: the inner error, result, arguments) |
| R003 | error | [expr.binary.overflow], [expr.unary.neg], [builtins.method.to_int], [builtins.method.abs], [builtins.method.sum] | integer overflow ... / X does not fit in Int | never |
| R004 | error | [expr.binary.div-zero] | division by zero | sometimes (Int form, and since 0.9.1 the BigInt form, "add `requires divisor != big(0)`") |
| R005 | error | [expr.index], [expr.index.str], [stmt.assign.order], [builtins.method.slice], [builtins.method.slice_from], [builtins.method.insert], [builtins.method.remove] | index I is out of bounds for a list / string of length N / slice(S, E) is out of bounds ... / since 0.9.1, slice_from(S) is out of bounds for length N / cannot insert at I ... | sometimes (read, slice and slice_from forms) |
| R006 | error | [types.checked-points], [expr.type-error] and about 65 other sites | a value of the wrong type, and others (**multi**); since 0.5 a checked program reaches the type forms only through [types.fallback] (and, before 0.9.8, [types.bound.eq.enum]); since 0.9.14 also `time: D is not a date: WHY` and `time: the day N after 1970-01-01 is outside the years -9999 to 9999` ([std.time.dates]), and `` `random.bytes` needs a number of bytes from 0 to 16777216, not N `` ([std.random]); since 0.9.16 "the operating system's random source failed" (an unseeded draw, `random.token` or the salt of `crypto.password_hash`, when the OS gives no bytes) ([std.random], [std.crypto]) | sometimes |
| R007 | error | [expr.match.nomatch] | no `match` arm matched V | never |
| R008 | error | [stmt.expect], [stmt.expect.eq], [test.expect] | expect failed: SOURCE (on one line since 0.8.1, [fn.contract.text]) | never (notes `left:`/`right:` for `==`) |
| R009 | error | [fn.recursion.limit] | calls nested more than 10000 deep, in F | always |
| R010 | error | [builtins.fn.range], [builtins.method.repeat] | range(S, E) is larger than the limit of 10000000 items / `.repeat(N)` must make between 0 and 10000000 bytes (**multi**) | never |
| R011 | error | [expr.field], [expr.struct.check], [stmt.assign.order] | type `T` has no field `f` / X has no field `f` / missing field `f` in `T` | never |
| R012 | error | [effects.runtime.check] | F uses effect `E`, which the running code did not declare | always |
| R013 | error | [expr.index.map] | key K is not in the map | always |
| R014 | error | [test.try] (0.4; paragraph revised in 0.9.19) | `?` stopped the test at V | never |
| R015 | error | [effects.sandbox.runtime] | `B` was denied: WHY (this run does not grant `E` / `P` is outside the granted paths `G` / `K` is not one of the granted keys `G` / since 0.9.10, for `cwd`, this run grants only the keys `G` of `Env`, and the current directory is not one). Since 0.9.12 `B` may be a `std.fs` function (`fs.list`), and with `File.read:` or `File.write:` grants the path reason ends " (reading)" or " (writing)", `G` in full form. Since 0.9.14 `B` may be `time.local_zone`, denied under `Env:KEY` grants without `TZ`: "this run grants only the keys `G` of `Env`, and the zone is read from `TZ`" (fix: "grant it with `--allow Env:TZ`"). Since 0.9.15 also `time.local_zone` under a narrow grant with `TZ` unset: "`TZ` is not set, and this run grants only the keys `G` of `Env`; the system's zone files need all of `Env`" (fix: "set `TZ`, or grant all of `Env` with `--allow Env`") | always (the grant that would allow it) Since 0.9.19 `B` may be `http.send`: "`H:P` is not one of the granted hosts `G`" (fix "grant it with `--allow Net:H:P`"), checked at the first request and at every redirect; and in `drics test` without `--allow` or `--fakes`, "`http.send` was denied: `drics test` does not grant `Net` unless `--allow` grants it or `--fakes` answers it" Since 0.9.20 `B` may be `proc.run`: "`P` is not one of the granted programs `G`" (note "`P` is `PATH`" when found; fix "grant it with `--allow Proc:P`"); "its working directory `D` is not inside a `File` grant for reading and writing (`G`)", or for the current directory "its working directory, the current directory `D`, is not inside ..." (note "a child process can read and change what is in its working directory"; fix "grant it with `--allow File:D`, or set `dir` to a granted directory"); "`inherit_path` reads `PATH`, and this run does not grant `Env:PATH`" (fix "grant it with `--allow Env:PATH`, or set `PATH` in `env` yourself"); and in `drics test` without `--allow` or `--fakes`, "`proc.run` was denied: `drics test` does not grant `Proc` unless `--allow` grants it or `--fakes` answers it" Since 0.9.21 `B` may be `http.serve` or `tcp.listen`: "`A` is not one of the granted listen addresses `G`" or "this run does not grant listening (`Net.listen:`), and `Net` grants are for connecting only" (fix "grant it with `--allow Net.listen:PORT`", or `Net.listen:ADDR:PORT` off loopback); and `tcp.connect` or `tcp.connect_tls`: "`H:P` is not one of the granted hosts `G`" |
| R016 | error | [effects.journal.replay] | since v0.7 (`drics replay`): the replay diverged at effect call K: ... | always (record a new trace) |
| R017 | error | [effects.journal.fakes] | since v0.7 (`--fakes`): the fakes have no recorded answer for `CALL` | always (record a trace that makes this call) |
| R018 | error | [expr.hole.guard] | since 0.8.1: the hole `?x` has no value: fill it before running (unreachable after a clean check) | always |
| R700 | error | [effects.journal.secrets] (RFC 0011, 3.4) | since 0.9.16: the replay needs a value the trace redacted: `CALL` (`drics replay`) / the fakes need a value the trace redacted: `CALL` (`drics test --fakes`); note "a trace keeps a secret (`random.token`, `crypto.password_hash`) only as its SHA-256, never in clear" | always (replay: "test the code that makes the secret with `drics test`, where `Random` is seeded"; fakes: "run this test without --fakes: `drics test` seeds `Random` itself") Since 0.9.19, for `http.send` (a response that set a cookie), the note is "a trace keeps the values of credential headers (`authorization`, `cookie`, `set-cookie`) only as their SHA-256, never in clear" and the fix "record the trace against a response that sets no cookie, or answer the call in a test from such a trace with `--fakes`" Since 0.9.20 also for `proc.run`, with the note "a trace keeps output that holds a secret of the command (a value of `secret`, or of an `env` variable named like `*_KEY` or `*_TOKEN`) only as its SHA-256, never in clear" and the fix "record the trace with a program that does not print the secret, or with a stand-in secret for the test" Since 0.9.21 also for `http.next`, a request to the server that carried a credential header, with the fix "record the session with requests that carry no credentials, or test the handler by calling it with a request you build" |
| R701 | error | (RFC 0011, 4.3) | since 0.9.11: `json.encode` (`json.pretty`): the Float at `P` is NaN / an infinity, which JSON cannot represent (`P` a JSON Pointer) | always ("check the value before encoding it") |
| R703 | error | [std.http.ssrf] (RFC 0011, 7.1) | since 0.9.19: `http.send` refused to connect to `H:P`: `H` is KIND / `H` resolves to `IP`, KIND; KIND is "a loopback address", "a private address", "a shared address (carrier-grade NAT)", "a link-local address", "a link-local address: the cloud metadata service", "a unique-local address", "a site-local address", "a private address (local NAT64)", "a multicast address", "a reserved address", "a reserved address (Teredo)", "an IPv4-compatible address (deprecated)" or "an unspecified address"; note "connections to loopback, private, link-local, multicast and unspecified addresses are refused, so that a program cannot reach this machine's own services, the local network or the cloud metadata service (SSRF)" | always (metadata: "a program has no business with the cloud metadata service: remove the call (its credentials are what SSRF attacks steal)"; an IP or `localhost`: "to reach a local server on purpose, grant exactly its address and port: `--allow Net:H:P`"; a name: "connect by IP address and grant exactly that address and port, as in `--allow Net:IP:P`") |
| R704 | error | [std.http.limits] (RFC 0011, 7.1) | since 0.9.19: `http.send`: the response body from `H:P` is larger than 64 MiB, the most the client reads | always |
| R705 | error | [std.http.limits] (RFC 0011, 7.1) | since 0.9.19: `http.send`: the response headers from `H:P` are larger than 64 KiB or have more than 256 lines, the most the client reads | always ("check the server: no ordinary response has headers this large") |
| R706 | error | [std.http.redirects] (RFC 0011, 7.1) | since 0.9.19: `http.send` followed 5 redirects, the most it follows, and was sent on to `URL` / `http.send` refused the redirect from `A` to `B`: it leaves `https` for plain `http` (note "a redirect from https to http would send the request, and its answer, in clear") | always ("request the final URL directly, or check the server for a redirect loop" / "ask the server to redirect to an `https://` URL, or request the http URL yourself") |
| R707 | error | [std.http.requests] (RFC 0011, 7.1) | since 0.9.19: `http.send`: the method `M` is not an HTTP method name / `N` is not a header name / the value of the header `N` has a line break (CR or LF) or a NUL, which could inject a header / the header `N` is one the client writes itself (`host`, `content-length`, `transfer-encoding`, `connection`) | always |
| R708 | error | [std.http.tls] (RFC 0011, 7.1) | since 0.9.19: `http.send` refused plain `http` to `H:P`: plain http is allowed only to a host that a `Net:` grant names; note "plain http can be read and changed by anyone on the way; https is the default" | always ("use `https://`, or grant the host by name with `--allow Net:H:P`") |
| R709 | error | [std.proc.limits] (RFC 0011, 8) | since 0.9.20: `proc.run`: the output of `P` is over the limit of N bytes (stdout or stderr over `max_output`); note "the program and what it started were killed" | always ("raise `max_output` (up to 1 GiB), or have the program write less, or write to a file") |
| R710 | error | [std.proc.no-shell] (RFC 0011, 8) | since 0.9.20: `proc.run` refused the command: WHY, where WHY is "the program is empty", "the program has a NUL byte", "the program `P` is a relative path, which would depend on the current directory", "argument N has a NUL byte", "the environment variable name `N` is empty or has `=` or a NUL byte", "the value of the environment variable `N` has a NUL byte" or "the working directory has a NUL byte"; note "a program is an absolute path, or a bare name looked up on the absolute entries of `PATH`" (for the program) or "the program and its arguments go to the OS as a list, never through a shell; a NUL byte cannot be passed" | always ("name the program by its absolute path, as in `/usr/bin/git`, or by its bare name, as in `git`", or "remove the NUL byte, or the `=` from the variable's name") |
| R711 | error | [effects.sandbox.listen] (RFC 0011, 3.3 and 7.3) | since 0.9.21: `F` refused to listen on `A`: it is not a loopback address, and no `Net.listen:` grant names it (`F` is `http.serve` or `tcp.listen`); note "this address listens on every interface of the machine, so anyone who can reach it can talk to this program" for `0.0.0.0` and `[::]`, otherwise "a server is reachable from outside this machine only when a grant says so"; reported with or without `--allow`, before anything binds | always ("listen on `127.0.0.1:PORT` behind a proxy, or grant exactly this address with `--allow Net.listen:A`") |
| R702 | error | (RFC 0011, 9.1) | since 0.9.10: `exit(N)` ended the test with a failure status | never; note "in a test, `exit(0)` ends the test, which passes; any other status fails it" |
| R501 | error | [fn.contract.props.fuel] | since v0.7 (`--props`): `f` did not finish within 200000 steps (calls and loop iterations) for these arguments | always (the replay command) |

[diag.unused-codes]
No code is defined and unused in 0.9.3, except the retired L006 and, since 0.9.1, W007 (now E032), and since 0.9.15 the retired L004.
Codes are numbered without gaps from L001 to L009 (L009 since 0.9.9), P001 to P012 (P012 since 0.9.15), E001 to E034 (E034 since 0.9.15), E101 to E107 (E107 since 0.9.25), W001 to
W008 and R000 to R018. The other codes come from the RFCs' ranges: E440, E442, E443 (since 0.9.19), E444 and E445 (RFC
0007's E440–E499, of which E441 is designed but not reported; E445 is the trace error of
the effect journal); from RFC 0008's ranges E500–E549, W500–W519 and R500–R509: W500 to W502 and R501
(part A, `--props`), and E510 to E513, W510, W512 and W513 (part C, `--prove`); and, since 0.9.0, from
RFC 0009's ranges E600–E649 and W600–W619: E600 to E616 (RFC 0009 lists E600 to E615; E616, a name
used as a module that is not imported, was added by the implementation) and W600 and W601; since
0.9.10, from RFC 0011's ranges E700–E749, W700–W719 and R700–R719: E701, E703 and R702, since
0.9.11 R701 and E704 (E704, a CSV row type that is not a record of cells, was added by the
implementation), since 0.9.13 E700 and E705 (E705, a literal of an opaque type, was added by the
implementation), since 0.9.16 W701 and R700, since 0.9.19 R703 to R708, since 0.9.20 E702, W700, R709 and R710 (R709 and R710, the output limit and a refused command of `std.proc`, were added by the implementation), and since 0.9.21 R711 (listening off loopback without a grant that names the address, added by the implementation; the rest are designed for later stages or unassigned); and RFC 0010's E650 to E654. In those
ranges, E500 to E502, E514, R500 and W511 are designed in RFC 0008 but not reported, and the rest are
unassigned. E035 to E099 are unassigned; E101 to E199 belong to the type checker (RFC 0001), and the
RFCs reserve E200 and above (0002: E200–E229; 0003: E230–E299; 0004: E300–E339; 0005: E340–E369;
0006: E400–E439).

[diag.w003]
W003 is retired as a normal outcome (RFC 0001): every function value has a static type, so its effects
are known. The code stays reserved and is still reported in the one case where prototype 0.5 cannot
infer a function value's type at all ([types.fallback], [effects.unknown-call]). A program with a W003
warning can still stop with R012.

## 9.3 Codes with more than one meaning

docs/PRODUCTION.md section 2.2 says codes are never reused. The following codes in v0.2 carry
more than one meaning. Each is listed so that Hardik can decide whether to split it before codes are
frozen; this Reference documents the current behavior. Sections 9.3 and 9.4 are informative: they have
no paragraph IDs and are not counted in [conformance.md](conformance.md).

<!-- informative: diag.multi.r006 -->
**R006** is used for runtime type mismatches (its README meaning), but also for: an unknown variable,
function or type at run time (unreachable after a clean check); an assignment or mutating method on an
immutable variable at run time (unreachable after a clean check); `split` or `replace` with an empty
separator, which is a value error, not a type error; `from_code` of a number that is not a code point;
`.code()` of a Str that is not one character; calling a value that is not a function, or a function
value with the wrong number of arguments; comparing functions; map keys of the wrong type; a contract
or `expect` that is not a Bool; a non-Bool `if` or `while` condition; and, since 0.9.1, `split_once`
with an empty separator and an `or_else` function that does not return an Option. In 0.9.3 it has 69
call sites in `src/interp.rs` (58 in v0.8), and the VM (`src/interp/vm.rs`, `src/interp/lower.rs`)
reports the same messages at 26 more.

<!-- informative: diag.multi.e011 -->
**E011** covers thirteen kinds of duplicate or clashing definitions: a redefined built-in type, a
duplicate type, an enum clashing with a type, a variant named like a built-in, a duplicate variant, a
function named like a built-in constructor (`Ok`, `Err`, `Some`, `Map`, `Heap`; until 0.9.1, like any
built-in function, which since 0.9.2 it may shadow), a function named like a variant, a duplicate function, a duplicate test,
a duplicate field in a type, a duplicate parameter (in a function or a function literal), and a field
given twice in a struct literal. These are one concept ("defined twice") and probably fine as one
code.

<!-- informative: diag.multi.e002 -->
**E002** means "wrong number of arguments" for functions and methods, and also "wrong number of values"
for a variant constructor, a variant used without its values, and a variant pattern. One concept,
"wrong count", in five places.

<!-- informative: diag.multi.e012 -->
**E012** means "wrong number of type arguments" (for built-in types), "this type takes no type
arguments" and "`Fn` needs its parameter types". Since 0.5, a wrong count for a generic record or enum,
or type arguments on a type parameter, is E106 instead ([types.generic.args]).

<!-- informative: diag.multi.e105 -->
**E105** has one meaning, "this type lacks a bound", with two messages: one for an operator or method
used on a type, and one for a type argument, at a call or, since v0.6, of a record or enum type.

<!-- informative: diag.multi.e023 -->
**E023** means both "an effect variable no parameter introduces" and "an effect variable in a record
field or variant payload".

<!-- informative: diag.multi.r010 -->
**R010** means both "a `range` too large" and "a `repeat` too large or negative". README describes both.

<!-- informative: diag.multi.e005 -->
**E005** means "unknown type" and also "struct literal with an unknown or missing field". Since 0.5
it also means "unknown bound" ([types.bounds]) and "a field or tuple element that a value does not have"
([types.record.field]), as RFC 0001's Status section records. README documents all of these.

<!-- informative: diag.multi.e013 -->
**E013** means both "`main` has parameters" and "`main` is called from code".

<!-- informative: diag.multi.e006 -->
**E006** means both "a contract calls an effectful function" and "a contract calls a mutating
method".

<!-- informative: diag.multi.l002 -->
**L002** means both "unterminated string" and "unterminated interpolation".

<!-- informative: diag.multi.l007 -->
**L007** is one rule (C-style logical operator) with three messages; that is one meaning.

<!-- informative: diag.multi.p007 -->
**P007** had two meanings in v0.1. In v0.2 an uppercase pattern name is a variant pattern (E024 if
unknown), so P007 then meant only "interpolated string pattern". Since the tuples of 0.3 and 0.4 it
also means "a tuple pattern needs at least two parts" (`(x)` in a pattern, including `for (x) in xs`),
so it has two meanings again.

<!-- informative: diag.multi.r003 -->
**R003** means integer overflow, and also a Float that does not fit in an Int in `to_int`, including
NaN, which is not an overflow.

<!-- informative: diag.multi.r011 -->
**R011** means "no such field" on read and write, and also "missing field" in a struct literal at run
time (unreachable after a clean check).

## 9.4 Codes not in the README

<!-- informative: diag.readme-gap -->
README's diagnostics table for 0.9.3 lists every code in 9.2, P011, E032, E600 to E616, W600 and W601
included, with L001 to L008 in one row, W003 marked as retired except where a function value's type
cannot be inferred, and W007 marked as retired. README also lists every `fix_id` of [diag.edit.ids].
It describes R005 as "index or slice out of bounds", which does not mention `insert`, and R006 as "a
value of the wrong type, or a wrong argument to a built-in", which does not cover every use listed in
9.3. (In 0.8.1 the table lacked P010, errata E49, fixed.)

<!-- informative: diag.multi.new -->
**New codes with more than one message** (one meaning each): E031 has three messages, for a hole of a
known type, of no known type yet, and whose value is not used; R016 has four, for a different call,
different arguments, a call after the trace ended, and calls left over; E445 has one message with
about a dozen reasons; W510 says "unknown" or "outside what --prove handles".
