# 8. Tests

*The Drics Reference, v0.2, with [test.uses], [test.run] and [test.in-file] revised for 0.9.0 and
0.9.1 (modules, effect budgets, and the compact output of `drics test`), checked against
`target/release/drics` 0.9.3. Ground truth: `src/parser.rs` (`test_decl`), `src/checker.rs` (`test`),
`src/interp.rs` (`run_test`), `src/main.rs`.*

[test.decl]
`test "name" { body }` declares a test at the top level. The name is a string literal; using
interpolation in it is error P004. Any other token after `test` is P001.

```drics
fn discount_percent(code: Str) -> Result<Int, Str> {
    match code.lower() {
        "half" => Ok(50),
        _ => Err("unknown code"),
    }
}

test "coupons are case-insensitive" {
    expect discount_percent("HALF") == Ok(50)
}
```

[test.unique]
Two tests with the same name is error E011.

```drics
test "adds" {
    expect 1 + 1 == 2
}

test "adds" { // error: E011
    expect 2 + 2 == 4
}
```

[test.uses]
A test may declare effects with `uses`, after the name: `test "reads config" uses File { ... }`. A
call in a test that needs an undeclared effect is E003, exactly as in a function ([effects.missing]).
Unused effects in a test are not reported (no W001). A test's `uses` cannot name an effect variable
(E010). While a test runs, its declared effects are the ones allowed at run time ([effects.runtime]).
In a program with effect budgets ([mod.budget.rule]), a test may use an effect that its module's
budget does not allow only if it declares it ([mod.budget.tests]); since 0.9.1 a test that uses such
an effect without declaring it is E610, not E003, and its fix and edit add the `uses`. (README says
"within the package's `effects`", but the prototype does not compare a test's `uses` with the
package's `effects`; errata E52.)

[test.body]
A test body is a block that runs in its own scope, not as a function call: it has no parameters, no
return type and no contracts.

```drics
test "no return type" -> Int { // error: P001
    expect true
}
```

```drics
test "no contracts" requires true { // error: P001
    expect true
}
```

[test.return]
`return` in a test is error E017. A `return` inside a function literal in a test leaves the literal
and is allowed.

```drics
test "a function literal may return" {
    let f = fn() -> Int { return 2 }
    expect f() == 2
}

test "a test may not" {
    let x = 1
    return // error: E017
}
```

[test.try]
`?` may be used directly in a test (since 0.4). On an `Err` or a `None` it fails the test with R014,
"`?` stopped the test at V", which shows the value; it is not E007 ([expr.try.context]), which is for
`?` in a function whose return type is neither `Result` nor `Option`. Inside a function literal in a
test it follows the rule for function literals.

```drics
test "question mark on Ok" {
    let n = "12".parse_int()?
    expect n == 12
}

test "question mark on Err" {
    let n = "x".parse_int()? // runtime error: R014
    expect n == 0
}
```

The second test fails with R014, "`?` stopped the test at Err("not an integer: \"x\"")".

[test.expect]
A test checks with `expect` ([stmt.expect], [stmt.expect.eq]). On a failed `expect` of the form
`left == right`, the R008 diagnostic shows both sides as notes `left:` and `right:`.

[test.pass]
A test passes if its body finishes without a runtime error. It fails with the first runtime error,
which can be R008 from `expect` or any other R-code (R001, R003, ...). The rest of that test does not
run.

[test.run]
The `test` command checks the program, then, if there are no errors, runs every test in source order
and prints `test NAME ... FAILED` with the diagnostic for each test that fails, then
`N passed, M failed`. Since 0.9.1 that is the default; with `--verbose` (or `--json`) it also prints
`test NAME ... ok` for each test that passes, as every run did before 0.9.1 ([tool.test]). It exits
with failure if any test failed. A program with no tests prints `FILE: no tests` and succeeds. `main`
is not run. In a program of several modules, the tests of every module are run, each module's in
source order, and a test of a module other than the entry is named with its module, as in
`test pricing: tax rounds half up ... ok` ([modules.md](modules.md)).

[test.isolation]
Tests do not share variables, since there are no globals ([stmt.toplevel]). Each test starts with an
empty scope.

```drics
test "one" {
    let x = 1
    expect x == 1
}

test "two" {
    expect x == 1 // error: E001
}
```

[test.output]
Under the `test` command, `print` output is collected and not shown.

[test.in-file]
Tests live in the same file as the code they test, and can call every function in it, private ones
included. Since 0.9.0 a test is never visible outside its module, cannot be `pub` (E614), and can call
another module's functions only through an `import`, like any code of its file ([mod.pub]).

```drics
fn helper(n: Int) -> Int {
    n * 2
}

test "calls a private function" {
    expect helper(2) == 4
}
```
