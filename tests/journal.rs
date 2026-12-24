//! The effect journal: `drics run --record`, `drics replay` and `drics test --fakes`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use drics::interp::Value;
use drics::journal::{Fakes, Replayer, Trace};
use drics::json::{json_to_value, parse, value_to_json};

/// A fresh directory under `target/`, for one test.
fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("journal-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `drics` in `dir`.
fn drics(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_drics"));
    c.current_dir(dir).args(args);
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

const APP: &str = r#"fn load(path: Str) -> Result<Str, Str> uses File {
    read_file(path)
}

fn main() -> Result<Unit, Str> uses Io, File, Env, Clock {
    let who = env_var("WHO").unwrap_or("nobody")
    print("hello ${who}")
    let data = load("data.txt")?
    print("lines: ${data.lines().len()}")
    let t = now_ms()
    write_file("out.txt", "done at ${t}")?
    Ok(())
}

test "counts the lines" uses File {
    let data = load("data.txt")?
    expect data.lines().len() == 3
}

test "reads the clock" uses Clock {
    expect now_ms() > 0
}
"#;

/// Records APP with a data file and `WHO`, then removes the files it read and wrote.
fn recorded(name: &str) -> PathBuf {
    let dir = workdir(name);
    std::fs::write(dir.join("app.drc"), APP).unwrap();
    std::fs::write(dir.join("data.txt"), "a\nb\nc\n").unwrap();
    let out = drics(
        &dir,
        &["run", "app.drc", "--record", "t.json"],
        &[("WHO", "ada")],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "hello ada\nlines: 3\n");
    assert!(text(&out.stderr).contains("recorded 6 effect call(s) to t.json"));
    std::fs::remove_file(dir.join("data.txt")).unwrap();
    std::fs::remove_file(dir.join("out.txt")).unwrap();
    dir
}

#[test]
fn trace_values_round_trip_through_json() {
    let vals = vec![
        Value::Unit,
        Value::Int(-7),
        Value::Int(i64::MIN),
        Value::Float(1.0),
        Value::Float(-0.25),
        Value::Str("a\"b\n\t\\ \u{1F600} é".into()),
        Value::Ok(Box::new(Value::Str("x".into()))),
        Value::Ok(Box::new(Value::Unit)),
        Value::Err(Box::new(Value::Str("e".into()))),
        Value::Some(Box::new(Value::Str("v".into()))),
        Value::None,
        Value::Tuple(vec![Value::Int(1), Value::Bool(true)]),
    ];
    for v in vals {
        let j = parse(&value_to_json(&v)).unwrap();
        assert_eq!(json_to_value(&j).unwrap(), v, "{}", value_to_json(&v));
    }
    assert_eq!(
        json_to_value(&parse("\"\\ud83d\\ude00\"").unwrap()).unwrap(),
        Value::Str("\u{1F600}".into())
    );
    assert!(parse("{\"a\": }").is_err());
    assert!(parse("[1, 2").is_err());
}

#[test]
fn a_trace_is_versioned_and_records_call_args_result_and_effect() {
    let dir = recorded("format");
    let t = std::fs::read_to_string(dir.join("t.json")).unwrap();
    assert!(t.starts_with("{\"drics_trace\":1,"), "{t}");
    assert!(t.contains(
        "{\"call\":\"env_var\",\"effect\":\"Env\",\"args\":[\"WHO\"],\"result\":{\"Some\":\"ada\"}}"
    ));
    assert!(t.contains(
        "{\"call\":\"read_file\",\"effect\":\"File\",\"args\":[\"data.txt\"],\"result\":{\"Ok\":\"a\\nb\\nc\\n\"}}"
    ));
    assert!(t.contains(
        "{\"call\":\"print\",\"effect\":\"Io\",\"args\":[\"hello ada\"],\"result\":null}"
    ));
    assert!(t.contains("\"call\":\"now_ms\",\"effect\":\"Clock\",\"args\":[],\"result\":"));
    let trace = Trace::parse(&t).unwrap();
    let calls: Vec<&str> = trace.events.iter().map(|e| e.call.as_str()).collect();
    assert_eq!(
        calls,
        [
            "env_var",
            "print",
            "read_file",
            "print",
            "now_ms",
            "write_file"
        ]
    );
    assert_eq!(trace.program, "app.drc");
    // Reading it back and writing it again gives the same text.
    assert_eq!(trace.to_json(), t);
}

#[test]
fn replay_reproduces_the_run_without_touching_the_world() {
    let dir = recorded("replay");
    // The data file is gone and WHO is different: replay must not notice.
    let out = drics(&dir, &["replay", "app.drc", "t.json"], &[("WHO", "eve")]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "hello ada\nlines: 3\n");
    assert!(!dir.join("out.txt").exists(), "replay must not write files");
    let out = drics(&dir, &["replay", "app.drc", "t.json", "--check"], &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty(), "--check prints only the verdict");
    assert!(text(&out.stderr).contains("replay: matches the trace (6 of 6 effect call(s))"));
}

#[test]
fn replay_check_reports_the_first_divergence_as_r016_with_the_call_path() {
    let dir = recorded("diverge");
    let changed = APP.replace(
        "load(\"data.txt\")?\n    print",
        "load(\"other.txt\")?\n    print",
    );
    std::fs::write(dir.join("args.drc"), &changed).unwrap();
    let out = drics(&dir, &["replay", "args.drc", "t.json", "--check"], &[]);
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(
        err.contains("error[R016]: the replay diverged at effect call 3: the program called `read_file(\"other.txt\")` with different arguments; the trace has `read_file(\"data.txt\")`"),
        "{err}"
    );
    assert!(
        err.contains("called from: main → load (line 8) → read_file (line 2)"),
        "{err}"
    );

    // A different call.
    let other = APP.replace(
        "let t = now_ms()",
        "let t = env_var(\"T\").unwrap_or(\"0\")",
    );
    std::fs::write(dir.join("call.drc"), &other).unwrap();
    let out = drics(&dir, &["replay", "call.drc", "t.json", "--check"], &[]);
    assert!(
        text(&out.stderr)
            .contains("the program called `env_var(\"T\")`, but the trace has `now_ms()`")
    );

    // A missing call: the program stops early.
    let fewer = APP.replace("    write_file(\"out.txt\", \"done at ${t}\")?\n", "");
    std::fs::write(dir.join("fewer.drc"), &fewer).unwrap();
    let out = drics(
        &dir,
        &["replay", "fewer.drc", "t.json", "--check", "--json"],
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(err.contains("\"code\":\"R016\""), "{err}");
    assert!(
        err.contains("the program finished, but the trace has 1 more call(s), starting with `write_file(\\\"out.txt\\\""),
        "{err}"
    );

    // An extra call.
    let more = APP.replace(
        "    Ok(())\n}\n\ntest",
        "    print(\"bye\")\n    Ok(())\n}\n\ntest",
    );
    std::fs::write(dir.join("more.drc"), &more).unwrap();
    let out = drics(&dir, &["replay", "more.drc", "t.json", "--check"], &[]);
    assert!(
        text(&out.stderr)
            .contains("the program called `print(\"bye\")`, but the trace ends after 6 call(s)")
    );
}

#[test]
fn replay_diff_shows_how_the_output_changed() {
    let dir = recorded("diff");
    let changed = APP.replace("print(\"lines: ", "print(\"count: ");
    std::fs::write(dir.join("c.drc"), &changed).unwrap();
    let out = drics(&dir, &["replay", "c.drc", "t.json", "--diff"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stdout),
        "--- recorded output\n+++ replayed output\n@@ -1,2 +1,2 @@\n hello ada\n-lines: 3\n+count: 3\n"
    );
    let out = drics(&dir, &["replay", "app.drc", "t.json", "--diff"], &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert!(text(&out.stderr).contains("the output is the same as the recorded run"));
}

#[test]
fn replay_and_record_go_through_the_sandbox_like_a_real_run() {
    let dir = recorded("allow");
    // The static layer: an effect that is not granted stops the replay before it starts.
    let out = drics(
        &dir,
        &["replay", "app.drc", "t.json", "--allow", "Io,File,Env"],
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(text(&out.stderr).contains("error[E440]: this program needs `Clock`"));
    // The run-time layer: a path outside a narrow grant is refused (R015), even
    // though the answer would come from the trace.
    let src = "fn main() uses Io, File {\n let p = \"secret\" + \".txt\"\n print(read_file(p).is_ok())\n}\n";
    std::fs::write(dir.join("s.drc"), src).unwrap();
    std::fs::write(dir.join("secret.txt"), "x").unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let out = drics(&dir, &["run", "s.drc", "--record", "s.json"], &[]);
    assert_eq!(out.status.code(), Some(0));
    let out = drics(
        &dir,
        &["replay", "s.drc", "s.json", "--allow", "Io,File:./data"],
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("error[R015]: `read_file` was denied"),
        "{}",
        text(&out.stderr)
    );
    let out = drics(
        &dir,
        &["replay", "s.drc", "s.json", "--allow", "Io,File:."],
        &[],
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(&out.stdout), "true\n");
    // --record is checked the same way: nothing the grant refuses is performed.
    let out = drics(
        &dir,
        &[
            "run",
            "s.drc",
            "--allow",
            "Io,File:./data",
            "--record",
            "d.json",
        ],
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    let t = Trace::parse(&std::fs::read_to_string(dir.join("d.json")).unwrap()).unwrap();
    assert!(t.events.is_empty());
}

#[test]
fn fakes_answer_the_tests_effects_from_a_recording() {
    let dir = recorded("fakes");
    // Without the data file the test fails...
    let out = drics(&dir, &["test", "app.drc"], &[]);
    assert_eq!(out.status.code(), Some(1));
    // ...and with the recording it passes.
    let out = drics(&dir, &["test", "app.drc", "--fakes", "t.json"], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert!(text(&out.stdout).contains("2 passed, 0 failed"));
    // A call the recording does not have is R017, even if the file exists.
    let other = APP.replace(
        "let data = load(\"data.txt\")?\n    expect",
        "let data = load(\"new.txt\")?\n    expect",
    );
    std::fs::write(dir.join("new.txt"), "x\ny\nz\n").unwrap();
    std::fs::write(dir.join("o.drc"), &other).unwrap();
    let out = drics(&dir, &["test", "o.drc", "--fakes", "t.json"], &[]);
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(
        err.contains("error[R017]: the fakes have no recorded answer for `read_file(\"new.txt\")`"),
        "{err}"
    );
    assert!(
        err.contains(
            "called from: test \"counts the lines\" → load (line 16) → read_file (line 2)"
        ),
        "{err}"
    );
}

#[test]
fn fakes_reuse_answers_in_order_and_start_again_for_each_test() {
    let t = Trace::parse(
        r#"{"drics_trace": 1, "events": [
        {"call": "now_ms", "args": [], "result": 5},
        {"call": "now_ms", "args": [], "result": 9},
        {"call": "write_file", "args": ["a", "x"], "result": {"Ok": null}},
        {"call": "print", "args": ["hi"], "result": null}
    ]}"#,
    )
    .unwrap();
    let mut f = Fakes::new(&t);
    let now = |f: &mut Fakes| f.answer("now_ms", &[]);
    assert_eq!(now(&mut f), Some(Value::Int(5)));
    assert_eq!(now(&mut f), Some(Value::Int(9)));
    assert_eq!(now(&mut f), Some(Value::Int(9)), "the last answer repeats");
    f.reset();
    assert_eq!(now(&mut f), Some(Value::Int(5)));
    // `write_file` is matched by its path.
    let w = f.answer(
        "write_file",
        &[Value::Str("a".into()), Value::Str("other".into())],
    );
    assert_eq!(w, Some(Value::Ok(Box::new(Value::Unit))));
    assert_eq!(f.answer("env_var", &[Value::Str("HOME".into())]), None);
    // The replayer answers strictly in order.
    let mut r = Replayer::new(t, false);
    assert_eq!(r.answer("now_ms", &[]), Ok(Value::Int(5)));
    assert!(
        r.answer("env_var", &[Value::Str("X".into())])
            .unwrap_err()
            .contains("but the trace has `now_ms()`")
    );
    assert!(r.leftover().unwrap().contains("3 more call(s)"));
}

#[test]
fn unusable_traces_are_e445() {
    let dir = recorded("e445");
    let cases = [
        (
            "v2.json",
            r#"{"drics_trace": 2, "events": []}"#,
            "it is trace format version 2, and this Drics reads version 1",
        ),
        (
            "none.json",
            r#"{"events": []}"#,
            "it has no `\"drics_trace\": 1` field",
        ),
        (
            "bad.json",
            "{\"drics_trace\": 1, \"events\": [",
            "unexpected end of the JSON text",
        ),
        (
            "pure.json",
            r#"{"drics_trace": 1, "events": [{"call": "range", "args": [], "result": null}]}"#,
            "event 1 calls `range`, which has no effect",
        ),
        (
            "lie.json",
            r#"{"drics_trace": 1, "events": [{"call": "now_ms", "effect": "Io", "args": [], "result": 1}]}"#,
            "says `now_ms` has effect `Io`, but it has `Clock`",
        ),
    ];
    for (name, body, why) in cases {
        std::fs::write(dir.join(name), body).unwrap();
        let out = drics(&dir, &["replay", "app.drc", name], &[]);
        assert_eq!(out.status.code(), Some(2), "{name}");
        let err = text(&out.stderr);
        assert!(err.contains("error[E445]: cannot use the trace"), "{err}");
        assert!(err.contains(why), "{name}: {err}");
    }
    let out = drics(
        &dir,
        &["test", "app.drc", "--fakes", "missing.json", "--json"],
        &[],
    );
    assert_eq!(out.status.code(), Some(2));
    let err = text(&out.stderr);
    assert!(err.contains("\"code\":\"E445\""), "{err}");
    assert!(err.contains("\"edit\":null"), "{err}");
    // A flag that does not go with the command is a usage error.
    let out = drics(&dir, &["run", "app.drc", "--fakes", "t.json"], &[]);
    assert_eq!(out.status.code(), Some(2));
    let out = drics(&dir, &["test", "app.drc", "--record", "x.json"], &[]);
    assert_eq!(out.status.code(), Some(2));
}

// ---------- 0.9.10: arguments, standard input and `exit` (RFC 0011, 9.1 and 6) ----------

/// Runs `drics` in `dir` with `input` on standard input.
fn drics_in(dir: &Path, args: &[&str], input: &str) -> Output {
    use std::io::Write;
    let mut c = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(dir)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    c.wait_with_output().unwrap()
}

const CLI: &str = r#"fn main() uses Io, Env {
    let a = args()
    print("args ${a}")
    let first = read_line()
    print("line ${first}")
    let rest = read_stdin()
    print("rest ${rest}")
    if a.contains("--fail") {
        eprint("failing")
        exit(3)
    }
    print("done")
}
"#;

#[test]
fn args_stdin_and_exit_are_recorded_and_replayed() {
    let dir = workdir("cli");
    std::fs::write(dir.join("cli.drc"), CLI).unwrap();
    let out = drics_in(
        &dir,
        &[
            "run", "cli.drc", "--allow", "Io,Env", "--record", "t.json", "--", "x y", "--fail",
        ],
        "one\r\ntwo\nthree",
    );
    assert_eq!(out.status.code(), Some(3), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "args [\"x y\", \"--fail\"]\nline Some(\"one\")\nrest Ok(\"two\\nthree\")\n"
    );
    assert_eq!(
        text(&out.stderr),
        "failing\nrecorded 8 effect call(s) to t.json\n"
    );
    // The trace has the arguments, the input and the status, in order.
    let trace = std::fs::read_to_string(dir.join("t.json")).unwrap();
    let t = Trace::parse(&trace).unwrap();
    let calls: Vec<&str> = t.events.iter().map(|e| e.call.as_str()).collect();
    assert_eq!(
        calls,
        vec![
            "args",
            "print",
            "read_line",
            "print",
            "read_stdin",
            "print",
            "eprint",
            "exit"
        ]
    );
    let exit = t.events.last().unwrap();
    assert_eq!(exit.args, vec![Value::Int(3)]);
    assert_eq!(exit.effect, "Io");
    // Replay needs neither the arguments nor the input, and ends with the same status.
    let out = drics_in(&dir, &["replay", "cli.drc", "t.json"], "");
    assert_eq!(out.status.code(), Some(3), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "args [\"x y\", \"--fail\"]\nline Some(\"one\")\nrest Ok(\"two\\nthree\")\n"
    );
    let out = drics_in(&dir, &["replay", "cli.drc", "t.json", "--check"], "");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    // A program that no longer exits there diverges: R016.
    std::fs::write(dir.join("cli2.drc"), CLI.replace("exit(3)", "exit(4)")).unwrap();
    let out = drics_in(&dir, &["replay", "cli2.drc", "t.json", "--check"], "");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("error[R016]"),
        "{}",
        text(&out.stderr)
    );
    // Words after the file are the program's too, and other commands refuse them.
    let out = drics_in(&dir, &["run", "cli.drc", "--allow", "Io,Env", "a", "b"], "");
    assert_eq!(out.status.code(), Some(0));
    assert!(text(&out.stdout).starts_with("args [\"a\", \"b\"]\nline None\nrest Ok(\"\")\n"));
    let out = drics_in(&dir, &["check", "cli.drc", "--", "a"], "");
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr).contains("only `drics run` takes arguments for the program"),
        "{}",
        text(&out.stderr)
    );
}

#[test]
fn drics_test_is_hermetic_and_fakes_answer_standard_input() {
    let dir = workdir("hermetic");
    let src = "fn ask() -> Option<Str> uses Io {\n    read_line()\n}\n\ntest \"no input, no arguments\" uses Io, Env {\n    expect args() == []\n    expect ask() == None\n    expect read_stdin() == Ok(\"\")\n}\n\ntest \"exit 0 passes\" uses Io {\n    exit(0)\n}\n\ntest \"exit 2 fails\" uses Io {\n    exit(2)\n}\n";
    std::fs::write(dir.join("h.drc"), src).unwrap();
    let out = drics_in(&dir, &["test", "h.drc", "--allow", "Io,Env"], "typed\n");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stdout).contains("2 passed, 1 failed"),
        "{}",
        text(&out.stdout)
    );
    let err = text(&out.stderr);
    assert!(
        err.contains("error[R702]: `exit(2)` ended the test with a failure status"),
        "{err}"
    );
    // Fakes answer `read_line` from a recording, as they answer any other effect.
    std::fs::write(
        dir.join("g.drc"),
        "fn main() uses Io {\n    print(read_line())\n}\n\ntest \"asks\" uses Io {\n    expect read_line() == Some(\"hi\")\n}\n",
    )
    .unwrap();
    let out = drics_in(&dir, &["run", "g.drc", "--record", "f.json"], "hi\n");
    assert_eq!(text(&out.stdout), "Some(\"hi\")\n");
    let out = drics_in(&dir, &["test", "g.drc"], "hi\n");
    assert_eq!(
        out.status.code(),
        Some(1),
        "standard input is empty in a test"
    );
    let out = drics_in(&dir, &["test", "g.drc", "--fakes", "f.json"], "");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
}
