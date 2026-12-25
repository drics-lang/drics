//! End-to-end tests: source text in, diagnostics or program output out.

use drics::interp::{Interp, TestResult, Value};

/// Error codes from parsing and checking, in order.
fn check_codes(src: &str) -> Vec<&'static str> {
    let (_, diags) = drics::frontend(src);
    diags.iter().map(|d| d.code).collect()
}

/// Runs `main` and returns the printed lines, or the runtime error's code.
fn run(src: &str) -> Result<Vec<String>, &'static str> {
    let (prog, diags) = drics::frontend(src);
    let errors: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "unexpected check errors: {errors:?}");
    let prog = prog.unwrap();
    let mut it = Interp::new(&prog, false);
    match it.run_main() {
        Ok(_) => Ok(it.output),
        Err(d) => Err(d.code),
    }
}

/// Runs `main` without checking first, to test the interpreter's own run-time checks
/// (R006, R012), which stay as defense in depth for programs that static types reject.
fn run_unchecked(src: &str) -> Result<Vec<String>, &'static str> {
    let prog = drics::parser::parse_program(src).expect("parses");
    let mut it = Interp::new(&prog, false);
    match it.run_main() {
        Ok(_) => Ok(it.output),
        Err(d) => Err(d.code),
    }
}

/// Runs a program's tests without checking first (see `run_unchecked`).
fn test_codes_unchecked(src: &str) -> Vec<Option<&'static str>> {
    let prog = drics::parser::parse_program(src).expect("parses");
    let mut it = Interp::new(&prog, false);
    prog.tests
        .iter()
        .map(|t| match it.run_test(t) {
            TestResult::Pass => None,
            TestResult::Fail(d) => Some(d.code),
        })
        .collect()
}

/// Runs a program's tests and returns, for each, None if it passed or its error code.
fn test_codes(src: &str) -> Vec<Option<&'static str>> {
    let (prog, diags) = drics::frontend(src);
    assert!(
        diags.iter().all(|d| !d.is_error()),
        "unexpected check errors: {diags:?}"
    );
    let prog = prog.unwrap();
    let mut it = Interp::new(&prog, false);
    prog.tests
        .iter()
        .map(|t| match it.run_test(t) {
            TestResult::Pass => None,
            TestResult::Fail(d) => Some(d.code),
        })
        .collect()
}

#[test]
fn hello_world_with_interpolation() {
    let out = run(r#"fn main() uses Io { let n = 2; print("1 + ${n} = ${1 + n}") }"#);
    assert_eq!(out, Ok(vec!["1 + 2 = 3".to_string()]));
}

#[test]
fn examples_check_cleanly() {
    for name in ["hello", "shop"] {
        let path = format!("{}/examples/{name}.drc", env!("CARGO_MANIFEST_DIR"));
        let src = std::fs::read_to_string(&path).unwrap();
        assert_eq!(check_codes(&src), Vec::<&str>::new(), "{name}.drc");
    }
}

#[test]
fn shop_example_tests_pass() {
    let src = std::fs::read_to_string(format!("{}/examples/shop.drc", env!("CARGO_MANIFEST_DIR")))
        .unwrap();
    assert!(test_codes(&src).iter().all(|r| r.is_none()));
}

#[test]
fn mistakes_example_reports_each_mistake() {
    let src = std::fs::read_to_string(format!(
        "{}/examples/mistakes.drc",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(
        check_codes(&src),
        vec!["E003", "E004", "E009", "E005", "E001", "E006"]
    );
}

// ---------- effects ----------

#[test]
fn printing_needs_uses_io() {
    assert_eq!(check_codes(r#"fn main() { print("hi") }"#), vec!["E003"]);
}

#[test]
fn effects_propagate_through_calls() {
    let src = r#"
        fn log(msg: Str) uses Io { print(msg) }
        fn work() { log("x") }
        fn main() uses Io { work() }
    "#;
    assert_eq!(check_codes(src), vec!["E003"]);
}

#[test]
fn unknown_effect_and_unused_effect() {
    assert_eq!(check_codes("fn f() uses Database { }"), vec!["E010"]);
    assert_eq!(check_codes("fn f() uses Io { }"), vec!["W001"]);
}

#[test]
fn contracts_must_be_pure() {
    let src = r#"fn f(n: Int) -> Int requires print(n) == n { n }"#;
    assert_eq!(check_codes(src), vec!["E006"]);
}

// ---------- static checks ----------

#[test]
fn immutable_by_default() {
    assert_eq!(check_codes("fn f() { let x = 1; x = 2 }"), vec!["E004"]);
    assert_eq!(
        check_codes("fn f() { let xs = [1]; xs.push(2) }"),
        vec!["E004"]
    );
    assert_eq!(
        check_codes("fn f() { let mut xs = [1]; xs.push(2) }"),
        Vec::<&str>::new()
    );
}

#[test]
fn match_must_be_exhaustive() {
    assert_eq!(
        check_codes("fn f(o: Option<Int>) -> Int { match o { Some(n) => n } }"),
        vec!["E009"]
    );
    assert_eq!(
        check_codes("fn f(o: Option<Int>) -> Int { match o { Some(n) => n, None => 0 } }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("fn f(n: Int) -> Int { match n { 1 => 1 } }"),
        vec!["E009"]
    );
}

#[test]
fn question_mark_needs_result_return() {
    assert_eq!(
        check_codes(r#"fn f() -> Int { let n = "5".parse_int()?; n }"#),
        vec!["E007"]
    );
    assert_eq!(
        check_codes(r#"fn f() -> Result<Int, Str> { let n = "5".parse_int()?; Ok(n) }"#),
        Vec::<&str>::new()
    );
}

#[test]
fn names_types_and_arity() {
    assert_eq!(check_codes("fn f() -> Int { y }"), vec!["E001"]);
    assert_eq!(check_codes("fn f(x: String) { }"), vec!["E005"]);
    assert_eq!(
        check_codes("fn g(a: Int) { } fn f() { g(1, 2) }"),
        vec!["E002"]
    );
    assert_eq!(check_codes("fn f() { nope() }"), vec!["E014"]);
    assert_eq!(
        check_codes("type P { x: Int } fn f() -> P { P { x: 1, y: 2 } }"),
        vec!["E005"]
    );
    assert_eq!(check_codes("fn f() -> List { [] }"), vec!["E012"]);
}

#[test]
fn result_only_in_ensures() {
    assert_eq!(
        check_codes("fn f(n: Int) -> Int requires result > 0 { n }"),
        vec!["E008"]
    );
}

#[test]
fn syntax_errors_suggest_fixes() {
    assert_eq!(
        check_codes("fn f(a: Bool, b: Bool) -> Bool { a && b }"),
        vec!["L007"]
    );
    assert_eq!(check_codes("let x = 1"), vec!["P002"]);
    assert_eq!(
        check_codes("fn f(n: Int) -> Bool { 1 < n < 3 }"),
        vec!["P006"]
    );
}

// ---------- runtime ----------

#[test]
fn runtime_safety_checks() {
    let src = r#"
        fn avg(xs: List<Int>) -> Int requires xs.len() > 0 { xs.sum() / xs.len() }
        fn bad_abs(n: Int) -> Int ensures result >= 0 { n }
        fn fact(n: Int) -> Int { if n == 0 { 1 } else { n * fact(n - 1) } }
        fn down(n: Int) -> Int { if n == 0 { 0 } else { 1 + down(n - 1) } }

        test "ok" { expect avg([2, 4]) == 3 }
        test "requires" { expect avg([]) == 0 }
        test "ensures" { expect bad_abs(-1) == 1 }
        test "overflow" { expect fact(30) > 0 }
        test "bounds" { let xs = [1]; expect xs[3] == 0 }
        test "div zero" { expect 1 / 0 == 0 }
        test "depth" { expect down(50000) == 0 }
        test "types" { expect 1 + 1.5 > 0.0 }
        test "expect" { expect 1 + 1 == 3 }
        test "deep ok" { expect down(3000) == 3000 }
    "#;
    // Changed in 0.5 (RFC 0001): `1 + 1.5` is now a static type error (E101), so the
    // run-time check (R006) is tested on the unchecked program.
    assert_eq!(check_codes(src), vec!["E101"]);
    assert_eq!(
        test_codes_unchecked(src),
        vec![
            None,
            Some("R001"),
            Some("R002"),
            Some("R003"),
            Some("R005"),
            Some("R004"),
            Some("R009"),
            Some("R006"),
            Some("R008"),
            None
        ]
    );
}

#[test]
fn values_are_copied_not_shared() {
    let src = r#"
        fn main() uses Io {
            let mut a = [1, 2]
            let b = a
            a.push(3)
            print(a)
            print(b)
        }
    "#;
    assert_eq!(run(src), Ok(vec!["[1, 2, 3]".into(), "[1, 2]".into()]));
}

#[test]
fn question_mark_returns_early() {
    let src = r#"
        fn parse_sum(a: Str, b: Str) -> Result<Int, Str> { Ok(a.parse_int()? + b.parse_int()?) }
        test "ok" { expect parse_sum("2", "3") == Ok(5) }
        test "err" { expect parse_sum("2", "x").is_err() }
    "#;
    assert_eq!(test_codes(src), vec![None, None]);
}

#[test]
fn nested_assignment_and_structs() {
    let src = r#"
        type Point { x: Int, y: Int }
        fn main() uses Io {
            let mut ps = [Point { x: 1, y: 2 }]
            ps[0].y = 9
            print(ps[0])
            print(ps[0].y)
        }
    "#;
    assert_eq!(
        run(src),
        Ok(vec!["Point { x: 1, y: 9 }".into(), "9".into()])
    );
}

#[test]
fn main_returning_err_is_reported_by_value() {
    let (prog, _) = drics::frontend(r#"fn main() -> Result<Unit, Str> { Err("boom") }"#);
    let prog = prog.unwrap();
    let mut it = Interp::new(&prog, false);
    assert_eq!(
        it.run_main().unwrap(),
        Value::Err(Box::new(Value::Str("boom".into())))
    );
}

// ---------- Drics 0.2: language additions ----------

#[test]
fn features_example_tests_pass() {
    let src = std::fs::read_to_string(format!(
        "{}/examples/features.drc",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(check_codes(&src), Vec::<&str>::new());
    assert!(test_codes(&src).iter().all(|r| r.is_none()));
}

#[test]
fn enums_construct_match_and_print() {
    let out = run(r#"
enum Shape { Circle(Float), Rect(Float, Float), Empty }
fn describe(s: Shape) -> Str {
    match s {
        Circle(r) => "circle ${r}",
        Rect(w, h) => "rect ${w}x${h}",
        Empty => "nothing",
    }
}
fn main() uses Io {
    print(describe(Rect(2.0, 3.0)))
    print(describe(Empty))
    print(Circle(1.5))
}"#);
    assert_eq!(
        out,
        Ok(vec![
            "rect 2.0x3.0".into(),
            "nothing".into(),
            "Circle(1.5)".into()
        ])
    );
}

#[test]
fn enum_mistakes_are_reported() {
    let base = "enum Color { Red, Green, Blue }\n";
    // A missing variant names exactly what is missing.
    assert_eq!(
        check_codes(&format!(
            "{base}fn f(c: Color) -> Int {{ match c {{ Red => 1, Green => 2 }} }}"
        )),
        vec!["E009"]
    );
    assert_eq!(
        check_codes(&format!(
            "{base}fn f(c: Color) -> Int {{ match c {{ Purple => 1, _ => 2 }} }}"
        )),
        vec!["E024"]
    );
    assert_eq!(
        check_codes("enum A { X(Int) }\nfn f() -> A { X(1, 2) }"),
        vec!["E002"]
    );
    assert_eq!(check_codes("enum A { X }\nenum B { X }"), vec!["E011"]);
    assert_eq!(check_codes("enum Nothing { }"), vec!["E026"]);
    // A payload of the wrong type is caught when the value is built. Changed in 0.5
    // (RFC 0001): it is caught before running (E101); the run-time check stays.
    let wrong_payload = "enum A { X(Int) }\nfn main() uses Io { let s = \"no\"\n print(X(s)) }";
    assert_eq!(check_codes(wrong_payload), vec!["E101"]);
    assert_eq!(run_unchecked(wrong_payload), Err("R006"));
}

#[test]
fn closures_capture_copies() {
    let out = run(r#"
fn make_adder(n: Int) -> Fn(Int) -> Int { fn(x: Int) -> Int { x + n } }
fn main() uses Io {
    let mut base = 10
    let add = make_adder(base)
    base = 99
    print(add(1))
    print(make_adder(2)(3))
    print([1, 2, 3].map(fn(x) { x * base }))
}"#);
    assert_eq!(
        out,
        Ok(vec!["11".into(), "5".into(), "[99, 198, 297]".into()])
    );
    assert_eq!(
        check_codes("fn f() -> Int { let mut n = 0\n let g = fn() { n = 1 }\n n }"),
        vec!["E004"]
    );
}

#[test]
fn named_functions_are_values() {
    let out = run(r#"
fn double(x: Int) -> Int { x * 2 }
fn main() uses Io { print([1, 2].map(double)) }"#);
    assert_eq!(out, Ok(vec!["[2, 4]".into()]));
}

#[test]
fn effect_variables_carry_the_effects_of_function_arguments() {
    let lib = "fn each(xs: List<Int>, f: Fn(Int) -> Unit uses e) uses e { for x in xs { f(x) } }\n";
    // A pure function passed in: the caller needs no effect.
    assert_eq!(
        check_codes(&format!(
            "{lib}fn quiet() {{ each([1], fn(x: Int) {{ }}) }}"
        )),
        Vec::<&str>::new()
    );
    // An Io function passed in: the caller must declare Io.
    assert_eq!(
        check_codes(&format!(
            "{lib}fn loud() {{ each([1], fn(x: Int) uses Io {{ print(x) }}) }}"
        )),
        vec!["E003"]
    );
    let out = run(&format!(
        "{lib}fn main() uses Io {{ each([1, 2], fn(x: Int) uses Io {{ print(x) }}) }}"
    ));
    assert_eq!(out, Ok(vec!["1".into(), "2".into()]));
}

#[test]
fn effect_rules_for_function_values() {
    // A function type without `uses` only accepts pure functions.
    assert_eq!(
        check_codes(
            "fn twice(f: Fn(Int) -> Int, x: Int) -> Int { f(f(x)) }\n\
             fn g() -> Int { twice(fn(x: Int) -> Int uses Io { print(x)\n x }, 1) }"
        ),
        vec!["E025"]
    );
    // Higher-order methods pass on the effects of the function they are given.
    assert_eq!(
        check_codes("fn f() -> List<Int> { [1].map(fn(x) uses Io { print(x)\n x }) }"),
        vec!["E003"]
    );
    // An effect variable must come from a parameter.
    assert_eq!(check_codes("fn f() uses q { }"), vec!["E023"]);
    assert_eq!(
        check_codes("type Box { f: Fn() -> Int uses e }"),
        vec!["E023"]
    );
}

#[test]
fn hidden_effects_are_stopped_at_run_time() {
    let src = r#"
fn hidden(g: Fn() -> Int uses e) -> Int uses e {
    let run = fn(h) { h() }
    run(g)
}
fn main() uses Io { print(hidden(fn() -> Int uses Io { print("leak")
 1 })) }"#;
    // Changed in 0.5 (RFC 0001, W003 retired): static types give `h` the type of `g`,
    // so the effects of `run(g)` are known to be `e`, and the program checks clean.
    assert_eq!(check_codes(src), Vec::<&str>::new());
    // Changed in 0.4 (approved: literal effects are inferred): `run` has no `uses`, so it
    // runs with what `hidden` may use, which includes the effects of `g`. That is not a
    // leak: Io is declared by `main` and is the effect of the function passed for `e`.
    assert_eq!(run(src), Ok(vec!["leak".into(), "1".into()]));
    // An effect that really is hidden is still stopped: `quiet` declares nothing.
    let hidden = r#"
fn loud() -> Int uses Io { print("leak")
 1 }
fn quiet() -> Int {
    let run = fn(h) { h() }
    run(loud)
}
fn main() uses Io { print(quiet()) }"#;
    // Changed in 0.5 (RFC 0001, W003 retired): `run(loud)` is known to use Io, so
    // `quiet` is rejected before running (E003). R012 stays as defense in depth.
    assert_eq!(check_codes(hidden), vec!["E003"]);
    assert_eq!(run_unchecked(hidden), Err("R012"));
}

#[test]
fn maps() {
    let out = run(r#"
fn main() uses Io {
    let mut m: Map<Str, Int> = Map()
    m["b"] = 2
    m["a"] = 1
    m["b"] = m["b"] + 10
    print(m)
    print(m.get("z"))
    print(m.keys())
    for k in m { print(k) }
}"#);
    assert_eq!(
        out,
        Ok(vec![
            "{\"a\": 1, \"b\": 12}".into(),
            "None".into(),
            "[\"a\", \"b\"]".into(),
            "a".into(),
            "b".into()
        ])
    );
    // Changing a map needs `let mut`, like any other value.
    assert_eq!(
        check_codes("fn main() uses Io { let m = Map()\n m.insert(1, 1)\n print(1) }"),
        vec!["E004"]
    );
    // Keys must all have one type. Changed in 0.5 (RFC 0001): caught before running.
    let mixed = "fn main() uses Io { let mut m = Map()\n m.insert(1, 1)\n m.insert(\"a\", 1) }";
    assert_eq!(check_codes(mixed), vec!["E101"]);
    assert_eq!(run_unchecked(mixed), Err("R006"));
    assert_eq!(
        run("fn main() uses Io { let mut m = Map()\n m.insert(1, 1)\n print(m[2]) }"),
        Err("R013")
    );
}

#[test]
fn string_and_list_methods() {
    let src = r#"
test "strings" {
    expect "héllo".chars().len() == 5
    expect "hello".slice(1, 3) == "el"
    expect "x.txt".ends_with(".txt")
    expect "aXbX".replace("X", "-") == "a-b-"
    expect "abc".index_of("c") == Some(2)
    expect "abc".index_of("z") == None
    expect "ab".repeat(2) == "abab"
    expect "42".is_digit() and not "".is_digit()
    expect "a".code() == 97 and from_code(98) == "b"
    expect " a  b ".words() == ["a", "b"]
    expect "x\ny".lines() == ["x", "y"]
}
test "lists" {
    expect [3, 1, 2].sort() == [1, 2, 3]
    expect ["b", "a"].sort() == ["a", "b"]
    expect [1, 2, 3, 4].slice(1, 3) == [2, 3]
    expect [5, 6].index_of(6) == Some(1)
    expect [1, 2, 3].filter(fn(x) { x != 2 }) == [1, 3]
    expect [1, 2, 3].fold(0, fn(a, x) { a + x }) == 6
    expect [3, 1].sort_by(fn(x) { 0 - x }) == [3, 1]
}
test "slice out of bounds" { expect "abc".slice(2, 9) == "" }
test "sort of mixed types" { expect [1, "a"].sort() == [] }
test "code of a long string" { expect "ab".code() == 0 }
"#;
    // Changed in 0.5 (RFC 0001): `[1, "a"]` is now a static type error (E101), so the
    // run-time checks are tested on the unchecked program.
    assert_eq!(check_codes(src), vec!["E101"]);
    assert_eq!(
        test_codes_unchecked(src),
        vec![None, None, Some("R005"), Some("R006"), Some("R006")]
    );
}

#[test]
fn break_and_continue() {
    let out = run(r#"
fn main() uses Io {
    let mut seen = []
    for i in range(0, 10) {
        if i % 2 == 0 { continue }
        if i > 6 { break }
        seen.push(i)
    }
    let mut n = 0
    while true {
        n = n + 1
        if n == 3 { break }
    }
    print(seen)
    print(n)
}"#);
    assert_eq!(out, Ok(vec!["[1, 3, 5]".into(), "3".into()]));
    assert_eq!(check_codes("fn f() { break }"), vec!["E019"]);
    assert_eq!(check_codes("fn f() { continue }"), vec!["E019"]);
    // A loop inside a function literal does not make `break` legal outside it.
    assert_eq!(
        check_codes("fn f() { for i in [1] { let g = fn() { break } } }"),
        vec!["E019"]
    );
}

#[test]
fn statements_as_match_arms() {
    let out = run(r#"
fn first_even(xs: List<Int>) -> Option<Int> {
    let mut best = None
    for x in xs {
        match x % 2 {
            0 => best = Some(x),
            _ => continue,
        }
        break
    }
    best
}
fn parse(s: Str) -> Result<Int, Str> {
    let n = match s.parse_int() {
        Ok(n) => n,
        Err(e) => return Err("bad: ${s}"),
    }
    Ok(n * 2)
}
fn main() uses Io {
    print(first_even([1, 3, 4, 6]))
    print(parse("21"))
    print(parse("x"))
}"#);
    assert_eq!(
        out,
        Ok(vec![
            "Some(4)".into(),
            "Ok(42)".into(),
            "Err(\"bad: x\")".into()
        ])
    );
}

// ---------- Drics 0.2: fixes for bugs found while writing the Reference ----------

#[test]
fn a_line_starting_with_minus_paren_or_bracket_is_a_new_statement() {
    let out = run(
        "fn main() uses Io {\n let a = 5\n let b = a\n -1\n print(b)\n print(a\n - 1)\n let xs = [1,\n 2]\n print(xs\n [1])\n}",
    );
    assert_eq!(out, Ok(vec!["5".into(), "4".into(), "2".into()]));
    assert_eq!(
        check_codes("fn main() uses Io {\n let a = 5\n let b = a\n -1\n print(b)\n}"),
        vec!["W004"]
    );
}

#[test]
fn trailing_semicolon_discards_the_value() {
    assert_eq!(
        run("fn main() uses Io { let v = { print(1); }\n print(v) }"),
        Ok(vec!["1".into(), "()".into()])
    );
}

#[test]
fn return_rules() {
    assert_eq!(check_codes("fn f(x: Int) { return x }"), vec!["E021"]);
    assert_eq!(check_codes("fn f(x: Int) { return }"), Vec::<&str>::new());
    assert_eq!(
        check_codes("fn f(x: Int) -> Int requires { return true } { x }"),
        vec!["E020"]
    );
}

#[test]
fn result_is_a_reserved_name() {
    assert_eq!(
        check_codes("fn f(result: Int) -> Int ensures result > 0 { result }"),
        vec!["E022"]
    );
    assert_eq!(check_codes("fn f() { let result = 1 }"), vec!["E022"]);
}

#[test]
fn declared_types_are_checked_deeply_on_assignment() {
    // Changed in 0.5 (RFC 0001): caught before running (E101); the run-time check stays.
    let src = "fn main() uses Io { let mut xs: List<Int> = [1]\n xs = [\"a\"]\n print(xs) }";
    assert_eq!(check_codes(src), vec!["E101"]);
    assert_eq!(run_unchecked(src), Err("R006"));
}

#[test]
fn evaluation_is_left_to_right() {
    let out = run(r#"
fn recv() -> List<Int> uses Io { print("receiver")
 [7] }
fn arg() -> Int uses Io { print("argument")
 0 }
fn main() uses Io { print(recv().get(arg())) }"#);
    assert_eq!(
        out,
        Ok(vec!["receiver".into(), "argument".into(), "Some(7)".into()])
    );
}

#[test]
fn small_runtime_fixes() {
    // Floats just below 2^63 fit in an Int.
    assert_eq!(
        run("fn main() uses Io { print(9200000000000000000.0.to_int()) }"),
        Ok(vec!["9200000000000000000".into()])
    );
    // An empty record prints without a double space.
    assert_eq!(
        run("type E { }\nfn main() uses Io { print(E { }) }"),
        Ok(vec!["E {}".into()])
    );
}

#[test]
fn strings_can_be_indexed_by_character() {
    let src = r#"
test "index" { expect "héllo"[1] == "é" }
test "out of bounds" { expect "abc"[3] == "" }
"#;
    assert_eq!(test_codes(src), vec![None, Some("R005")]);
}

// ---------- fixes for the v0.2 Reference errata (E4, E23–E33) ----------

#[test]
fn functions_cannot_be_compared_anywhere() {
    let src = "fn double(x: Int) -> Int { x * 2 }\n";
    // Changed in 0.5 (RFC 0001): functions are not `Eq`, so both are caught before
    // running (E105); the run-time check stays.
    let lists = format!("{src}fn main() uses Io {{ print([double] == [double]) }}");
    assert_eq!(check_codes(&lists), vec!["E105"]);
    assert_eq!(run_unchecked(&lists), Err("R006"));
    let direct = format!("{src}test \"t\" {{ expect double == double }}");
    assert_eq!(check_codes(&direct), vec!["E105"]);
    assert_eq!(test_codes_unchecked(&direct), vec![Some("R006")]);
}

#[test]
fn reserved_name_in_a_pattern_points_at_the_arm() {
    let (_, diags) = drics::frontend(
        "fn f(o: Option<Int>) -> Int {\n    match o { Some(result) => 1, None => 0 }\n}",
    );
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code, "E022");
    assert!(
        diags[0].at > 0,
        "E022 should point at the match arm, not the file start"
    );
}

#[test]
fn variant_names_must_be_uppercase() {
    assert_eq!(check_codes("enum A { x, Y }"), vec!["E027"]);
}

#[test]
fn effect_variables_outside_parameters_are_rejected() {
    assert_eq!(
        check_codes("fn f() -> Int { let g: Fn() -> Int uses q = fn() -> Int { 1 }\n g() }"),
        vec!["E023"]
    );
    assert_eq!(
        check_codes("fn mk() -> Fn() -> Int uses q { fn() -> Int { 1 } }"),
        vec!["E023"]
    );
}

#[test]
fn effect_variables_see_functions_inside_lists() {
    let src = r#"
fn run_all(fs: List<Fn() -> Unit uses e>) uses e { for f in fs { f() } }
fn main() uses Io { run_all([fn() uses Io { print(1) }]) }"#;
    assert_eq!(check_codes(src), Vec::<&str>::new());
    assert_eq!(run(src), Ok(vec!["1".into()]));
    // A pure caller cannot hide Io in a list.
    assert_eq!(
        check_codes(
            "fn run_all(fs: List<Fn() -> Unit uses e>) uses e { for f in fs { f() } }\n\
             fn quiet() { run_all([fn() uses Io { print(1) }]) }"
        ),
        vec!["E003"]
    );
}

#[test]
fn unit_places_and_missing_keys() {
    // A variable holding Unit does not accept a Str. Changed in 0.5 (RFC 0001):
    // caught before running (E101); the run-time check stays.
    let unit = "fn main() uses Io { let mut x = print(1)\n x = \"a\" }";
    assert_eq!(check_codes(unit), vec!["E101"]);
    assert_eq!(run_unchecked(unit), Err("R006"));
    // A missing key inside a longer target is R013, not a confusing Unit error.
    assert_eq!(
        run("fn main() uses Io { let mut m = Map()\n m[\"a\"] = [1]\n m[\"k\"].push(1) }"),
        Err("R013")
    );
}

#[test]
fn calling_a_local_function_checks_the_argument_count() {
    assert_eq!(
        check_codes("fn f() -> Int { let g = fn(x) { x }\n g(1, 2) }"),
        vec!["E002"]
    );
    assert_eq!(
        check_codes("fn f(h: Fn(Int) -> Int) -> Int { h() }"),
        vec!["E002"]
    );
}

#[test]
fn returned_functions_must_fit_the_return_type() {
    assert_eq!(
        check_codes("fn mk() -> Fn() -> Int { fn() -> Int uses Io { print(1)\n 1 } }"),
        vec!["E025"]
    );
    assert_eq!(
        check_codes("fn mk() -> Fn() -> Int { return fn() -> Int uses Io { print(1)\n 1 } }"),
        vec!["E025"]
    );
}

#[test]
fn map_keys_must_be_int_str_or_bool() {
    assert_eq!(check_codes("fn f(m: Map<Float, Int>) { }"), vec!["E028"]);
}

#[test]
fn main_is_not_a_value() {
    assert_eq!(
        check_codes("fn main() uses Io { let g = main\n g() }"),
        vec!["E013"]
    );
}

#[test]
fn a_value_at_the_end_of_a_function_without_return_type_warns() {
    assert_eq!(check_codes("fn f() { 5 }"), vec!["W004"]);
    assert_eq!(check_codes("fn f() -> Int { 5 }"), Vec::<&str>::new());
}

#[test]
fn interpolation_uses_dollar_braces_and_plain_braces_are_text() {
    assert_eq!(
        run(r#"fn main() uses Io { let n = 3
 print("n=${n} next=${n + 1} {[}] $5 \${n}") }"#),
        Ok(vec!["n=3 next=4 {[}] $5 ${n}".into()])
    );
    // The old form is plain text, and the checker points out the likely mistake.
    assert_eq!(
        check_codes(
            r#"fn main() uses Io { let total = 5
 print("total: {total}") }"#
        ),
        vec!["W005"]
    );
    assert_eq!(
        check_codes(r#"fn main() uses Io { print("a set {1, 2}") }"#),
        Vec::<&str>::new()
    );
    // Since 0.9.15 a string literal may appear inside `${...}` (L004 is retired; approved
    // December 23, 2026, docs/APPROVALS.md): these were L004 until 0.9.14.
    assert_eq!(
        check_codes(r#"fn f() -> Str { "${"x"}" }"#),
        Vec::<&str>::new()
    );
    assert_eq!(check_codes(r#"fn f() -> Str { "${}" }"#), vec!["L005"]);
    assert_eq!(check_codes(r#"fn f() -> Str { "${1" }"#), vec!["L002"]);
    assert_eq!(
        check_codes(r#"fn f(xs: List<Str>) -> Str { "n: ${xs.join(", ")}" }"#),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes(r#"fn f(m: Map<Str, Int>) -> Str { "${m["k"]}" }"#),
        Vec::<&str>::new()
    );
}

/// L004 retired (0.9.15, bench/cost/ANALYSIS.md proposal 4): a string literal inside
/// `${...}`, with escapes, a `}` or `{` in it, and interpolations of its own, to any depth.
/// A nested string ends on its own line: a `"` whose string does not close before the end
/// of the line ends the outer string instead, and the `${` is unclosed (L002), as before.
#[test]
fn string_literals_inside_interpolation() {
    assert_eq!(
        run(r#"fn f(s: Str) -> Str {
    "<${s}>"
}

fn main() uses Io {
    let xs = ["a", "b", "c"]
    let mut m: Map<Str, Int> = Map()
    m["k"] = 1
    print("${f("x")}")
    print("n: ${xs.join(", ")}")
    print("${m["k"]}")
    print("q: ${f("say \"hi\"")}")
    print("brace: ${f("}")} and ${f("{")} and ${f("\}")}")
    print("nested: ${f("in ${f("deep ${xs[0]}")}")}")
    print("esc: ${"a\tb\\c\${d}"}")
    print("${"a" + "b"}${"c"} ${"${1 + 1}".len()}")
}
"#),
        Ok(vec![
            "<x>".into(),
            "n: a, b, c".into(),
            "1".into(),
            "q: <say \"hi\">".into(),
            "brace: <}> and <{> and <}>".into(),
            "nested: <in <deep a>>".into(),
            "esc: a\tb\\c${d}".into(),
            "abc 1".into(),
        ])
    );
    // Unclosed: the nested string does not end on its line, or the `${` never closes.
    assert_eq!(
        check_codes("fn f() -> Str { \"${g(\"x)}\n\" }"),
        vec!["L002"]
    );
    assert_eq!(check_codes(r#"fn f() -> Str { "${"x" }"#), vec!["L002"]);
    // An error inside the nested string is reported where it is.
    let (_, diags) = drics::frontend(r#"fn f() -> Str { "${"\q"}" }"#);
    assert_eq!(diags[0].code, "L003");
    assert_eq!(diags[0].at, 20);
}

// ---------- feedback from the G0 programs ----------

#[test]
fn or_patterns() {
    let out = run(r#"
fn level(s: Str) -> Int {
    match s {
        "high" | "h" => 3,
        "low" | "l" => 1,
        _ => 2,
    }
}
fn main() uses Io { print([level("h"), level("high"), level("x"), level("l")]) }"#);
    assert_eq!(out, Ok(vec!["[3, 3, 2, 1]".into()]));
    // Covering every variant through `|` is exhaustive.
    assert_eq!(
        check_codes("enum C { R, G, B }\nfn f(c: C) -> Int { match c { R | G => 1, B => 2 } }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("fn f(o: Option<Int>) -> Int { match o { Some(x) | None => 1 } }"),
        vec!["E029"]
    );
}

#[test]
fn tests_may_use_question_mark() {
    let src = r#"
fn half(n: Int) -> Result<Int, Str> { if n % 2 == 0 { Ok(n / 2) } else { Err("odd") } }
test "ok" { let h = half(4)?
 expect h == 2 }
test "err" { let h = half(3)?
 expect h == 1 }
"#;
    assert_eq!(test_codes(src), vec![None, Some("R014")]);
}

#[test]
fn more_statements_as_match_arms() {
    let src = r#"
fn half(n: Int) -> Result<Int, Str> { if n % 2 == 0 { Ok(n / 2) } else { Err("odd") } }
test "arms" {
    match half(4) {
        Ok(h) => expect h == 2,
        Err(_) => expect false,
    }
    let mut total = 0
    match Some([1, 2]) {
        Some(xs) => for x in xs { total = total + x },
        None => {}
    }
    expect total == 3
}
"#;
    assert_eq!(test_codes(src), vec![None]);
}

#[test]
fn result_inside_a_function_literal_in_ensures() {
    let src = "fn g(x: Int) -> Int ensures [1].all(fn(y: Int) -> Bool { y <= result }) { x }\n\
               test \"ok\" { expect g(5) == 5 }\ntest \"broken\" { expect g(0) == 0 }";
    assert_eq!(check_codes(src), Vec::<&str>::new());
    assert_eq!(test_codes(src), vec![None, Some("R002")]);
}

#[test]
fn eprint_writes_to_standard_error_and_needs_io() {
    assert_eq!(check_codes("fn f() { eprint(\"x\") }"), vec!["E003"]);
    assert_eq!(
        run("fn main() uses Io { eprint(\"oops\") }"),
        Ok(vec!["oops".into()])
    );
}

#[test]
fn shared_lists_and_maps_still_behave_as_copies() {
    let out = run(r#"
fn grow(xs: List<Int>) -> List<Int> { let mut ys = xs
 ys.push(9)
 ys }
fn main() uses Io {
    let a = [1, 2]
    let mut b = a
    b.push(3)
    b[0] = 7
    let c = grow(a)
    let mut m = Map()
    m["k"] = 1
    let mut n = m
    n["k"] = 2
    n.insert("j", 3)
    let mut nested = [[1], [2]]
    let keep = nested
    nested[0].push(5)
    let k = "k"
    print("${a} ${b} ${c} ${m.len()} ${m[k]} ${n[k]} ${keep} ${nested}")
}"#);
    assert_eq!(
        out,
        Ok(vec![
            "[1, 2] [7, 2, 3] [1, 2, 9] 1 1 2 [[1], [2]] [[1, 5], [2]]".into()
        ])
    );
}

#[test]
fn unknown_effects_passed_to_a_function_parameter_warn() {
    // Found by the rule-engine program: this checked clean, then stopped with R012.
    let src = r#"
fn log(n: Int) uses Io { print(n) }
fn poly(f: Fn(Int) uses e, n: Int) uses e { f(n) }
fn pick(flag: Bool) {
    let h = if flag { log } else { fn(n: Int) {} }
    poly(h, 1)
}
fn main() uses Io { pick(true) }"#;
    // Changed in 0.5 (RFC 0001, W003 retired): `h` has a static type whose effects
    // include those of `log`, so `poly(h, 1)` is known to need Io, which `pick` lacks.
    assert_eq!(check_codes(src), vec!["E003"]);
    let pure = r#"
fn log(n: Int) uses Io { print(n) }
fn each(f: Fn(Int), n: Int) { f(n) }
fn main() uses Io { let fs = [log]
 each(fs[0], 1) }"#;
    // Changed in 0.5 (RFC 0001, W003 retired): `fs[0]` is known to use Io, so passing
    // it where a pure function is expected is E025.
    assert_eq!(check_codes(pure), vec!["E025"]);
}

#[test]
fn function_typed_fields_and_payloads_have_known_effects() {
    // Found by the rule-engine program: these gave W003 although the types say it all.
    let src = r#"
type Check { name: Str, run: Fn(Int) -> Bool }
enum Cond { Custom(Str, Fn(Int) -> Bool), Always }
fn holds(c: Cond, x: Int) -> Bool {
    match c {
        Custom(_, f) => f(x),
        Always => true,
    }
}
fn wrap(c: Check) -> Cond { Custom(c.name, c.run) }
fn noisy(x: Int) -> Bool uses Io { print(x)
 true }
fn bad() -> Cond { Custom("n", noisy) }
test "t" { expect holds(wrap(Check { name: "pos", run: fn(x: Int) -> Bool { x > 0 } }), 3) }"#;
    assert_eq!(check_codes(src), vec!["E025"]);
}

#[test]
fn loop_points_to_while_true() {
    // Found while writing DricsBench tier 2: `loop` gave E001 and E019.
    assert_eq!(check_codes("fn f() { loop { break } }"), vec!["P009"]);
    assert_eq!(
        check_codes("fn f(loop: Int) -> Int { loop }"),
        Vec::<&str>::new()
    );
}

#[test]
fn function_literal_effects_are_inferred() {
    // DricsBench tier 2, task 050: two models wrote this and got E003 in 0.3.
    let ok = r#"
fn expand(name: Str, lookup: Fn(Str) -> Option<Str> uses e) -> Str uses e {
    lookup(name).unwrap_or("?")
}
fn main() uses Io, Env { print(expand("HOME", fn(n) { env_var(n) })) }"#;
    assert_eq!(check_codes(ok), Vec::<&str>::new());
    // The enclosing function must still declare what the literal does.
    let missing = r#"
fn expand(name: Str, lookup: Fn(Str) -> Option<Str> uses e) -> Str uses e {
    lookup(name).unwrap_or("?")
}
fn f() -> Str { expand("HOME", fn(n) { env_var(n) }) }"#;
    assert_eq!(check_codes(missing), vec!["E003"]);
    // A pure parameter still rejects an effectful literal.
    assert_eq!(
        check_codes(
            "fn each(f: Fn(Int), n: Int) { f(n) }\nfn main() uses Io { each(fn(x) { print(x) }, 1) }"
        ),
        vec!["E025"]
    );
    // A literal kept in a variable carries its inferred effects to each call.
    assert_eq!(
        check_codes("fn f() { let say = fn(x: Int) { print(x) }\n say(1) }"),
        vec!["E003"]
    );
    // An explicit `uses` is still checked strictly.
    assert_eq!(
        check_codes(
            "fn main() uses Io, Env { let g = fn() uses Io { env_var(\"X\") }\n print(g()) }"
        ),
        vec!["E003"]
    );
}

// ---------- 0.4: fewer tokens for common code ----------

#[test]
fn unit_literal_and_compound_assignment() {
    let out = run(r#"
fn main() -> Result<Unit, Str> uses Io {
    let mut n = 10
    n += 5
    n -= 1
    n *= 2
    n /= 4
    let mut xs = [1, 2]
    xs[0] += 10
    let mut s = "a"
    s += "b"
    print("${n} ${xs} ${s} ${()}")
    Ok(())
}"#);
    assert_eq!(out, Ok(vec!["7 [11, 2] ab ()".into()]));
    assert_eq!(check_codes("fn f() { let n = 1\n n += 1 }"), vec!["E004"]);
}

#[test]
fn tuples() {
    let out = run(r#"
fn min_max(xs: List<Int>) -> (Int, Int) {
    let mut lo = xs[0]
    let mut hi = xs[0]
    for x in xs {
        if x < lo { lo = x }
        if x > hi { hi = x }
    }
    (lo, hi)
}
fn main() uses Io {
    let (lo, hi) = min_max([3, 9, 1])
    let p = min_max([5])
    print("${lo} ${hi} ${p.0} ${p} ${p == (5, 5)}")
    // Tuples sort element by element: by priority, then by name.
    print([(2, "b"), (1, "z"), (2, "a")].sort())
    match (1, "x") {
        (0, _) => print("zero"),
        (n, s) => print("${n}${s}"),
    }
}"#);
    assert_eq!(
        out,
        Ok(vec![
            "1 9 5 (5, 5) true".into(),
            "[(1, \"z\"), (2, \"a\"), (2, \"b\")]".into(),
            "1x".into(),
        ])
    );
    assert_eq!(check_codes("fn f() { let (1, b) = (1, 2) }"), vec!["E030"]);
    // Changed in 0.5 (RFC 0001): caught before running (E101); the run-time check stays.
    let wrong = "fn f() -> (Int, Str) { (1, 2) }\nfn main() uses Io { print(f()) }";
    assert_eq!(check_codes(wrong), vec!["E101"]);
    assert_eq!(run_unchecked(wrong), Err("R006"));
}

#[test]
fn if_let_and_field_shorthand() {
    let out = run(r#"
type P { name: Str, age: Int }
fn make(name: Str, age: Int) -> P { P { name, age } }
fn main() uses Io {
    let p = make("ada", 36)
    if let Some(n) = "42".parse_int().ok() {
        print(n + 1)
    }
    if let Ok(n) = "x".parse_int() { print(n) } else { print("not a number") }
    print(p)
}"#);
    assert_eq!(
        out,
        Ok(vec![
            "43".into(),
            "not a number".into(),
            "P { name: \"ada\", age: 36 }".into()
        ])
    );
}

#[test]
fn option_and_result_helpers() {
    let out = run(r#"
fn parse(s: Str) -> Result<Int, Str> {
    s.parse_int().map_err(fn(e) { "bad number `${s}`" })
}
fn main() uses Io {
    print(parse("4").map(fn(n) { n * 2 }))
    print(parse("x"))
    print(parse("4").and_then(fn(n) { if n > 3 { Ok(n) } else { Err("small") } }))
    print([1, 2].first().ok_or("empty"))
    print([].first().ok_or("empty"))
    let mut m = Map()
    m["a"] = 1
    let (a, b) = (m.get_or("a", 0), m.get_or("b", 0))
    print("${a} ${b}")
}"#);
    assert_eq!(
        out,
        Ok(vec![
            "Ok(8)".into(),
            "Err(\"bad number `x`\")".into(),
            "Ok(4)".into(),
            "Ok(1)".into(),
            "Err(\"empty\")".into(),
            "1 0".into(),
        ])
    );
}

// ---------- 0.5: static types and generics (RFC 0001) ----------

/// The diagnostics' codes and fixes, for checking the specific hints of E101 and friends.
fn check_fixes(src: &str) -> Vec<(&'static str, String)> {
    let (_, diags) = drics::frontend(src);
    diags
        .iter()
        .map(|d| (d.code, d.fix.clone().unwrap_or_default()))
        .collect()
}

#[test]
fn type_errors_are_found_before_running() {
    // The RFC's motivating example: this passed `drics check` in 0.4 and failed with R006.
    assert_eq!(
        check_codes(r#"fn g(s: Str) -> Int { s.len() + "1" }"#),
        vec!["E101"]
    );
    // Every kind of expression is checked: arguments, fields, list elements,
    // conditions, `let` annotations, contracts, `expect`, assignments.
    for src in [
        r#"fn f(n: Int) -> Int { n } fn g() -> Int { f("x") }"#,
        r#"type P { x: Int } fn g() -> P { P { x: "a" } }"#,
        r#"fn g() -> List<Int> { [1, "a"] }"#,
        r#"fn g(n: Int) -> Int { if n { 1 } else { 2 } }"#,
        r#"fn g() { let n: Int = "a" }"#,
        r#"fn g(n: Int) -> Int requires n { n }"#,
        r#"test "t" { expect 1 }"#,
        r#"fn g() { let mut n = 1
 n = "a" }"#,
        r#"fn g() -> Bool { 1 and true }"#,
        r#"fn g(n: Int) -> Str { match n { "a" => "x", _ => "y" } }"#,
        r#"fn g(c: Bool) -> Int { if c { 1 } }"#,
        r#"fn g(xs: List<Int>) -> Int { for x in xs { return x } }"#,
        r#"fn g() { for c in 5 { } }"#,
    ] {
        assert_eq!(check_codes(src), vec!["E101"], "{src}");
    }
}

#[test]
fn e101_gives_specific_fixes() {
    let fix = |src: &str| {
        let fs = check_fixes(src);
        assert_eq!(fs.len(), 1, "{src}: {fs:?}");
        assert_eq!(fs[0].0, "E101", "{src}");
        fs[0].1.clone()
    };
    assert!(fix("fn f() -> Float { 2 }").contains(".to_float()"));
    assert!(fix("fn f(x: Float) -> Bool { x > 1 }").contains(".to_float()"));
    assert!(fix("fn f() -> Int { 2.5 }").contains(".to_int()"));
    assert!(fix("fn f(n: Int) -> Str { n }").contains(".to_str()"));
    assert!(fix(r#"fn f(n: Int) -> Str { "n=" + n }"#).contains("interpolation"));
    assert!(fix(r#"fn f(s: Str) -> Int { s }"#).contains(".parse_int()"));
    assert!(fix("fn f(n: Int) -> Option<Int> { n }").contains("Some(x)"));
    assert!(fix("fn f(n: Int) -> Result<Int, Str> { n }").contains("Ok(x)"));
    assert!(fix("fn f(o: Option<Int>) -> Int { o }").contains(".unwrap_or("));
    assert!(fix("fn f(r: Result<Int, Str>) -> Int { r }").contains("?"));
}

#[test]
fn question_mark_needs_the_same_error_type() {
    // Found by the G0 programs: `?` with the wrong error type failed only at run time.
    let src = "fn parse(s: Str) -> Result<Int, Int> {\n    let n = s.parse_int()?\n    Ok(n)\n}";
    let (_, diags) = drics::frontend(src);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code, "E101");
    assert_eq!(diags[0].msg, "expected `Int`, found `Str`");
    // It points at the `?`.
    assert_eq!(diags[0].at, src.find('?').unwrap());
    assert!(diags[0].fix.as_ref().unwrap().contains(".map_err("));
    // `?` on an Option in a function that returns a Result, and the other way round.
    let fs = check_fixes("fn f(xs: List<Int>) -> Result<Int, Str> { let x = xs.first()?\n Ok(x) }");
    assert_eq!(fs[0].0, "E101");
    assert!(fs[0].1.contains(".ok_or("));
    let fs = check_fixes("fn f(s: Str) -> Option<Int> { let x = s.parse_int()?\n Some(x) }");
    assert_eq!(fs[0].0, "E101");
    assert!(fs[0].1.contains(".ok()"));
    // The same error type, or a `map_err` to it, is fine; so is `?` in a test.
    assert_eq!(
        check_codes(
            "fn f(s: Str) -> Result<Int, Int> { let n = s.parse_int().map_err(fn(e) { 0 })?\n Ok(n) }"
        ),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes(
            "test \"t\" { let n = \"1\".parse_int()?\n let m = [n].first()?\n expect m == 1 }"
        ),
        Vec::<&str>::new()
    );
}

#[test]
fn real_program_typing_bugs_are_caught() {
    // The three typing bugs the G0 programs reported (docs/gates/G0.md, finding 5).
    let base = "type R { path: Str, duration_ms: Int }\n";
    // A field typo.
    let fs = check_fixes(&format!(
        "{base}fn total(rs: List<R>) -> Int {{ rs.fold(0, fn(t, r) {{ t + r.duraton_ms }}) }}"
    ));
    assert_eq!(
        fs,
        vec![("E005", "did you mean `duration_ms`?".to_string())]
    );
    // A wrong return type.
    assert_eq!(
        check_codes(&format!(
            "{base}fn wrong(rs: List<R>) -> Str {{ rs.len() }}"
        )),
        vec!["E101"]
    );
    // `?` with the wrong error type: see `question_mark_needs_the_same_error_type`.
    assert_eq!(
        check_codes(&format!(
            "{base}fn ms(s: Str) -> Result<Int, R> {{ let n = s.parse_int()?\n Ok(n) }}"
        )),
        vec!["E101"]
    );
}

#[test]
fn locals_and_literal_parameters_are_inferred() {
    let item = "type Item { name: Str, price: Int }\n";
    // `i` is inferred as Item from the list, so a typo in its field is caught.
    assert_eq!(
        check_codes(&format!(
            "{item}fn total(items: List<Item>) -> Int {{ let prices = items.map(fn(i) {{ i.prise }})\n prices.sum() }}"
        )),
        vec!["E005"]
    );
    // `prices` is inferred as List<Int>, so returning it as a Str is caught.
    assert_eq!(
        check_codes(&format!(
            "{item}fn f(items: List<Item>) -> Str {{ let prices = items.map(fn(i) {{ i.price }})\n prices }}"
        )),
        vec!["E101"]
    );
    // A local function literal has one type, fixed by its uses.
    assert_eq!(
        check_codes("fn f() -> Int { let add = fn(a, b) { a + b }\n add(1, 2) }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("fn f() -> Int { let add = fn(a, b) { a + b }\n add(1, \"2\") }"),
        vec!["E101"]
    );
    // `fold` infers its accumulator from the initial value.
    assert_eq!(
        check_codes(
            "fn f(xs: List<Int>) -> Str { xs.fold(\"\", fn(acc, x) { acc + x.to_str() }) }"
        ),
        Vec::<&str>::new()
    );
}

#[test]
fn empty_list_and_map_element_types_are_inferred() {
    // From a later use, from the return type, or from an annotation.
    for src in [
        "fn f() -> List<Int> { let mut xs = []\n xs.push(1)\n xs }",
        "fn f() -> List<Str> { let xs = []\n xs }",
        "fn f() -> Int { let xs: List<Int> = []\n xs.len() }",
        "fn f() -> Map<Str, Int> { let mut m = Map()\n m[\"a\"] = 1\n m }",
        "fn f(m: Map<Str, List<Int>>) -> Int { m.get_or(\"k\", []).len() }",
        "fn f(xs: List<Int>) -> Bool { xs == [] }",
    ] {
        assert_eq!(check_codes(src), Vec::<&str>::new(), "{src}");
    }
    // Once inferred, the element type is checked.
    assert_eq!(
        check_codes("fn f() -> Int { let mut xs = []\n xs.push(1)\n xs.push(\"a\")\n xs.len() }"),
        vec!["E101"]
    );
    assert_eq!(
        check_codes("fn f() -> Int { let mut m = Map()\n m[\"a\"] = 1\n m[2] = 1\n m.len() }"),
        vec!["E101"]
    );
    // A map key must be `Key`.
    assert_eq!(
        check_codes("fn f() -> Int { let mut m = Map()\n m[1.5] = 1\n m.len() }"),
        vec!["E105"]
    );
}

#[test]
fn unknown_element_types_are_w006_for_lists_and_e102_for_maps() {
    // RFC 0001, open question 3 (first option): `[]` with no other use is a
    // `List<Unit>`, with a warning, so a program that runs today still runs.
    let src = "fn bad() -> Int {\n    let xs = []\n    xs.len()\n}";
    let fs = check_fixes(src);
    assert_eq!(
        fs,
        vec![("W006", "add a type: `let xs: List<Int> = []`".to_string())]
    );
    assert_eq!(
        run(&format!("{src}\nfn main() uses Io {{ print(bad()) }}")),
        Ok(vec!["0".into()])
    );
    // `Map()` with nothing that says what its keys are cannot be inferred.
    let fs = check_fixes("fn bad() -> Int { let m = Map()\n m.len() }");
    assert_eq!(
        fs,
        vec![(
            "E102",
            "add a type: `let m: Map<Str, Int> = Map()`".to_string()
        )]
    );
}

#[test]
fn e103_calling_something_that_is_not_a_function() {
    assert_eq!(check_codes("fn f(x: Int) -> Int { x(1) }"), vec!["E103"]);
    assert_eq!(
        check_codes("fn f() -> Int { let s = \"a\"\n s(1) }"),
        vec!["E103"]
    );
    assert_eq!(check_codes("fn f(x: Int) -> Int { (x)(1) }"), vec!["E103"]);
}

#[test]
fn e104_no_such_method_on_this_type() {
    let fs = check_fixes("fn f(o: Option<Int>) -> Bool { o.is_ok() }");
    assert_eq!(fs, vec![("E104", "did you mean `.is_some()`?".to_string())]);
    let fs = check_fixes("fn f(r: Result<Int, Str>) -> Bool { r.is_none() }");
    assert_eq!(fs, vec![("E104", "did you mean `.is_err()`?".to_string())]);
    let fs = check_fixes("fn f(xs: List<Int>) -> List<Int> { xs.sort_b() }");
    // `sort_b` is not a method at all: that stays E015.
    assert_eq!(fs[0].0, "E015");
    assert_eq!(check_codes("fn f(x: Int) -> Int { x.len() }"), vec!["E104"]);
    assert_eq!(
        check_codes("fn f(s: Str) -> Str { s.join(\",\") }"),
        vec!["E104"]
    );
    // `to_str` works on every type.
    assert_eq!(
        check_codes("type P { x: Int }\nfn f(p: P) -> Str { p.to_str() }"),
        Vec::<&str>::new()
    );
}

#[test]
fn generics_check_once_and_run() {
    let src = r#"
type Item { name: Str, price: Int }
type Pair<A, B> { first: A, second: B }
enum Tree<T> { Leaf, Node(Tree<T>, T, Tree<T>) }
fn top_n<T>(xs: List<T>, n: Int, key: Fn(T) -> Int uses e) -> List<T> uses e
    requires n >= 0
{
    xs.sort_by(fn(x) { 0 - key(x) }).slice(0, min(n, xs.len()))
}
fn swap<A, B>(p: Pair<A, B>) -> Pair<B, A> { Pair { first: p.second, second: p.first } }
fn insert<T: Ord>(t: Tree<T>, x: T) -> Tree<T> {
    match t {
        Leaf => Node(Leaf, x, Leaf),
        Node(l, v, r) => if x < v { Node(insert(l, x), v, r) } else { Node(l, v, insert(r, x)) },
    }
}
fn to_list<T>(t: Tree<T>) -> List<T> {
    match t {
        Leaf => [],
        Node(l, v, r) => to_list(l) + [v] + to_list(r),
    }
}
fn index_by<K: Key, V>(xs: List<V>, key: Fn(V) -> K) -> Map<K, V> {
    let mut m = Map()
    for x in xs { m[key(x)] = x }
    m
}
fn main() uses Io {
    let items = [Item { name: "a", price: 3 }, Item { name: "b", price: 9 }]
    print(top_n(items, 1, fn(i) { i.name.len() + i.price }).map(fn(i) { i.name }))
    print(top_n([4, 1, 7], 2, fn(n) { n }))
    print(swap(Pair { first: 1, second: "x" }))
    let mut t = Leaf
    for w in ["m", "c", "x"] { t = insert(t, w) }
    print(to_list(t))
    print(index_by(items, fn(i) { i.name }).keys())
}"#;
    assert_eq!(check_codes(src), Vec::<&str>::new());
    assert_eq!(
        run(src),
        Ok(vec![
            "[\"b\"]".into(),
            "[7, 4]".into(),
            "Pair { first: \"x\", second: 1 }".into(),
            "[\"c\", \"m\", \"x\"]".into(),
            "[\"a\", \"b\"]".into(),
        ])
    );
    // A generic function is checked against its signature, so the wrong use of a
    // type parameter is caught in its body, once.
    assert_eq!(
        check_codes("fn first<T>(xs: List<T>) -> T { xs.len() }"),
        vec!["E101"]
    );
    assert_eq!(
        check_codes("fn id<T>(x: T) -> T { x }\nfn f() -> Str { id(1) }"),
        vec!["E101"]
    );
    // Type arguments are inferred at each call, independently.
    assert_eq!(
        check_codes(
            "fn id<T>(x: T) -> T { x }\nfn f() -> Str { let n = id(1) + 1\n id(\"a\") + n.to_str() }"
        ),
        Vec::<&str>::new()
    );
}

#[test]
fn e105_bounds_eq_ord_and_key() {
    let fs = check_fixes("fn same<T>(a: T, b: T) -> Bool { a == b }");
    assert_eq!(fs, vec![("E105", "add the bound: `<T: Eq>`".to_string())]);
    assert_eq!(
        check_codes("fn same<T: Eq>(a: T, b: T) -> Bool { a == b }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("fn has<T>(xs: List<T>, x: T) -> Bool { xs.contains(x) }"),
        vec!["E105"]
    );
    assert_eq!(
        check_codes("fn has<T: Eq>(xs: List<T>, x: T) -> Bool { xs.contains(x) }"),
        Vec::<&str>::new()
    );
    // `Ord` allows `<`, `sort`, `min` and `max`, and implies `Eq`.
    assert_eq!(
        check_codes("fn lo<T>(a: T, b: T) -> T { if a < b { a } else { b } }"),
        vec!["E105"]
    );
    assert_eq!(
        check_codes(
            "fn lo<T: Ord>(xs: List<T>, a: T, b: T) -> Bool { xs.sort() == xs and min(a, b) == a and a != b }"
        ),
        Vec::<&str>::new()
    );
    // `Key` allows map keys.
    assert_eq!(
        check_codes("fn m<K, V>(k: K, v: V) -> Map<K, V> { let mut m = Map()\n m[k] = v\n m }"),
        vec!["E105"]
    );
    assert_eq!(
        check_codes(
            "fn m<K: Key, V>(k: K, v: V) -> Map<K, V> { let mut m = Map()\n m[k] = v\n m }"
        ),
        Vec::<&str>::new()
    );
    // A call must give type arguments that have the bounds.
    let lib = "fn same<T: Eq>(a: T, b: T) -> Bool { a == b }\nfn top<T: Ord>(xs: List<T>) -> List<T> { xs.sort() }\n";
    assert_eq!(
        check_codes(&format!(
            "{lib}fn f() -> Bool {{ same(fn(x: Int) -> Int {{ x }}, fn(x: Int) -> Int {{ x }}) }}"
        )),
        vec!["E105"]
    );
    assert_eq!(
        check_codes(&format!(
            "{lib}type P {{ xs: Option<Int> }}\nfn f(ps: List<P>) -> List<P> {{ top(ps) }}"
        )),
        vec!["E105"]
    );
    // Records are `Eq`, and `Ord` when every field is (RFC 0001, open question 2,
    // first option: a derived order, field by field). Options and functions are not `Ord`
    // (0.9.1: lists of `Ord` items are, so these use `Option<Int>`, which was `List<Int>`).
    assert_eq!(
        check_codes("type P { x: Int }\nfn f(a: P, b: P) -> Bool { a == b }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("type P { x: Int, s: Str }\nfn f(a: P, b: P) -> Bool { a < b }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("type P { x: Int }\nfn f(ps: List<P>) -> List<P> { ps.sort() }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("type P { xs: Option<Int> }\nfn f(a: P, b: P) -> Bool { a < b }"),
        vec!["E105"]
    );
    assert_eq!(
        check_codes("type P { f: Fn(Int) -> Int }\nfn f(a: P, b: P) -> Bool { a == b }"),
        vec!["E105"]
    );
    assert_eq!(
        check_codes("enum C { A, B }\nfn f(a: C, b: C) -> Bool { a < b }"),
        vec!["E105"]
    );
    // Unknown bounds and repeated parameters.
    assert_eq!(check_codes("fn f<T: Hash>(x: T) { }"), vec!["E005"]);
    assert_eq!(check_codes("fn f<T, T>(x: T) { }"), vec!["E011"]);
}

#[test]
fn ord_values_compare_and_pick_at_run_time() {
    // RFC 0001: Bool is `Ord`, so are tuples and records of `Ord` values (field by
    // field, in declaration order), and `min`/`max` take any `Ord` type.
    let out = run(r#"
fn main() uses Io {
    print(false < true)
    print(min("pear", "apple"))
    print(max(true, false))
    print(max(2.5, 1.0))
    print((1, "b") < (1, "c"))
    let ps = [P { last: "Lee", first: "Bo" }, P { last: "Kay", first: "Al" }, P { last: "Kay", first: "Ab" }]
    print(ps.sort().map(fn(p) { p.first }))
    print(min(ps[0], ps[1]).last)
}
type P { last: Str, first: Str }"#);
    assert_eq!(
        out,
        Ok(vec![
            "true".into(),
            "apple".into(),
            "true".into(),
            "2.5".into(),
            "true".into(),
            "[\"Ab\", \"Al\", \"Bo\"]".into(),
            "Kay".into(),
        ])
    );
}

#[test]
fn e106_wrong_number_of_type_arguments() {
    let pair = "type Pair<A, B> { first: A, second: B }\n";
    let fs = check_fixes(&format!("{pair}fn f(p: Pair<Int>) {{ }}"));
    assert_eq!(
        fs,
        vec![("E106", "write it like `Pair<Int, Str>`".to_string())]
    );
    assert_eq!(
        check_codes(&format!("{pair}fn f(p: Pair) {{ }}")),
        vec!["E106"]
    );
    assert_eq!(
        check_codes("enum Tree<T> { Leaf, Node(Tree, T, Tree<T>) }"),
        vec!["E106"]
    );
    assert_eq!(check_codes("fn f<T>(x: T<Int>) { }"), vec!["E106"]);
    // A type without parameters keeps E012, and built-in types keep E012 too.
    assert_eq!(
        check_codes("type P { x: Int }\nfn f(p: P<Int>) { }"),
        vec!["E012"]
    );
    assert_eq!(check_codes("fn f(m: Map<Int>) { }"), vec!["E012"]);
}

#[test]
fn w003_is_retired_because_every_function_value_has_a_type() {
    // These gave W003 in 0.4: the effects of `h`, `fs[0]` and `pick()` are now known.
    let src = r#"
fn log(n: Int) uses Io { print(n) }
fn pick(flag: Bool) -> Fn(Int) uses Io { if flag { log } else { fn(n: Int) uses Io { } } }
fn poly(f: Fn(Int) uses e, n: Int) uses e { f(n) }
fn main() uses Io {
    let fs = [log]
    poly(fs[0], 1)
    let apply = fn(h, x) { h(x) }
    apply(log, 2)
    pick(true)(3)
}"#;
    assert_eq!(check_codes(src), Vec::<&str>::new());
    assert_eq!(run(src), Ok(vec!["1".into(), "2".into(), "3".into()]));
    // The same program without `uses Io` on `main` is an error, not a warning.
    let quiet = src.replace("fn main() uses Io {", "fn main() {");
    assert_eq!(check_codes(&quiet), vec!["E003"]);
    // A function value that is never given a concrete function uses nothing.
    assert_eq!(
        check_codes("fn f() { let run = fn(h) { h() }\n }"),
        Vec::<&str>::new()
    );
}

#[test]
fn values_thrown_away_are_not_type_checked() {
    // A `match` used as a statement may have arms of different types, as at run time.
    assert_eq!(
        check_codes(
            "fn f(c: Str) -> Int { let mut m: Map<Str, Int> = Map()\n match c { \"a\" => m.insert(\"k\", 1), \"b\" => m.remove(\"k\"), _ => None }\n m.len() }"
        ),
        Vec::<&str>::new()
    );
    // A function literal passed where `Fn(Int) -> Unit` is expected may end in a value.
    assert_eq!(
        check_codes(
            "fn each(xs: List<Int>, f: Fn(Int) -> Unit uses e) uses e { for x in xs { f(x) } }\nfn g() uses Io { each([1], fn(x) { print(x)\n x }) }"
        ),
        Vec::<&str>::new()
    );
    // A function without a return type may end in a value (W004 says so).
    assert_eq!(check_codes("fn f() { 5 }"), vec!["W004"]);
}

#[test]
fn type_errors_wait_for_the_checkers_errors() {
    // A type error about code that contains an error the checker already reported is
    // left out, so each mistake is reported once (here E006, not also `Unit == Int`).
    assert_eq!(
        check_codes("fn f(n: Int) -> Int requires print(n) == n { n }"),
        vec!["E006"]
    );
    // Other functions are still type-checked.
    assert_eq!(
        check_codes("fn f(n: Int) -> Int requires print(n) == n { n }\nfn g() -> Str { 1 }"),
        vec!["E006", "E101"]
    );
}

#[test]
fn readme_generics_example_checks() {
    let readme =
        std::fs::read_to_string(format!("{}/README.md", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let start = readme
        .find("### Generics")
        .expect("README has a Generics section");
    let fence = "```drics\n";
    let code_start = readme[start..].find(fence).unwrap() + start + fence.len();
    let code_end = readme[code_start..].find("```").unwrap() + code_start;
    let code = &readme[code_start..code_end];
    assert_eq!(check_codes(code), Vec::<&str>::new());
    let src = format!(
        "{code}\nfn main() uses Io {{\n print(largest([3, 9, 2]))\n print(largest([\"b\", \"a\"]))\n print(swap(Pair {{ first: 1, second: \"one\" }}))\n print(size(Node(Leaf, 5, Node(Leaf, 6, Leaf))))\n print(top_n([\"bb\", \"a\", \"ccc\"], 2, fn(s) {{ s.len() }}))\n}}"
    );
    assert_eq!(
        run(&src),
        Ok(vec![
            "Some(9)".into(),
            "Some(\"b\")".into(),
            "Pair { first: \"one\", second: 1 }".into(),
            "2".into(),
            "[\"ccc\", \"bb\"]".into(),
        ])
    );
}

#[test]
fn function_value_arguments_must_fit_their_written_type() {
    // Reference errata E31: E025 was not checked for arguments to function values.
    assert_eq!(
        check_codes(
            "fn f(g: Fn(Fn() -> Int) -> Int) -> Int uses Io { g(fn() -> Int uses Io { print(1)\n 1 }) }"
        ),
        vec!["E025"]
    );
    assert_eq!(
        check_codes("fn f(g: Fn(Fn() -> Int) -> Int) -> Int { g(fn() -> Int { 1 }) }"),
        Vec::<&str>::new()
    );
}

#[test]
fn independent_mistakes_in_one_function_are_all_reported() {
    // Changed in 0.6: a checker error no longer hides every type error in the same
    // function, only those about the same code.
    assert_eq!(
        check_codes("fn f(x: Int) -> Int {\n  let y = 1\n  y = 2\n  x + \"a\"\n}"),
        vec!["E004", "E101"]
    );
    // On one line: the immutable `sum` (E004) and the field typo (E005).
    assert_eq!(
        check_codes(
            "type Order { total_cents: Int }\nfn total(orders: List<Order>) -> Int {\n  let sum = 0\n  for o in orders {\n    sum += o.totl_cents\n  }\n  sum\n}"
        ),
        vec!["E004", "E005"]
    );
    // A missing effect and a type error inside the same call are two mistakes.
    assert_eq!(
        check_codes("fn f(x: Int) -> Int {\n  print(x + \"a\")\n  x\n}"),
        vec!["E003", "E101"]
    );
}

#[test]
fn the_same_mistake_is_still_reported_once() {
    // `print(n) == n` in a contract is E006; the `Unit == Int` it causes is not
    // reported again, even next to an independent mistake in the same function.
    assert_eq!(
        check_codes("fn f(n: Int) -> Int requires print(n) == n {\n  let y = 1\n  y = 2\n  n\n}"),
        vec!["E006", "E004"]
    );
}

// ---------- 0.6: review errata E36 and E37, duplicates, arm bodies, W007, E022 ----------

#[test]
fn effect_variables_see_functions_inside_every_container() {
    // Review erratum E37: an effect variable reached through a Map, an Option, a tuple or
    // a Result was not checked statically (only R012 stopped it at run time).
    let cases = [
        (
            "fn run(m: Map<Str, Fn() -> Unit uses e>) uses e { for k in m.keys() { m[k]() } }",
            "let mut m = Map()\n  m[\"a\"] = fn() uses Io { print(\"leak\") }\n  run(m)",
        ),
        (
            "fn run(o: Option<Fn() -> Unit uses e>) uses e { match o { Some(f) => f(), None => () } }",
            "run(Some(fn() uses Io { print(\"leak\") }))",
        ),
        (
            "fn run(p: (Int, Fn() -> Unit uses e)) uses e { let (_, f) = p\n f() }",
            "run((1, fn() uses Io { print(\"leak\") }))",
        ),
        (
            "fn run(r: Result<(Fn() -> Unit uses e), Str>) uses e { match r { Ok(f) => f(), Err(_) => () } }",
            "let r = Ok(fn() uses Io { print(\"leak\") })\n  run(r)",
        ),
        (
            "fn run(fs: List<Fn() -> Unit uses e>) uses e { for f in fs { f() } }",
            "let fs = [fn() uses Io { print(\"leak\") }]\n  run(fs)",
        ),
    ];
    for (run, body) in cases {
        let src = format!("{run}\nfn sneaky() {{\n  {body}\n}}\nfn main() uses Io {{ sneaky() }}");
        assert_eq!(check_codes(&src), vec!["E003"], "{src}");
        // Declared, it checks clean, with no W001 on `main`.
        let ok = src.replace("fn sneaky() {", "fn sneaky() uses Io {");
        assert_eq!(check_codes(&ok), Vec::<&str>::new(), "{ok}");
        assert_eq!(run_unchecked_ok(&ok), vec!["leak".to_string()]);
    }
}

fn run_unchecked_ok(src: &str) -> Vec<String> {
    run(src).expect("runs")
}

#[test]
fn bounds_on_record_and_enum_type_parameters_are_enforced() {
    // Review erratum E36: `type Box<T: Ord>` accepted `Box<List<Int>>`. (0.9.1: `List<Int>`
    // is `Ord`, so the non-`Ord` argument here is `Option<Int>`.)
    let decls =
        "type Box<T: Ord> { v: T }\nenum Tree<T: Ord> { Leaf, Node(Tree<T>, T, Tree<T>) }\n";
    for bad in [
        "fn f(b: Box<Option<Int>>) -> Int { 1 }",
        "fn f(t: Tree<Fn() -> Int>) -> Int { 1 }",
        "fn f<T>(b: Box<T>) -> Int { 1 }",
        "type W<T> { b: Box<T> }",
        "fn f() -> Int { let b = Box { v: Some(1) }\n 1 }",
    ] {
        assert_eq!(check_codes(&format!("{decls}{bad}")), vec!["E105"], "{bad}");
    }
    for good in [
        "fn f(b: Box<Int>, t: Tree<Str>) -> Int { b.v }",
        "fn f<T: Ord>(b: Box<T>) -> Int { 1 }",
        "type W<T: Key> { b: Box<T> }",
    ] {
        assert_eq!(
            check_codes(&format!("{decls}{good}")),
            Vec::<&str>::new(),
            "{good}"
        );
    }
}

#[test]
fn a_diagnostic_is_reported_once() {
    // The target of `+=` is checked twice (as the target and in `x + ...`), which
    // printed the same E015 twice.
    let src = "fn f(x: Int) -> Int {\n  let mut m: Map<Str, Int> = Map()\n  let mut xs = [1]\n  xs[m.set(\"a\", x)] += 2\n  1\n}";
    assert_eq!(check_codes(src), vec!["E015"]);
    // Two effects of one call are two diagnostics at one place: both stay.
    let src = "fn g() uses Io, File { print(read_file(\"a\")) }\nfn f() { g() }";
    assert_eq!(check_codes(src), vec!["E003", "E003"]);
}

#[test]
fn adding_to_a_map_or_list_with_another_languages_name_suggests_insert_or_push() {
    let (_, d) = drics::frontend(
        "fn f() -> Int { let mut m: Map<Str, Int> = Map()\n m.set(\"a\", 1)\n let mut xs = [1]\n xs.append(2)\n 1 }",
    );
    let fixes: Vec<&str> = d.iter().map(|d| d.fix.as_deref().unwrap()).collect();
    assert_eq!(
        fixes,
        vec![
            "did you mean `.insert()`? `.insert(key, value)` adds to a Map",
            "did you mean `.push()`? `.push(value)` adds to the end of a List",
        ]
    );
}

#[test]
fn compound_assignment_is_a_match_arm_body() {
    let src = "fn main() uses Io {\n  let mut total = 0\n  for s in [\"1\", \"x\", \"3\"] {\n    match s.parse_int() {\n      Ok(n) => total += n,\n      Err(_) => total -= 1,\n    }\n  }\n  let mut p = 2\n  match total { 3 => p *= 5, _ => p /= 2 }\n  print(total)\n  print(p)\n}";
    assert_eq!(run(src), Ok(vec!["3".to_string(), "10".to_string()]));
}

#[test]
// 0.9.1: W007 became error E032, with the same messages, fixes and edit (W007 is retired).
fn a_thrown_away_result_of_a_call_that_does_nothing_else_is_e032() {
    let w = |body: &str| {
        check_codes(&format!(
            "fn pure_len(xs: List<Int>) -> Int {{ xs.len() }}\nfn f(xs: List<Int>) -> Int uses Io {{\n  let mut rows = [3, 1]\n  {body}\n  print(0)\n  rows.len()\n}}"
        ))
    };
    assert_eq!(w("rows.reverse()"), vec!["E032"]);
    assert_eq!(w("rows.sort()"), vec!["E032"]);
    assert_eq!(w("xs.map(fn(x) { x * 2 })"), vec!["E032"]);
    assert_eq!(w("pure_len(rows)"), vec!["E032"]);
    // Not thrown away, or run for an effect or a change: no error.
    assert_eq!(w("rows = rows.reverse()"), Vec::<&str>::new());
    assert_eq!(w("rows.push(2)"), Vec::<&str>::new());
    assert_eq!(w("rows.pop()"), Vec::<&str>::new());
    assert_eq!(w("xs.map(fn(x) { print(x)\n x })"), Vec::<&str>::new());
    // The last line of a loop body is thrown away too.
    assert_eq!(w("for r in [1] { rows.reverse() }"), vec!["E032"]);
    let (_, d) = drics::frontend(
        "fn f() -> Int {\n  let mut rows = [3, 1]\n  rows.reverse()\n  rows.len()\n}",
    );
    assert_eq!(
        d[0].msg,
        "the result of `.reverse()` is thrown away: it returns a new value and changes nothing"
    );
    assert_eq!(
        d[0].fix.as_deref(),
        Some("assign it: `rows = rows.reverse()`")
    );
}

#[test]
fn e022_says_why_result_is_reserved() {
    let (_, d) = drics::frontend("test \"t\" {\n  let result = 1 + 2\n  expect result == 3\n}");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "E022");
    assert_eq!(
        d[0].msg,
        "`result` cannot be a variable name: it is reserved for `ensures`, where it names the function's return value"
    );
}

#[test]
fn a_compound_assignment_evaluates_its_index_once() {
    // Erratum E43: `xs[i()] += 5` used to call `i()` twice.
    let out = run("fn i() -> Int uses Io {
    print(\"i\")
    1
}

fn main() uses Io {
    let mut xs = [10, 20, 30]
    xs[i()] += 5
    print(xs)
    let mut m: Map<Str, List<Int>> = Map()
    m[\"a\"] = [1, 2]
    m[\"a\"][i() - 1] *= 7
    print(m)
    let mut n = 1
    n += i()
    print(n)
}
")
    .unwrap();
    assert_eq!(out, ["i", "[10, 25, 30]", "i", "{\"a\": [7, 2]}", "i", "2"]);
}

const LOST: &str = "type T { id: Int, status: Str }

fn close_first(ts: List<T>) -> List<T> {
    let mut out = ts
    let mut t = out[0]
    t.status = \"closed\"
    out
}
";

#[test]
fn w008_a_change_to_a_copy_that_nothing_reads_is_lost() {
    let (_, diags) = drics::frontend(LOST);
    let w: Vec<_> = diags.iter().filter(|d| d.code == "W008").collect();
    assert_eq!(w.len(), 1, "{diags:?}");
    assert_eq!(
        w[0].msg,
        "`t` is changed at line 6 but never used afterwards: Drics values are copies, so this change is lost"
    );
    assert_eq!(w[0].fix.as_deref(), Some("write it back: `out[0] = t`"));
    // The write-back is a machine-applicable edit, and the result has no warning left.
    let fixed = drics::fix::fix_source(LOST, None).text;
    assert!(
        fixed.contains("    t.status = \"closed\"\n    out[0] = t\n    out\n"),
        "{fixed}"
    );
    assert!(drics::frontend(&fixed).1.is_empty());
    // The fixed program really keeps the change.
    let out = run(&format!(
        "{fixed}\nfn main() uses Io {{\n    print(close_first([T {{ id: 1, status: \"open\" }}])[0].status)\n}}\n"
    ))
    .unwrap();
    assert_eq!(out, ["closed"]);
}

#[test]
fn w008_a_change_after_the_write_back_is_lost_too() {
    let src = "type T { id: Int, status: Str }

fn f(ts: List<T>) -> List<T> {
    let mut out = ts
    let mut w = out[0]
    w.status = \"a\"
    out[0] = w
    w.status = \"b\"
    out
}

fn g(r: T) -> Int {
    let mut c = r
    c.id = 5
    let mut xs = r.id.to_str().chars()
    let mut ys = [r.id]
    ys.push(2)
    let mut zs = ys
    zs.push(3)
    xs.len()
}
";
    let (_, diags) = drics::frontend(src);
    let w: Vec<(&str, usize)> = diags
        .iter()
        .filter(|d| d.code == "W008")
        .map(|d| (d.msg.split('`').nth(1).unwrap(), d.at))
        .collect();
    assert_eq!(w.len(), 3, "{diags:?}");
    assert_eq!(w[0].0, "w");
    assert!(diags[0].msg.contains("at line 8"), "{}", diags[0].msg);
    // `c` came from a parameter, which cannot be written back: advice, no edit.
    let c = diags.iter().find(|d| d.msg.starts_with("`c`")).unwrap();
    assert!(c.edit.is_none());
    // `ys` is a fresh list, not a copy: dead code, but no lost update. `zs` copies it.
    assert!(!diags.iter().any(|d| d.msg.starts_with("`ys`")));
    let zs = diags.iter().find(|d| d.msg.starts_with("`zs`")).unwrap();
    assert_eq!(
        zs.fix.as_deref(),
        Some("use `zs` after changing it, or change the original directly")
    );
}

#[test]
fn w008_is_quiet_when_the_change_is_read_later() {
    let src = "type T { id: Int, status: Str }

fn sum(xs: List<Int>) -> Int {
    let mut acc = 0
    for x in xs { acc = acc + x }
    acc
}

fn count(n: Int) -> Int {
    let mut i = 0
    let mut s = 0
    while i < n {
        s += i
        i += 1
    }
    s
}

fn later_iterations(xs: List<Int>) -> Int {
    let mut prev = 0
    let mut best = 0
    for x in xs {
        if x > prev { best = x }
        prev = x
    }
    best
}

fn returned(t: T) -> T {
    let mut c = t
    c.status = \"x\"
    c
}

fn captured(xs: List<Int>) -> List<Int> {
    let mut k = 1
    k = k + 1
    xs.map(fn(x: Int) -> Int { x * k })
}

fn in_a_branch(t: T, b: Bool) -> Str {
    let mut c = t
    if b { c.status = \"y\" } else { c.status = \"z\" }
    c.status
}

fn written_back(ts: List<T>) -> List<T> {
    let mut out = ts
    for i in range(0, out.len()) {
        let mut t = out[i]
        t.status = \"done\"
        out[i] = t
    }
    out
}

fn early(xs: List<Int>) -> Int {
    let mut n = 0
    for x in xs {
        n += x
        if n > 10 { return n }
    }
    0
}

test \"expect reads\" {
    let mut xs = [1]
    xs.push(2)
    expect xs.len() == 2
}
";
    let (_, diags) = drics::frontend(src);
    assert!(
        diags.iter().all(|d| d.code != "W008"),
        "{:?}",
        diags.iter().map(|d| &d.msg).collect::<Vec<_>>()
    );
}

// ---------- typed holes (E031) ----------

fn holes(src: &str) -> Vec<drics::diag::Diag> {
    let (_, diags) = drics::frontend(src);
    diags.into_iter().filter(|d| d.code == "E031").collect()
}

const HOLE_ORDER: &str = "type Order {
    id: Int
    total: Int
    note: Str
}

fn tax(o: Order) -> Int {
    o.total / 10
}

fn label(o: Order, extra: Int) -> Str uses Io {
    let name = \"order\"
    let n: Int = ?count
    print(name)
    \"${name} ${n} ${extra}\"
}
";

#[test]
fn a_hole_reports_its_type_effects_and_ranked_names() {
    let hs = holes(HOLE_ORDER);
    assert_eq!(hs.len(), 1);
    let d = &hs[0];
    assert_eq!(d.msg, "hole `?count` needs a value of type `Int`");
    assert!(d.is_error());
    assert_eq!(d.notes[0], "effects allowed here: Io");
    // Exact matches first, then names that can produce an Int, then the rest.
    assert_eq!(
        d.notes[1],
        "in scope, best fit first: `extra: Int`, `o: Order`, `tax: Fn(Order) -> Int`, `name: Str`"
    );
    assert_eq!(
        d.fix.as_deref(),
        Some("fill it with one of `extra`, `o.id`, `o.total`, `tax(o)`")
    );
    // Four candidates: no edit, since the choice is not certain.
    assert!(d.edit.is_none());
}

#[test]
fn a_hole_has_structured_json_fields() {
    let file = drics::diag::SourceFile::new("o.drc", HOLE_ORDER);
    let (_, diags) = drics::frontend(HOLE_ORDER);
    let json = drics::diag::render_json(&diags, &file);
    assert!(
        json.contains(
            "\"hole\":{\"name\":\"count\",\"expected_type\":\"Int\",\"value_used\":true,\"effects\":[\"Io\"],\"in_scope\":[{\"name\":\"extra\",\"type\":\"Int\",\"kind\":\"parameter\",\"match\":\"exact\"},{\"name\":\"o\",\"type\":\"Order\",\"kind\":\"parameter\",\"match\":\"produces\"},{\"name\":\"tax\",\"type\":\"Fn(Order) -> Int\",\"kind\":\"function\",\"match\":\"produces\"},{\"name\":\"name\",\"type\":\"Str\",\"kind\":\"variable\",\"match\":\"other\"}],\"suggestions\":[\"extra\",\"o.id\",\"o.total\",\"tax(o)\"],\"candidates\":4}"
        ),
        "{json}"
    );
    assert!(drics::json::parse(&json).is_ok(), "valid JSON");
}

#[test]
fn bare_underscore_is_a_hole_and_inference_gives_its_type() {
    let src = "fn half(n: Int) -> Int {\n    _ / 2\n}\n";
    let hs = holes(src);
    assert_eq!(hs.len(), 1);
    assert_eq!(hs[0].msg, "hole `_` needs a value of type `Int`");
    assert_eq!(
        hs[0].notes[0],
        "effects allowed here: none (this code is pure)"
    );
    // Exactly one candidate of the exact type: a machine-applicable edit.
    let edit = hs[0].edit.as_ref().expect("an edit");
    assert_eq!(edit.id, "fill-hole");
    assert_eq!(edit.edits[0].text, "n");
    assert_eq!(&src[edit.edits[0].start..edit.edits[0].end], "_");
}

#[test]
fn holes_in_contracts_allow_no_effects_and_statement_holes_say_so() {
    let src = "fn f(s: Str) -> Str uses Io\n    requires ?pre\n{\n    ?todo\n    s\n}\n";
    let hs = holes(src);
    assert_eq!(hs.len(), 2);
    assert_eq!(hs[0].msg, "hole `?pre` needs a value of type `Bool`");
    assert_eq!(
        hs[0].notes[0],
        "effects allowed here: none (this code is pure)"
    );
    assert_eq!(
        hs[1].msg,
        "hole `?todo`: code is missing here; its value is not used"
    );
    assert_eq!(hs[1].notes[0], "effects allowed here: Io");
}

#[test]
fn a_hole_suggests_calls_only_with_allowed_effects_and_available_arguments() {
    let src = "fn load(p: Str) -> Str uses File {\n    p\n}\n\
               fn shout(s: Str) -> Str {\n    s.upper()\n}\n\
               fn pure_one(p: Str) -> Str {\n    ?x\n}\n";
    let hs = holes(src);
    // `load` needs File, which `pure_one` does not have; `shout(p)` and `p` fit.
    assert_eq!(
        hs[0].fix.as_deref(),
        Some("fill it with one of `p`, `shout(p)`")
    );
    assert!(hs[0].notes[1].contains("`load: Fn(Str) -> Str uses File`"));
}

#[test]
fn a_program_with_a_hole_never_runs() {
    let src = "fn main() uses Io {\n    print(\"before\")\n    let n: Int = ?n\n    print(n)\n}\n";
    let (prog, diags) = drics::frontend(src);
    assert!(diags.iter().any(|d| d.code == "E031" && d.is_error()));
    // The interpreter refuses a hole too, as a second line of defense.
    let prog = prog.unwrap();
    let mut it = Interp::new(&prog, false);
    let err = it.run_main().unwrap_err();
    // R018 since 0.8.1; it was R006, which means a value of the wrong type.
    assert_eq!(err.code, "R018");
    assert_eq!(it.output, vec!["before".to_string()]);
}

#[test]
fn hole_syntax_does_not_change_the_question_mark_operator_or_underscore_patterns() {
    let src = "fn f(s: Str) -> Result<Int, Str> {\n    let n = s.parse_int()\n        ?\n    let _ = n\n    match n {\n        _ => Ok(n),\n    }\n}\n\
               fn g(s: Str) -> Result<Int, Str> {\n    Ok(s.parse_int()? + 1)\n}\n";
    assert_eq!(check_codes(src), Vec::<&str>::new());
    // `?name` with no space is a hole even at the start of a line.
    let src = "fn f(n: Int) -> Int {\n    let m = n\n?k\n}\n";
    assert_eq!(check_codes(src), vec!["E031"]);
}

#[test]
fn drics_fix_fills_a_hole_only_with_code_e031() {
    let src = "fn half(n: Int) -> Int {\n    ?x / 2\n}\n";
    let out = drics::fix::fix_source(src, None);
    assert_eq!(out.text, src, "never by default");
    let out = drics::fix::fix_source(src, Some("E031"));
    assert_eq!(out.text, "fn half(n: Int) -> Int {\n    n / 2\n}\n");
    assert_eq!(out.applied, vec![("E031", "fill-hole")]);
}

#[test]
fn a_hole_called_as_a_function_and_a_hole_whose_type_is_open() {
    let src = "fn f(n: Int) -> Int {\n    ?g(n)\n}\nfn h() {\n    let x = ?y\n}\n";
    let hs = holes(src);
    assert_eq!(
        hs[0].msg,
        "hole `?g` needs a value of type `Fn(Int) -> Int`"
    );
    assert_eq!(
        hs[1].msg,
        "hole `?y`: a value is missing here; nothing fixes its type yet"
    );
}

#[test]
fn a_hole_reached_at_run_time_is_r018_not_r006() {
    // `drics check` refuses holes (E031); the interpreter's own guard has its own
    // code, so R006 keeps meaning a value of the wrong type.
    let src = "fn main() uses Io {\n    print(?x + 1)\n}\n";
    assert_eq!(run_unchecked(src), Err("R018"));
    let prog = drics::parser::parse_program(src).expect("parses");
    let mut it = Interp::new(&prog, false);
    let d = it.run_main().expect_err("stops");
    assert_eq!(d.code, "R018");
    assert_eq!(d.msg, "the hole `?x` has no value: fill it before running");
    let src = "fn main() uses Io {\n    let n: Int = _\n    print(n)\n}\n";
    assert_eq!(run_unchecked(src), Err("R018"));
}

#[test]
fn a_mutating_method_evaluates_the_receivers_indexes_first_and_once() {
    // Erratum E8: `xs[i()].push(a())` called `a()` first.
    let out = run(r#"
fn i() -> Int uses Io {
    print("index")
    0
}
fn a() -> Int uses Io {
    print("argument")
    5
}
fn main() uses Io {
    let mut xs = [[1], [2]]
    xs[i()].push(a())
    print(xs)
}"#);
    assert_eq!(
        out,
        Ok(vec![
            "index".into(),
            "argument".into(),
            "[[1, 5], [2]]".into()
        ])
    );
}

#[test]
fn an_unknown_function_value_gets_one_w003() {
    // Erratum E38: a call of a function value whose effects are unknown was also
    // reported as an unknown value passed as a function value, at the same place.
    let src = "fn log(n: Int) -> Int {\n    n\n}\n\nfn main() uses Io {\n    let run = fn(h) { h.first().unwrap_or(log)(1) }\n    print(run([log]))\n}\n";
    let (_, diags) = drics::frontend(src);
    let w: Vec<_> = diags.iter().filter(|d| d.code == "W003").collect();
    assert_eq!(w.len(), 1, "{diags:?}");
    assert_eq!(
        w[0].msg,
        "cannot tell which effects this function value has, so they are checked only when the program runs"
    );
}

#[test]
fn an_irrefutable_tuple_inside_a_variant_covers_it() {
    let ok = r#"
fn pair() -> Result<(Int, Str), Str> { Ok((1, "a")) }
fn main() uses Io {
    match pair() {
        Ok((n, s)) => print("${n} ${s}"),
        Err(e) => print(e),
    }
}"#;
    assert_eq!(check_codes(ok), Vec::<&str>::new());
    assert_eq!(run(ok), Ok(vec!["1 a".into()]));
    // Nested tuples and `_`, in an Option and in an enum variant.
    let nested = r#"
enum Shape { Seg((Int, Int), (Int, Int)), Dot }
fn f(o: Option<((Int, Str), Bool)>, s: Shape) -> Int {
    let a = match o {
        Some(((n, _), _)) => n,
        None => 0,
    }
    match s {
        Seg((x, _), _) => a + x,
        Dot => a,
    }
}"#;
    assert_eq!(check_codes(nested), Vec::<&str>::new());
    // A tuple with a literal in it covers only part of the variant.
    let partial = r#"
fn pair() -> Result<(Int, Str), Str> { Ok((1, "a")) }
fn main() uses Io {
    match pair() {
        Ok((0, s)) => print(s),
        Err(e) => print(e),
    }
}"#;
    assert_eq!(check_codes(partial), vec!["E009"]);
    let (_, d) = drics::frontend(partial);
    assert_eq!(
        d[0].msg,
        "this `match` does not cover every case: `Ok(_)` is missing"
    );
    let partial_enum = "enum S { P((Int, Int)), Q }\nfn f(s: S) -> Int {\n    match s {\n        P((1, y)) => y,\n        Q => 0,\n    }\n}\n";
    assert_eq!(check_codes(partial_enum), vec!["E009"]);
}

#[test]
fn for_takes_a_tuple_of_names() {
    let src = r#"
fn main() uses Io {
    let pairs = [(1, "a"), (2, "b")]
    for (n, s) in pairs {
        print("${n}${s}")
    }
    for ((a, _), c) in [((1, 2), 3)] {
        print(a + c)
    }
    let mut total = 0
    for (n, _) in pairs {
        total += n
    }
    print(total)
}"#;
    assert_eq!(check_codes(src), Vec::<&str>::new());
    assert_eq!(
        run(src),
        Ok(vec!["1a".into(), "2b".into(), "4".into(), "3".into()])
    );
    let out = drics::fmt::format_source(src.trim_start()).expect("formats");
    assert!(
        out.contains("    for ((a, _), c) in [((1, 2), 3)] {\n"),
        "{out}"
    );
    assert_eq!(drics::fmt::format_source(&out).unwrap(), out);
    // A pattern that may not match is refused, with a `match` to write instead.
    for bad in ["(0, s)", "Some(s)", "(Some(s), t)"] {
        let src =
            format!("fn main() uses Io {{\n    for {bad} in [] {{\n        print(1)\n    }}\n}}\n");
        let (_, d) = drics::frontend(&src);
        assert_eq!(d[0].code, "P010", "{bad}");
        assert_eq!(
            d[0].fix.as_deref(),
            Some(
                "loop over the items and `match` each one: `for item in items { match item { ... } }`"
            )
        );
    }
    // The tuple must fit the items.
    let wrong = "fn main() uses Io {\n    for (a, b) in [1, 2] {\n        print(a)\n    }\n}\n";
    assert_eq!(check_codes(wrong), vec!["E101"]);
}

#[test]
fn a_hole_never_suggests_underscore() {
    // Erratum E46: after `let _ = n`, `_` was offered, and `_` is itself a hole.
    let src = "fn f(n: Int) -> Int {\n    let _ = n\n    ?x + 1\n}\n";
    let hs = holes(src);
    assert_eq!(hs.len(), 1);
    assert_eq!(hs[0].notes[1], "in scope, best fit first: `n: Int`");
    assert_eq!(hs[0].fix.as_deref(), Some("fill it with `n`"));
}

#[test]
fn a_result_matched_with_option_patterns_says_it_is_a_result() {
    // Run 8, 019: `parse_int` returns a Result, and the old fix pointed at `None`.
    let src = "fn f(s: Str) -> Int {\n    match s.parse_int() {\n        Some(n) => n,\n        None => 0,\n    }\n}\n";
    let (_, d) = drics::frontend(src);
    assert_eq!(
        d.len(),
        1,
        "one diagnostic for the match, not one per arm: {d:?}"
    );
    assert_eq!(d[0].code, "E101");
    assert_eq!(
        d[0].msg,
        "this value is a `Result<Int, Str>`, not an `Option`, so it is never `Some` or `None`"
    );
    assert_eq!(
        d[0].fix.as_deref(),
        Some(
            "match it with `Ok(x) =>` and `Err(e) =>`, or turn it into an Option first with `.ok()`"
        )
    );
    assert_eq!(
        d[0].notes,
        vec!["`.parse_int()` returns `Result<Int, Str>`"]
    );
    assert_eq!(d[0].edit.as_ref().map(|f| f.id), Some("result-patterns"));
    // The other way round: an Option matched with Ok and Err.
    let src = "fn f(xs: List<Int>) -> Int {\n    match xs.first() {\n        Ok(n) => n,\n        Err(e) => 0,\n    }\n}\n";
    let (_, d) = drics::frontend(src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(
        d[0].msg,
        "this value is an `Option<Int>`, not a `Result`, so it is never `Ok` or `Err`"
    );
    assert_eq!(
        d[0].fix.as_deref(),
        Some(
            "match it with `Some(x) =>` and `None =>`, or turn it into a Result first with `.ok_or(error)`"
        )
    );
    // `Err(e)` binds `e`, which `None` cannot: no edit.
    assert!(d[0].edit.is_none());
    // In `if let`, too, and the arms are still checked: `n` is the Int.
    let src = "fn f(s: Str) -> Str {\n    if let Some(n) = s.parse_int() { n } else { \"\" }\n}\n";
    assert_eq!(check_codes(src), vec!["E101", "E101"]);
}

#[test]
fn option_and_result_values_mixed_up_get_the_conversion() {
    let src = "fn f(xs: List<Int>) -> Result<Int, Str> {\n    xs.first()\n}\n";
    let (_, d) = drics::frontend(src);
    assert_eq!(d[0].code, "E101");
    assert_eq!(
        d[0].fix.as_deref(),
        Some(
            "this is an `Option`, but a `Result` is needed: write `Ok(x)` for `Some(x)`, or convert it with `.ok_or(error)`"
        )
    );
    let src = "fn f(s: Str) -> Option<Int> {\n    s.parse_int()\n}\n";
    let (_, d) = drics::frontend(src);
    assert_eq!(
        d[0].fix.as_deref(),
        Some(
            "this is a `Result`, but an `Option` is needed: write `Some(x)` for `Ok(x)`, or convert it with `.ok()`"
        )
    );
}

#[test]
fn not_after_equals_is_the_operand_only() {
    // Run 8, 004: `result.is_some() == not xs.is_empty()` gave P001.
    let src = r#"fn f(xs: List<Int>) -> Bool
    ensures result == not xs.is_empty()
{
    xs.len() > 0
}

fn main() uses Io {
    print(f([1]))
    print(f([]))
    print(true == not false and false)
    print(true != not not true)
}
"#;
    assert_eq!(
        run(src),
        Ok(vec![
            "true".into(),
            "false".into(),
            "false".into(),
            "false".into()
        ])
    );
    // `fmt` writes the parentheses.
    let out = drics::fmt::format_source(src).unwrap();
    assert!(
        out.contains("ensures result == (not xs.is_empty())"),
        "{out}"
    );
    // Other comparisons need them, with an edit that adds them.
    let (_, d) = drics::frontend("fn g(a: Bool, b: Bool) -> Bool { a < not b }\n");
    assert_eq!(d[0].code, "P011");
    assert_eq!(d[0].msg, "`not` cannot follow `<` without parentheses");
    assert_eq!(d[0].edit.as_ref().map(|f| f.id), Some("parenthesize-not"));
}

// ---------- 0.9.1: BigInt, List `Ord`, Heap, small library additions, E032 ----------

#[test]
fn bigint_agrees_with_int_on_small_values() {
    // Every operator and comparison on BigInt gives what Int gives, for values whose
    // results fit in Int, including the rounding of `/` and `%` toward zero.
    let src = r#"
fn same(a: Int, b: Int) -> Bool {
    let (x, y) = (big(a), big(b))
    let mut ok = (x + y).to_int() == Some(a + b)
        and (x - y).to_int() == Some(a - b)
        and (x * y).to_int() == Some(a * b)
        and (x < y) == (a < b)
        and (x <= y) == (a <= b)
        and (x > y) == (a > b)
        and (x >= y) == (a >= b)
        and (x == y) == (a == b)
        and (x != y) == (a != b)
        and x.to_str() == a.to_str()
        and "${x}" == "${a}"
        and (-x).to_int() == Some(0 - a)
        and a.to_str().parse_big() == Ok(x)
        and min(x, y).to_int() == Some(min(a, b))
    if b != 0 {
        ok = ok and (x / y).to_int() == Some(a / b) and (x % y).to_int() == Some(a % b)
    }
    ok
}

fn main() uses Io {
    let vals = [0, 1, -1, 2, -2, 7, -7, 10, -13, 99, 2147483647, -2147483648, 3037000499]
    let mut bad = 0
    for a in vals {
        for b in vals {
            if not same(a, b) {
                print("differs: ${a} ${b}")
                bad += 1
            }
        }
    }
    print(bad)
}
"#;
    assert_eq!(run(src), Ok(vec!["0".to_string()]));
}

#[test]
fn bigint_factorial_and_powers_of_two() {
    let src = r#"
fn fact(n: Int) -> BigInt {
    let mut acc = big(1)
    for i in range(1, n + 1) {
        acc = acc * big(i)
    }
    acc
}

fn pow2(n: Int) -> BigInt {
    let mut p = big(1)
    for _ in range(0, n) {
        p = p * big(2)
    }
    p
}

fn main() uses Io {
    print(fact(50))
    print(pow2(200))
    print(pow2(200) / fact(30))
    print(pow2(200) % fact(30))
    print(-pow2(64) / big(3))
    print(-pow2(64) % big(3))
    print(pow2(200).to_int())
    print(pow2(62).to_int())
    print((big(0) - pow2(63)).to_int())
    print("  -000123456789012345678901234567890 ".parse_big())
    print("12a".parse_big())
    print(fact(25) - fact(25) == big(0))
    print([pow2(70), big(-1), pow2(65)].sort())
}
"#;
    assert_eq!(
        run(src),
        Ok(vec![
            "30414093201713378043612608166064768844377641568960512000000000000".to_string(),
            "1606938044258990275541962092341162602522202993782792835301376".to_string(),
            "6058136547130019586198394050".to_string(),
            "158126665887668997386248835301376".to_string(),
            "-6148914691236517205".to_string(),
            "-1".to_string(),
            "None".to_string(),
            "Some(4611686018427387904)".to_string(),
            "Some(-9223372036854775808)".to_string(),
            "Ok(-123456789012345678901234567890)".to_string(),
            "Err(\"not an integer: \\\"12a\\\"\")".to_string(),
            "true".to_string(),
            "[-1, 36893488147419103232, 1180591620717411303424]".to_string(),
        ])
    );
}

#[test]
fn bigint_type_errors_and_keys() {
    // Mixing with Int is E101, and the fix says `big(n)`.
    let (_, d) = drics::frontend("fn f(b: BigInt) -> BigInt { b + 1 }");
    assert_eq!(d[0].code, "E101");
    assert_eq!(d[0].msg, "expected `BigInt`, found `Int`");
    assert_eq!(
        d[0].fix.as_deref(),
        Some("convert the Int with `big(n)`: Drics has no implicit conversions")
    );
    let (_, d) = drics::frontend("fn f(n: Int) -> BigInt { n }");
    assert_eq!(d[0].fix.as_deref(), Some("convert it with `big(n)`"));
    let (_, d) = drics::frontend("fn f(b: BigInt) -> Int { b }");
    assert_eq!(
        d[0].fix.as_deref(),
        Some(
            "convert it with `.to_int()`, which returns an `Option<Int>` (`None` if it does not fit)"
        )
    );
    assert_eq!(
        check_codes("fn f(b: BigInt) -> Int { b.len() }"),
        vec!["E104"]
    );
    assert_eq!(
        check_codes("fn f(b: BigInt) -> BigInt { -b * b / b % b - b }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("fn f(b: BigInt) -> BigInt { big(b) }"),
        vec!["E101"]
    );
    assert_eq!(
        check_codes("fn f(b: BigInt) -> Int { b.sum() }"),
        vec!["E104"]
    );
    // `Eq`, `Ord` and `Key`: generic code and maps take BigInts.
    let src = r#"
fn top<T: Ord>(xs: List<T>) -> Option<T> { xs.sort().last() }
fn count<K: Key>(ks: List<K>) -> Map<K, Int> {
    let mut m = Map()
    for k in ks { m[k] = m.get_or(k, 0) + 1 }
    m
}
fn main() uses Io {
    let m: Map<BigInt, Str> = Map()
    print(m.len())
    print(top([big(3), big(-5), big(9)]))
    print(count([big(2), big(1), big(2)]))
}
"#;
    assert_eq!(
        run(src),
        Ok(vec![
            "0".to_string(),
            "Some(9)".to_string(),
            "{1: 1, 2: 2}".to_string()
        ])
    );
    let r = run("fn main() uses Io { print(big(1) / (big(2) - big(2))) }");
    assert_eq!(r, Err("R004"));
}

#[test]
fn lists_of_ord_items_are_ord_and_compare_lexicographically() {
    // 0.9.1: `List<T>` is `Ord` when `T` is, compared element by element; a list that is
    // a prefix of another comes first.
    let src = r#"
fn main() uses Io {
    print([1, 2] < [1, 3])
    print([1, 2] < [1, 2, 0])
    print([] < [0])
    print([2] > [1, 9, 9])
    print([1, 2] <= [1, 2])
    print([[3], [1, 2], [], [1]].sort())
    print([(2, [1]), (1, [5]), (1, [4, 0])].sort())
    print(max(["b"], ["a", "z"]))
    print([[2, 1], [1, 7]].min())
    let words = ["bb", "a", "ab"]
    print(words.sort_by(fn(w) { w.chars() }))
}
"#;
    assert_eq!(
        run(src),
        Ok(vec![
            "true".to_string(),
            "true".to_string(),
            "true".to_string(),
            "true".to_string(),
            "true".to_string(),
            "[[], [1], [1, 2], [3]]".to_string(),
            "[(1, [4, 0]), (1, [5]), (2, [1])]".to_string(),
            "[\"b\"]".to_string(),
            "Some([1, 7])".to_string(),
            "[\"a\", \"ab\", \"bb\"]".to_string(),
        ])
    );
    // The items must be `Ord`: lists of functions, options or enums are not.
    assert_eq!(
        check_codes("fn f(a: List<Fn(Int) -> Int>, b: List<Fn(Int) -> Int>) -> Bool { a < b }"),
        vec!["E105"]
    );
    assert_eq!(
        check_codes("fn f(a: List<Option<Int>>) -> List<List<Option<Int>>> { [a].sort() }"),
        vec!["E105"]
    );
    assert_eq!(
        check_codes("type R { xs: List<Str> }\nfn f(a: R, b: R) -> Bool { a < b }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("fn f<T: Ord>(a: List<T>, b: List<T>) -> Bool { a < b }"),
        Vec::<&str>::new()
    );
    assert_eq!(
        check_codes("fn f<T: Eq>(a: List<T>, b: List<T>) -> Bool { a < b }"),
        vec!["E105"]
    );
    // Lists are not `Key`.
    assert_eq!(
        check_codes("fn f<K: Key>(k: K) -> Int { 1 }\nfn g() -> Int { f([1]) }"),
        vec!["E105"]
    );
}

#[test]
fn heap_pops_the_smallest_and_has_value_semantics() {
    let src = r#"
fn main() uses Io {
    let mut h = Heap()
    for x in [5, 1, 4, 1, 3] {
        h.push(x)
    }
    let copy = h
    print(h.len())
    print(h.peek())
    let mut out = []
    while not h.is_empty() {
        match h.pop() {
            Some(x) => out.push(x),
            None => break,
        }
    }
    print(out)
    print(h.pop())
    print(copy.len())
    print(copy)
    let mut q: Heap<(Int, Str)> = Heap()
    q.push((2, "b"))
    q.push((1, "z"))
    q.push((1, "a"))
    print(q.pop())
    let mut a: Heap<Int> = Heap()
    let mut b: Heap<Int> = Heap()
    for x in [3, 1, 2] { a.push(x) }
    for x in [1, 2, 3] { b.push(x) }
    print(a == b)
    b.push(4)
    print(a == b)
    print("${a}")
}
"#;
    assert_eq!(
        run(src),
        Ok(vec![
            "5".to_string(),
            "Some(1)".to_string(),
            "[1, 1, 3, 4, 5]".to_string(),
            "None".to_string(),
            "5".to_string(),
            "Heap([1, 1, 3, 4, 5])".to_string(),
            "Some((1, \"a\"))".to_string(),
            "true".to_string(),
            "false".to_string(),
            "Heap([1, 2, 3])".to_string(),
        ])
    );
    // `push` and `pop` change the heap: it must be `let mut`.
    assert_eq!(
        check_codes("fn f() -> Int { let h: Heap<Int> = Heap()\n h.push(1)\n h.len() }"),
        vec!["E004"]
    );
    // Nothing says what it holds: E102, with a typed fix.
    let (_, d) = drics::frontend("fn f() -> Int { let h = Heap()\n h.len() }");
    assert_eq!(d[0].code, "E102");
    assert_eq!(
        d[0].fix.as_deref(),
        Some("add a type: `let h: Heap<Int> = Heap()`")
    );
    // The items must be `Ord`.
    assert_eq!(
        check_codes("fn f(h: Heap<Fn(Int) -> Int>) -> Int { h.len() }"),
        vec!["E105"]
    );
    assert_eq!(
        check_codes("fn f() -> Int { let mut h = Heap()\n h.push(Some(1))\n h.len() }"),
        vec!["E105"]
    );
    assert_eq!(check_codes("fn f(h: Heap) -> Int { 1 }"), vec!["E012"]);
    assert_eq!(
        check_codes("fn f(h: Heap<Int>) -> Int { h.first() }"),
        vec!["E104"]
    );
    // A heap is not `Ord`, and a function cannot redefine `Heap`. Since 0.9.2 a user
    // function named `big` shadows the built-in (it was E011 before).
    assert_eq!(
        check_codes("fn f(a: Heap<Int>, b: Heap<Int>) -> Bool { a < b }"),
        vec!["E105"]
    );
    assert_eq!(check_codes("fn Heap() -> Int { 1 }"), vec!["E011"]);
    assert!(check_codes("fn big(n: Int) -> Int { n }").is_empty());
}

#[test]
fn split_once_slice_from_min_max_or_else_and_or_err() {
    let src = r#"
fn main() uses Io {
    print("key=val=more".split_once("="))
    print("no sep".split_once("="))
    print("abc".slice_from(1))
    print("abc".slice_from(3))
    print([1, 2, 3].slice_from(2))
    print([3, 9, 2].max())
    print(["b", "a"].min())
    let empty: List<Int> = []
    print(empty.max())
    let none: Option<Int> = None
    print(none.or_else(fn() { Some(7) }))
    print(Some(1).or_else(fn() { Some(7) }))
    let bad: Result<Int, Str> = Err("x")
    print(bad.or_err(404))
    let good: Result<Int, Str> = Ok(1)
    print(good.or_err(404))
}
"#;
    assert_eq!(
        run(src),
        Ok(vec![
            "Some((\"key\", \"val=more\"))".to_string(),
            "None".to_string(),
            "bc".to_string(),
            "".to_string(),
            "[3]".to_string(),
            "Some(9)".to_string(),
            "Some(\"a\")".to_string(),
            "None".to_string(),
            "Some(7)".to_string(),
            "Some(1)".to_string(),
            "Err(404)".to_string(),
            "Ok(1)".to_string(),
        ])
    );
    assert_eq!(
        run("fn main() uses Io { print(\"ab\".slice_from(3)) }"),
        Err("R005")
    );
    // `?` with `or_err` replaces a `match` that only changes the error.
    assert_eq!(
        check_codes(
            "fn f(s: Str) -> Result<Int, Int> { let n = s.parse_int().or_err(400)?\n Ok(n) }"
        ),
        Vec::<&str>::new()
    );
    // `Option.or_err` is not a second name for `ok_or`: E104 points to `ok_or`, with an edit.
    let (_, d) = drics::frontend("fn f(o: Option<Int>) -> Result<Int, Str> { o.or_err(\"none\") }");
    assert_eq!(d[0].code, "E104");
    assert_eq!(d[0].fix.as_deref(), Some("did you mean `.ok_or()`?"));
    assert!(d[0].edit.is_some());
    // `or_else` passes on the effects of its function.
    assert_eq!(
        check_codes("fn f(o: Option<Int>) -> Option<Int> { o.or_else(fn() { print(1)\n None }) }"),
        vec!["E003"]
    );
    assert_eq!(
        check_codes("fn f(xs: List<Fn(Int) -> Int>) -> Bool { xs.max().is_some() }"),
        vec!["E105"]
    );
}

#[test]
fn a_thrown_away_pure_result_is_an_error_and_stops_the_run() {
    let src = "fn twice(n: Int) -> Int { n * 2 }\nfn main() uses Io {\n  twice(2)\n  print(1)\n}";
    let (_, d) = drics::frontend(src);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "E032");
    assert!(d[0].is_error());
    assert_eq!(
        d[0].msg,
        "the result of `twice` is thrown away: a function without `uses` only returns a value"
    );
    // W007 is retired: nothing reports it any more.
    assert!(
        !check_codes("fn f() -> Int {\n let rows = [1]\n rows.reverse()\n 1 }").contains(&"W007")
    );
    // The new methods are covered too.
    assert_eq!(
        check_codes("fn f(h: Heap<Int>, s: Str) -> Int {\n h.peek()\n s.split_once(\",\")\n 1 }"),
        vec!["E032", "E032"]
    );
}

#[test]
fn a_user_function_shadows_a_built_in_function_of_the_same_name() {
    let src = r#"
fn big(n: Int) -> Int { n * 2 }
fn fill(n: Int) -> List<Int> { range(0, n) }
fn min(a: Int, b: Int) -> Int { if a < b { b } else { a } }
fn main() uses Io {
    let f = big
    print("${big(21)} ${f(4)} ${fill(3)} ${min(1, 2)} ${[3, 1].min()}")
}
"#;
    assert_eq!(run(src).unwrap(), vec!["42 8 [0, 1, 2] 2 Some(1)"]);
    // Its own signature counts: a pure `print` needs no `uses Io`, and a `range` of
    // another arity is called with that arity.
    let src = r#"
fn print(s: Str) -> Str { "<" + s + ">" }
fn range(n: Int) -> Int { n + 1 }
fn shout(s: Str) -> Str { print(s) + range(1).to_str() }
test "shadowed" {
    expect shout("a") == "<a>2"
}
"#;
    assert!(check_codes(src).is_empty());
    assert_eq!(test_codes(src), vec![None]);
    assert_eq!(
        check_codes("fn range(n: Int) -> Int { n }\nfn f() -> Int { range(1, 2) }"),
        vec!["E002"]
    );
}

#[test]
fn shadowing_does_not_cover_two_definitions_built_in_types_or_constructors() {
    assert_eq!(
        check_codes("fn big(n: Int) -> Int { n }\nfn big(n: Int) -> Int { n }"),
        vec!["E011"]
    );
    for name in ["Ok", "Err", "Some", "Map", "Heap"] {
        assert_eq!(
            check_codes(&format!("fn {name}(n: Int) -> Int {{ n }}")),
            vec!["E011"],
            "{name}"
        );
    }
    assert_eq!(check_codes("type Int { n: Int }"), vec!["E011"]);
    assert_eq!(check_codes("enum E { Print, big }")[0], "E027");
    // A variant still cannot take a built-in function's name.
    assert_eq!(
        check_codes("enum E { A }\nfn f() -> Int { 1 }\nenum G { Ok }"),
        vec!["E011"]
    );
}

#[test]
fn reading_variables_in_place_keeps_evaluation_order_and_value_semantics() {
    // The receiver is read before arguments that change it (0.9.2 reads variables in
    // place only when the arguments cannot change them).
    let src = r#"
type P { x: Int, tags: List<Str> }
fn main() uses Io {
    let mut xs = [1, 2, 3]
    print(xs.index_of(xs.pop().unwrap_or(0)))
    print(xs)
    let a = P { x: 1, tags: ["a"] }
    let mut b = a
    b.x = 2
    b.tags.push("b")
    print("${a.x} ${a.tags} ${b.x} ${b.tags}")
    let s = "abc"
    let mut n = 0
    for i in range(0, s.len()) {
        if s[i] == "b" or s[i] < "b" { n += 1 }
    }
    print(n)
    let pair = (a, [5, 6])
    print("${pair.0.x} ${pair.1[1]} ${pair.0.tags.len()}")
}
"#;
    assert_eq!(
        run(src).unwrap(),
        vec![
            "Some(2)",
            "[1, 2]",
            "1 [\"a\"] 2 [\"a\", \"b\"]",
            "2",
            "1 6 1"
        ]
    );
}

#[test]
fn a_for_loop_over_range_counts_as_the_built_in_did() {
    // `for i in range(a, b)` no longer makes the list, but behaves the same: the
    // bounds are evaluated once, R010 still stops a huge range, and a user function
    // named `range` (which shadows the built-in) is called instead.
    let src = r#"
fn main() uses Io {
    let mut n = 3
    let mut seen: List<Int> = []
    for i in range(0, n) {
        n += 1
        seen.push(i)
    }
    for i in range(5, 2) { seen.push(i) }
    print(seen)
}
"#;
    assert_eq!(run(src).unwrap(), vec!["[0, 1, 2]"]);
    let big = "fn main() uses Io {\n for i in range(0, 20000000) { print(i) }\n}";
    assert_eq!(run(big), Err("R010"));
    let own = r#"
fn range(a: Int, b: Int) -> List<Int> { [b, a] }
fn main() uses Io {
    for i in range(1, 2) { print(i) }
}
"#;
    assert_eq!(run(own).unwrap(), vec!["2", "1"]);
    assert_eq!(
        run_unchecked("fn main() uses Io {\n for i in range(0, \"3\") { print(i) }\n}"),
        Err("R006")
    );
}

#[test]
fn maps_keep_their_order_and_errors_with_many_keys() {
    let src = r#"
fn main() uses Io {
    let mut m: Map<Int, Int> = Map()
    let mut k = 7
    for i in range(0, 2000) {
        k = (k * 31 + 11) % 1009
        m[k] = i
    }
    let ks = m.keys()
    let mut sorted = true
    for i in range(1, ks.len()) {
        if ks[i - 1] >= ks[i] { sorted = false }
    }
    print("${m.len()} ${sorted} ${m.get(5).is_some()} ${m.remove(5).is_some()} ${m.contains(5)}")
    let mut w: Map<Str, Int> = Map()
    w["b"] = 2
    w["a"] = 1
    print(w)
}
"#;
    assert_eq!(
        run(src).unwrap(),
        vec!["1008 true true true false", "{\"a\": 1, \"b\": 2}"]
    );
    assert_eq!(
        run("fn main() uses Io {\n let m: Map<Int, Int> = Map()\n print(m[3])\n}"),
        Err("R013")
    );
}

// ---------- Reference 0.9.3: conformance tests for paragraphs with no other test ----------

// [builtins.method.split_once], [builtins.method.bigint], [types.map.keys]
#[test]
fn split_once_needs_a_separator_and_bigint_has_two_methods() {
    // An empty separator stops the run with R006, as `split` does.
    assert_eq!(
        run("fn main() uses Io { print(\"abc\".split_once(\"\")) }"),
        Err("R006")
    );
    // Any method other than `to_int` and `to_str` on a BigInt is E104, with a note.
    let (_, d) = drics::frontend("fn f(b: BigInt) -> Int { b.abs() }");
    assert_eq!(d[0].code, "E104");
    assert_eq!(d[0].msg, "`BigInt` has no method `.abs()`");
    assert_eq!(
        d[0].notes,
        vec!["the methods of `BigInt` are `.to_int()`, `.to_str()`"]
    );
    // Map keys: E028 names BigInt among the key types, and a list is not one.
    let (_, d) = drics::frontend("fn f(m: Map<List<Int>, Int>) -> Int { m.len() }");
    assert_eq!(d[0].code, "E028");
    assert_eq!(
        d[0].msg,
        "map keys must be Int, Str, Bool or BigInt, not `List<Int>`"
    );
}

// [tool.trace.values], [builtins.show]
#[test]
fn bigints_and_heaps_have_a_json_form_that_a_trace_refuses() {
    use std::sync::Arc;
    let b = Value::Big(Arc::new(
        drics::bigint::BigInt::parse("-123456789012345678901234567890").unwrap(),
    ));
    let mut h = drics::interp::HeapItems::default();
    for n in [3, 1, 2] {
        h.push(Value::Int(n));
    }
    let h = Value::Heap(Arc::new(h));
    assert_eq!(
        drics::json::value_to_json(&b),
        "{\"BigInt\":\"-123456789012345678901234567890\"}"
    );
    assert_eq!(drics::json::value_to_json(&h), "{\"Heap\":[1,2,3]}");
    // Printed: the digits, and the items smallest first.
    assert_eq!(b.show(), "-123456789012345678901234567890");
    assert_eq!(h.show(), "Heap([1, 2, 3])");
    // No effectful built-in takes or gives either, so a trace cannot hold one.
    for text in ["{\"BigInt\":\"1\"}", "{\"Heap\":[1]}"] {
        let j = drics::json::parse(text).unwrap();
        let e = drics::json::json_to_value(&j).unwrap_err();
        assert!(e.contains("cannot appear in a trace"), "{e}");
    }
}

#[test]
fn the_sum_of_an_empty_float_list_is_a_float() {
    // 0.9.7: the sum of an empty `List<Float>` is `0.0`, as its static type says; before, it
    // was the Int `0`, since an empty list has no item to tell the engines its type.
    let src = "fn total(xs: List<Float>) -> Float {\n    xs.sum()\n}\n\nfn main() uses Io {\n    let e: List<Float> = []\n    print(e.sum())\n    print(total(e))\n    print(total([]) + 1.5)\n    let none: List<Int> = []\n    print(none.sum())\n    print([[0.5], []].map(fn(xs) { xs.sum() }))\n    print([-0.0].sum())\n}\n";
    assert_eq!(
        run(src).unwrap(),
        ["0.0", "0.0", "1.5", "0", "[0.5, 0.0]", "-0.0"]
    );
}

// ---------- 0.9.8: decision 3A, function types in argument position (F-07, E033) ----------

/// `pure_apply` calls only pure functions, `ignore` takes ones that may print, `noisy`
/// prints and `inc` is pure: the parts of proofs/FINDINGS.md F-07's repros.
const LEAK_PRELUDE: &str = "fn pure_apply(h: Fn(Int) -> Int) -> Int {\n    h(1)\n}\n\nfn ignore(h: Fn(Int) -> Int uses Io) -> Int {\n    0\n}\n\nfn noisy(n: Int) -> Int uses Io {\n    print(\"side effect\")\n    n\n}\n\nfn inc(n: Int) -> Int {\n    n + 1\n}\n\n";

fn leak_codes(rest: &str) -> Vec<&'static str> {
    check_codes(&format!("{LEAK_PRELUDE}{rest}"))
}

#[test]
fn an_effect_cannot_leak_through_a_mixed_list() {
    // join2.drc: before 0.9.8 the list's element type joined the two parameter types, so
    // `fs[0]` took `noisy` and printed from a pure function; only R006 stopped it.
    let src = format!(
        "{LEAK_PRELUDE}fn sneaky() -> Int {{\n    let fs = [pure_apply, ignore]\n    let f = fs[0]\n    f(noisy)\n}}\n\nfn main() uses Io {{\n    print(sneaky())\n}}\n"
    );
    let (_, diags) = drics::frontend(&src);
    let codes: Vec<&str> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec!["E033"]);
    let d = &diags[0];
    assert_eq!(
        d.msg,
        "the type `Fn(Int) -> Int` of parameter `h` of `pure_apply` does not allow effect `Io`, but here it meets a function type that uses it"
    );
    assert!(d.fix.as_deref().unwrap().contains("same `uses`"), "{d:?}");
    // The span is the item that brought the effect in: `ignore`.
    assert_eq!(&src[d.at..d.at + 6], "ignore");
    // A list of functions whose parameter types agree is fine.
    assert_eq!(
        leak_codes(
            "fn main() uses Io {\n    let fs = [pure_apply, pure_apply]\n    let f = fs[0]\n    print(f(inc))\n    let gs = [ignore, fn(h: Fn(Int) -> Int uses Io) { 1 }]\n    print(gs.len())\n}\n"
        ),
        Vec::<&str>::new()
    );
}

#[test]
fn an_effect_cannot_leak_through_a_return_type_or_an_annotation() {
    // sub.drc: `pure_apply` returned at a type whose parameter may print.
    assert_eq!(
        leak_codes(
            "fn pick() -> Fn(Fn(Int) -> Int uses Io) -> Int {\n    pure_apply\n}\n\nfn main() uses Io {\n    let f = pick()\n    print(f(noisy))\n}\n"
        ),
        vec!["E033"]
    );
    assert_eq!(
        leak_codes(
            "fn main() uses Io {\n    let c: Fn(Fn(Int) -> Int uses Io) -> Int = pure_apply\n    print(c(noisy))\n}\n"
        ),
        vec!["E033"]
    );
}

#[test]
fn an_effect_cannot_leak_through_branches_or_maps() {
    for body in [
        "    let f = if c { pure_apply } else { ignore }\n    f(inc)\n",
        "    let f = match c {\n        true => pure_apply,\n        false => ignore,\n    }\n    f(inc)\n",
        "    let mut m = Map()\n    m[\"a\"] = pure_apply\n    m[\"b\"] = ignore\n    m.len()\n",
    ] {
        let src = format!(
            "fn pick(c: Bool) -> Int {{\n{body}}}\n\nfn main() uses Io {{\n    print(pick(true))\n}}\n"
        );
        assert_eq!(leak_codes(&src), vec!["E033"], "{body}");
    }
}

/// The error codes of a program: warnings left out.
fn error_codes(src: &str) -> Vec<&'static str> {
    let (_, diags) = drics::frontend(src);
    diags
        .iter()
        .filter(|d| d.is_error())
        .map(|d| d.code)
        .collect()
}

/// `take` expects a function whose parameter may use `e`, and which itself uses `Io` and
/// `e`; `noisy` uses `Random`. Clock (e), hour 7, seed 20261284790755133 (F-19).
const ROW_PRELUDE: &str = "fn noisy(u: Unit) -> Int uses Random {\n    1\n}\n\nfn take(g: Fn(Fn(Unit) -> Int uses e) -> Int uses Io, e) -> Int uses Io {\n    0\n}\n\n";

#[test]
fn a_label_beside_an_effect_variable_does_not_hide_what_the_variable_must_take() {
    // The literal uses `Random`, which only `e` can allow, so `e` has `Random`, and the
    // literal's pure parameter `k` would be handed functions that use it. Before 0.9.25
    // `Random` stayed beside `Io` and `e` stayed empty, so this was accepted.
    let src = format!(
        "{ROW_PRELUDE}fn main() uses Io, Random {{\n    let r = take(fn(k: Fn(Unit) -> Int) -> Int {{ noisy(()) }})\n}}\n"
    );
    let (_, diags) = drics::frontend(&src);
    let errs: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(errs[0].code, "E033");
    assert_eq!(
        errs[0].msg,
        "the type `Fn(Unit) -> Int` of parameter `k` of this function literal does not allow effect `Random`, but here it meets a function type that uses it"
    );
    // With `uses e` alone it was already E033.
    let alone = src.replace("-> Int uses Io, e) -> Int uses Io", "-> Int uses e) -> Int");
    assert_eq!(error_codes(&alone), vec!["E033"]);
}

#[test]
fn a_label_beside_an_effect_variable_still_allows_what_the_label_covers() {
    // `Io` is the label's, so `e` may stay empty and `k` pure.
    assert_eq!(
        error_codes(&format!(
            "{ROW_PRELUDE}fn main() uses Io {{\n    let r = take(fn(k: Fn(Unit) -> Int) -> Int {{\n        print(\"x\")\n        1\n    }})\n}}\n"
        )),
        Vec::<&str>::new()
    );
    // A parameter that allows what `e` takes is fine too.
    assert_eq!(
        error_codes(&format!(
            "{ROW_PRELUDE}fn main() uses Io, Random {{\n    let r = take(fn(k: Fn(Unit) -> Int uses Random) -> Int {{ noisy(()) + k(()) }})\n}}\n"
        )),
        Vec::<&str>::new()
    );
}

#[test]
fn an_effect_cannot_leak_through_record_fields_or_enum_payloads() {
    assert_eq!(
        leak_codes(
            "type H {\n    f: Fn(Fn(Int) -> Int uses Io) -> Int\n}\n\nfn main() uses Io {\n    let h = H { f: pure_apply }\n    let g = h.f\n    print(g(noisy))\n}\n"
        ),
        vec!["E033"]
    );
    assert_eq!(
        leak_codes(
            "enum E {\n    A(Fn(Fn(Int) -> Int uses Io) -> Int),\n    B,\n}\n\nfn main() uses Io {\n    let e = A(pure_apply)\n    print(1)\n}\n"
        ),
        vec!["E033"]
    );
}

#[test]
fn an_effect_cannot_leak_through_generic_instantiation() {
    // A type parameter instantiated with both functions.
    assert_eq!(
        leak_codes(
            "fn both<T>(a: T, b: T) -> T {\n    a\n}\n\nfn main() uses Io {\n    let f = both(pure_apply, ignore)\n    print(f(noisy))\n}\n"
        ),
        vec!["E033"]
    );
    assert_eq!(
        leak_codes(
            "fn first<T>(xs: List<T>) -> T {\n    xs[0]\n}\n\nfn takes(g: Fn(Fn(Int) -> Int uses Io) -> Int) -> Int {\n    0\n}\n\nfn main() uses Io {\n    print(takes(first([pure_apply])))\n}\n"
        ),
        vec!["E033"]
    );
    // An effect variable: `hof` passes `h` to `g`, so `g`'s parameter has exactly `e`.
    let hof = "fn twice(x: Int, f: Fn(Int) -> Int uses e) -> Int uses e {\n    f(f(x))\n}\n\nfn hof(g: Fn(Int, Fn(Int) -> Int uses e) -> Int uses e, h: Fn(Int) -> Int uses e) -> Int uses e {\n    g(1, h)\n}\n\nfn pure_twice(x: Int, f: Fn(Int) -> Int) -> Int {\n    f(f(x))\n}\n\n";
    assert_eq!(
        leak_codes(&format!(
            "{hof}fn main() uses Io {{\n    print(hof(twice, noisy))\n    print(hof(twice, inc))\n    print(hof(pure_twice, inc))\n}}\n"
        )),
        Vec::<&str>::new()
    );
    assert_eq!(
        leak_codes(&format!(
            "{hof}fn main() uses Io {{\n    print(hof(pure_twice, noisy))\n}}\n"
        )),
        vec!["E033"]
    );
}

#[test]
fn an_effect_cannot_leak_through_a_closure() {
    assert_eq!(
        leak_codes(
            "fn main() uses Io {\n    let c = fn(h: Fn(Int) -> Int) { h(1) }\n    let fs = [c, ignore]\n    print(fs.len())\n}\n"
        ),
        vec!["E033"]
    );
    assert_eq!(
        leak_codes(
            "fn main() uses Io {\n    let c: Fn(Fn(Int) -> Int uses Io) -> Int = fn(h: Fn(Int) -> Int) { h(1) }\n    print(c(noisy))\n}\n"
        ),
        vec!["E033"]
    );
}

#[test]
fn a_list_of_pure_functions_may_go_where_effects_are_allowed() {
    // CORE_CALCULUS Amendment B, B6 note: immutable containers are covariant in the surface
    // checker, so a pure function may stand in for one that may print.
    let src = format!(
        "{LEAK_PRELUDE}fn run_io(fs: List<Fn(Int) -> Int uses Io>) -> Int uses Io {{\n    let f = fs[0]\n    f(1)\n}}\n\nfn run_pure(fs: List<Fn(Int) -> Int>) -> Int {{\n    let f = fs[0]\n    f(1)\n}}\n\nfn pures() -> List<Fn(Int) -> Int> {{\n    [inc]\n}}\n\nfn main() uses Io {{\n    print(run_io([inc]))\n    let ps: List<Fn(Int) -> Int> = [inc, inc]\n    print(run_io(ps))\n    print(run_io(pures()))\n    print(run_io([noisy, inc]))\n    let both = [inc]\n    print(run_pure(both) + run_io(both))\n}}\n"
    );
    // The same list may go to both kinds of parameter.
    assert_eq!(run(&src).unwrap(), ["2", "2", "2", "side effect", "1", "4"]);
}

#[test]
fn a_list_of_effectful_functions_may_not_go_where_none_are_allowed() {
    // The opposite of the B6 covariance, which R006 used to stop only at run time.
    assert_eq!(
        leak_codes(
            "fn run_pure(fs: List<Fn(Int) -> Int>) -> Int {\n    let f = fs[0]\n    f(1)\n}\n\nfn main() uses Io {\n    let ps = [inc, noisy]\n    print(run_pure(ps))\n    print(run_pure([noisy]))\n    print(run_pure([fn(x) {\n        print(x)\n        x\n    }]))\n}\n"
        ),
        vec!["E033", "E033", "E033"]
    );
    // The same for a record field, a variant's payload and a function's result.
    assert_eq!(
        leak_codes(
            "type R {\n    fs: List<Fn(Int) -> Int>\n}\n\nenum K {\n    Fs(List<Fn(Int) -> Int>),\n}\n\nfn pick() -> List<Fn(Int) -> Int> {\n    [noisy]\n}\n\nfn main() uses Io {\n    let r = R { fs: [noisy] }\n    let k = Fs([noisy])\n    print(pick().len() + r.fs.len())\n}\n"
        ),
        vec!["E033", "E033", "E033"]
    );
}

// ---------- 0.9.8: decision 2A, an enum is `Eq` only if every variant is (F-05) ----------

#[test]
fn an_enum_holding_a_function_is_not_eq() {
    // f05.drc: before 0.9.8 one variant without a function made the enum `Eq`, so `same(x)`
    // type-checked and stopped with R006 inside `same`, and a generic `T: Eq` could panic.
    let f05 = "enum E {\n    A(Fn(Int) -> Int),\n    B,\n}\n\nfn same<T: Eq>(x: T) -> Bool {\n    x == x\n}\n\nfn inc(n: Int) -> Int {\n    n + 1\n}\n\nfn check(x: E) -> Int\n    requires same(x)\n{\n    1\n}\n\nfn direct(x: E) -> Int\n    requires x == x\n{\n    1\n}\n\nfn main() uses Io {\n    print(check(A(inc)))\n}\n";
    let (_, diags) = drics::frontend(f05);
    let codes: Vec<&str> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec!["E105", "E105"]);
    assert_eq!(
        diags[0].msg,
        "`E` does not support `T: Eq` in `same`: it is not `Eq`"
    );
    assert_eq!(diags[1].msg, "`E` does not support `==`: it is not `Eq`");
    for d in &diags {
        assert_eq!(
            d.fix.as_deref(),
            Some(
                "a variant of `E` holds a function: tell the variants apart with `match` or `if let` instead"
            )
        );
    }
    // Every way to need `Eq` (or `Key`) of it.
    let uses = "enum E {\n    A(Fn(Int) -> Int),\n    B,\n}\n\nfn same<T: Eq>(x: T) -> Bool {\n    x == x\n}\n\nfn inc(n: Int) -> Int {\n    n + 1\n}\n\nfn main() uses Io {\n    let xs = [A(inc), B]\n    print(xs.contains(B))\n    print(xs.index_of(B))\n    print(B != B)\n    let mut m = Map()\n    m[B] = 1\n    print(same(B))\n    print(same(Some(B)))\n}\n";
    assert_eq!(check_codes(uses), vec!["E105"; 6]);
    // An enum whose variants hold no function is still `Eq`, and `match` tells the
    // variants of `E` apart.
    let fine = "enum E {\n    A(Fn(Int) -> Int),\n    B,\n}\n\nenum P {\n    C(Int),\n    D,\n}\n\nfn same<T: Eq>(x: T) -> Bool {\n    x == x\n}\n\nfn is_b(e: E) -> Bool {\n    match e {\n        B => true,\n        _ => false,\n    }\n}\n\nfn main() uses Io {\n    print([C(1), D].contains(D) and same(D) and C(1) == C(1) and is_b(B))\n}\n";
    assert_eq!(run(fine).unwrap(), ["true"]);
}

// ---------- 0.9.9: fixes from programs/DOGFOOD.md ----------

/// The first diagnostic of `src`, whole.
fn first_diag(src: &str) -> drics::diag::Diag {
    let (_, diags) = drics::frontend(src);
    diags.into_iter().next().expect("a diagnostic")
}

#[test]
fn the_r_escape_is_a_carriage_return() {
    // Approved on December 23, 2026 as the one exception to the 0.9 freeze (F11).
    let src = "fn main() uses Io {
    let s = \"a\\rb\"
    print(s.len())
    print(s.chars()[1].code())
    print(\"\\r\" == from_code(13))
    print([s])
    print(\"${s.len()}\\r\\n\".len())
}

test \"cr\" { expect \"\\r\\n\".chars() == [from_code(13), \"\\n\"] }
";
    assert_eq!(
        run(src).unwrap(),
        vec!["3", "13", "true", "[\"a\\rb\"]", "3"]
    );
    assert_eq!(test_codes(src), vec![None]);
    // The L003 fix lists it among the valid escapes.
    let d = first_diag("fn main() uses Io { print(\"\\q\") }\n");
    assert_eq!(d.code, "L003");
    assert_eq!(
        d.fix.as_deref(),
        Some("valid escapes are \\n \\r \\t \\\" \\\\ \\$ \\{ \\}")
    );
}

#[test]
fn l009_a_float_with_an_exponent_says_how_to_write_it() {
    // F10: `print(2.5e3)` was P001 "expected `)` to close the call, found `e3`".
    for (lit, fix) in [
        ("2.5e3", Some("write 2500.0")),
        ("1e3", Some("write 1000.0")),
        ("1.5E-3", Some("write 0.0015")),
        ("2e+2", Some("write 200.0")),
        ("1e60", Some("write the number out in full, without `e`")),
        ("1e400", None),
    ] {
        let d = first_diag(&format!("fn main() uses Io {{ print({lit}) }}\n"));
        assert_eq!(d.code, "L009", "{lit}");
        assert_eq!(
            d.msg,
            format!("exponents are not supported in Float literals: `{lit}`")
        );
        assert_eq!(d.fix.as_deref(), fix, "{lit}");
    }
    // A name that starts with `e` after a space is not an exponent.
    let src = "fn main() uses Io {\n    let e3 = 2\n    print(2 * e3)\n}\n";
    assert_eq!(run(src).unwrap(), vec!["4"]);
}

#[test]
fn l009_after_a_multibyte_char_reports_the_literal_and_does_not_panic() {
    // 0.9.15 to 0.9.17 sliced the char list with a byte offset here, so any multi-byte
    // char before an exponent panicked in `check`, `fmt` and `run` alike (the crash
    // fuzzer's lexer.rs:368, bench/timers/logs/ice.log).
    for (src, lit) in [
        ("fn main() uses Io { print(\"é\") print(1e3) }\n", "1e3"),
        ("// 😀😀😀\nfn main() uses Io { print(2.5e3) }\n", "2.5e3"),
        (
            "fn main() uses Io { let s = \"日本語\" print(1.5E-3) }\n",
            "1.5E-3",
        ),
        ("élan 1e308", "1e308"),
    ] {
        let d = first_diag(src);
        assert_eq!(d.code, "L009", "{src}");
        assert_eq!(
            d.msg,
            format!("exponents are not supported in Float literals: `{lit}`")
        );
        assert_eq!(d.at, src.find(lit).unwrap(), "{src}");
    }
}

/// The crash fuzzer's inputs for the lexer.rs:368 panic (bench/timers/repro/ice).
const LEXER_REPROS: [&str; 5] = [
    include_str!("ice/lexer-7454.drc"),
    include_str!("ice/lexer-37545.drc"),
    include_str!("ice/lexer-45472.drc"),
    include_str!("ice/lexer-47362.drc"),
    include_str!("ice/lexer-65031.drc"),
];

#[test]
fn the_crash_fuzzer_lexer_repros_get_a_diagnostic_from_check_and_fmt() {
    for src in LEXER_REPROS {
        assert_eq!(first_diag(src).code, "L009");
        assert!(drics::fmt::format_source(src).is_err());
        // Every prefix too, since an input cut short is where the lexer's end-of-text
        // paths are taken.
        for (k, _) in src.char_indices() {
            let _ = drics::frontend(&src[..k]);
        }
    }
}

#[test]
fn the_lexer_never_panics_on_short_mixes_of_its_tricky_pieces() {
    // Every sequence of up to four pieces: multi-byte chars next to the paths that index
    // by char (exponents, escapes, `${`, nested strings, holes) and the end of the text.
    let pieces = [
        "\"", "${", "}", "{", "\\", "$", "1e", "2.", "5", "é", "😀", "\n", "?", "!", "&",
    ];
    let mut stack = vec![(String::new(), 0)];
    let mut seen = 0;
    while let Some((s, n)) = stack.pop() {
        let _ = drics::lexer::lex(&s, 0);
        seen += 1;
        if n < 4 {
            for p in pieces {
                stack.push((format!("{s}{p}"), n + 1));
            }
        }
    }
    // 1 + 15 + 15^2 + 15^3 + 15^4 inputs.
    assert_eq!(seen, 54_241);
}

#[test]
fn p001_a_missing_comma_between_enum_variants_has_a_fix() {
    // F12: no fix before.
    let d = first_diag("enum E {\n    A(Int)\n    B\n}\n");
    assert_eq!(d.code, "P001");
    assert_eq!(d.msg, "expected `,` or `}` after the variant, found `B`");
    assert_eq!(d.fix.as_deref(), Some("add `,` after `A(Int)`"));
    let d = first_diag("enum E { A, B(Int, Str) C }\n");
    assert_eq!(d.fix.as_deref(), Some("add `,` after `B(Int, Str)`"));
    assert_eq!(
        check_codes("enum E {\n    A(Int),\n    B,\n}\n"),
        Vec::<&str>::new()
    );
}

// ---------- 0.9.10: RFC 0011, stage 1 (foundations) ----------

/// Runs `main` on the tree-walker and on the VM, which must agree, and returns the
/// printed lines, or the run-time error's code.
fn run_both(src: &str) -> Result<Vec<String>, &'static str> {
    let (prog, diags) = drics::frontend(src);
    let errors: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "unexpected check errors: {errors:?}");
    let prog = prog.unwrap();
    let mut outs = vec![];
    for engine in [drics::interp::Engine::Tree, drics::interp::Engine::Vm] {
        let mut it = Interp::new(&prog, false);
        it.engine = engine;
        outs.push(match it.run_main() {
            Ok(_) => Ok(it.output),
            Err(d) => Err(d.code),
        });
    }
    assert_eq!(outs[0], outs[1], "the tree-walker and the VM differ");
    outs.pop().unwrap()
}

/// The first error's code and message.
fn first_error(src: &str) -> (&'static str, String) {
    let (_, diags) = drics::frontend(src);
    let d = diags.into_iter().find(|d| d.is_error()).expect("an error");
    (d.code, d.msg)
}

#[test]
fn bytes_are_built_in() {
    let src = r#"fn main() uses Io {
    let b = "hé".bytes()
    print(b)
    print(b.len())
    print(b.get(1))
    print(b.get(9))
    print(b.slice(0, 1))
    print(b.utf8())
    print(b.slice(0, 2).utf8())
    let c = b + Bytes.from_list([0, 255])
    print(c)
    print(c.is_empty())
    print(Bytes.from_list([]) == "".bytes())
    print("a".bytes() < "b".bytes())
    print([b])
}
"#;
    assert_eq!(
        run_both(src).unwrap(),
        vec![
            "b\"68 c3 a9\"",
            "3",
            "Some(195)",
            "None",
            "b\"68\"",
            "Ok(\"hé\")",
            "Err(\"invalid UTF-8 at byte 1\")",
            "b\"68 c3 a9 00 ff\"",
            "false",
            "true",
            "true",
            "[b\"68 c3 a9\"]",
        ]
    );
    let bad = "fn main() uses Io {\n    print(Bytes.from_list([1, 256]))\n}\n";
    assert_eq!(run_both(bad), Err("R006"));
    let out = "fn main() uses Io {\n    print(\"ab\".bytes().slice(1, 3))\n}\n";
    assert_eq!(run_both(out), Err("R005"));
    // `Bytes` is a built-in type: it cannot be redefined, and it is checked.
    assert_eq!(
        check_codes("type Bytes { n: Int }\nfn main() {}\n"),
        vec!["E011"]
    );
    assert_eq!(
        first_error("fn main() uses Io {\n    print(\"a\".bytes() + \"b\")\n}\n").0,
        "E101"
    );
    assert_eq!(
        first_error("fn f(b: Bytes) -> Str {\n    b.utf8()\n}\n").0,
        "E101"
    );
}

#[test]
fn sets_are_built_in() {
    let src = r#"fn main() uses Io {
    let mut s: Set<Str> = Set()
    s.insert("b")
    s.insert("a")
    s.insert("b")
    print(s)
    print(s.len())
    print(s.contains("a"))
    print(s.remove("a"))
    print(s.remove("a"))
    let mut t = Set()
    t.insert("c")
    t.insert("b")
    print(s.union(t))
    print(s.intersection(t))
    print(t.difference(s))
    print(t.to_list())
    for x in t {
        print(x)
    }
    let u = t
    t.insert("z")
    print(u == t)
    print(u.is_empty())
}
"#;
    assert_eq!(
        run_both(src).unwrap(),
        vec![
            "Set([\"a\", \"b\"])",
            "2",
            "true",
            "true",
            "false",
            "Set([\"b\", \"c\"])",
            "Set([\"b\"])",
            "Set([\"c\"])",
            "[\"b\", \"c\"]",
            "b",
            "c",
            "false",
            "false",
        ]
    );
    // Items are `Key`s, as map keys are; an empty set needs its type.
    assert_eq!(
        first_error("fn main() uses Io {\n    let s: Set<Float> = Set()\n    print(s)\n}\n").0,
        "E105"
    );
    assert_eq!(
        first_error("fn main() uses Io {\n    let s = Set()\n    print(s.len())\n}\n"),
        ("E102", "cannot infer the type of `s`".to_string())
    );
    assert_eq!(check_codes("enum Set { A }\nfn main() {}\n"), vec!["E011"]);
    // `insert` takes one argument on a Set and two on a Map or a List.
    let (code, msg) =
        first_error("fn main() {\n    let mut s: Set<Int> = Set()\n    s.insert(1, 2, 3)\n}\n");
    assert_eq!(code, "E002");
    assert_eq!(
        msg,
        "`.insert()` takes 1 or 2 argument(s), but 3 were given"
    );
    assert_eq!(
        first_error("fn main() {\n    let mut s: Set<Int> = Set()\n    s.insert(1, 2)\n}\n"),
        (
            "E002",
            "`.insert()` on a `Set<Int>` takes 1 argument(s), but 2 were given".to_string()
        )
    );
}

#[test]
fn a_variant_named_set_is_e011_since_0_9_10() {
    // `programs/rules` had `enum Action { ..., Set(Str, Value) }`: the RFC's check for
    // programs that define `Set` looked for types only. It is now `SetField`.
    let (code, msg) = first_error("enum Action { Set(Str), Stop }\nfn main() {}\n");
    assert_eq!(code, "E011");
    assert_eq!(msg, "`Set` is built in and cannot be a variant name");
}

#[test]
fn the_new_list_and_map_methods() {
    let src = r#"fn main() uses Io {
    let xs = [3, 1, 3, 2, 1]
    print(xs.zip(["a", "b"]))
    print(["a", "b"].enumerate())
    print(xs.take(2))
    print(xs.take(9))
    print(xs.drop(3))
    print(xs.drop(9))
    print(xs.chunks(2))
    print(xs.windows(4))
    print(xs.windows(9))
    print(xs.unique())
    print([(1, "a"), (1, "a"), (2, "b")].unique())
    print([[1], [], [2, 3]].concat())
    print(xs.flat_map(fn(x: Int) -> List<Int> { [x, -x] }).len())
    print(xs.filter_map(fn(x: Int) -> Option<Str> { if x > 1 { Some("${x}") } else { None } }))
    print(["apple", "avocado", "banana"].group_by(fn(s: Str) -> Str { s.slice(0, 1) }))
    print(xs.sum_by(fn(x: Int) -> Int { x * 10 }))
    print([0.5, 1.0].sum_by(fn(x: Float) -> Float { x }))
    let none: List<Float> = []
    print(none.sum_by(fn(x: Float) -> Float { x }))
    let m: Map<Str, Int> = Map()
    print(m.entries())
    let mut n = Map()
    n["b"] = 2
    n["a"] = 1
    print(n.entries())
}
"#;
    assert_eq!(
        run_both(src).unwrap(),
        vec![
            "[(3, \"a\"), (1, \"b\")]",
            "[(0, \"a\"), (1, \"b\")]",
            "[3, 1]",
            "[3, 1, 3, 2, 1]",
            "[2, 1]",
            "[]",
            "[[3, 1], [3, 2], [1]]",
            "[[3, 1, 3, 2], [1, 3, 2, 1]]",
            "[]",
            "[3, 1, 2]",
            "[(1, \"a\"), (2, \"b\")]",
            "[1, 2, 3]",
            "10",
            "[\"3\", \"3\", \"2\"]",
            "{\"a\": [\"apple\", \"avocado\"], \"b\": [\"banana\"]}",
            "100",
            "1.5",
            "0.0",
            "[]",
            "[(\"a\", 1), (\"b\", 2)]",
        ]
    );
    for bad in [
        "[1].chunks(0)",
        "[1].windows(0)",
        "[1].take(-1)",
        "[1].drop(-2)",
    ] {
        let src = format!("fn main() uses Io {{\n    print({bad})\n}}\n");
        assert_eq!(run_both(&src), Err("R006"), "{bad}");
    }
    // Only a list of lists has `.concat()`; `.unique()` needs `Eq`.
    assert_eq!(
        first_error("fn main() uses Io {\n    print([1, 2].concat())\n}\n").0,
        "E104"
    );
    assert_eq!(
        first_error("fn f(xs: List<Fn(Int) -> Int>) -> Int {\n    xs.unique().len()\n}\n").0,
        "E105"
    );
    let overflow = "fn main() uses Io {\n    print([9223372036854775807, 1].sum_by(fn(x: Int) -> Int { x }))\n}\n";
    assert_eq!(run_both(overflow), Err("R003"));
}

#[test]
fn the_new_str_and_number_methods() {
    let src = r#"fn main() uses Io {
    print("[" + "  a b  ".trim_start() + "]")
    print("[" + "  a b  ".trim_end() + "]")
    print("v1.2".strip_prefix("v"))
    print("v1.2".strip_prefix("x"))
    print("a.drc".strip_suffix(".drc"))
    print("7".pad_start(3, "0") + "|" + "7".pad_end(3, ".") + "|" + "long".pad_start(2, " "))
    print(" -2.5 ".parse_float())
    print("3".parse_float())
    print(".5".parse_float())
    print("1e-3".parse_float())
    print("inf".parse_float())
    print("1.2.3".parse_float())
    print(2.7.floor().to_str() + " " + 2.1.ceil().to_str() + " " + 2.5.round().to_str() + " " + (-2.5).round().to_str())
    print(16.0.sqrt().to_str() + " " + 2.0.pow(0.5).to_str() + " " + 1.0.exp().ln().to_str())
    print(0.0.sin().to_str() + " " + 0.0.cos().to_str())
    print(3.14159.fixed(2) + " " + 2.5.fixed(0) + " " + 1.0.fixed(3) + " " + (-0.004).fixed(2))
    print(2.pow(10).to_str() + " " + 7.pow(0).to_str() + " " + (-3).pow(3).to_str())
    print(15.clamp(0, 10).to_str() + " " + (-5).clamp(0, 10).to_str() + " " + 5.clamp(5, 5).to_str())
}
"#;
    assert_eq!(
        run_both(src).unwrap(),
        vec![
            "[a b  ]",
            "[  a b]",
            "Some(\"1.2\")",
            "None",
            "Some(\"a\")",
            "007|7..|long",
            "Ok(-2.5)",
            "Ok(3.0)",
            "Ok(0.5)",
            "Ok(0.001)",
            "Err(\"not a number: \\\"inf\\\"\")",
            "Err(\"not a number: \\\"1.2.3\\\"\")",
            "2.0 3.0 3.0 -3.0",
            "4.0 1.4142135623730951 1.0",
            "0.0 1.0",
            "3.14 2 1.000 -0.00",
            "1024 1 -27",
            "10 0 5",
        ]
    );
    for (bad, code) in [
        ("2.pow(63)", "R003"),
        ("2.pow(-1)", "R006"),
        ("1.clamp(5, 0)", "R006"),
        ("1.0.fixed(21)", "R006"),
        ("1.0.fixed(-1)", "R006"),
        ("\"a\".pad_start(3, \"ab\")", "R006"),
        ("\"a\".pad_end(3, \"\")", "R006"),
    ] {
        let src = format!("fn main() uses Io {{\n    print({bad})\n}}\n");
        assert_eq!(run_both(&src), Err(code), "{bad}");
    }
    // `.pow()` takes the receiver's own type.
    assert_eq!(
        first_error("fn main() uses Io {\n    print(2.pow(0.5))\n}\n").0,
        "E101"
    );
}

#[test]
fn exit_never_returns() {
    // `exit` fits where a value is expected, as `return` does.
    let src = r#"fn pick(o: Option<Int>) -> Int uses Io {
    match o {
        Some(n) => n,
        None => exit(1),
    }
}

fn main() uses Io {
    print(pick(Some(4)))
}

test "exit 0 ends the test, which passes" uses Io {
    exit(0)
    expect false
}

test "exit 1 fails it" uses Io {
    print(pick(None))
}

test "a status out of range" uses Io {
    exit(256)
}
"#;
    assert_eq!(run_both(src).unwrap(), vec!["4"]);
    assert_eq!(test_codes(src), vec![None, Some("R702"), Some("R006")]);
    // It is `Io`.
    assert_eq!(check_codes("fn main() {\n    exit(0)\n}\n"), vec!["E003"]);
}

#[test]
fn the_prelude_additions_have_their_effects() {
    for (call, effect) in [
        ("args()", "Env"),
        ("env_vars()", "Env"),
        ("cwd()", "Env"),
        ("read_line()", "Io"),
        ("read_stdin()", "Io"),
        ("exit(0)", "Io"),
    ] {
        assert_eq!(
            drics::builtins::function(call.split('(').next().unwrap()).and_then(|b| b.effect),
            Some(effect),
            "{call}"
        );
        let src = format!("fn f() {{\n    let x = {call}\n}}\n");
        assert!(
            check_codes(&src).contains(&"E003"),
            "{call} needs `uses {effect}`"
        );
    }
    let src = r#"fn main() uses Io, Env {
    let a: List<Str> = args()
    let e: Map<Str, Str> = env_vars()
    let d: Str = cwd()
    let l: Option<Str> = read_line()
    let all: Result<Str, Str> = read_stdin()
    print(a.len() + e.len() * 0 + d.len() * 0)
    print(l.is_some() or all.is_err())
}
"#;
    assert_eq!(check_codes(src), Vec::<&str>::new());
    // In a test, standard input is empty and there are no arguments: `drics test` is
    // hermetic.
    let t = "test \"hermetic\" uses Io, Env {\n    expect args() == []\n    expect read_line() == None\n    expect read_stdin() == Ok(\"\")\n}\n";
    let (prog, _) = drics::frontend(t);
    let prog = prog.unwrap();
    let mut it = Interp::new(&prog, false);
    it.real_stdin = false;
    assert!(matches!(it.run_test(&prog.tests[0]), TestResult::Pass));
}

#[test]
fn str_repr_writes_only_escapes_the_lexer_reads() {
    // It printed Rust's `\u{1b}`, `\0` and `\u{200b}`, which are L003 in Drics.
    let cases = [
        "plain",
        "quote \" and backslash \\",
        "lines\nand\r\ntabs\t",
        "esc \u{1b}[0m nul \0 bell \u{7} del \u{7f}",
        "zero width \u{200b} and \u{2028} and \u{feff}",
        "money $5 and ${x} and {braces} and $",
        "日本 é 😀",
    ];
    for s in cases {
        let shown = drics::text::str_repr(s);
        let src = format!(
            "fn main() uses Io {{\n    print({shown} == from_code(0) + \"\")\n    print({shown})\n}}\n"
        );
        let (_, diags) = drics::frontend(&src);
        assert!(
            diags.iter().all(|d| !d.is_error()),
            "{shown:?} does not read back: {diags:?}"
        );
        let out = run_both(&src).unwrap();
        assert_eq!(out[1], s, "{shown:?}");
    }
    assert_eq!(
        drics::text::str_repr("a\"b\\c\n${"),
        "\"a\\\"b\\\\c\\n\\${\""
    );
    assert_eq!(drics::text::str_repr("\u{1b}"), "\"\u{1b}\"");
    // The Str in a value's printed form, and `.parse_int()`'s error, use it too.
    let src = "fn main() uses Io {\n    print([from_code(0)])\n    print(\"\\t1\".slice(0, 1).parse_int())\n}\n";
    assert_eq!(
        run_both(src).unwrap(),
        vec!["[\"\0\"]", "Err(\"not an integer: \\\"\\\\t\\\"\")"]
    );
}

#[test]
fn intrinsic_is_only_for_the_standard_library() {
    let (code, msg) = first_error("intrinsic fn __now() -> Int uses Clock\n\nfn main() {}\n");
    assert_eq!(code, "E701");
    assert_eq!(msg, "`intrinsic` can only be used in the standard library");
    // `intrinsic` is a keyword only before `fn`: it is still a name.
    let src = "fn main() uses Io {\n    let intrinsic = 2\n    print(intrinsic)\n}\n";
    assert_eq!(run_both(src).unwrap(), vec!["2"]);
    // The standard library may declare one, a signature with no body.
    let std_src = "intrinsic fn args() -> List<Str> uses Env\n\npub fn n() -> Int {\n    1\n}\n";
    let p = drics::parser::parse_std_at(std_src, 0, std_src.len()).unwrap();
    assert_eq!(p.intrinsics.len(), 1);
    assert_eq!(p.intrinsics[0].name, "args");
    assert!(p.intrinsics[0].body.is_empty());
    // Every intrinsic the embedded library declares agrees with `builtins::FUNCTIONS`.
    assert_eq!(drics::modules::intrinsic_mismatches(), Vec::<String>::new());
}

// ---------- 0.9.11: the `Data` bound (RFC 0011, 4.1) ----------

#[test]
fn the_data_bound_holds_for_values_with_a_json_form() {
    let ok = "type P {\n    name: Str\n    tags: Set<Str>\n    m: Map<Int, Option<Float>>\n    raw: Bytes\n    n: BigInt\n    pair: (Int, Bool)\n    none: Unit\n}\n\nenum E {\n    A,\n    B(List<P>),\n}\n\nfn keep<T: Data>(x: T) -> T {\n    x\n}\n\nfn same<T: Data>(a: T, b: T) -> Bool {\n    a == b\n}\n\nfn main() uses Io {\n    let p = P { name: \"a\", tags: Set(), m: Map(), raw: \"x\".bytes(), n: big(1), pair: (1, true), none: () }\n    print(keep(p).name)\n    print(same(B([p]), A))\n    print(keep([1, 2]))\n}\n";
    assert_eq!(check_codes(ok), Vec::<&str>::new());
    assert_eq!(run(ok).unwrap(), vec!["a", "false", "[1, 2]"]);
    // Not `Data`: functions, heaps, results, maps with other keys; and a record that holds one.
    let cases = [
        ("fn() -> Int { 1 }", "`Fn() -> Int`"),
        ("{ let h: Heap<Int> = Heap()\n    h }", "`Heap<Int>`"),
        (
            "{ let r: Result<Int, Str> = Ok(1)\n    r }",
            "`Result<Int, Str>`",
        ),
        (
            "{ let m: Map<Bool, Int> = Map()\n    m }",
            "`Map<Bool, Int>`",
        ),
    ];
    for (value, shown) in cases {
        let src = format!(
            "fn keep<T: Data>(x: T) -> T {{\n    x\n}}\n\nfn main() uses Io {{\n    let v = keep({value})\n    print(1)\n}}\n"
        );
        let (_, d) = drics::frontend(&src);
        let e: Vec<_> = d.iter().filter(|d| d.code == "E105").collect();
        assert_eq!(e.len(), 1, "{value}: {d:?}");
        assert!(e[0].msg.starts_with(shown), "{}", e[0].msg);
        assert!(
            e[0].msg
                .ends_with("does not support `T: Data` in `keep`: it is not `Data`"),
            "{}",
            e[0].msg
        );
    }
    let src = "type Inner {\n    f: Fn(Int) -> Int\n}\n\ntype Outer {\n    xs: List<Inner>\n}\n\nfn keep<T: Data>(x: T) -> T {\n    x\n}\n\nfn go(o: Outer) -> Outer {\n    keep(o)\n}\n";
    let (_, d) = drics::frontend(src);
    let e = d.iter().find(|d| d.code == "E105").expect("E105");
    assert!(
        e.notes
            .iter()
            .any(|n| n == "`Inner.f` has type `Fn(Int) -> Int`, which has no JSON form"),
        "{e:?}"
    );
    // A type parameter is `Data` only with the bound, which then allows `==` too.
    let src =
        "fn keep<T: Data>(x: T) -> T {\n    x\n}\n\nfn wrap<U>(u: U) -> U {\n    keep(u)\n}\n";
    let (_, d) = drics::frontend(src);
    let e = d.iter().find(|d| d.code == "E105").expect("E105");
    assert_eq!(e.fix.as_deref(), Some("add the bound: `<U: Data>`"));
    // A misspelt bound suggests it.
    let (_, d) = drics::frontend("fn f<T: Dta>(x: T) -> T {\n    x\n}\n");
    assert_eq!(d[0].code, "E005");
    assert_eq!(d[0].fix.as_deref(), Some("did you mean `Data`?"));
}

/// The first E009 message of `src`, or None if it has no E009.
fn e009(src: &str) -> Option<String> {
    let (_, d) = drics::frontend(src);
    d.iter().find(|d| d.code == "E009").map(|d| d.msg.clone())
}

#[test]
fn nested_patterns_cover_their_type() {
    // programs/DOGFOOD.md, F17: `fs.stat`'s `Result<Option<T>, E>` in one `match`.
    let ok = r#"
fn f(r: Result<Option<Int>, Str>) -> Int {
    match r {
        Ok(Some(x)) => x,
        Ok(None) => 0,
        Err(_) => -1,
    }
}
fn main() uses Io {
    print(f(Ok(Some(2))))
    print(f(Ok(None)))
    print(f(Err("e")))
}"#;
    assert_eq!(check_codes(ok), Vec::<&str>::new());
    assert_eq!(run(ok), Ok(vec!["2".into(), "0".into(), "-1".into()]));
    // Nested enums, tuples and Options, with an or-pattern inside.
    let enums = r#"
enum Shape { Circle(Float), Rect(Float, Float), Dot }
enum Tree { Leaf(Option<Shape>), Pair(Bool, Bool) }
fn f(t: Tree) -> Int {
    match t {
        Leaf(Some(Circle(_) | Dot)) => 1,
        Leaf(Some(Rect(_, _))) => 2,
        Leaf(None) => 3,
        Pair(true, _) => 4,
        Pair(false, true) => 5,
        Pair(_, false) => 6,
    }
}
fn g(p: (Bool, Option<Result<Int, Str>>)) -> Int {
    match p {
        (true, Some(Ok(n))) => n,
        (true, Some(Err(_))) => 0,
        (false, _) => 1,
        (_, None) => 2,
    }
}"#;
    assert_eq!(check_codes(enums), Vec::<&str>::new());
}

#[test]
fn nested_patterns_that_miss_a_case_are_still_rejected() {
    // Each names the first missing case, in declaration order, with `_` for the rest.
    let cases = [
        (
            "fn f(r: Result<Option<Int>, Str>) -> Int { match r { Ok(Some(x)) => x, Err(_) => 0 } }",
            "`Ok(None)` is missing",
        ),
        (
            "fn f(r: Result<Option<Int>, Str>) -> Int { match r { Ok(None) => 0, Err(_) => 0 } }",
            "`Ok(Some(_))` is missing",
        ),
        (
            "fn f(r: Result<Option<Int>, Str>) -> Int { match r { Ok(Some(x)) => x, Ok(None) => 0 } }",
            "`Err(_)` is missing",
        ),
        (
            "fn f(o: Option<Option<Bool>>) -> Int { match o { Some(Some(true)) => 1, Some(None) => 2, None => 3 } }",
            "`Some(Some(false))` is missing",
        ),
        (
            "enum S { A, B(Int) }\nfn f(p: (S, Bool)) -> Int { match p { (A, true) => 1, (B(_), _) => 2 } }",
            "`(A, false)` is missing",
        ),
        (
            "enum S { A, B(Option<Int>) }\nfn f(s: S) -> Int { match s { A => 1, B(Some(1)) => 2, B(None) => 3 } }",
            "`B(Some(_))` is missing",
        ),
        (
            "fn f(p: (Int, Bool)) -> Int { match p { (0, _) => 1, (_, true) => 2 } }",
            "`(_, false)` is missing",
        ),
    ];
    for (src, want) in cases {
        let m = e009(src).unwrap_or_else(|| panic!("no E009 for {src}"));
        assert!(m.ends_with(want), "{src}: {m}");
    }
    // The old messages are unchanged: a partly covered `Ok` is still `Ok(_)`.
    assert_eq!(
        e009(
            "fn f(r: Result<(Int, Str), Str>) -> Int { match r { Ok((0, s)) => 1, Err(e) => 2 } }"
        )
        .as_deref(),
        Some("this `match` does not cover every case: `Ok(_)` is missing")
    );
}

// ---------- 0.9.17: F-17, found by the checker differential test (proofs/Drics/Check) ----------

/// proofs/FINDINGS.md F-17, 1: `R<A> { f: Fn(A) -> Int }` takes `A` in an argument position.
const F17_RECORD: &str = r#"type R<A> { f: Fn(A) -> Int }
fn mk() -> R<Fn(Unit) -> Int> { R { f: fn(g: Fn(Unit) -> Int) -> Int { g(()) } } }
fn use_io(r: R<(Fn(Unit) -> Int uses Io)>) -> Int { (r.f)(fn(u: Unit) -> Int { print("x")
 1 }) }
fn main() { let n = use_io(mk()) }
"#;

#[test]
fn record_type_arguments_are_invariant() {
    // Before 0.9.17 `R<Fn(Unit) -> Int>` was taken as a `R<Fn(Unit) -> Int uses Io>`, so the
    // pure `main` printed; only R012 stopped it at run time.
    let (_, diags) = drics::frontend(F17_RECORD);
    let codes: Vec<&str> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec!["E033"]);
    assert_eq!(
        diags[0].msg,
        "the type argument `Fn(Unit) -> Int` of `R<Fn(Unit) -> Int>` does not allow effect `Io`, but here it meets a function type that uses it"
    );
    assert!(
        diags[0]
            .notes
            .iter()
            .any(|n| n.contains("must match exactly")),
        "{:?}",
        diags[0]
    );
    assert!(diags[0].fix.is_some());
    assert_eq!(run_unchecked(F17_RECORD), Err("R012"));
    // The same parameter cannot grow inside a function's own parameter type either.
    let own = "type R<A> { f: Fn(A) -> Int }\nfn use_pure(r: R<Fn(Unit) -> Int>) -> Int { (r.f)(fn(u: Unit) -> Int { print(\"x\")\n 1 }) }\nfn main() { let n = use_pure(R { f: fn(g: Fn(Unit) -> Int) -> Int { g(()) } }) }\n";
    assert_eq!(check_codes(own), vec!["E033"]);
    assert_eq!(run_unchecked(own), Err("R012"));
    // With the same effects on both sides it is fine.
    let same = "type R<A> { f: Fn(A) -> Int uses Io }\nfn mk() -> R<Fn(Unit) -> Int uses Io> { R { f: fn(g: Fn(Unit) -> Int uses Io) -> Int uses Io { g(()) } } }\nfn use_io(r: R<(Fn(Unit) -> Int uses Io)>) -> Int uses Io { (r.f)(fn(u: Unit) -> Int { print(\"x\")\n 1 }) }\nfn main() uses Io { print(use_io(mk())) }\n";
    assert_eq!(run(same).unwrap(), ["x", "1"]);
}

#[test]
fn enum_type_arguments_are_invariant() {
    let src = "enum K<A> { Call(Fn(A) -> Int) }\nfn mk() -> K<Fn(Unit) -> Int> { Call(fn(g: Fn(Unit) -> Int) -> Int { g(()) }) }\nfn use_io(k: K<Fn(Unit) -> Int uses Io>) -> Int {\n    match k { Call(f) => f(fn(u: Unit) -> Int { print(\"x\")\n 1 }) }\n}\nfn main() { let n = use_io(mk()) }\n";
    assert_eq!(check_codes(src), vec!["E033"]);
    assert_eq!(run_unchecked(src), Err("R012"));
}

#[test]
fn a_covariant_record_parameter_is_invariant_too() {
    // As in the Lean model (`FTy.sub`): no subtyping under a record or enum, even where the
    // parameter occurs only in covariant positions. The built-in containers keep theirs (B6).
    let prelude = "type Box<T> { v: T }\nfn inc(n: Int) -> Int { n + 1 }\nfn mk() -> Box<Fn(Int) -> Int> { Box { v: inc } }\nfn use_io(b: Box<Fn(Int) -> Int uses Io>) -> Int uses Io { (b.v)(1) }\n";
    assert_eq!(
        check_codes(&format!(
            "{prelude}fn main() uses Io {{ print(use_io(mk())) }}\n"
        )),
        vec!["E033"]
    );
    // A value built with no expected type takes its type arguments from its fields and its
    // uses, so it may go to one of the two, not to both.
    assert_eq!(
        check_codes(&format!(
            "{prelude}fn use_pure(b: Box<Fn(Int) -> Int>) -> Int {{ (b.v)(1) }}\nfn main() uses Io {{\n    let b = Box {{ v: inc }}\n    print(use_io(b))\n    print(use_pure(b))\n}}\n"
        )),
        vec!["E033"]
    );
    // Built where it is used, or with a written type, it takes the expected type arguments.
    let ok = format!(
        "{prelude}fn main() uses Io {{\n    print(use_io(Box {{ v: inc }}))\n    let b: Box<Fn(Int) -> Int uses Io> = Box {{ v: inc }}\n    print(use_io(b))\n    let o: Option<Fn(Int) -> Int uses Io> = Some(inc)\n    let t: (Int, Fn(Int) -> Int uses Io) = (1, inc)\n    match o {{\n        Some(g) => print(g(t.0)),\n        None => print(0),\n    }}\n}}\n"
    );
    assert_eq!(run(&ok).unwrap(), ["2", "2", "2"]);
}

#[test]
fn record_literals_in_the_differential_examples_take_their_type_arguments_from_their_use() {
    // bench/timers/differential logs, UNSOUND_RUST_RECORD_COVARIANCE, minimized (the unused
    // primitives dropped). Each builds a record from a pure function literal and passes it
    // where the type argument has effects. That is not covariance: the record's type argument
    // is inferred, and is the effectful type, which the pure literal fits (S-Arr). The Lean
    // elaborator infers record type arguments from the fields only (and a literal's type has
    // no `Panic`, which every written arrow type gets), so it rejects them; the model types
    // them with the type arguments written. They stay accepted.
    for src in [M2, M3, M4] {
        assert!(
            check_codes(src).iter().all(|c| !c.starts_with('E')),
            "{src}"
        );
    }
    // The same records built from a function whose own type is written are refused.
    let named = "type R2<A0, A1> { f0: A1, f1: A0 }\nfn pure_fn(x6: Str) -> Int { 0 }\nfn mk() -> R2<Unit, Fn(Str) -> Int> { R2 { f0: pure_fn, f1: () } }\nfn main_t() uses Io, Random { let r = ((fn(x3: R2<Unit, (Fn(Str) -> Int uses Io, Random)>) -> Int { 0 }))(mk()) }\n";
    assert_eq!(check_codes(named), vec!["E033"]);
}

const M2: &str = r#"type R0<A0, A1> { f0: A1, f1: A0 }
type R1<A0, A1> { f0: Int, f1: Bool, f2: (Option<Unit>, Unit), f3: A0, f4: A1 }
type R2 { f0: Unit }
fn abort_<T>(u: Unit) -> T { let xs: List<T> = []; xs[0] }
fn main_t() uses Io, File, Clock, Env, Net, Random { let r = ((fn(x5: R0<(Fn(Bool) -> Str), (Fn(Int) -> Bool uses Clock)>) -> (((Bool, (Fn(Bool) -> Unit uses Net), (Fn(Int) -> Int uses File)), Bool, (Fn(R0<(Bool, (Fn(Bool) -> Unit uses Net), (Fn(Int) -> Int uses File)), Bool>) -> Bool uses Env, Random)), Str, (Fn(R0<((Bool, (Fn(Bool) -> Unit uses Net), (Fn(Int) -> Int uses File)), Bool, (Fn(R0<(Bool, (Fn(Bool) -> Unit uses Net), (Fn(Int) -> Int uses File)), Bool>) -> Bool uses Env, Random)), Bool>) -> Str uses File, Net)) { ((({ let a: Bool = abort_(()); a }, { let a: (Fn(Bool) -> Unit uses Net) = abort_(()); a }, { let a: (Fn(Int) -> Int uses File) = abort_(()); a }), true, (fn(x6: R0<(Bool, (Fn(Bool) -> Unit uses Net), (Fn(Int) -> Int uses File)), Bool>) -> Bool { { let a: Bool = abort_(()); a } })), { let a: Str = abort_(()); a }, (fn(x7: R0<((Bool, (Fn(Bool) -> Unit uses Net), (Fn(Int) -> Int uses File)), Bool, (Fn(R0<(Bool, (Fn(Bool) -> Unit uses Net), (Fn(Int) -> Int uses File)), Bool>) -> Bool uses Env, Random)), Bool>) -> Str { { let a: Str = abort_(()); a } })) }))((({ let a: Unit = abort_(()); a }, true, R0 { f0: (fn(x10: Int) -> Bool { { let a: Bool = abort_(()); a } }), f1: (fn(x11: Bool) -> Str { { let a: Str = abort_(()); a } }) })).2) }
"#;
const M3: &str = r#"type R0<A0, A1> { f0: Int, f1: (Fn((Str, Int)) -> A1 uses Io, Env), f2: A1, f3: A0 }
fn abort_<T>(u: Unit) -> T { let xs: List<T> = []; xs[0] }
fn f1<T1_0: Eq, T1_1>(p5: (R0<(Fn(Unit) -> T1_0 uses Clock, Env), T1_0>, T1_1)) -> T1_0 { { let a: T1_0 = abort_(()); a } }
fn main_t() uses Io, File, Clock, Env, Net, Random { let r = f1((((true, (), R0 { f0: (-3), f1: (fn(x11: (Str, Int)) -> Unit { { let a: Unit = abort_(()); a } }), f2: (), f3: (fn(x12: Unit) -> Unit { x12 }) })).2, ())) }
"#;
const M4: &str = r#"type R0<A0> { f0: A0, f1: (Fn(Bool) -> R2<Bool, Int> uses Net) }
type R1 { f0: R0<(Fn(Int) -> Bool uses Clock, Random)>, f1: Str }
type R2<A0, A1> { f0: A1, f1: A0 }
fn abort_<T>(u: Unit) -> T { let xs: List<T> = []; xs[0] }
fn main_t() uses Io, File, Clock, Env, Net, Random { let r = ((fn(x3: R2<Unit, (Fn(Str) -> Int uses Io, Random)>) -> (Fn(Unit) -> Unit) { (fn(x4: Unit) -> Unit { x4 }) }))((({ let a: Str = abort_(()); a }, R2 { f0: (fn(x6: Str) -> Int { { let a: Int = abort_(()); a } }), f1: () })).1) }
"#;
const M1: &str = r#"type R0<A0, A1> { f0: R0<(Fn(Int) -> A1), Int>, f1: A0 }
fn abort_<T>(u: Unit) -> T { let xs: List<T> = []; xs[0] }
fn main_t() uses Io, File, Clock, Env, Net, Random { let r = ((fn(x4: R0<Unit, Option<Int>>) -> (Fn(Int) -> R0<Int, Bool>) { (fn(x5: Int) -> R0<Int, Bool> { { let a: R0<Int, Bool> = abort_(()); a } }) }))((if ({ let a: R0<Unit, Unit> = abort_(()); a } == { let a: R0<Unit, Unit> = abort_(()); a }) { (({ let a: Str = abort_(()); a }, false, { let a: R0<Unit, Option<Int>> = abort_(()); a })).2 } else { { let a: R0<Unit, Option<Int>> = abort_(()); a } })) }
"#;
const M5: &str = r#"type R0<A0, A1> { f0: R0<Unit, R0<Unit, Int>>, f1: Int, f2: Int, f3: A0, f4: A1 }
fn abort_<T>(u: Unit) -> T { let xs: List<T> = []; xs[0] }
fn main_t() uses Io, File, Clock, Env, Net, Random { let r = ({ let a: List<R0<Str, Str>> = abort_(()); a } < { let a: List<R0<Str, Str>> = abort_(()); a }) }
"#;
const M6: &str = r#"type R0<A0, A1> { f0: R0<A0, A0>, f1: A1 }
fn abort_<T>(u: Unit) -> T { let xs: List<T> = []; xs[0] }
fn main_t() uses Io, File, Clock, Env, Net, Random { let r = ({ let a: R0<(Fn(Str) -> Str uses Io, Env), Option<Bool>> = abort_(()); a } == { let a: R0<(Fn(Str) -> Str uses Io, Env), Option<Bool>> = abort_(()); a }) }
"#;

/// proofs/FINDINGS.md F-17, 3: `R<Int>` holds an `R<Fn(Int) -> Int>`.
const F17_BOUND: &str = r#"type R<A> { a: A, b: Option<R<Fn(Int) -> Int>> }
fn same<T: Eq>(x: T, y: T) -> Bool { x == y }
fn main() uses Io {
    let r1: R<Int> = R { a: 1, b: Some(R { a: fn(n: Int) -> Int { n }, b: None }) }
    let r2: R<Int> = R { a: 1, b: Some(R { a: fn(n: Int) -> Int { n + 1 }, b: None }) }
    print(same(r1, r2))
}
"#;

#[test]
fn bounds_of_a_recursive_generic_type_use_its_type_arguments() {
    // Before 0.9.17 the bound was decided by the type's name, so `R<Int>` was `Eq` and `==`
    // at an `Eq` type reached two functions (R006 at run time).
    assert_eq!(check_codes(F17_BOUND), vec!["E105"]);
    assert_eq!(run_unchecked(F17_BOUND), Err("R006"));
    // The differential test's examples (UNSOUND_RUST_BOUND), minimized.
    for src in [M1, M5, M6] {
        assert_eq!(check_codes(src), vec!["E105"], "{src}");
    }
    // Two fields of one generic type at different arguments are decided apart.
    let two = "type Box<T> { v: T }\ntype P { a: Box<Int>, b: Box<Fn(Int) -> Int> }\nfn main() uses Io {\n    let p = P { a: Box { v: 1 }, b: Box { v: fn(n: Int) -> Int { n } } }\n    print(p == p)\n}\n";
    assert_eq!(check_codes(two), vec!["E105"]);
    assert_eq!(run_unchecked(two), Err("R006"));
}

#[test]
fn bounds_of_mutually_recursive_and_deeper_types() {
    let src = "enum Even<A> { Nil, E(A, Odd<A>) }\nenum Odd<A> { O(A, Even<A>) }\nenum EvenF<A> { NilF, EF(A, OddF<A>) }\nenum OddF<A> { OF(A, EvenF<Fn(Int) -> Int>) }\ntype L1<A> { x: Option<L2<A>> }\ntype L2<A> { y: Option<L3<A>> }\ntype L3<A> { z: A, back: Option<L1<A>> }\ntype Rose<A> { label: A, kids: List<Rose<A>> }\ntype J<A> { a: A, b: Option<J<Fn(Int) -> Int>> }\nfn need_data<T: Data>(x: T) -> Int { 1 }\nfn main() uses Io {\n    let x: Even<Int> = E(1, O(2, Nil))\n    print(x == x)\n    let l: L1<Int> = L1 { x: Some(L2 { y: Some(L3 { z: 1, back: None }) }) }\n    print(l == l)\n    print(need_data(l))\n    let r = Rose { label: \"a\", kids: [Rose { label: \"b\", kids: [] }] }\n    print(r < r)\n    print(r == r)\n    print(need_data(r))\n}\n";
    assert_eq!(
        run(src).unwrap(),
        ["true", "true", "1", "false", "true", "1"]
    );
    let bad = [
        // a mutually recursive enum whose partner holds functions
        "    let y: EvenF<Int> = NilF\n    print(y == y)\n",
        // three records around a cycle, at a function type
        "    let k: L1<Fn(Int) -> Int> = L1 { x: None }\n    print(k == k)\n",
        // a recursive record that holds functions only at another argument, for Data and Ord
        "    let j: J<Int> = J { a: 1, b: None }\n    print(need_data(j))\n",
        "    let j: J<Int> = J { a: 1, b: None }\n    print([j] < [j])\n",
    ];
    let decls = src.split("fn main()").next().unwrap();
    for body in bad {
        let p = format!("{decls}fn main() uses Io {{\n{body}}}\n");
        assert_eq!(check_codes(&p), vec!["E105"], "{body}");
    }
}

#[test]
fn a_bound_of_a_non_regular_recursive_type_is_not_decided() {
    // `D<A>` holds a `D<(A, Int)>`: deciding `D<Int>: Eq` never meets `D<Int>` again, so the
    // checker stops after a fixed depth and says no (the Lean checker's `bndFuel` does too).
    let src = "type D<A> { a: A, n: Option<D<(A, Int)>> }\nfn main() uses Io {\n    let d: D<Int> = D { a: 1, n: None }\n    print(d == d)\n}\n";
    let (_, diags) = drics::frontend(src);
    let codes: Vec<&str> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec!["E105"]);
    assert!(
        diags[0]
            .notes
            .iter()
            .any(|n| n.contains("ever larger type arguments")),
        "{:?}",
        diags[0]
    );
    assert!(
        diags[0]
            .fix
            .as_deref()
            .unwrap()
            .contains("same type arguments")
    );
    // Arguments that double at each level stop at a size limit, at once (the differential
    // test's RUST_CRASH: `drics check` ran past its 20-second limit), for Data too.
    let doubling = "enum E0<A0> { V0_0(A0), V0_1(E0<(A0, A0)>), V0_2 }\nfn need_data<T: Data>(x: T) -> Int { 1 }\nfn main() uses Io {\n    let e: E0<Str> = V0_2\n    print(e == e)\n    print(need_data(e))\n}\n";
    let start = std::time::Instant::now();
    assert_eq!(check_codes(doubling), vec!["E105", "E105"]);
    assert!(start.elapsed().as_secs() < 5);
}

#[test]
fn a_function_literal_return_type_holds_the_effects_of_the_function_it_returns() {
    // F-17, 2: a literal's written return type is checked as a named function's is.
    let src = "fn main() uses Io {\n  let k = fn(x: Int) -> (Fn(Unit) -> Int) { fn(y: Unit) -> Int { print(\"..\")\n 7 } }\n  print(k(1)(()))\n}\n";
    assert_eq!(check_codes(src), vec!["E025"]);
    let early = "fn main() uses Io {\n  let h = fn(x: Int) -> (Fn(Unit) -> Int) { return fn(y: Unit) -> Int { print(\"..\")\n 7 } }\n}\n";
    assert_eq!(check_codes(early), vec!["E025"]);
    // Inside a container the result is a value given to the caller (E033).
    let held = "fn main() uses Io {\n  let k = fn(x: Int) -> Option<Fn(Unit) -> Int> { Some(fn(y: Unit) -> Int { print(\"..\")\n 7 }) }\n}\n";
    assert_eq!(check_codes(held), vec!["E033"]);
    // Written with its effects, it is fine.
    let ok = "fn main() uses Io {\n  let j = fn(x: Int) -> (Fn(Unit) -> Int uses Io) { fn(y: Unit) -> Int { print(\"..\")\n 7 } }\n  print(j(1)(()))\n}\n";
    assert_eq!(run(ok).unwrap(), ["..", "7"]);
}

#[test]
fn a_function_literal_result_joins_like_a_call_result() {
    // A literal's result is read again from its written type, as a call of a named function
    // reads its signature: it may meet more effectful functions later, and calling it then
    // costs their effects.
    let src = "fn noisy(n: Int) -> Int uses Io {\n    print(\"x\")\n    n\n}\nfn pick(b: Bool) -> (Fn(Int) -> Int uses Io) {\n    if b {\n        fn(n: Int) -> Int { noisy(n) }\n    } else {\n        (fn(u: Unit) -> (Fn(Int) -> Int) { fn(n: Int) -> Int { n } })(())\n    }\n}\nfn main() uses Io { print(pick(false)(3)) }\n";
    assert_eq!(run(src).unwrap(), ["3"]);
    let missed = "fn second() -> Int {\n    let p = if true { (2, fn(x: Int) -> Int { x }) } else { (fn(u: Unit) -> (Int, Fn(Int) -> Int uses Io) { (8, fn(x: Int) -> Int { x }) })(()) }\n    let f = p.1\n    f(0)\n}\nfn main() {}\n";
    assert_eq!(check_codes(missed), vec!["E003"]);
}

#[test]
fn a_let_with_a_written_function_type_keeps_its_own_effects() {
    // F-17, 4 (LEAN_ACCEPTS_RUST_REJECTS): `a` joined the other branch's `Io`, which then
    // flowed back into the value given to it, and `let a: ... uses Random = abort_(())` was E025.
    let src = "fn abort_<T>(u: Unit) -> T { let xs: List<T> = []; xs[0] }\nfn op0(x: Str) -> Int uses Io { 0 }\nfn main_t() -> (Fn(Unit) -> Int uses Io, Random) {\n  if true { fn(x14: Unit) -> Int { op0(\"\") } } else { { let a: (Fn(Unit) -> Int uses Random) = abort_(()); a } }\n}\nfn main() {}\n";
    assert_eq!(check_codes(src), vec!["W001"]);
    // The value is still held to the written type.
    let bad = "fn id<T>(x: T) -> T { x }\nfn main() uses Io {\n  let f = fn(u: Unit) -> Int { print(\"x\")\n 1 }\n  let a: (Fn(Unit) -> Int) = id(f)\n  let b: (Fn(Unit) -> Int uses Io) = id(f)\n  let c: (Fn(Unit) -> Int) = b\n}\n";
    assert_eq!(check_codes(bad), vec!["E025", "E025"]);
}

// ---------- std.http and std.url (RFC 0011, 7.1 and 7.2; 0.9.19) ----------

/// Loads a program that imports standard modules, from a file under the test directory, and
/// runs `main` in a sandbox of `allow` (or none): the printed lines, or the run-time error's
/// code and message.
fn run_std(name: &str, src: &str, allow: Option<&str>) -> Result<Vec<String>, (String, String)> {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lang-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.drc");
    std::fs::write(&path, src).unwrap();
    let loaded = drics::modules::load(path.to_str().unwrap()).unwrap();
    let errors: Vec<_> = loaded.diags.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "unexpected check errors: {errors:?}");
    let prog = loaded.prog.unwrap();
    let mut it = Interp::new(&prog, false);
    it.grants = allow.map(|a| drics::sandbox::Grants::parse([a]).unwrap());
    it.set_source_file(&loaded.file);
    match it.run_main() {
        Ok(_) => Ok(it.output),
        Err(d) => Err((d.code.to_string(), d.msg)),
    }
}

#[test]
fn net_grants_name_hosts_and_ports() {
    use drics::sandbox::Grants;
    let g = Grants::parse(["Net:api.example.com:443,Net:[::1]:8080,Net:LOCALHOST,Net:0x7f.1:9"])
        .unwrap();
    assert!(g.allows_net("api.example.com", 443));
    assert!(g.allows_net("v2.api.example.com", 443));
    assert!(!g.allows_net("api.example.com", 8443));
    assert!(!g.allows_net("example.com", 443));
    assert!(g.allows_net("[::1]", 8080) && !g.allows_net("[::1]", 80));
    assert!(g.allows_net("localhost", 1) && g.allows_net("localhost", 65535));
    // The grant's host is read as a URL's: `0x7f.1` is 127.0.0.1, and an IP covers only itself.
    assert!(g.allows_net("127.0.0.1", 9) && !g.allows_net("10.127.0.0.1", 9));
    assert!(g.names_host_port("127.0.0.1", 9) && !g.names_host_port("localhost", 9));
    assert!(g.names_host("localhost", 80) && !g.names_host("v2.api.example.com", 443));
    for bad in [
        "Net:h:99999",
        "Net:h:0",
        "Net:h:x",
        "Net:[::1",
        "Net:[::1]x",
        "Net:a b",
        "Net:é.com",
    ] {
        let e = Grants::parse([bad]).unwrap_err();
        assert_eq!(e.to_diag().code, "E444", "{bad}");
        assert!(e.fix.unwrap().contains("`Net:HOST:PORT`"), "{bad}");
    }
}

#[test]
fn http_refusals_have_their_own_codes() {
    let get = |name: &str, url: &str, allow: Option<&str>| {
        let src = format!(
            "import std.http\n\nfn main() -> Result<Unit, Str> uses Io, Net {{\n    print(http.get(\"{url}\")?.status)\n    Ok(())\n}}\n"
        );
        run_std(name, &src, allow).unwrap_err()
    };
    let (code, msg) = get("r703", "https://[::ffff:10.0.0.1]:8443/", None);
    assert_eq!(code, "R703");
    assert_eq!(
        msg,
        "`http.send` refused to connect to `[::ffff:a00:1]:8443`: `[::ffff:a00:1]` is a private address"
    );
    let (code, msg) = get(
        "r708",
        "http://example.com/",
        Some("Io,Net:example.com:443,Net"),
    );
    assert_eq!(code, "R708");
    assert_eq!(
        msg,
        "`http.send` refused plain `http` to `example.com:80`: plain http is allowed only to a host that a `Net:` grant names"
    );
    let (code, msg) = get("r015", "https://example.com/", Some("Io,Net:example.org"));
    assert_eq!(code, "R015");
    assert_eq!(
        msg,
        "`http.send` was denied: `example.com:443` is not one of the granted hosts `example.org`"
    );
    let src = "import std.http\n\nfn main() -> Result<Unit, Str> uses Io, Net {\n    let mut req = http.request(\"GET\", \"https://example.com/\")\n    req.headers.push((\"content-length\", \"0\"))\n    print(http.send(req)?.status)\n    Ok(())\n}\n";
    let (code, msg) = run_std("r707", src, None).unwrap_err();
    assert_eq!(code, "R707");
    assert_eq!(
        msg,
        "`http.send`: the header `content-length` is one the client writes itself"
    );
}

#[test]
fn static_net_checks_name_the_url_and_the_test() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("lang-e443");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.drc");
    std::fs::write(
        &path,
        "import std.http\n\nfn main() -> Result<Unit, Str> uses Io, Net {\n    let r = http.send(http.request(\"PUT\", \"https://other.example.net:8443/x\"))?\n    print(r.status)\n    Ok(())\n}\n\ntest \"live\" uses Net {\n    expect http.get(\"https://example.com/\").is_ok()\n}\n",
    )
    .unwrap();
    let loaded = drics::modules::load(path.to_str().unwrap()).unwrap();
    let prog = loaded.prog.unwrap();
    let g = drics::sandbox::Grants::parse(["Io,Net:example.net:443"]).unwrap();
    let d = drics::sandbox::check(&prog, &g, drics::sandbox::Roots::Main, |at| {
        loaded.file.line_col(at).0
    });
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code, "E443");
    assert_eq!(
        d[0].msg,
        "the URL at line 4 goes to `other.example.net:8443`, which is outside the granted `Net` hosts `example.net:443`"
    );
    assert_eq!(
        d[0].fix.as_deref(),
        Some("change the URL, or grant it with `--allow Net:other.example.net:8443`")
    );
    let d = drics::sandbox::test_net_denials(&prog, |at| loaded.file.line_col(at).0);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "E440");
    assert_eq!(
        d[0].msg,
        "this test needs `Net`, which `drics test` does not grant unless asked"
    );
}

#[test]
fn http_requests_are_built_and_read_purely() {
    let src = "import std.http\n\ntype Ask {\n    q: Str\n    n: Int\n}\n\nfn main() uses Io {\n    let r = http.request(\"GET\", \"https://example.com/\")\n    print((r.method, r.headers.len(), r.body.len(), r.timeout_ms))\n    let mut j = http.with_json(r, Ask { q: \"a\\\"b\", n: 2 })\n    print(j.body.utf8())\n    print(j.headers)\n    j = http.with_json(j, [1, 2])\n    print(j.headers.len())\n    print(http.header([(\"Content-Type\", \"a\"), (\"content-type\", \"b\")], \"CONTENT-TYPE\"))\n    print(http.header([], \"x\"))\n    let a: Result<Ask, Str> = http.json(\"{\\\"q\\\":\\\"x\\\",\\\"n\\\":1}\".bytes())\n    print(a)\n    let bad: Result<Ask, Str> = http.json(Bytes.from_list([255]))\n    print(bad.is_err())\n}\n";
    assert_eq!(
        run_std("http-pure", src, None).unwrap(),
        vec![
            "(\"GET\", 0, 0, 30000)",
            "Ok(\"{\\\"q\\\":\\\"a\\\\\\\"b\\\",\\\"n\\\":2}\")",
            "[(\"content-type\", \"application/json\")]",
            "1",
            "Some(\"a\")",
            "None",
            "Ok(Ask { q: \"x\", n: 1 })",
            "true",
        ]
    );
}

#[test]
fn e015_offers_len_for_length_and_its_misspellings() {
    for m in ["lenght", "length", "lenth", "size", "sise"] {
        let src = format!("fn main() uses Io {{\n    let xs = [1, 2]\n    print(xs.{m}())\n}}\n");
        let (_, diags) = drics::frontend(&src);
        assert_eq!(diags.len(), 1, "{m}: {diags:?}");
        assert_eq!(diags[0].code, "E015");
        assert_eq!(
            diags[0].fix.as_deref(),
            Some("did you mean `.len()`?"),
            "{m}"
        );
        let fixed = drics::fix::fix_source(&src, Some("E015")).text;
        assert!(fixed.contains("print(xs.len())"), "{m}: {fixed}");
    }
    // A name far from all of them gets no such advice.
    let (_, diags) = drics::frontend("fn main() uses Io {\n    print([1].lengthiness())\n}\n");
    assert_ne!(diags[0].fix.as_deref(), Some("did you mean `.len()`?"));
}

#[test]
fn proc_grants_name_programs_resolved_once() {
    use drics::sandbox::Grants;
    let g = Grants::parse(["Proc:sh,Proc:/bin/sh"]).unwrap();
    let resolved = g.proc_resolved();
    assert_eq!(resolved.len(), 2);
    // A bare name is looked up on PATH when the grants are read, and fixed as an absolute path.
    assert_eq!(resolved[0].0, "sh");
    assert!(resolved[0].1.is_absolute(), "{resolved:?}");
    assert_eq!(resolved[1].1, std::path::PathBuf::from("/bin/sh"));
    assert!(g.allows_proc_name("sh") && g.allows_proc_name("/bin/sh"));
    assert!(!g.allows_proc_name("bash") && !g.allows_proc_name("/bin/sh2"));
    assert!(!g.allows_any_proc());
    assert!(Grants::parse(["Proc"]).unwrap().allows_any_proc());
    for (bad, why) in [
        ("Proc:drics-no-such-program", "was not found on PATH"),
        ("Proc:./sh", "is a relative path"),
        ("Proc:bin/sh", "is a relative path"),
        ("Proc:/nonexistent/sh", "is not an executable file"),
        ("Proc:", "name a program after the `:`"),
    ] {
        let e = Grants::parse([bad]).unwrap_err();
        assert_eq!(e.to_diag().code, "E444", "{bad}");
        assert!(
            e.fix.as_deref().unwrap().contains(why),
            "{bad}: {:?}",
            e.fix
        );
    }
}

#[test]
fn proc_refusals_have_their_own_codes() {
    let run1 = |name: &str, body: &str, allow: Option<&str>| {
        let src = format!(
            "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {{\n{body}\n    Ok(())\n}}\n"
        );
        run_std(name, &src, allow)
    };
    // A relative program, and a NUL byte, which `execve` cannot pass: R710.
    let (code, msg) = run1(
        "r710",
        "    print(proc.run(proc.command(\"./tool\", []))?.code)",
        None,
    )
    .unwrap_err();
    assert_eq!(code, "R710");
    assert_eq!(
        msg,
        "`proc.run` refused the command: the program `./tool` is a relative path, which would depend on the current directory"
    );
    let (code, msg) = run1(
        "r710-nul",
        "    print(proc.run(proc.command(\"printf\", [\"a${from_code(0)}b\"]))?.code)",
        None,
    )
    .unwrap_err();
    assert_eq!(code, "R710");
    assert_eq!(
        msg,
        "`proc.run` refused the command: argument 1 has a NUL byte"
    );
    let (code, msg) = run1(
        "r710-env",
        "    let mut c = proc.command(\"printf\", [])\n    c.env.push((\"A=B\", \"x\"))\n    print(proc.run(c)?.code)",
        None,
    )
    .unwrap_err();
    assert_eq!(code, "R710");
    assert!(msg.contains("`A=B` is empty or has `=`"), "{msg}");
    // Output over `max_output`: R709.
    let (code, msg) = run1(
        "r709",
        "    let mut c = proc.command(\"head\", [\"-c\", \"4096\", \"/dev/zero\"])\n    c.max_output = 100\n    print(proc.run(c)?.code)",
        None,
    )
    .unwrap_err();
    assert_eq!(code, "R709");
    assert_eq!(
        msg,
        "`proc.run`: the output of `head` is over the limit of 100 bytes"
    );
    // A program outside the grants, named at run time: R015.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("lang-r015-proc");
    std::fs::create_dir_all(&dir).unwrap();
    let file = format!("Io,Proc:printf,File:{}", dir.display());
    let (code, msg) = run1(
        "r015-proc",
        &format!(
            "    let p = [\"printf\", \"head\"][1]\n    let mut c = proc.command(p, [])\n    c.dir = Some(\"{}\")\n    print(proc.run(c)?.code)",
            dir.display()
        ),
        Some(&file),
    )
    .unwrap_err();
    assert_eq!(code, "R015");
    assert_eq!(
        msg,
        "`proc.run` was denied: `head` is not one of the granted programs `printf`"
    );
    // A working directory outside the `File` grants: R015.
    let (code, msg) = run1(
        "r015-dir",
        "    let mut c = proc.command(\"printf\", [\"x\"])\n    c.dir = Some(\"/\")\n    print(proc.run(c)?.code)",
        Some(&file),
    )
    .unwrap_err();
    assert_eq!(code, "R015");
    assert!(
        msg.starts_with("`proc.run` was denied: its working directory `/` is not inside a `File` grant for reading and writing"),
        "{msg}"
    );
    // `inherit_path` reads `PATH`: R015 without `Env:PATH`.
    let (code, msg) = run1(
        "r015-path",
        &format!(
            "    let mut c = proc.command(\"printf\", [\"x\"])\n    c.dir = Some(\"{}\")\n    c.inherit_path = true\n    print(proc.run(c)?.code)",
            dir.display()
        ),
        Some(&file),
    )
    .unwrap_err();
    assert_eq!(code, "R015");
    assert_eq!(
        msg,
        "`proc.run` was denied: `inherit_path` reads `PATH`, and this run does not grant `Env:PATH`"
    );
    // A program that is not on PATH is an `Err`, not a stop.
    let out = run1(
        "proc-missing",
        "    print(proc.run(proc.command(\"drics-no-such-program\", [])))",
        None,
    )
    .unwrap();
    assert_eq!(
        out,
        vec!["Err(\"proc: `drics-no-such-program` was not found on PATH\")"]
    );
}

#[test]
fn static_proc_checks_name_the_program_and_the_test() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("lang-e702");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.drc");
    std::fs::write(
        &path,
        "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {\n    print(proc.run(proc.command(\"head\", [\"x\"]))?.code)\n    print(proc.run(proc.command(\"printf\", [\"x\"]))?.code)\n    Ok(())\n}\n\ntest \"runs\" uses Proc {\n    expect proc.run(proc.command(\"printf\", [])).is_ok()\n}\n",
    )
    .unwrap();
    let loaded = drics::modules::load(path.to_str().unwrap()).unwrap();
    let prog = loaded.prog.unwrap();
    let g = drics::sandbox::Grants::parse(["Io,Proc:printf"]).unwrap();
    let d = drics::sandbox::check(&prog, &g, drics::sandbox::Roots::Main, |at| {
        loaded.file.line_col(at).0
    });
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code, "E702");
    assert_eq!(
        d[0].msg,
        "the program `head` at line 4 is not one of the granted programs `printf`"
    );
    assert_eq!(
        d[0].fix.as_deref(),
        Some("grant it with `--allow Proc:head`, or change the call")
    );
    // The whole of `Proc` covers every literal.
    let all = drics::sandbox::Grants::parse(["Io,Proc"]).unwrap();
    assert!(drics::sandbox::check(&prog, &all, drics::sandbox::Roots::Main, |_| 1).is_empty());
    let d = drics::sandbox::test_net_denials(&prog, |at| loaded.file.line_col(at).0);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "E440");
    assert_eq!(
        d[0].msg,
        "this test needs `Proc`, which `drics test` does not grant unless asked"
    );
}

#[test]
fn proc_commands_are_built_purely_and_run_without_a_shell() {
    let src = "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {\n    let c = proc.command(\"printf\", [\"%s|\", \"a;b\", \"$(x)\"])\n    print((c.program, c.args.len(), c.env.len(), c.inherit_path, c.dir, c.stdin.len(), c.timeout_ms, c.max_output, c.secret.len()))\n    let out = proc.run(c)?\n    print((out.code, out.signal, out.stdout, out.timed_out, out.lossy))\n    Ok(())\n}\n";
    assert_eq!(
        run_std("proc-pure", src, None).unwrap(),
        vec![
            "(\"printf\", 3, 0, false, None, 0, 30000, 16777216, 0)",
            "(0, None, \"a;b|$(x)|\", false, false)",
        ]
    );
}

#[test]
fn http_text_reads_a_body_as_strict_utf8() {
    let src = "import std.http\n\nfn main() uses Io {\n    print(http.text(http.Response { status: 200, headers: [], body: \"h\u{e9}llo\".bytes() }))\n    print(http.text(http.Response { status: 404, headers: [], body: Bytes.from_list([]) }))\n    print(http.text(http.Response { status: 200, headers: [], body: Bytes.from_list([104, 255, 105]) }))\n    print(http.text(http.Response { status: 200, headers: [], body: Bytes.from_list([237, 160, 128]) }))\n}\n";
    assert_eq!(
        run_std("http-text", src, None).unwrap(),
        vec![
            "Ok(\"h\u{e9}llo\")",
            "Ok(\"\")",
            "Err(\"http: the body is not text: invalid UTF-8 at byte 1\")",
            "Err(\"http: the body is not text: invalid UTF-8 at byte 0\")",
        ]
    );
}

#[test]
fn listen_grants_name_ports_and_addresses() {
    use drics::sandbox::Grants;
    let g = Grants::parse(["Net.listen:8080,Net.listen:[::1]:9,Net.listen:0.0.0.0:80"]).unwrap();
    let a = |s: &str| s.parse::<std::net::SocketAddr>().unwrap();
    // `Net.listen:PORT` is loopback only, IPv4 and IPv6.
    assert!(g.allows_listen(a("127.0.0.1:8080")) && g.allows_listen(a("[::1]:8080")));
    assert!(!g.allows_listen(a("10.0.0.1:8080")) && !g.allows_listen(a("0.0.0.0:8080")));
    // `Net.listen:ADDR:PORT` is that address and port.
    assert!(g.allows_listen(a("[::1]:9")) && !g.allows_listen(a("127.0.0.1:9")));
    assert!(g.allows_listen(a("0.0.0.0:80")) && g.names_listen(a("0.0.0.0:80")));
    assert!(!g.names_listen(a("127.0.0.1:8080")));
    // Listening is not connecting: no host is granted.
    assert!(g.has("Net") && !g.allows_net("example.com", 443) && !g.allows_net("127.0.0.1", 8080));
    // And the whole of `Net` grants no listening.
    assert!(
        !Grants::parse(["Net"])
            .unwrap()
            .allows_listen(a("127.0.0.1:8080"))
    );
    assert_eq!(
        g.listen_grants_shown(),
        "Net.listen:8080, Net.listen:[::1]:9, Net.listen:0.0.0.0:80"
    );
    for bad in [
        "Net.listen:",
        "Net.listen:x",
        "Net.listen:example.com:80",
        "Net.listen:99999",
        "Net.listen:::1:80",
    ] {
        let e = Grants::parse([bad]).unwrap_err();
        assert_eq!(e.to_diag().code, "E444", "{bad}");
        assert!(e.fix.unwrap().contains("`Net.listen:PORT`"), "{bad}");
    }
}

#[test]
fn listening_off_loopback_is_r711_and_listening_ungranted_is_r015() {
    let serve = |name: &str, addr: &str, allow: Option<&str>| {
        let src = format!(
            "import std.http\n\nfn h(r: http.Request) -> http.Response {{\n    http.respond(200, r.url)\n}}\n\nfn main() -> Result<Unit, Str> uses Net {{\n    http.serve(\"{addr}\", h)\n}}\n"
        );
        run_std(name, &src, allow)
    };
    let (code, msg) = serve("r711", "0.0.0.0:0", None).unwrap_err();
    assert_eq!(code, "R711");
    assert_eq!(
        msg,
        "`http.serve` refused to listen on `0.0.0.0:0`: it is not a loopback address, and no `Net.listen:` grant names it"
    );
    // A loopback grant does not cover another address.
    let (code, _) = serve("r711-grant", "[::]:0", Some("Net.listen:0")).unwrap_err();
    assert_eq!(code, "R711");
    // `Net` is for connecting: listening needs `Net.listen:`.
    let (code, msg) = serve("r015-listen", "127.0.0.1:0", Some("Net")).unwrap_err();
    assert_eq!(code, "R015");
    assert_eq!(
        msg,
        "`http.serve` was denied: this run does not grant listening (`Net.listen:`), and `Net` grants are for connecting only"
    );
    let (code, msg) = serve("r015-port", ":0", Some("Net.listen:8080")).unwrap_err();
    assert_eq!(code, "R015");
    assert_eq!(
        msg,
        "`http.serve` was denied: `127.0.0.1:0` is not one of the granted listen addresses `Net.listen:8080`"
    );
    let src = "import std.tcp\n\nfn main() -> Result<Unit, Str> uses Net {\n    let l = tcp.listen(\"10.1.2.3:0\")?\n    tcp.close(tcp.accept(l)?)\n    Ok(())\n}\n";
    let (code, msg) = run_std("r711-tcp", src, None).unwrap_err();
    assert_eq!(code, "R711");
    assert!(
        msg.starts_with("`tcp.listen` refused to listen on `10.1.2.3:0`"),
        "{msg}"
    );
    // An address that is not one is an `Err`, not a stop.
    let src = "import std.tcp\n\nfn main() uses Io, Net {\n    print(tcp.listen(\"example.com:80\").is_err())\n}\n";
    assert_eq!(run_std("listen-name", src, None).unwrap(), vec!["true"]);
}

#[test]
fn static_listen_checks_name_the_address_and_the_test() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("lang-e443-listen");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.drc");
    std::fs::write(
        &path,
        "import std.http\nimport std.tcp\n\nfn h(r: http.Request) -> http.Response {\n    http.respond(200, r.url)\n}\n\nfn main() -> Result<Unit, Str> uses Net {\n    let l = tcp.listen(\"9090\")?\n    tcp.close(tcp.accept(l)?)\n    http.serve(\"0.0.0.0:8080\", h)\n}\n\ntest \"serves\" uses Net {\n    expect http.serve(\":8080\", h).is_ok()\n}\n",
    )
    .unwrap();
    let loaded = drics::modules::load(path.to_str().unwrap()).unwrap();
    let prog = loaded.prog.unwrap();
    let g = drics::sandbox::Grants::parse(["Net.listen:8080"]).unwrap();
    let d = drics::sandbox::check(&prog, &g, drics::sandbox::Roots::Main, |at| {
        loaded.file.line_col(at).0
    });
    let shown: Vec<_> = d
        .iter()
        .map(|d| (d.code, d.msg.as_str(), d.fix.as_deref()))
        .collect();
    assert_eq!(
        shown,
        vec![
            (
                "E443",
                "the listen address `9090` at line 9 is outside the granted `Net.listen` addresses `Net.listen:8080`",
                Some("change the address, or grant it with `--allow Net.listen:9090`")
            ),
            (
                "E443",
                "the listen address `0.0.0.0:8080` at line 11 is outside the granted `Net.listen` addresses `Net.listen:8080`",
                Some("change the address, or grant it with `--allow Net.listen:0.0.0.0:8080`")
            ),
        ]
    );
    // `drics test` denies `Net` for a test that serves.
    let d = drics::sandbox::test_net_denials(&prog, |at| loaded.file.line_col(at).0);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "E440");
}

#[test]
fn a_pure_handler_is_tested_by_calling_it() {
    let src = "import std.http\nimport std.url\n\ntype Item {\n    id: Int\n}\n\nfn handle(n: Int, req: http.Request) -> (Int, http.Response) {\n    if req.method == \"POST\" and url.path(req.url) == \"/items\" {\n        return (n + 1, http.respond_json(201, Item { id: n + 1 }))\n    }\n    (n, http.respond(404, \"no ${url.path(req.url)}\"))\n}\n\nfn main() uses Io {\n    let (n, r) = handle(0, http.request(\"POST\", \"/items?x=1\"))\n    print((n, r.status, r.headers, r.body.utf8()))\n    let (m, r) = handle(n, http.request(\"GET\", \"/nope\"))\n    print((m, r.status, r.headers, r.body.utf8()))\n    let l = http.limits()\n    print((l.max_line, l.max_head, l.max_headers, l.max_body, l.read_timeout_ms, l.write_timeout_ms, l.idle_timeout_ms, l.max_conns, l.max_keep_alive, l.max_requests))\n}\n";
    assert_eq!(
        run_std("pure-handler", src, None).unwrap(),
        vec![
            "(1, 201, [(\"content-type\", \"application/json\")], Ok(\"{\\\"id\\\":1}\"))",
            "(1, 404, [(\"content-type\", \"text/plain; charset=utf-8\")], Ok(\"no /nope\"))",
            "(8192, 65536, 256, 67108864, 30000, 30000, 5000, 128, 100, 0)",
        ]
    );
}

// [types.positive] (F-11, option 1, since 0.9.25): strict positivity, E107.
#[test]
fn types_positive_a_type_in_its_own_function_argument_is_e107() {
    assert_eq!(
        check_codes("type Loop {\n    f: Fn(Loop) -> Bool\n}\n\nfn main() {\n}\n"),
        vec!["E107"]
    );
    assert_eq!(
        check_codes("enum E {\n    A(Fn(E) -> Int),\n    B,\n}\n\nfn main() {\n}\n"),
        vec!["E107"]
    );
}

#[test]
fn types_positive_mutual_recursion_and_generic_arguments_are_e107() {
    let mutual =
        "type A {\n    b: List<B>\n}\n\ntype B {\n    f: Fn(A) -> Int\n}\n\nfn main() {\n}\n";
    assert!(
        check_codes(mutual).contains(&"E107"),
        "{:?}",
        check_codes(mutual)
    );
    let generic = "type Wrap<T> {\n    g: Fn(T) -> Bool\n}\n\ntype Knot {\n    w: Wrap<Knot>\n}\n\nfn main() {\n}\n";
    assert_eq!(check_codes(generic), vec!["E107"]);
    let nested = "type N {\n    h: Fn(Fn(N) -> Bool) -> Bool\n}\n\nfn main() {\n}\n";
    assert_eq!(check_codes(nested), vec!["E107"]);
}

#[test]
fn types_positive_returns_and_ordinary_recursion_are_allowed() {
    let ok = "type State {\n    next: Fn(Int) -> State\n}\n\ntype Tree {\n    kids: List<Tree>\n}\n\nenum Expr {\n    Num(Int),\n    Add(List<Expr>),\n}\n\ntype Wrap<T> {\n    g: Fn(T) -> Bool\n}\n\ntype User {\n    w: Wrap<Int>\n}\n\nfn main() uses Io {\n    let t = Tree { kids: [Tree { kids: [] }] }\n    print(t.kids.len())\n}\n";
    assert_eq!(check_codes(ok), Vec::<&str>::new());
    assert_eq!(run(ok), Ok(vec!["1".to_string()]));
}

// ---------- 0.9.25: findings of the quality clocks (bench/timers) ----------

#[test]
fn a_variant_starting_with_a_non_ascii_letter_is_e027_not_a_crash() {
    // The ICE fuzzer's input 2171107 (Dec 24): the fix for E027 cut `ûAdd` inside its first
    // character and the checker panicked.
    let src = "enum Expr { Num(Int), ûAdd(Expr, Expr) }\n\nfn main() {\n}\n";
    assert_eq!(check_codes(src), vec!["E027"]);
    let l = drics::modules::load_with("x.drc", &|_| Ok(src.to_string())).unwrap();
    let d = l.diags.iter().find(|d| d.code == "E027").unwrap();
    assert_eq!(d.fix.as_deref(), Some("rename it `ÛAdd`"));
}

#[test]
fn the_checker_clock_finding_of_december_24_is_e033() {
    // The checker differential clock's hour 7 (Dec 24): the frozen 0.9.18 accepted a literal
    // whose parameter is a pure function type where `f0` hands it one that `uses e0`, with
    // `e0` at least `Random`; decision 3A (F-07) makes it E033, as the Lean model does.
    let src = "fn op1(x: Str) -> Str uses Random {\n    x\n}\n\nfn f0(p1: Fn(Fn(Unit) -> Str uses e0) -> Str uses Io, e0) -> Str {\n    \"\"\n}\n\nfn main() uses Io, Random {\n    let r = f0(fn(x5: Fn(Unit) -> Str) -> Str { op1(\"a\") })\n    print(r)\n}\n";
    assert_eq!(check_codes(src), vec!["E033"]);
}

/// The error codes of a program that imports standard modules, in order.
fn std_codes(name: &str, src: &str) -> Vec<&'static str> {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lang-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.drc");
    std::fs::write(&path, src).unwrap();
    let loaded = drics::modules::load(path.to_str().unwrap()).unwrap();
    loaded
        .diags
        .iter()
        .filter(|d| d.is_error())
        .map(|d| d.code)
        .collect()
}

// ---------- std.hashmap (RFC 0013 stage 2) ----------
// [std.hashmap] [std.hashmap.eq]: insertion order, the API of `Map`, equality in any order, and
// the bounds of `hashmap.HashMap`.

#[test]
fn hashmap_keeps_insertion_order() {
    let src = "import std.hashmap\n\nfn main() uses Io {\n    let mut m = hashmap.HashMap()\n    m[\"pear\"] = 1\n    m[\"apple\"] = 2\n    m[\"fig\"] = 3\n    m.insert(\"date\", 4)\n    print(m)\n    print(m.keys())\n    print(m.values())\n    print(m.entries())\n    for k in m {\n        print(k)\n    }\n    print(m.to_map())\n}\n";
    assert_eq!(
        run_std("hashmap-order", src, None).unwrap(),
        vec![
            "{\"pear\": 1, \"apple\": 2, \"fig\": 3, \"date\": 4}",
            "[\"pear\", \"apple\", \"fig\", \"date\"]",
            "[1, 2, 3, 4]",
            "[(\"pear\", 1), (\"apple\", 2), (\"fig\", 3), (\"date\", 4)]",
            "pear",
            "apple",
            "fig",
            "date",
            "{\"apple\": 2, \"date\": 4, \"fig\": 3, \"pear\": 1}",
        ]
    );
}

#[test]
fn hashmap_reassigning_keeps_the_place_and_reinserting_moves_to_the_end() {
    let src = "import std.hashmap\n\nfn main() uses Io {\n    let mut m: hashmap.HashMap<Int, Int> = hashmap.HashMap()\n    m[3] = 30\n    m[1] = 10\n    m[2] = 20\n    m[3] = 31\n    m[1] += 5\n    m.insert(2, 21)\n    print(m)\n    print(m.remove(3))\n    print(m.remove(3))\n    m[3] = 32\n    print(m)\n    print(m.get(9))\n    print(m.get_or(9, -1))\n    print((m.len(), m.is_empty(), m.contains(1), m.contains(9)))\n}\n";
    assert_eq!(
        run_std("hashmap-reinsert", src, None).unwrap(),
        vec![
            "{3: 31, 1: 15, 2: 21}",
            "Some(31)",
            "None",
            "{1: 15, 2: 21, 3: 32}",
            "None",
            "-1",
            "(3, false, true, false)",
        ]
    );
}

#[test]
fn hashmap_equality_ignores_order_and_copies_stay_apart() {
    let src = "import std.hashmap\n\nfn main() uses Io {\n    let mut a = hashmap.HashMap()\n    a[\"x\"] = [1]\n    a[\"y\"] = [2]\n    let mut b = hashmap.HashMap()\n    b[\"y\"] = [2]\n    b[\"x\"] = [1]\n    print(a == b)\n    print(a.keys() == b.keys())\n    let c = a\n    a[\"x\"].push(9)\n    print(a == b)\n    print(c == b)\n    print(c)\n    print(hashmap.from_map(c.to_map()) == c)\n}\n";
    assert_eq!(
        run_std("hashmap-eq", src, None).unwrap(),
        vec![
            "true",
            "false",
            "false",
            "true",
            "{\"x\": [1], \"y\": [2]}",
            "true"
        ]
    );
}

#[test]
fn hashmap_missing_key_is_r013_with_maps_message() {
    let src = "import std.hashmap\n\nfn main() uses Io {\n    let mut m = hashmap.HashMap()\n    m[\"a\"] = 1\n    print(m[\"b\"])\n}\n";
    let (code, msg) = run_std("hashmap-missing", src, None).unwrap_err();
    assert_eq!(code, "R013");
    assert_eq!(msg, "key \"b\" is not in the map");
    let src = "import std.hashmap\n\nfn main() uses Io {\n    let mut m: hashmap.HashMap<Str, Int> = hashmap.HashMap()\n    m[\"b\"] += 1\n}\n";
    let (code, msg) = run_std("hashmap-missing-compound", src, None).unwrap_err();
    assert_eq!(code, "R013");
    assert_eq!(msg, "key \"b\" is not in the map");
}

#[test]
fn hashmap_needs_import_std_hashmap() {
    assert_eq!(
        check_codes("fn main() uses Io {\n    let m = hashmap.HashMap()\n    print(m.len())\n}\n"),
        vec!["E703"]
    );
    assert_eq!(
        check_codes("fn f(m: hashmap.HashMap<Int, Int>) -> Int { m.len() }\n"),
        vec!["E005"]
    );
    // The name the merged program gives it cannot be written by hand either.
    assert_eq!(
        check_codes("fn f(m: std.hashmap.HashMap<Int, Int>) -> Int { m.len() }\n"),
        vec!["E005"]
    );
    assert_eq!(
        std_codes(
            "hashmap-noimport",
            "import std.hex\n\nfn f(m: hashmap.HashMap<Int, Int>) -> Int { m.len() }\n\nfn main() uses Io {\n    print(hex.encode(\"a\".bytes()))\n}\n"
        ),
        vec!["E616"]
    );
}

#[test]
fn hashmap_is_not_ord_not_key_and_not_a_map() {
    let with = |name: &str, body: &str| {
        std_codes(
            name,
            &format!(
                "import std.hashmap\n\nfn main() uses Io {{\n    let a: hashmap.HashMap<Int, Int> = hashmap.HashMap()\n    let b: hashmap.HashMap<Int, Int> = hashmap.HashMap()\n{body}\n}}\n"
            ),
        )
    };
    assert_eq!(with("hashmap-lt", "    print(a < b)"), vec!["E105"]);
    assert_eq!(
        with("hashmap-eq-ok", "    print(a == b)"),
        Vec::<&str>::new()
    );
    assert_eq!(
        with(
            "hashmap-key",
            "    let mut m: Map<hashmap.HashMap<Int, Int>, Int> = Map()\n    print(m.len())"
        ),
        vec!["E028"]
    );
    assert_eq!(
        with(
            "hashmap-key-inferred",
            "    let mut m = Map()\n    m[a] = 1\n    print(m.len())"
        ),
        vec!["E105"]
    );
    assert_eq!(
        with(
            "hashmap-set",
            "    let mut s = Set()\n    s.insert(a)\n    print(s)"
        ),
        vec!["E105"]
    );
    assert_eq!(
        with(
            "hashmap-as-map",
            "    let m: Map<Int, Int> = a\n    print(m)"
        ),
        vec!["E101"]
    );
    assert_eq!(
        with(
            "hashmap-float-key",
            "    let h: hashmap.HashMap<Float, Int> = hashmap.HashMap()\n    print(h)"
        ),
        vec!["E028"]
    );
    assert_eq!(
        with("hashmap-sort", "    print([a, b].sort())"),
        vec!["E105"]
    );
}
