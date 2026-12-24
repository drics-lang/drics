//! `std.proc` through the `drics` binary (RFC 0011, 8, 3.3 to 3.5 and 11; release 0.9.20), on
//! both engines, with programs every Unix system has (`/bin/sh`, `printf`, `env`, `cat`,
//! `head`) and with scripts the tests write under the target directory.
//!
//! Covered: no shell (`;`, `|`, `$()`, backticks, quotes and newlines reach the program as
//! bytes); an explicit environment (the parent's variables, secrets included, never reach the
//! child; `PATH` only with `inherit_path`); grants and denial (R015, E440, E444, E702, W700,
//! the resolved path reported); PATH resolution (first absolute entry, never `.`); the timeout,
//! which kills a grandchild too; the output limits (R709); exit codes and signals; stdin;
//! record and replay with secrets absent from the trace (W701, R700); `--fakes`; `drics test`
//! denying `Proc`; and native code refusing std.proc (E651).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("proc-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drics_env(engine: &str, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_drics"));
    c.current_dir(repo())
        .args(args)
        .env("DRICS_ENGINE", engine)
        .env_remove("DRICS_VM_REPORT");
    for (k, v) in env {
        c.env(k, v);
    }
    let out = c.output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn drics(engine: &str, args: &[&str]) -> (i32, String, String) {
    drics_env(engine, args, &[])
}

fn same_env(args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let tree = drics_env("tree", args, env);
    let vm = drics_env("vm", args, env);
    assert_eq!(
        tree,
        vm,
        "`drics {}` differs between the engines",
        args.join(" ")
    );
    vm
}

fn same(args: &[&str]) -> (i32, String, String) {
    same_env(args, &[])
}

fn program(dir: &Path, src: &str) -> String {
    let path = dir.join("main.drc");
    std::fs::write(&path, src).unwrap();
    path.to_string_lossy().into_owned()
}

/// An executable shell script at `path`.
fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// Runs `args()[0]` with the rest of `args()` as its arguments, and prints what it did.
const RUNNER: &str = r#"import std.proc

fn main() -> Result<Unit, Str> uses Io, Env, Proc {
    let a = args()
    let out = proc.run(proc.command(a[0], a.slice(1, a.len())))?
    print("code ${out.code} signal ${out.signal}")
    print(out.stdout)
    Ok(())
}
"#;

#[test]
fn arguments_reach_the_program_as_bytes_without_a_shell() {
    let dir = workdir("injection");
    let p = program(&dir, RUNNER);
    let marker = dir.join("PWNED");
    let m = marker.to_str().unwrap().to_string();
    let hostile = [
        format!("a; touch {m}"),
        format!("a | touch {m}"),
        format!("$(touch {m})"),
        format!("`touch {m}`"),
        format!("x\ntouch {m}"),
        format!("'\"; touch {m}; echo \""),
        format!("&& touch {m} &"),
        "$HOME ${PATH} * ?".to_string(),
    ];
    let mut args = vec!["run", &p, "--", "printf", "[%s]\n"];
    args.extend(hostile.iter().map(String::as_str));
    let (code, out, err) = same(&args);
    assert_eq!(code, 0, "{err}");
    let want: String = hostile.iter().map(|h| format!("[{h}]\n")).collect();
    assert_eq!(out, format!("code 0 signal None\n{want}\n"));
    assert!(!marker.exists(), "an argument ran as a command");
    // A program name with shell syntax is a name, not a command line: nothing is found.
    let (code, _, err) = same(&["run", &p, "--", &format!("printf x; touch {m}")]);
    assert_eq!(code, 1);
    assert!(err.contains("error[R710]"), "{err}");
    let (code, out, _) = same(&["run", &p, "--", "printf x;touch"]);
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert!(!marker.exists());
}

const ENV: &str = r#"import std.proc

fn main() -> Result<Unit, Str> uses Io, Env, Proc {
    let mut c = proc.command("/usr/bin/env", [])
    if args().contains("path") {
        c.inherit_path = true
    }
    if args().contains("mode") {
        c.env.push(("MODE", "fast"))
    }
    let out = proc.run(c)?
    print("[${out.stdout}]")
    Ok(())
}
"#;

#[test]
fn the_child_gets_only_the_environment_it_is_given() {
    let dir = workdir("env");
    let p = program(&dir, ENV);
    let parent = [
        ("DRICS_PARENT_SECRET", "s3cr3t-parent"),
        ("AWS_SECRET_ACCESS_KEY", "aws-key-123"),
    ];
    // By default the environment is empty.
    let (code, out, err) = same_env(&["run", &p], &parent);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "[]\n");
    // `PATH` only when asked, and exactly the variables given.
    let (code, out, err) = same_env(&["run", &p, "--", "path", "mode"], &parent);
    assert_eq!(code, 0, "{err}");
    let lines: Vec<&str> = out.trim_matches(['[', ']', '\n']).lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(lines.iter().any(|l| l.starts_with("PATH=/")), "{out}");
    assert!(lines.contains(&"MODE=fast"), "{out}");
    for (k, v) in parent {
        assert!(!out.contains(k) && !out.contains(v), "{k} leaked: {out}");
    }
    // In a sandboxed run, `inherit_path` is a read of `PATH`: it needs `Env:PATH`.
    let file = format!("File:{}", repo().display());
    let grant = format!("Io,Env:HOME,Proc:/usr/bin/env,{file}");
    let (code, _, err) = same(&["run", &p, "--allow", &grant, "--", "path"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R015]: `proc.run` was denied: `inherit_path` reads `PATH`"),
        "{err}"
    );
    let (code, out, err) = same(&["run", &p, "--allow", &grant, "--", "mode"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "[MODE=fast\n]\n");
    let (code, out, err) = same(&[
        "run",
        &p,
        "--allow",
        &format!("{grant},Env:PATH"),
        "--",
        "path",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("[PATH=/"), "{out}");
}

#[test]
fn grants_and_denial() {
    let dir = workdir("grants");
    let p = program(&dir, RUNNER);
    let file = format!("File:{}", repo().display());
    // A granted program runs, and the run says which file the grant fixed.
    let grant = format!("Io,Env,Proc:printf,{file}");
    let (code, out, err) = same(&["run", &p, "--allow", &grant, "--", "printf", "hi"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "code 0 signal None\nhi\n");
    assert!(err.starts_with("note: `Proc:printf` runs `/"), "{err}");
    // Another program: R015 before it starts.
    let marker = dir.join("ran");
    let (code, _, err) = same(&[
        "run",
        &p,
        "--allow",
        &grant,
        "--",
        "touch",
        marker.to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(
        err.contains(
            "error[R015]: `proc.run` was denied: `touch` is not one of the granted programs `printf`"
        ),
        "{err}"
    );
    assert!(err.contains("grant it with `--allow Proc:touch`"), "{err}");
    assert!(!marker.exists());
    // The granted program by its absolute path is the same program.
    let printf = err_path(&err_of(&p, &grant));
    let (code, out, _) = same(&["run", &p, "--allow", &grant, "--", &printf, "abs"]);
    assert_eq!(code, 0);
    assert_eq!(out, "code 0 signal None\nabs\n");
    // No `Proc` at all: E440 before the run.
    let (code, _, err) = same(&["run", &p, "--allow", &format!("Io,Env,{file}")]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E440]: this program needs `Proc`"),
        "{err}"
    );
    // The working directory must be inside a `File` grant.
    let (code, _, err) = same(&["run", &p, "--allow", "Io,Env,Proc:printf", "--", "printf"]);
    assert_eq!(code, 1);
    assert!(
        err.contains(
            "error[R015]: `proc.run` was denied: its working directory, the current directory"
        ),
        "{err}"
    );
    // The whole of `Proc`: W700, and any program.
    let (code, out, err) = same(&[
        "run",
        &p,
        "--allow",
        &format!("Io,Env,Proc,{file}"),
        "--",
        "printf",
        "any",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(out.ends_with("any\n"));
    assert!(
        err.contains("warning[W700]: `Proc` is granted for every program: the sandbox does not apply inside child processes"),
        "{err}"
    );
    // Grants that cannot be read: E444.
    for bad in [
        "Proc:drics-no-such-program",
        "Proc:./printf",
        "Proc:bin/printf",
        "Proc:/nonexistent/printf",
        "Proc:",
    ] {
        let (code, _, err) = same(&["run", &p, "--allow", bad]);
        assert_eq!(code, 2, "{bad}");
        assert!(err.contains("error[E444]"), "{bad}: {err}");
    }
    // A literal program outside the grants: E702 before the run.
    let lit = program(
        &workdir("grants-literal"),
        "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {\n    print(proc.run(proc.command(\"head\", [\"-c1\", \"/dev/zero\"]))?.code)\n    Ok(())\n}\n",
    );
    let (code, _, err) = same(&["run", &lit, "--allow", &format!("Io,Proc:printf,{file}")]);
    assert_eq!(code, 1);
    assert!(
        err.contains(
            "error[E702]: the program `head` at line 4 is not one of the granted programs `printf`"
        ),
        "{err}"
    );
}

/// The stderr of a granted run, for the path its note reports.
fn err_of(p: &str, grant: &str) -> String {
    drics("vm", &["run", p, "--allow", grant, "--", "printf", ""]).2
}

/// The path in "note: `Proc:X` runs `PATH`".
fn err_path(err: &str) -> String {
    let line = err.lines().find(|l| l.starts_with("note: `Proc:")).unwrap();
    line.rsplit('`').nth(1).unwrap().to_string()
}

#[test]
fn bare_names_resolve_on_absolute_path_entries_once() {
    let dir = workdir("path");
    let p = program(&dir, RUNNER);
    let (first, second) = (dir.join("first"), dir.join("second"));
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    script(&first.join("drics-tool"), "echo first");
    script(&second.join("drics-tool"), "echo second");
    let sys = std::env::var("PATH").unwrap_or_default();
    let path = format!("{}:{}:{sys}", first.display(), second.display());
    let env = [("PATH", path.as_str())];
    // The first absolute entry wins, in the call and in the grant, which reports its file.
    let (code, out, err) = same_env(&["run", &p, "--", "drics-tool"], &env);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "code 0 signal None\nfirst\n\n");
    let grant = format!("Io,Env,Proc:drics-tool,File:{}", repo().display());
    let (code, out, err) = same_env(&["run", &p, "--allow", &grant, "--", "drics-tool"], &env);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "code 0 signal None\nfirst\n\n");
    assert!(
        err.contains(&format!(
            "note: `Proc:drics-tool` runs `{}`",
            first.join("drics-tool").display()
        )),
        "{err}"
    );
    // The other file of that name is not granted by `Proc:drics-tool`.
    let other = second.join("drics-tool");
    let (code, _, err) = same_env(
        &["run", &p, "--allow", &grant, "--", other.to_str().unwrap()],
        &env,
    );
    assert_eq!(code, 1);
    assert!(err.contains("error[R015]"), "{err}");
    // A relative entry (`.`, `first`) or an empty one never answers: a file of that name in the
    // current directory cannot stand in for a program (PATH hijack).
    script(
        &repo().join("target").join("drics-cwd-tool"),
        "echo hijacked",
    );
    let rel = format!(".:target::{sys}");
    let (code, out, err) = same_env(&["run", &p, "--", "drics-cwd-tool"], &[("PATH", &rel)]);
    let _ = std::fs::remove_file(repo().join("target").join("drics-cwd-tool"));
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        err.contains("main returned Err(\"proc: `drics-cwd-tool` was not found on PATH\")"),
        "{err}"
    );
    assert!(!out.contains("hijacked"));
}

#[test]
fn a_timeout_kills_the_program_and_what_it_started() {
    let dir = workdir("timeout");
    let pidfile = dir.join("grandchild.pid");
    let src = format!(
        "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {{\n    let mut c = proc.command(\"/bin/sh\", [\"-c\", \"sleep 30 & echo $! > {}; echo started; sleep 30\"])\n    c.timeout_ms = 500\n    let out = proc.run(c)?\n    print((out.code, out.signal, out.timed_out, out.stdout))\n    Ok(())\n}}\n",
        pidfile.display()
    );
    let p = program(&dir, &src);
    for engine in ["tree", "vm"] {
        let started = Instant::now();
        let (code, out, err) = drics(engine, &["run", &p]);
        assert_eq!(code, 0, "{err}");
        assert!(started.elapsed() < Duration::from_secs(10));
        assert_eq!(out, "(137, Some(9), true, \"started\\n\")\n");
        // The grandchild was in the program's process group, and is gone too.
        let pid = std::fs::read_to_string(&pidfile).unwrap();
        let proc_dir = PathBuf::from(format!("/proc/{}", pid.trim()));
        let deadline = Instant::now() + Duration::from_secs(5);
        while proc_dir.exists() && !is_zombie(&proc_dir) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !proc_dir.exists() || is_zombie(&proc_dir),
            "the grandchild {} still runs",
            pid.trim()
        );
    }
}

fn is_zombie(proc_dir: &Path) -> bool {
    std::fs::read_to_string(proc_dir.join("stat"))
        .map(|s| {
            s.rsplit(')')
                .next()
                .unwrap_or("")
                .trim_start()
                .starts_with('Z')
        })
        .unwrap_or(true)
}

#[test]
fn a_program_that_exits_does_not_leave_a_holder_of_its_output() {
    // The program exits at once, and its child keeps the output open: the call ends soon
    // after, and the child is killed with the group.
    let dir = workdir("holder");
    let p = program(
        &dir,
        "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {\n    let out = proc.run(proc.command(\"/bin/sh\", [\"-c\", \"(sleep 30; echo late) & echo now\"]))?\n    print((out.code, out.timed_out, out.stdout))\n    Ok(())\n}\n",
    );
    let started = Instant::now();
    let (code, out, err) = same(&["run", &p]);
    assert_eq!(code, 0, "{err}");
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(out, "(0, false, \"now\\n\")\n");
}

// 0.9.24 security review, G2: a background process that does not hold the output open (its
// output sent to /dev/null) used to outlive `proc.run`, and the whole Drics run.
#[test]
fn a_background_process_that_closed_its_output_ends_with_the_call() {
    let dir = workdir("background");
    let pidfile = dir.join("bg.pid");
    let src = format!(
        "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {{\n    let out = proc.run(proc.command(\"/bin/sh\", [\"-c\", \"sleep 30 >/dev/null 2>&1 </dev/null & echo $! > {}; echo now\"]))?\n    print((out.code, out.timed_out, out.stdout))\n    Ok(())\n}}\n",
        pidfile.display()
    );
    let p = program(&dir, &src);
    for engine in ["tree", "vm"] {
        let (code, out, err) = drics(engine, &["run", &p]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(out, "(0, false, \"now\\n\")\n");
        let pid = std::fs::read_to_string(&pidfile).unwrap();
        let proc_dir = PathBuf::from(format!("/proc/{}", pid.trim()));
        let deadline = Instant::now() + Duration::from_secs(5);
        while proc_dir.exists() && !is_zombie(&proc_dir) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !proc_dir.exists() || is_zombie(&proc_dir),
            "the background process {} still runs",
            pid.trim()
        );
    }
}

#[test]
fn output_limits_stop_the_run() {
    let dir = workdir("limits");
    for (stream, cmd) in [
        ("stdout", "head -c 5000 /dev/zero"),
        ("stderr", "head -c 5000 /dev/zero >&2"),
    ] {
        let src = format!(
            "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {{\n    let mut c = proc.command(\"/bin/sh\", [\"-c\", \"{cmd}\"])\n    c.max_output = 1000\n    print(proc.run(c)?.code)\n    Ok(())\n}}\n"
        );
        let p = program(&dir, &src);
        let (code, out, err) = same(&["run", &p]);
        assert_eq!(code, 1, "{stream}");
        assert!(out.is_empty());
        assert!(
            err.contains(
                "error[R709]: `proc.run`: the output of `/bin/sh` is over the limit of 1000 bytes"
            ),
            "{stream}: {err}"
        );
    }
    // Exactly at the limit is fine; a bad limit or timeout is an `Err`.
    let p = program(
        &dir,
        "import std.proc\n\nfn main() -> Result<Unit, Str> uses Io, Proc {\n    let mut c = proc.command(\"head\", [\"-c\", \"1000\", \"/dev/zero\"])\n    c.max_output = 1000\n    print(proc.run(c)?.stdout.len())\n    c.timeout_ms = 0\n    print(proc.run(c))\n    c.timeout_ms = 1000\n    c.max_output = -1\n    print(proc.run(c))\n    Ok(())\n}\n",
    );
    let (code, out, err) = same(&["run", &p]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "1000\nErr(\"proc: `timeout_ms` is 0, and a command needs from 1 ms to 86400000 (a day)\")\nErr(\"proc: `max_output` is -1, and a command takes from 0 to 1073741824 bytes (1 GiB)\")\n"
    );
}

#[test]
fn exit_codes_signals_stdin_and_text() {
    let dir = workdir("exit");
    let p = program(
        &dir,
        r#"import std.proc

fn sh(script: Str) -> proc.Command {
    proc.command("/bin/sh", ["-c", script])
}

fn main() -> Result<Unit, Str> uses Io, Proc {
    let out = proc.run(sh("echo out; echo err >&2; exit 7"))?
    print((out.code, out.signal, out.stdout, out.stderr))
    let killed = proc.run(sh("kill -TERM $$"))?
    print((killed.code, killed.signal, killed.timed_out))
    let mut cat = proc.command("cat", [])
    cat.stdin = Bytes.from_list([104, 105, 10, 0, 1])
    let echoed = proc.run(cat)?
    print((echoed.stdout.len(), echoed.lossy))
    let bad = proc.run(sh("printf 'a\\377b'"))?
    print((bad.stdout, bad.lossy))
    let mut here = sh("pwd")
    here.dir = Some("/")
    print(proc.run(here)?.stdout)
    print(proc.run(proc.command("/nonexistent/tool", [])))
    Ok(())
}
"#,
    );
    let (code, out, err) = same(&["run", &p]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "(7, None, \"out\\n\", \"err\\n\")\n(143, Some(15), false)\n(5, false)\n(\"a\u{fffd}b\", true)\n/\n\nErr(\"proc: cannot start `/nonexistent/tool`: No such file or directory (os error 2)\")\n"
    );
}

const SECRETS: &str = r#"import std.proc

fn main() -> Result<Unit, Str> uses Io, Env, Proc {
    let token = env_var("DRICS_T").unwrap_or("none")
    let mut c = proc.command("printf", ["%s|", "--token=${token}", "public-arg"])
    c.env.push(("SERVICE_API_KEY", "k-env-777"))
    c.env.push(("MODE", "fast"))
    c.secret.push(token)
    c.stdin = "stdin ${token}".bytes()
    let out = proc.run(c)?
    print(out.code)
    let show = proc.run(proc.command("printf", ["shown"]))?
    print(show.stdout)
    if args().contains("leak") {
        let mut e = proc.command("/usr/bin/env", [])
        e.env.push(("SERVICE_API_KEY", "k-env-777"))
        print(proc.run(e)?.code)
    }
    Ok(())
}
"#;

#[test]
fn a_trace_records_and_replays_without_the_secrets() {
    let dir = workdir("trace");
    let p = program(&dir, SECRETS);
    let trace = dir.join("t.json");
    let t = trace.to_str().unwrap();
    let env = [("DRICS_T", "hunter2-token")];
    let (code, out, err) = drics_env("vm", &["run", &p, "--record", t], &env);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "0\nshown\n");
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(
        text.contains("\"call\":\"proc.run\",\"effect\":\"Proc\""),
        "{text}"
    );
    // The token is in the trace only where the program read it (`env_var`, as before 0.9.20):
    // never in the command's arguments, stdin or output.
    let proc_events: Vec<&str> = text.lines().filter(|l| l.contains("proc.run")).collect();
    for secret in ["hunter2-token", "k-env-777"] {
        for e in &proc_events {
            assert!(!e.contains(secret), "{secret} is in the trace: {e}");
        }
    }
    assert!(
        text.contains("public-arg") && text.contains("fast"),
        "{text}"
    );
    assert!(text.contains("\"$redacted\":\"withheld\""), "{text}");
    // The output held the token, so it is a hash too: W701, and the replay stops (R700).
    assert!(
        err.contains("warning[W701]: the trace redacted the result of `proc.run`"),
        "{err}"
    );
    let (code, _, err) = drics("vm", &["replay", &p, t]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[R700]: the replay needs a value the trace redacted"),
        "{err}"
    );
    // With no secret in the output, the replay answers from the trace on both engines, and
    // the arguments are compared by their hashes.
    let clean = SECRETS.replace("\"--token=${token}\"", "\"--flag\"");
    let p2 = program(&workdir("trace-clean"), &clean);
    let (code, out, err) = drics_env("vm", &["run", &p2, "--record", t], &env);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("W701"), "{err}");
    for engine in ["tree", "vm"] {
        let (code, again, err) = drics(engine, &["replay", &p2, t]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(again, out);
    }
    // An env value named like a secret is redacted in the output too.
    let (code, _, err) = drics_env("vm", &["run", &p2, "--record", t, "--", "leak"], &env);
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(!text.contains("k-env-777"), "{text}");
}

#[test]
fn tests_deny_proc_unless_granted_or_faked() {
    let dir = workdir("fakes");
    let src = "import std.proc\n\nfn greet(name: Str) -> Result<Str, Str> uses Proc {\n    let out = proc.run(proc.command(\"printf\", [\"hello %s\", name]))?\n    Ok(out.stdout)\n}\n\nfn main() -> Result<Unit, Str> uses Io, Proc {\n    print(greet(\"ann\")?)\n    Ok(())\n}\n\ntest \"greets\" uses Proc {\n    expect greet(\"ann\") == Ok(\"hello ann\")\n}\n";
    let p = program(&dir, src);
    // Without `--allow` or `--fakes`: E440 before any test runs.
    let (code, _, err) = same(&["test", &p]);
    assert_eq!(code, 1);
    assert!(
        err.contains(
            "error[E440]: this test needs `Proc`, which `drics test` does not grant unless asked"
        ),
        "{err}"
    );
    // With the program granted, the test passes.
    let grant = format!("Proc:printf,File:{}", repo().display());
    let (code, out, err) = same(&["test", &p, "--allow", &grant]);
    assert_eq!(code, 0, "{out}{err}");
    // A trace recorded once answers the test with nothing run: keyed by program and arguments.
    let trace = dir.join("t.json");
    let t = trace.to_str().unwrap();
    let (code, _, err) = drics("vm", &["run", &p, "--record", t]);
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = same(&["test", &p, "--fakes", t]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("1 passed, 0 failed"), "{out}");
    // Other arguments are not in the trace: R017.
    let other = src.replace("greet(\"ann\") ==", "greet(\"bob\") ==");
    let p2 = program(&workdir("fakes-miss"), &other);
    let (code, out, _) = same(&["test", &p2, "--fakes", t]);
    assert_eq!(code, 1);
    assert!(out.contains("FAILED"), "{out}");
}

#[test]
fn native_code_refuses_std_proc_with_e651() {
    let dir = workdir("native");
    let p = program(&dir, RUNNER);
    let out = dir.join("runner");
    let (code, _, err) = drics("vm", &["build", &p, "-o", out.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E651]")
            && err.contains("`proc.run` (std.proc needs the `Proc` sandbox and the journal"),
        "{err}"
    );
}

#[test]
fn the_proc_example_passes_from_its_recorded_trace() {
    let (code, out, err) = same(&[
        "test",
        "examples/proc_tool.drc",
        "--fakes",
        "examples/proc_tool.trace.json",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("2 passed, 0 failed"), "{out}");
}
