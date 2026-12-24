//! Tests for the tooling of RFC 0007: effect sandboxes (`--allow`, `drics capabilities`)
//! and machine-applicable fixes (`drics fix`).

use drics::diag::SourceFile;
use drics::interp::{Interp, TestResult};
use drics::sandbox::{Grants, Roots};

fn checked(src: &str) -> drics::ast::Program {
    let (prog, diags) = drics::frontend(src);
    let errors: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "unexpected check errors: {errors:?}");
    prog.unwrap()
}

fn sandbox_codes(src: &str, allow: &str, roots: Roots) -> Vec<&'static str> {
    let prog = checked(src);
    let file = SourceFile::new("t.drc", src);
    let g = Grants::parse([allow]).expect("grants parse");
    drics::sandbox::check(&prog, &g, roots, |at| file.line_col(at).0)
        .iter()
        .map(|d| d.code)
        .collect()
}

const PROGRAM: &str = r#"fn load(p: Str) -> Result<Str, Str> uses File {
    read_file(p)
}

fn port() -> Str uses Env {
    env_var("PORT").unwrap_or("80")
}

fn main() uses Io, File, Env {
    print(load("data/a.txt"))
    print(port())
}

test "pure" { expect 1 + 1 == 2 }
test "reads" uses File { expect load("nothing-here.txt").is_err() }
"#;

// ---------- effect sandboxes ----------

#[test]
fn capabilities_name_each_effect_and_its_call_path() {
    let prog = checked(PROGRAM);
    let file = SourceFile::new("t.drc", PROGRAM);
    let caps = drics::sandbox::capabilities(&prog);
    let main = caps.main.expect("has main");
    let line = |at| file.line_col(at).0;
    let shown: Vec<String> = main
        .iter()
        .map(|n| format!("{}: {}", n.effect, drics::sandbox::show_path(&n.path, line)))
        .collect();
    assert_eq!(
        shown,
        vec![
            "Env: main → port (line 11) → env_var (line 6)",
            "File: main → load (line 10) → read_file (line 2)",
            "Io: main → print (line 10)",
        ]
    );
    let tests: Vec<(String, Vec<String>)> = caps
        .tests
        .iter()
        .map(|(n, needs)| (n.clone(), needs.iter().map(|x| x.effect.clone()).collect()))
        .collect();
    assert_eq!(
        tests,
        vec![
            ("pure".to_string(), vec![]),
            ("reads".to_string(), vec!["File".to_string()]),
        ]
    );
}

#[test]
fn capabilities_leave_out_declared_effects_that_are_never_used() {
    // `main` declares `Clock` but nothing it reaches uses it (W001), so a run does not need it.
    let (prog, _) = drics::frontend("fn main() uses Io, Clock { print(1) }");
    let caps = drics::sandbox::capabilities(&prog.unwrap());
    let effects: Vec<String> = caps.main.unwrap().into_iter().map(|n| n.effect).collect();
    assert_eq!(effects, vec!["Io"]);
}

#[test]
fn capabilities_follow_function_values() {
    // A user function passed as a value, and a function literal, count where they are made.
    let src = "fn log(s: Str) uses Io { print(s) }\nfn each(xs: List<Str>, f: Fn(Str) -> Unit uses e) uses e { for x in xs { f(x) } }\nfn main() uses Io, Env { each([\"a\"], log)\n each([\"b\"], fn(k) { print(env_var(k).unwrap_or(\"\")) }) }";
    let caps = drics::sandbox::capabilities(&checked(src));
    let effects: Vec<String> = caps.main.unwrap().into_iter().map(|n| n.effect).collect();
    assert_eq!(effects, vec!["Env", "Io"]);
}

#[test]
fn a_run_that_needs_an_ungranted_effect_is_rejected_before_it_starts() {
    assert_eq!(
        sandbox_codes(PROGRAM, "Io", Roots::Main),
        vec!["E440", "E440"]
    );
    assert_eq!(sandbox_codes(PROGRAM, "Io,File", Roots::Main), vec!["E440"]);
    assert_eq!(
        sandbox_codes(PROGRAM, "Io,File,Env", Roots::Main),
        Vec::<&str>::new()
    );
    // Narrow grants satisfy the static check; they are enforced at run time.
    assert_eq!(
        sandbox_codes(PROGRAM, "Io,File:./data,Env:PORT", Roots::Main),
        Vec::<&str>::new()
    );
    // Tests are checked on their own needs.
    assert_eq!(sandbox_codes(PROGRAM, "", Roots::Tests), vec!["E440"]);
    assert_eq!(
        sandbox_codes(PROGRAM, "File", Roots::Tests),
        Vec::<&str>::new()
    );
}

#[test]
fn e440_names_the_effect_the_path_and_the_grant() {
    let prog = checked(PROGRAM);
    let file = SourceFile::new("t.drc", PROGRAM);
    let g = Grants::parse(["Io,File"]).unwrap();
    let d = drics::sandbox::check(&prog, &g, Roots::Main, |at| file.line_col(at).0);
    assert_eq!(d.len(), 1);
    assert_eq!(
        d[0].msg,
        "this program needs `Env`, which this run does not grant"
    );
    assert_eq!(
        d[0].notes,
        vec![
            "`Env` is used by: main → port (line 11) → env_var (line 6)",
            "granted: File,Io"
        ]
    );
    assert_eq!(
        d[0].fix.as_deref(),
        Some("re-run with `--allow File,Io,Env`, or remove the call to `env_var` at line 6")
    );
    assert_eq!(file.line_col(d[0].at), (11, 11));
}

#[test]
fn literal_paths_outside_the_grant_are_reported_statically() {
    let src = "fn main() uses Io, File {\n print(read_file(\"/etc/passwd\"))\n print(read_file(\"data/a.txt\"))\n}\nfn unused() uses File { write_file(\"/tmp/x\", \"\").unwrap_or(()) }";
    assert_eq!(
        sandbox_codes(src, "Io,File:data", Roots::Main),
        vec!["E442"]
    );
    assert_eq!(
        sandbox_codes(src, "Io,File", Roots::Main),
        Vec::<&str>::new()
    );
}

#[test]
fn a_user_function_that_shadows_read_file_is_not_a_file_access() {
    let src = "fn read_file(p: Str) -> Str { p }\nfn main() uses Io {\n print(read_file(\"/etc/passwd\"))\n}";
    assert_eq!(sandbox_codes(src, "Io", Roots::Main), Vec::<&str>::new());
}

#[test]
fn unknown_grants_are_e444_with_a_suggestion() {
    let e = Grants::parse(["Io,Fiel"]).unwrap_err();
    assert_eq!(e.to_diag().code, "E444");
    assert_eq!(
        e.msg,
        "the sandbox policy has an unknown key or effect `Fiel`"
    );
    assert_eq!(e.fix.as_deref(), Some("did you mean `File`?"));
    // Only File, Net and Env can be narrowed.
    assert_eq!(
        Grants::parse(["Io:stdout"]).unwrap_err().to_diag().code,
        "E444"
    );
    assert_eq!(Grants::parse(["File:"]).unwrap_err().to_diag().code, "E444");
    assert!(Grants::parse(["Io", "File:./data,Env:PORT", "Net:example.com"]).is_ok());
}

#[test]
fn narrow_grants_match_paths_keys_and_hosts_exactly() {
    let dir = std::env::temp_dir().join(format!("drics-sandbox-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let data = dir.join("data");
    let g = Grants::parse([format!("File:{},Env:PORT,Net:example.com", data.display()).as_str()])
        .unwrap();
    assert!(g.allows_path(data.join("a.txt").to_str().unwrap()));
    assert!(g.allows_path(data.join("new/b.txt").to_str().unwrap()));
    // `..` cannot climb out, and a sibling that shares the prefix is not inside.
    assert!(!g.allows_path(data.join("../secret.txt").to_str().unwrap()));
    assert!(!g.allows_path(dir.join("database/x").to_str().unwrap()));
    assert!(!g.allows_path("/etc/passwd"));
    assert!(g.allows_env("PORT"));
    assert!(!g.allows_env("HOME"));
    assert!(!g.allows_env("PORT2"));
    assert!(g.allows_host("example.com"));
    assert!(g.allows_host("api.example.com"));
    assert!(!g.allows_host("example.com.evil.org"));
    assert!(!g.allows_host("notexample.com"));
    // A whole grant allows everything of that effect; nothing else is granted.
    let all = Grants::parse(["File"]).unwrap();
    assert!(all.allows_path("/anything"));
    assert!(!all.allows_env("PORT"));
    #[cfg(unix)]
    {
        // A symbolic link inside the granted directory cannot point out of it.
        let link = data.join("out");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink("/etc", &link).unwrap();
        assert!(!g.allows_path(link.join("passwd").to_str().unwrap()));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_built_ins_enforce_narrow_grants_at_run_time() {
    let src = "fn main() uses Io, File, Env {\n print(read_file(\"/etc/hostname\").is_ok())\n}\ntest \"env\" uses Env { expect env_var(\"HOME\").is_none() }\ntest \"port\" uses Env { expect env_var(\"DRICS_NOT_SET_ANYWHERE\").is_none() }";
    let prog = checked(src);
    let mut it = Interp::new(&prog, false);
    it.grants = Some(Grants::parse(["Io,File:./data,Env:DRICS_NOT_SET_ANYWHERE"]).unwrap());
    assert_eq!(it.run_main().err().map(|d| d.code), Some("R015"));
    let results: Vec<Option<&str>> = prog
        .tests
        .iter()
        .map(|t| match it.run_test(t) {
            TestResult::Pass => None,
            TestResult::Fail(d) => Some(d.code),
        })
        .collect();
    assert_eq!(results, vec![Some("R015"), None]);
    // Without grants, nothing changes.
    let mut it = Interp::new(&prog, false);
    assert!(it.run_main().is_ok());
}

#[test]
fn drics_run_with_allow_runs_nothing_when_rejected() {
    let dir = std::env::temp_dir().join(format!("drics-run-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.drc");
    std::fs::write(
        &path,
        "fn main() uses Io, Env {\n print(\"started\")\n print(env_var(\"PORT\").unwrap_or(\"80\"))\n}\n",
    )
    .unwrap();
    let bin = env!("CARGO_BIN_EXE_drics");
    let run = |args: &[&str]| {
        std::process::Command::new(bin)
            .args(args)
            .arg(&path)
            .output()
            .unwrap()
    };
    let out = run(&["run", "--allow", "Io"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "nothing may run");
    assert!(String::from_utf8_lossy(&out.stderr).contains("error[E440]"));
    let out = run(&["run", "--allow", "Io,Env:PORT"]);
    assert_eq!(out.status.code(), Some(0));
    // No --allow: as before.
    let out = run(&["run"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("started\n"));
    // A bad grant is a usage error.
    let out = run(&["run", "--allow", "Clok"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("error[E444]"));
    let out = run(&["capabilities", "--json"]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("\"main\":{\"effects\":[\"Env\",\"Io\"]"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- machine-applicable fixes and `drics fix` ----------

/// Runs `drics fix` on `src` and returns the fixed text, after checking that it now
/// checks with no diagnostics at all.
fn fix_clean(src: &str) -> String {
    let out = drics::fix::fix_source(src, None);
    let (_, diags) = drics::frontend(&out.text);
    let codes: Vec<&str> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, Vec::<&str>::new(), "after fixing:\n{}", out.text);
    out.text
}

/// The fix ids that the diagnostics of `src` carry.
fn fix_ids(src: &str) -> Vec<Option<&'static str>> {
    let (_, diags) = drics::frontend(src);
    diags
        .iter()
        .map(|d| d.edit.as_ref().map(|f| f.id))
        .collect()
}

#[test]
fn let_mut_fix() {
    let src = "fn f() -> Int {\n  let n = 1\n  n = 2\n  n\n}";
    assert_eq!(fix_ids(src), vec![Some("let-mut")]);
    assert_eq!(
        fix_clean(src),
        "fn f() -> Int {\n  let mut n = 1\n  n = 2\n  n\n}"
    );
    // A parameter or a copy captured by a function literal has no `let` to change.
    assert_eq!(fix_ids("fn f(n: Int) -> Int { n = 2\n n }"), vec![None]);
}

#[test]
fn rename_fixes_for_names_fields_methods_types_and_functions() {
    let src = "type Order { total_cents: Int }\nfn total(orders: List<Order>) -> Int {\n  let mut sum = 0\n  for o in orders {\n    sum += o.totl_cents\n  }\n  sum\n}";
    assert_eq!(fix_ids(src), vec![Some("rename")]);
    assert!(fix_clean(src).contains("sum += o.total_cents"));
    // A variable, a method, a type and a function.
    let src =
        "fn helper(s: Strng) -> Str { s.uper() }\nfn f(count: Int) -> Str { helpr(\"a${cout}\") }";
    let fixed = fix_clean(src);
    assert_eq!(
        fixed,
        "fn helper(s: Str) -> Str { s.upper() }\nfn f(count: Int) -> Str { helper(\"a${count}\") }"
    );
    // A field in a struct literal.
    let src = "type P { name: Str }\nfn f() -> P { P { nme: \"a\" } }";
    assert_eq!(
        fix_clean(src),
        "type P { name: Str }\nfn f() -> P { P { name: \"a\" } }"
    );
    // `.set()` on a Map becomes `.insert()`.
    let src = "fn f() -> Int { let mut m: Map<Str, Int> = Map()\n m.set(\"a\", 1)\n m.len() }";
    assert!(fix_clean(src).contains("m.insert(\"a\", 1)"));
}

#[test]
fn ambiguous_did_you_mean_has_no_edit() {
    // `ab` is as close to `aa` as to `bb`: the prose names one, but no edit is applied.
    let src = "fn f(aa: Int, bb: Int) -> Int { ab }";
    let (_, d) = drics::frontend(src);
    assert_eq!(d[0].code, "E001");
    assert!(d[0].fix.is_some());
    assert!(d[0].edit.is_none());
    assert_eq!(drics::fix::fix_source(src, None).applied, vec![]);
    // A field shorthand would rename the field too.
    let src = "type R { name: Str }\nfn f(nam: Str) -> R { R { nme } }";
    assert!(fix_ids(src).iter().all(|f| f.is_none()));
}

#[test]
fn add_uses_fix_follows_the_call_chain() {
    let src = "fn log(msg: Str) uses Io { print(msg) }\nfn work() { log(\"x\") }\nfn read() -> Str uses Clock { now_ms().to_str() }\nfn both() -> Str uses Clock { log(read())\n \"\" }\nfn main() { work()\n print(both()) }\ntest \"t\" { work() }";
    assert_eq!(
        fix_clean(src),
        "fn log(msg: Str) uses Io { print(msg) }\nfn work() uses Io { log(\"x\") }\nfn read() -> Str uses Clock { now_ms().to_str() }\nfn both() -> Str uses Clock, Io { log(read())\n \"\" }\nfn main() uses Clock, Io { work()\n print(both()) }\ntest \"t\" uses Io { work() }"
    );
    // With a function type as the return type, a new `uses` would belong to it.
    assert_eq!(
        fix_ids("fn mk() -> Fn() -> Int { print(1)\n fn() { 1 } }"),
        vec![None]
    );
}

#[test]
fn to_float_fixes() {
    let src = "fn avg(xs: List<Int>) -> Float {\n  let n: Float = xs.len()\n  let total: Float = xs.sum()\n  total / n * 2\n}";
    assert_eq!(
        fix_clean(src),
        "fn avg(xs: List<Int>) -> Float {\n  let n: Float = xs.len().to_float()\n  let total: Float = xs.sum().to_float()\n  total / n * 2.0\n}"
    );
    // `total * n` with an Int `n`: which side to convert is a choice, so no edit.
    assert_eq!(
        fix_ids("fn f(total: Float, n: Int) -> Float { total * n }"),
        vec![None]
    );
}

#[test]
fn operator_fixes() {
    assert_eq!(
        fix_clean("fn f(a: Bool, b: Bool) -> Bool { a&&b || a }"),
        "fn f(a: Bool, b: Bool) -> Bool { a and b or a }"
    );
}

#[test]
fn rename_result_fix() {
    let src = "fn total(xs: List<Int>) -> Int { xs.sum() }\ntest \"t\" {\n  let result = total([1, 2])\n  expect result == 3\n  expect \"${result}\" == \"3\"\n}";
    assert_eq!(fix_ids(src), vec![Some("rename-result")]);
    assert_eq!(
        fix_clean(src),
        "fn total(xs: List<Int>) -> Int { xs.sum() }\ntest \"t\" {\n  let res = total([1, 2])\n  expect res == 3\n  expect \"${res}\" == \"3\"\n}"
    );
    // `res` is taken, so `out`; both taken, no edit.
    let src = "test \"t\" {\n  let res = 1\n  let result = res + 1\n  expect result == 2\n}";
    assert!(fix_clean(src).contains("let out = res + 1\n  expect out == 2"));
    let src = "test \"t\" {\n  let res = 1\n  let out = 2\n  let result = res + out\n  expect result == 3\n}";
    assert_eq!(fix_ids(src), vec![None]);
}

#[test]
fn assign_result_fix_for_e032() {
    let src = "fn f() -> List<Int> {\n  let rows = [3, 1]\n  rows.reverse()\n  rows\n}";
    assert_eq!(fix_ids(src), vec![Some("assign-result")]);
    assert_eq!(
        fix_clean(src),
        "fn f() -> List<Int> {\n  let mut rows = [3, 1]\n  rows = rows.reverse()\n  rows\n}"
    );
}

#[test]
fn e102_has_no_edit_because_the_type_is_not_known() {
    let (_, d) = drics::frontend("fn f() -> Int { let m = Map()\n m.len() }");
    assert_eq!(d[0].code, "E102");
    assert!(d[0].edit.is_none());
}

#[test]
fn fix_only_one_code_and_never_makes_a_file_worse() {
    let src =
        "fn f() -> Int {\n  let n = 1\n  n = 2\n  n + cout\n}\nfn g(count: Int) -> Int { count }";
    let out = drics::fix::fix_source(src, Some("E004"));
    assert_eq!(out.applied, vec![("E004", "let-mut")]);
    assert!(out.text.contains("cout"));
    let out = drics::fix::fix_source(src, None);
    assert_eq!(
        out.applied.len(),
        1,
        "`cout` is not close to anything in scope"
    );
    // A file with nothing to fix is left alone.
    let ok = "fn f() -> Int { 1 }";
    assert_eq!(drics::fix::fix_source(ok, None).text, ok);
}

#[test]
fn json_edits_have_lines_columns_and_a_replacement() {
    let src = "fn f() -> Int {\n  let n = 1\n  n = 2\n  n\n}";
    let file = SourceFile::new("t.drc", src);
    let (_, diags) = drics::frontend(src);
    let json = drics::diag::render_json(&diags, &file);
    assert!(
        json.contains(
            "\"fix\":\"declare it with `let mut n = ...`\",\"notes\":[],\"edit\":{\"fix_id\":\"let-mut\",\"edits\":[{\"line\":2,\"column\":6,\"end_line\":2,\"end_column\":6,\"replacement\":\" mut\"}]}"
        ),
        "{json}"
    );
    // A diagnostic with no edit says `null`.
    let (_, diags) = drics::frontend("fn f() -> Int { \"a\" }");
    assert!(drics::diag::render_json(&diags, &file).contains("\"edit\":null"));
}

#[test]
fn drics_fix_command_dry_run_check_and_write() {
    let dir = std::env::temp_dir().join(format!("drics-fix-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.drc");
    let broken = "fn f() -> Int {\n  let n = 1\n  n = 2\n  n\n}\n";
    std::fs::write(&path, broken).unwrap();
    let bin = env!("CARGO_BIN_EXE_drics");
    let run = |args: &[&str]| {
        std::process::Command::new(bin)
            .args(args)
            .arg(&path)
            .output()
            .unwrap()
    };
    let out = run(&["fix", "--dry-run"]);
    assert_eq!(out.status.code(), Some(0));
    let diff = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(diff.contains("-  let n = 1\n+  let mut n = 1\n"), "{diff}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "--dry-run writes nothing"
    );
    assert_eq!(run(&["fix", "--check"]).status.code(), Some(1));
    assert_eq!(run(&["fix", "--code", "E001"]).status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
    let out = run(&["fix"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("let mut n = 1")
    );
    assert_eq!(run(&["fix", "--check"]).status.code(), Some(0));
    assert_eq!(run(&["check"]).status.code(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_mistakes_example_is_fixed_as_far_as_is_certain() {
    let src = std::fs::read_to_string(format!(
        "{}/examples/mistakes.drc",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let out = drics::fix::fix_source(&src, None);
    let ids: Vec<&str> = out.applied.iter().map(|(_, id)| *id).collect();
    assert_eq!(ids, vec!["add-uses", "let-mut", "rename", "rename"]);
    // Left for a person: the missing `match` arm and the impure contract.
    let (_, d) = drics::frontend(&out.text);
    let codes: Vec<&str> = d.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec!["E009", "E006"]);
}

#[test]
fn a_denied_path_shows_where_it_really_leads_and_never_suggests_granting_dot_dot() {
    let (shown, real) = drics::sandbox::describe_path("data/../secret.txt");
    assert_eq!(real, "secret.txt");
    assert!(shown.contains("which leads to `secret.txt`"), "{shown}");
    let (shown, real) = drics::sandbox::describe_path("data/a.txt");
    assert_eq!(
        (shown.as_str(), real.as_str()),
        ("`data/a.txt`", "data/a.txt")
    );
    let src = "fn main() uses Io, File {\n print(read_file(\"data/../secret.txt\").is_ok())\n}";
    let prog = checked(src);
    let mut it = Interp::new(&prog, false);
    it.grants = Some(Grants::parse(["Io,File:./data"]).unwrap());
    let d = it.run_main().expect_err("denied");
    assert_eq!(d.code, "R015");
    let fix = d.fix.clone().unwrap_or_default();
    assert!(
        !fix.contains(".."),
        "the fix must not suggest a `..` path: {fix}"
    );
    assert!(fix.contains("File:secret.txt"), "{fix}");
}

#[cfg(unix)]
#[test]
fn a_link_followed_by_dot_dot_cannot_escape_a_file_grant() {
    // Erratum E39: `data/deep` links outside `data`, so `data/deep/../secret.txt`
    // really is `outside/secret.txt`, as the operating system resolves it.
    let dir = std::env::current_dir()
        .unwrap()
        .join("target")
        .join("e39-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::create_dir_all(dir.join("outside").join("sub")).unwrap();
    std::fs::write(dir.join("outside").join("secret.txt"), "s").unwrap();
    std::os::unix::fs::symlink(
        dir.join("outside").join("sub"),
        dir.join("data").join("deep"),
    )
    .unwrap();
    let grant = format!("File:{}", dir.join("data").display());
    let g = Grants::parse([grant.as_str()]).unwrap();
    let escape = dir.join("data").join("deep").join("..").join("secret.txt");
    assert!(
        std::fs::read_to_string(&escape).is_ok(),
        "the OS reaches outside/secret.txt"
    );
    assert!(
        !g.allows_path(escape.to_str().unwrap()),
        "the grant must refuse it"
    );
    assert!(g.allows_path(dir.join("data").join("x.txt").to_str().unwrap()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_diagnostics_have_an_edit_key_and_fix_and_effects_refuse_json() {
    let bin = env!("CARGO_BIN_EXE_drics");
    let run = |args: &[&str]| std::process::Command::new(bin).args(args).output().unwrap();
    // Erratum E40: every JSON diagnostic has `edit`, including E444's.
    let out = run(&["run", "examples/hello.drc", "--allow", "Fiel", "--json"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("\"code\":\"E444\""), "{err}");
    assert!(err.contains("\"edit\":null"), "{err}");
    // Erratum E41: `--json` is refused where it would be ignored.
    for args in [
        &["effects", "--json"][..],
        &["fix", "examples/mistakes.drc", "--dry-run", "--json"][..],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("does not take --json"));
    }
}

#[test]
fn fix_turns_bang_into_not() {
    // Run 8, 035: `expect !is_balanced(...)` in the model's own test.
    let src = "fn bal(s: Str) -> Bool {\n    !s.is_empty()\n}\n\ntest \"t\" {\n    expect !bal(\"\")\n    expect bal(\"a\") == !false\n    expect !(bal(\"\") and true)\n}\n";
    assert_eq!(fix_ids(src), vec![Some("not-operator")]);
    assert_eq!(
        fix_clean(src),
        "fn bal(s: Str) -> Bool {\n    not s.is_empty()\n}\n\ntest \"t\" {\n    expect not bal(\"\")\n    expect bal(\"a\") == not false\n    expect not (bal(\"\") and true)\n}\n"
    );
}

#[test]
fn fix_rewrites_option_patterns_on_a_result() {
    let src = "fn f(s: Str) -> Int {\n    match s.parse_int() {\n        Some(n) => n,\n        None => 0,\n    }\n}\n\nfn g(xs: List<Int>) -> Int {\n    match xs.first() {\n        Ok(n) => n,\n        Err(_) => 0,\n    }\n}\n";
    assert_eq!(
        fix_clean(src),
        "fn f(s: Str) -> Int {\n    match s.parse_int() {\n        Ok(n) => n,\n        Err(_) => 0,\n    }\n}\n\nfn g(xs: List<Int>) -> Int {\n    match xs.first() {\n        Some(n) => n,\n        None => 0,\n    }\n}\n"
    );
    // `a < not b` gets its parentheses.
    assert_eq!(
        fix_clean("fn g(a: Bool, b: Bool) -> Bool { a < not b }\n"),
        "fn g(a: Bool, b: Bool) -> Bool { a < (not b) }\n"
    );
}

#[test]
fn drics_test_compact_prints_only_failures_and_the_totals() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("compact_tests");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.drc");
    std::fs::write(
        &file,
        "test \"one\" { expect 1 == 1 }\ntest \"two\" { expect 1 == 2 }\ntest \"three\" { expect true }\n",
    )
    .unwrap();
    let run = |extra: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
            .arg("test")
            .arg(&file)
            .args(extra)
            .output()
            .unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    // --verbose (and --json): a line for every test, then the totals.
    let all = "test one ... ok\ntest two ... FAILED\ntest three ... ok\n\n2 passed, 1 failed\n";
    for extra in [&["--verbose"][..], &["--json"], &["--json", "--compact"]] {
        let (code, out, _) = run(extra);
        assert_eq!((code, out.as_str()), (Some(1), all), "{extra:?}");
    }
    // The default (since 0.9.1) and --compact: the failure in full (its line, and its
    // error on stderr), then the totals.
    for extra in [&[][..], &["--compact"]] {
        let (code, out, err) = run(extra);
        assert_eq!(code, Some(1));
        assert_eq!(
            out, "test two ... FAILED\n\n2 passed, 1 failed\n",
            "{extra:?}"
        );
        assert!(err.contains("R008"), "{err}");
    }
    std::fs::write(&file, "test \"one\" { expect 1 == 1 }\n").unwrap();
    assert_eq!(
        run(&["--compact"]),
        (Some(0), "1 passed, 0 failed\n".into(), String::new())
    );
    let (code, _, err) = run(&["--compact", "--verbose"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("--verbose and --compact cannot go together"));
}

#[test]
fn drics_test_prints_only_failures_and_totals_by_default() {
    // From 0.9.1 the default is compact (agents piped long output to `tail`, Run 9);
    // --verbose lists every test, as the default did before.
    let dir = std::env::current_dir()
        .unwrap()
        .join("target")
        .join("compact-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("t.drc");
    std::fs::write(
        &f,
        "test \"a\" { expect 1 == 1 }\ntest \"b\" { expect 2 == 2 }\n",
    )
    .unwrap();
    let bin = env!("CARGO_BIN_EXE_drics");
    let run = |extra: &[&str]| {
        let mut args = vec!["test", f.to_str().unwrap()];
        args.extend_from_slice(extra);
        let o = std::process::Command::new(bin)
            .args(&args)
            .output()
            .unwrap();
        String::from_utf8(o.stdout).unwrap()
    };
    let quiet = run(&[]);
    assert!(!quiet.contains("test a ... ok"), "{quiet}");
    assert!(quiet.contains("2 passed, 0 failed"), "{quiet}");
    let loud = run(&["--verbose"]);
    assert!(
        loud.contains("test a ... ok") && loud.contains("test b ... ok"),
        "{loud}"
    );
    assert!(loud.contains("2 passed, 0 failed"), "{loud}");
    let _ = std::fs::remove_dir_all(&dir);
}

// Erratum E51 (0.9.4): the usage text takes its version from Cargo.toml, as
// `drics version` does, so the two cannot drift apart.
#[test]
fn the_usage_text_names_the_version_of_drics_version() {
    let bin = env!("CARGO_BIN_EXE_drics");
    let out = std::process::Command::new(bin)
        .arg("--no-such-option")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    let first = format!(
        "\n\nDrics {} (prototype)\n\nusage:\n",
        env!("CARGO_PKG_VERSION")
    );
    assert!(err.contains(&first), "{err}");
    let out = std::process::Command::new(bin)
        .arg("version")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("drics {}\n", env!("CARGO_PKG_VERSION"))
    );
}

// 0.9.5: `drics --help` and `-h` print the usage text to stdout and succeed (they used to be
// "unknown option"), and the text lists `drics build`.
#[test]
fn help_prints_the_usage_text() {
    let bin = env!("CARGO_BIN_EXE_drics");
    for flag in [&["--help"][..], &["-h"], &["run", "--help"]] {
        let out = std::process::Command::new(bin).args(flag).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{flag:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.starts_with(&format!(
                "Drics {} (prototype)\n\nusage:\n",
                env!("CARGO_PKG_VERSION")
            )),
            "{flag:?}: {text}"
        );
        assert!(text.contains("drics build <file.drc>"), "{text}");
        assert!(text.contains("drics --help"), "{text}");
        assert!(out.stderr.is_empty(), "{flag:?}");
    }
}

#[test]
fn e004_on_a_copy_of_a_parameter_or_local_offers_the_let_mut_edit() {
    // A `let` whose value is another variable (a parameter or a local) is a plain
    // value too: E004 on it carries the `let-mut` edit, so `drics fix` repairs it.
    let src = "fn f(n: Int) -> Int {\n  let x = n\n  x = x + 1\n  x\n}\nfn h() -> Int {\n  let n = 5\n  let y = n\n  y = y + 1\n  y\n}";
    assert_eq!(fix_ids(src), vec![Some("let-mut"), Some("let-mut")]);
    // A copy of a function value still gets no edit: `let mut` would forget its effects.
    let src = "fn f(g: Fn() -> Int) -> Int {\n  let k = g\n  k = g\n  k()\n}";
    assert_eq!(fix_ids(src), vec![None]);
}

#[test]
fn passing_a_big_list_to_a_function_is_not_o_n_per_call() {
    // programs/DOGFOOD.md, finding 1: the run-time argument check (R006) looked at every
    // item of a list on every call, so 20,000 calls with a 100,000-item list took minutes.
    let dir = std::env::current_dir()
        .unwrap()
        .join("target")
        .join("big-list-calls");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("c.drc");
    std::fs::write(
        &f,
        "fn at(cs: List<Str>, i: Int) -> Str { cs[i] }\n\
         fn main() uses Io {\n    let cs = \"a\".repeat(100000).chars()\n    let mut k = 0\n    \
         for i in range(0, 20000) { if at(cs, i) == \"a\" { k += 1 } }\n    print(k)\n}\n",
    )
    .unwrap();
    let start = std::time::Instant::now();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    let took = start.elapsed();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "20000\n");
    assert!(took.as_secs() < 10, "took {took:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_function_with_effects_hidden_after_the_first_item_of_a_list_is_still_caught() {
    // The shallow container check (finding 1 of programs/DOGFOOD.md) must not apply to
    // containers of function values. Until 0.9.8 the static checker let an effect through
    // a function type used as an argument (proofs/FINDINGS.md, F-07) and only R006 stopped
    // it; since decision 3A the checker rejects the program (E033). The run-time check
    // stays as a second line of defense: tests/engines.rs runs this program unchecked.
    let dir = std::env::current_dir()
        .unwrap()
        .join("target")
        .join("leak-in-list");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("l.drc");
    std::fs::write(
        &f,
        "fn pure_all(hs: List<Fn(Int) -> Int>) -> Int { hs.fold(0, fn(a, h) { a + h(1) }) }\n\
         fn ok1(n: Int) -> Int { n }\n\
         fn noisy(n: Int) -> Int uses Io { print(\"side effect\") n }\n\
         fn pick() -> Fn(List<Fn(Int) -> Int uses Io>) -> Int { pure_all }\n\
         fn sneaky() -> Int { let f = pick() f([ok1, noisy]) }\n\
         fn main() uses Io { print(sneaky()) }\n",
    )
    .unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(["run", f.to_str().unwrap()])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stdout.contains("side effect"), "{stdout}");
    assert!(stderr.contains("error[E033]"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- fixes from programs/DOGFOOD.md (0.9.9) ----------

/// A fresh directory under the test target directory, for one test.
fn fresh_dir(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tooling-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `drics args` in `dir`: (exit code, stdout, stderr).
fn drics_in(dir: &std::path::Path, args: &[&str]) -> (i32, String, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn native_build_of_a_recursive_enum_held_in_a_tuple_compiles() {
    // programs/DOGFOOD.md, F4: the tuple `(Str, J)` was defined before the enum `J` it holds
    // by value, so the C did not compile (E652, "field 'f1' has incomplete type").
    if let Err(d) = drics::native::find_compiler() {
        eprintln!(
            "note: no C compiler, so `drics build` was not tested ({})",
            d.msg
        );
        return;
    }
    let dir = fresh_dir("recenum");
    std::fs::write(
        dir.join("j.drc"),
        "enum J { Leaf(Int), Node(List<(Str, J)>) }\n\n\
         fn size(j: J) -> Int {\n    match j {\n        Leaf(_) => 1,\n        \
         Node(kv) => kv.fold(1, fn(a: Int, p: (Str, J)) -> Int { a + size(p.1) }),\n        \
    }\n}\n\n\
         fn main() uses Io {\n    let j = Node([(\"a\", Leaf(1)), (\"b\", Node([(\"c\", Leaf(2))]))])\n    \
         print(size(j))\n    print(j)\n}\n",
    )
    .unwrap();
    let run = drics_in(&dir, &["run", "j.drc"]);
    assert_eq!(run.0, 0, "{}", run.2);
    let (code, _, err) = drics_in(&dir, &["build", "j.drc", "-o", "j.bin"]);
    assert_eq!(code, 0, "{err}");
    let out = std::process::Command::new(dir.join("j.bin"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), run.1);
}

#[test]
fn a_closed_pipe_ends_output_quietly() {
    // `drics fmt --diff | head` panicked: "failed printing to stdout: Broken pipe".
    let dir = fresh_dir("broken-pipe");
    let mut unformatted = String::new();
    for i in 0..3000 {
        unformatted.push_str(&format!("fn f{i}(x:Int)->Int{{x}}\n"));
    }
    std::fs::write(dir.join("big.drc"), unformatted).unwrap();
    std::fs::write(
        dir.join("loop.drc"),
        "fn main() uses Io {\n    for i in range(0, 100000) { print(i) }\n}\n",
    )
    .unwrap();
    for args in [vec!["fmt", "--diff", "big.drc"], vec!["run", "loop.drc"]] {
        for engine in ["tree", "vm"] {
            let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
                .current_dir(&dir)
                .args(&args)
                .env("DRICS_ENGINE", engine)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            // The reader goes away before reading anything.
            drop(child.stdout.take());
            let out = child.wait_with_output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(!err.contains("panicked"), "{args:?}: {err}");
            assert!(!err.contains("Broken pipe"), "{args:?}: {err}");
            assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
        }
    }
}

#[test]
fn e651_names_every_construct_outside_the_native_subset() {
    // programs/DOGFOOD.md, 1.5: E651 named only the first, so a real program took one build
    // for each construct.
    let dir = fresh_dir("e651-all");
    let mut body = String::new();
    for i in 0..13 {
        body.push_str(&format!("    print(env_var(\"V{i}\"))\n"));
    }
    std::fs::write(
        dir.join("p.drc"),
        format!(
            "fn load(p: Str) -> Result<Str, Str> uses File {{\n    read_file(p)\n}}\n\n\
             fn main() uses Io, Env, File {{\n{body}    print(load(\"x\"))\n}}\n"
        ),
    )
    .unwrap();
    let (code, _, err) = drics_in(&dir, &["build", "p.drc", "--emit-c", "-o", "p.c"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(err.matches("error[E651]").count(), 1, "{err}");
    assert!(
        err.starts_with("error[E651]: `drics build` does not support the built-in function `read_file` yet\n --> p.drc:2:5"),
        "{err}"
    );
    assert!(
        err.contains("= note: it also does not support 13 more construct(s) of this program:\n"),
        "{err}"
    );
    for line in 6..16 {
        assert!(
            err.contains(&format!(
                "= note: the built-in function `env_var`, at p.drc:{line}:11\n"
            )),
            "{line}: {err}"
        );
    }
    assert!(!err.contains("p.drc:16:11"), "{err}");
    assert!(err.contains("= note: and 3 more\n"), "{err}");
}

// ---------- 0.9.10: the sandbox and the new prelude functions (RFC 0011, 9.1) ----------

const ENV_PROGRAM: &str = r#"fn main() uses Io, Env {
    print(args())
    let vars = env_vars()
    print(vars.keys())
    print(cwd().len() > 0)
}
"#;

#[test]
fn args_env_vars_and_cwd_follow_the_env_grant() {
    // Statically: they are `Env`, so a run that grants only `Io` refuses to start.
    assert_eq!(sandbox_codes(ENV_PROGRAM, "Io", Roots::Main), vec!["E440"]);
    assert!(sandbox_codes(ENV_PROGRAM, "Io,Env", Roots::Main).is_empty());
    assert!(sandbox_codes(ENV_PROGRAM, "Io,Env:DRICS_T_A", Roots::Main).is_empty());
    // `read_line`, `read_stdin` and `exit` are `Io`.
    let io =
        "fn main() uses Io {\n    print(read_line())\n    print(read_stdin())\n    exit(0)\n}\n";
    assert!(sandbox_codes(io, "Io", Roots::Main).is_empty());
    assert_eq!(sandbox_codes(io, "File", Roots::Main), vec!["E440"]);
    let dir = std::env::temp_dir().join(format!("drics-env-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.drc");
    std::fs::write(&path, ENV_PROGRAM).unwrap();
    let run = |allow: &str| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
            .args(["run", path.to_str().unwrap(), "--allow", allow, "--", "w"])
            .env("DRICS_T_A", "1")
            .env("DRICS_T_B", "2")
            .output()
            .unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    // All of `Env`: every variable, and the directory.
    let (code, out, _) = run("Io,Env");
    assert_eq!(code, Some(0));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "[\"w\"]");
    assert!(lines[1].contains("\"DRICS_T_A\"") && lines[1].contains("\"DRICS_T_B\""));
    assert_eq!(lines[2], "true");
    // `Env:KEY`: any Env grant allows `args()`, `env_vars()` has only the granted keys, and
    // the current directory is not a key, so `cwd()` stops the run.
    let (code, out, err) = run("Io,Env:DRICS_T_A");
    assert_eq!(code, Some(1));
    assert_eq!(out, "[\"w\"]\n[\"DRICS_T_A\"]\n");
    assert!(
        err.contains(
            "error[R015]: `cwd` was denied: this run grants only the keys `DRICS_T_A` of `Env`, and the current directory is not one"
        ),
        "{err}"
    );
    assert!(
        err.contains("fix: grant all of it with `--allow Env`"),
        "{err}"
    );
    // Without the grant nothing runs.
    let (code, out, err) = run("Io");
    assert_eq!(code, Some(1));
    assert_eq!(out, "");
    assert!(err.contains("error[E440]"), "{err}");
}

#[test]
fn exit_sets_the_status_of_drics_run() {
    let dir = std::env::temp_dir().join(format!("drics-exit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.drc");
    let status = |src: &str| {
        std::fs::write(&path, src).unwrap();
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
            .args(["run", path.to_str().unwrap()])
            .output()
            .unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let (code, out, _) =
        status("fn main() uses Io {\n    print(\"a\")\n    exit(7)\n    print(\"b\")\n}\n");
    assert_eq!((code, out.as_str()), (Some(7), "a\n"));
    let (code, _, _) = status("fn main() uses Io {\n    exit(0)\n}\n");
    assert_eq!(code, Some(0));
    let (code, _, err) = status("fn main() uses Io {\n    let n = 300\n    exit(n)\n}\n");
    assert_eq!(code, Some(1));
    assert!(
        err.contains("error[R006]: `exit` needs a status from 0 to 255, not 300"),
        "{err}"
    );
    assert!(
        err.contains("fix: use 0 for success and 1 for a failure"),
        "{err}"
    );
}

#[test]
fn capabilities_list_the_new_prelude_functions() {
    let src = "fn main() uses Io, Env {\n    print(args())\n    exit(1)\n}\n";
    let prog = checked(src);
    let file = SourceFile::new("t.drc", src);
    let main = drics::sandbox::capabilities(&prog).main.expect("has main");
    let shown: Vec<String> = main
        .iter()
        .map(|n| {
            format!(
                "{}: {}",
                n.effect,
                drics::sandbox::show_path(&n.path, |at| file.line_col(at).0)
            )
        })
        .collect();
    assert_eq!(
        shown,
        vec!["Env: main → args (line 2)", "Io: main → print (line 2)"]
    );
}

// ---------- deep nesting and nested `if` (0.9.15, the ICE clock of 0.9.14) ----------

/// A program whose `main` prints `x`, the expression `e`.
fn printing(e: &str) -> String {
    format!("fn main() uses Io {{\n    let x = {e}\n    print(x)\n}}\n")
}

/// 3,000 nested parentheses, brackets and `if`s, a 5,000-term `1 + 1 + ...`, and more:
/// 0.9.14's `check`, `fmt` and `run` overflowed the stack and aborted (SIGABRT). Now the
/// parser stops each with P012, and every command exits normally with status 1.
#[test]
fn deep_nesting_is_p012_and_never_aborts() {
    let dir = fresh_dir("deep-nesting");
    let n = 3000;
    let plus = vec!["1"; 5000].join(" + ");
    let and = vec!["true"; 5000].join(" and ");
    let cases = [
        ("parens", format!("{}1{}", "(".repeat(n), ")".repeat(n))),
        ("lists", format!("{}1{}", "[".repeat(n), "]".repeat(n))),
        ("plus", plus),
        ("and", and),
        ("neg", format!("{}1", "-".repeat(n))),
        ("not", format!("{}true", "not ".repeat(n))),
        ("calls", format!("1{}", ".abs()".repeat(n))),
        (
            "ifs",
            format!("{}1{}", "if true { ".repeat(n), " } else { 2 }".repeat(n)),
        ),
        (
            "interp",
            format!("\"{}1{}\"", "${\"".repeat(n), "\"}".repeat(n)),
        ),
    ];
    for (name, e) in &cases {
        let file = format!("{name}.drc");
        std::fs::write(dir.join(&file), printing(e)).unwrap();
        for cmd in ["check", "fmt", "run", "test"] {
            let (code, _, err) = drics_in(&dir, &[cmd, &file]);
            assert_eq!(code, 1, "{name}: drics {cmd}: {err}");
            assert!(
                err.contains("error[P012]: the code nests more than 1000 levels deep here"),
                "{name}: drics {cmd}: {err}"
            );
            assert!(err.contains("fix: give the inner parts names"), "{err}");
        }
    }
    // A nested type and a nested pattern too.
    let ty = format!("{}Int{}", "List<".repeat(n), ">".repeat(n));
    let src = format!("fn f(x: {ty}) -> Int {{\n    1\n}}\n");
    std::fs::write(dir.join("type.drc"), src).unwrap();
    let (code, _, err) = drics_in(&dir, &["check", "type.drc"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("error[P012]"), "{err}");
    let pat = format!("{}x{}", "Some(".repeat(n), ")".repeat(n));
    let src = format!(
        "fn f(o: Option<Int>) -> Int {{\n    match o {{\n        {pat} => 1,\n        _ => 0,\n    }}\n}}\n"
    );
    std::fs::write(dir.join("pat.drc"), src).unwrap();
    let (code, _, err) = drics_in(&dir, &["check", "pat.drc"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("error[P012]"), "{err}");
}

/// Just under the limit, every command works, in a debug build too: `drics` runs on a
/// stack with room for the deepest tree the parser makes.
#[test]
fn nesting_just_under_the_limit_checks_formats_and_runs() {
    let dir = fresh_dir("deep-ok");
    let cases = [
        (
            "parens",
            format!("{}1{}", "(".repeat(990), ")".repeat(990)),
            "1",
        ),
        ("plus", vec!["1"; 995].join(" + "), "995"),
        ("calls", format!("1{}", ".abs()".repeat(990)), "1"),
        (
            "ifs",
            format!(
                "{}1{}",
                "if true { ".repeat(330),
                " } else { 2 }".repeat(330)
            ),
            "1",
        ),
    ];
    for (name, e, want) in &cases {
        let file = format!("{name}.drc");
        std::fs::write(dir.join(&file), printing(e)).unwrap();
        for cmd in ["check", "test", "fmt"] {
            let (code, _, err) = drics_in(&dir, &[cmd, &file]);
            assert_eq!(code, 0, "{name}: drics {cmd}: {err}");
        }
        let (code, out, err) = drics_in(&dir, &["run", &file]);
        assert_eq!((code, out.trim()), (0, *want), "{name}: {err}");
    }
}

/// Nested `if ... else` and nested loops: 0.9.14's `check` took time exponential in the
/// depth (22 levels of `if` 2.7 s, 28 over 30 s; 30 nested `while` loops never finished),
/// because the walks of src/lost.rs visited the blocks of each `if` twice and iterated
/// each inner loop again at every round of the outer one. Now 300 levels take
/// milliseconds; the bound is loose, for a debug build on a busy machine.
#[test]
fn nested_ifs_and_loops_check_in_linear_time() {
    let dir = fresh_dir("nested-time");
    let n = 300;
    let ifs = printing(&format!(
        "{}1{}",
        "if true { ".repeat(n),
        " } else { 2 }".repeat(n)
    ));
    let stmts = format!(
        "fn main() uses Io {{\n{}print(1)\n{}}}\n",
        "if true {\n".repeat(n),
        "} else {\nprint(2)\n}\n".repeat(n)
    );
    let whiles = format!(
        "fn main() uses Io {{\nlet mut i = 0\n{}{}print(i)\n}}\n",
        "while i < 1 {\ni += 1\n".repeat(n),
        "}\n".repeat(n)
    );
    let fors = format!(
        "fn main() uses Io {{\nlet mut t = 0\n{}t += 1\n{}print(t)\n}}\n",
        "for i in range(0, 1) {\nif t > 5 {\nbreak\n}\n".repeat(n),
        "}\n".repeat(n)
    );
    for (name, src) in [
        ("ifs", ifs),
        ("stmts", stmts),
        ("whiles", whiles),
        ("fors", fors),
    ] {
        let file = format!("{name}.drc");
        std::fs::write(dir.join(&file), src).unwrap();
        let t = std::time::Instant::now();
        let (code, _, err) = drics_in(&dir, &["check", &file]);
        let secs = t.elapsed().as_secs_f64();
        assert_eq!(code, 0, "{name}: {err}");
        assert!(secs < 10.0, "{name}: {secs:.1} s");
    }
}

// ---------- `drics build -g` (0.9.23): DWARF line tables that name `.drc` lines ----------

const DEBUG_SRC: &str = "fn half(n: Int) -> Int {\n    let h = n / 2\n    h\n}\n\nfn main() uses Io {\n    let xs = [1, 2, 3]\n    print(half(10))\n    print(xs[5])\n}\n";

/// The decoded DWARF line table of a binary, from objdump or else readelf; None when
/// neither is installed.
fn decoded_lines(exe: &std::path::Path) -> Option<String> {
    for (tool, flag) in [
        ("objdump", "--dwarf=decodedline"),
        ("readelf", "--debug-dump=decodedline"),
    ] {
        if let Ok(o) = std::process::Command::new(tool).arg(flag).arg(exe).output()
            && o.status.success()
        {
            return Some(String::from_utf8_lossy(&o.stdout).into_owned());
        }
    }
    None
}

/// The `.drc` lines that a line table names for `file`.
fn drc_lines(table: &str, file: &str) -> std::collections::BTreeSet<usize> {
    table
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            (w.next()? == file).then_some(())?;
            w.next()?.parse().ok()
        })
        .collect()
}

#[test]
fn native_build_with_g_maps_machine_code_to_drc_lines_reproducibly() {
    if let Err(d) = drics::native::find_compiler() {
        eprintln!(
            "note: no C compiler, so `drics build -g` was not tested ({})",
            d.msg
        );
        return;
    }
    let dir = fresh_dir("build-g");
    std::fs::write(dir.join("half.drc"), DEBUG_SRC).unwrap();
    // The C: a `#line` before each function and each instruction's C.
    let (code, _, err) = drics_in(
        &dir,
        &["build", "-g", "half.drc", "--emit-c", "-o", "half.c"],
    );
    assert_eq!(code, 0, "{err}");
    let c = std::fs::read_to_string(dir.join("half.c")).unwrap();
    for n in [1, 2, 3, 6, 7, 8, 9] {
        assert!(
            c.contains(&format!("#line {n} \"half.drc\"\n")),
            "no #line {n}"
        );
    }
    let (code, _, err) = drics_in(&dir, &["build", "half.drc", "--emit-c", "-o", "plain.c"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        !std::fs::read_to_string(dir.join("plain.c"))
            .unwrap()
            .contains("#line")
    );
    // The binary: `-g` and the same output twice.
    for out in ["a.bin", "b.bin", "plain.bin"] {
        let mut args = vec!["build", "-O0", "half.drc", "-o", out];
        if out != "plain.bin" {
            args.insert(1, "-g");
        }
        let (code, _, err) = drics_in(&dir, &args);
        assert_eq!(code, 0, "{err}");
        if out != "plain.bin" {
            assert!(err.contains("-O0, -g, with"), "{err}");
        }
    }
    let a = std::fs::read(dir.join("a.bin")).unwrap();
    assert_eq!(
        a,
        std::fs::read(dir.join("b.bin")).unwrap(),
        "-g is not reproducible"
    );
    let here = dir.canonicalize().unwrap();
    let text = String::from_utf8_lossy(&a);
    assert!(
        !text.contains(here.to_str().unwrap()),
        "the build directory is in the binary"
    );
    // A run-time error of the debug binary names its `.drc` line, as without `-g`.
    let run = std::process::Command::new(dir.join("a.bin"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "5\n");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        stderr.contains("error[R005]") && stderr.contains("--> half.drc:9:"),
        "{stderr}"
    );
    let Some(table) = decoded_lines(&dir.join("a.bin")) else {
        eprintln!("note: neither objdump nor readelf is installed; the line table was not read");
        return;
    };
    let lines = drc_lines(&table, "half.drc");
    for n in [1, 2, 3, 6, 7, 8, 9] {
        assert!(
            lines.contains(&n),
            "line {n} of half.drc is not in {lines:?}"
        );
    }
    assert!(lines.iter().all(|n| *n <= 10), "{lines:?}");
    let plain = decoded_lines(&dir.join("plain.bin")).unwrap_or_default();
    assert!(drc_lines(&plain, "half.drc").is_empty());
}

#[test]
fn gdb_stops_at_a_drc_line_of_a_g_build() {
    let gdb = std::process::Command::new("gdb").arg("--version").output();
    if !gdb.is_ok_and(|o| o.status.success()) || drics::native::find_compiler().is_err() {
        eprintln!("note: gdb or a C compiler is not installed; gdb was not tested");
        return;
    }
    let dir = fresh_dir("build-g-gdb");
    std::fs::write(dir.join("half.drc"), DEBUG_SRC).unwrap();
    let (code, _, err) = drics_in(&dir, &["build", "-g", "-O0", "half.drc", "-o", "half.bin"]);
    assert_eq!(code, 0, "{err}");
    let out = std::process::Command::new("gdb")
        .current_dir(&dir)
        .args(["-nx", "-batch", "-ex", "set debuginfod enabled off"])
        .args([
            "-ex",
            "break half.drc:2",
            "-ex",
            "run",
            "-ex",
            "bt",
            "./half.bin",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("half.drc:2"), "{text}");
    assert!(
        text.contains("half.drc:8"),
        "the caller's line is not in the backtrace: {text}"
    );
}

// ---------- `drics run --profile` (0.9.23) ----------

const PROFILED: &str = "fn fib(n: Int) -> Int {\n    if n < 2 {\n        return n\n    }\n    fib(n - 1) + fib(n - 2)\n}\n\nfn twice(x: Int) -> Int {\n    x * 2\n}\n\nfn main() uses Io {\n    print(fib(10))\n    print([1, 2, 3].map(fn(x: Int) -> Int { twice(x) }))\n}\n";

/// The rows of a profile summary: function, calls, self ms, self %, total ms.
fn profile_rows(stderr: &str) -> Vec<(String, u64, f64, f64, f64)> {
    let mut lines = stderr.lines().skip_while(|l| !l.starts_with("profile: "));
    let head = lines.next().expect("a profile summary");
    assert!(
        head.contains("function(s) called") && head.ends_with(')'),
        "{head}"
    );
    let cols: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
    assert_eq!(
        cols,
        [
            "calls", "self", "ms", "self", "%", "total", "ms", "function"
        ]
    );
    lines
        .take_while(|l| l.starts_with(' '))
        .map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            assert_eq!(w.len(), 5, "{l}");
            (
                w[4].to_string(),
                w[0].parse().unwrap(),
                w[1].parse().unwrap(),
                w[2].parse().unwrap(),
                w[3].parse().unwrap(),
            )
        })
        .collect()
}

#[test]
fn run_profile_counts_calls_exactly_and_writes_folded_stacks_on_both_engines() {
    let dir = fresh_dir("profile");
    std::fs::write(dir.join("fib.drc"), PROFILED).unwrap();
    let mut seen = vec![];
    for engine in ["vm", "tree"] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(&dir)
            .args(["run", "fib.drc", "--profile-out", "fib.folded"])
            .env("DRICS_ENGINE", engine)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{stderr}");
        // The program's output is untouched.
        assert_eq!(String::from_utf8_lossy(&out.stdout), "55\n[2, 4, 6]\n");
        let mut rows = profile_rows(&stderr);
        // Sorted by self time, the most first.
        assert!(rows.windows(2).all(|w| w[0].2 >= w[1].2), "{rows:?}");
        for (name, _, self_ms, pct, total_ms) in &rows {
            assert!(*total_ms >= *self_ms, "{name}");
            assert!((0.0..=100.0).contains(pct), "{name}");
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        let calls: Vec<(&str, u64)> = rows.iter().map(|r| (r.0.as_str(), r.1)).collect();
        // fib(10) makes 177 calls; `twice` is called by the literal, 3 times.
        assert_eq!(calls, [("fib", 177), ("main", 1), ("twice", 3)], "{engine}");
        assert!(stderr.contains("wrote the folded stacks to fib.folded"));
        let folded = std::fs::read_to_string(dir.join("fib.folded")).unwrap();
        let mut paths = vec![];
        for l in folded.lines() {
            let (path, n) = l.rsplit_once(' ').unwrap();
            n.parse::<u64>().unwrap();
            paths.push(path.to_string());
        }
        // fib(10) is 10 calls deep at most: main, then fib 10 times.
        let mut want = vec!["main".to_string(), "main;twice".to_string()];
        for d in 1..=10 {
            want.push(format!("main{}", ";fib".repeat(d)));
        }
        want.sort();
        assert_eq!(paths, want, "{engine}");
        seen.push(
            calls
                .iter()
                .map(|(n, c)| format!("{n}{c}"))
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn run_profile_reports_a_failed_or_exited_run_and_only_run_takes_it() {
    let dir = fresh_dir("profile-fail");
    std::fs::write(
        dir.join("f.drc"),
        "fn f(n: Int) -> Int {\n    10 / n\n}\n\nfn main() uses Io {\n    print(f(2))\n    print(f(0))\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("e.drc"),
        "fn g() uses Io {\n    exit(3)\n}\n\nfn main() uses Io {\n    g()\n}\n",
    )
    .unwrap();
    let (code, out, err) = drics_in(&dir, &["run", "f.drc", "--profile"]);
    assert_eq!((code, out.as_str()), (1, "5\n"), "{err}");
    assert!(err.contains("error[R004]"), "{err}");
    let rows = profile_rows(&err);
    let calls: Vec<(&str, u64)> = rows.iter().map(|r| (r.0.as_str(), r.1)).collect();
    assert!(
        calls.contains(&("f", 2)) && calls.contains(&("main", 1)),
        "{calls:?}"
    );
    let (code, _, err) = drics_in(&dir, &["run", "e.drc", "--profile"]);
    assert_eq!(code, 3, "{err}");
    let rows = profile_rows(&err);
    assert_eq!(rows.len(), 2, "{err}");
    let (code, _, err) = drics_in(&dir, &["test", "f.drc", "--profile"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("`drics test` does not take --profile"),
        "{err}"
    );
    let (code, _, err) = drics_in(&dir, &["run", "f.drc", "--profile-out"]);
    assert_eq!(code, 2);
    assert!(err.contains("--profile-out needs a value"), "{err}");
}

/// The codes `"X123"` written in the Rust sources under `dir`.
fn codes_in_sources(dir: &std::path::Path, out: &mut std::collections::BTreeSet<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            codes_in_sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let text = std::fs::read_to_string(&p).unwrap();
            let b = text.as_bytes();
            for i in 0..b.len().saturating_sub(5) {
                if b[i] == b'"'
                    && b"ELPWR".contains(&b[i + 1])
                    && b[i + 2..i + 5].iter().all(u8::is_ascii_digit)
                    && b[i + 5] == b'"'
                {
                    out.insert(text[i + 1..i + 5].to_string());
                }
            }
        }
    }
}

/// The codes in the first cell of each row of the markdown tables of `text`; `A001–A009` is a
/// range.
fn codes_in_tables(text: &str) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let is_code = |w: &str| {
        w.len() == 4 && "ELPWR".contains(&w[..1]) && w[1..].bytes().all(|c| c.is_ascii_digit())
    };
    for line in text.lines().filter(|l| l.starts_with('|')) {
        let first = line.split('|').nth(1).unwrap_or("").replace('`', "");
        let words: Vec<&str> = first
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '–')
            .filter(|w| !w.is_empty())
            .collect();
        for w in words {
            if let Some((a, b)) = w.split_once('–')
                && is_code(a)
                && is_code(b)
                && a[..1] == b[..1]
            {
                let (x, y): (u32, u32) = (a[1..].parse().unwrap(), b[1..].parse().unwrap());
                for n in x..=y {
                    out.insert(format!("{}{n:03}", &a[..1]));
                }
            } else if is_code(w) {
                out.insert(w.to_string());
            }
        }
    }
    out
}

// [diag.unused-codes]: every code the toolchain uses is in the Reference's table and the
// README's, and the codes in those tables that no source uses are exactly the retired ones the
// paragraph names (L004, L006 and W007); the codes it calls designed but not reported are not
// used (0.9.24).
#[test]
fn diag_unused_codes_every_used_code_is_documented_and_the_unused_list_is_accurate() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut used = std::collections::BTreeSet::new();
    codes_in_sources(&root.join("src"), &mut used);
    assert!(
        used.len() > 100 && used.contains("E001") && used.contains("R711"),
        "{used:?}"
    );
    let reference = codes_in_tables(
        &std::fs::read_to_string(root.join("docs/reference/diagnostics.md")).unwrap(),
    );
    let readme = codes_in_tables(&std::fs::read_to_string(root.join("README.md")).unwrap());
    let missing: Vec<_> = used.difference(&reference).collect();
    assert!(
        missing.is_empty(),
        "used but not in docs/reference/diagnostics.md: {missing:?}"
    );
    let missing: Vec<_> = used.difference(&readme).collect();
    assert!(
        missing.is_empty(),
        "used but not in the README's table: {missing:?}"
    );
    let retired: std::collections::BTreeSet<String> = ["L004", "L006", "W007"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let unused: std::collections::BTreeSet<String> = reference.difference(&used).cloned().collect();
    assert_eq!(
        unused, retired,
        "documented in the Reference but used nowhere"
    );
    assert!(readme.difference(&used).all(|c| retired.contains(c)));
    for designed in ["E441", "E500", "E501", "E502", "E514", "R500", "W511"] {
        assert!(
            !used.contains(designed),
            "{designed} is listed as not reported, but is used"
        );
    }
}
