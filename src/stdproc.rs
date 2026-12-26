//! `std.proc`, running a program (RFC 0011, 8, 3.3, 3.4 and 11; release 0.9.20): the Rust half
//! of `src/std/proc.drc`, on the standard library's `std::process` only.
//!
//! The rules, each one the safe choice where the RFC leaves room:
//!
//! - **No shell, ever.** The program and its arguments are a list, given to the OS as they are
//!   (`execve`). Nothing here parses a command line, so `;`, `|`, `$()`, backticks, quotes and
//!   newlines in an argument reach the child as bytes. A NUL byte, which `execve` cannot pass,
//!   is refused (R710), as is a program named by a relative path (`./tool`, `bin/tool`): a
//!   program is an absolute path or a bare name, looked up on the absolute entries of the
//!   parent's `PATH` (an empty or relative entry, such as `.`, is skipped).
//! - **An explicit environment.** The child gets exactly `env`, and `PATH` from the parent only
//!   when `inherit_path` asks for it (in a sandboxed run that is a read of `PATH`, so it needs
//!   `Env` or `Env:PATH`). Nothing else of the parent's environment reaches the child.
//! - **The sandbox.** In a sandboxed run the program must be granted (`Proc`, or a
//!   `Proc:PROGRAM` grant, which `sandbox.rs` resolves to an absolute path when the grants are
//!   read), and the working directory (`dir`, or the current directory) must be inside a
//!   `File` grant for reading and writing; else R015.
//! - **Limits.** A timeout (30 s by default) after which the child's whole process group is
//!   killed (`timed_out`, and the signal, in the result), and a cap on each of stdout and
//!   stderr (16 MiB by default): over it, the group is killed and the run stops (R709). When
//!   the program has exited, its process group is killed too, so nothing it started in the
//!   background outlives the call (0.9.24, security review G2; before, only a process that
//!   still held the output open was killed).
//! - **The journal** records the whole command and its output. An argument, `env` value or
//!   stdin that holds a value of `secret`, or the value of an `env` variable whose name looks
//!   like a secret (`*KEY*`, `*TOKEN*`, `*SECRET*`, `*PASS*`, ...), is kept only as its
//!   SHA-256, and so is a stream of output that holds one of those values; `secret` itself is
//!   withheld. A replay or `--fakes` that needs such an output stops with R700.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::interp::{Text, Value};
use crate::sandbox::Grants;
use crate::stdhttp::Failure;

/// The timeout of `proc.command`, in milliseconds.
pub const DEFAULT_TIMEOUT_MS: i64 = 30_000;
/// The cap of `proc.command` on each of stdout and stderr, in bytes.
pub const DEFAULT_MAX_OUTPUT: i64 = 16 << 20;
/// The largest cap a command may ask for, in bytes.
pub const MAX_OUTPUT_LIMIT: i64 = 1 << 30;
/// The longest timeout a command may ask for: one day.
pub const MAX_TIMEOUT_MS: i64 = 86_400_000;
/// How long the program's output may stay open after it exited before whatever holds it open
/// is killed.
const GRACE: Duration = Duration::from_millis(100);

/// Parts of an environment variable's name that mark its value as a secret, in any case.
pub const SECRET_NAMES: &[&str] = &[
    "KEY",
    "TOKEN",
    "SECRET",
    "PASS",
    "CREDENTIAL",
    "AUTH",
    "COOKIE",
    "SESSION",
    "PRIVATE",
];

/// True if the value of the variable `name` is kept out of traces.
pub fn secret_name(name: &str) -> bool {
    let up = name.to_ascii_uppercase();
    SECRET_NAMES.iter().any(|s| up.contains(s))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub inherit_path: bool,
    pub dir: Option<String>,
    pub stdin: Vec<u8>,
    pub timeout_ms: i64,
    pub max_output: i64,
    pub secret: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The exit code, or 128 + the signal that ended the program, as shells report it.
    pub code: i64,
    pub signal: Option<i64>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub timed_out: bool,
}

fn err<T>(msg: impl Into<String>) -> Result<T, Failure> {
    Err(Failure::Err(msg.into()))
}

fn stop<T>(code: &'static str, msg: String, note: Option<String>, fix: &str) -> Result<T, Failure> {
    Err(Failure::Stop {
        code,
        msg,
        note,
        fix: fix.to_string(),
    })
}

// ---------- programs and PATH ----------

/// True if `p` is a regular file that someone may execute.
fn executable(p: &Path) -> bool {
    match std::fs::metadata(p) {
        Ok(m) if m.is_file() => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                m.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                true
            }
        }
        _ => false,
    }
}

/// Where a bare program name is on `path` (the value of a `PATH`): the first absolute entry
/// that holds an executable file of that name. Empty and relative entries are skipped, so a
/// file in the current directory never answers for a name.
pub fn find_on_path(name: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let path = path?;
    std::env::split_paths(path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(name))
        .find(|p| executable(p))
}

/// How a program is named: `Ok(true)` for an absolute path, `Ok(false)` for a bare name, and
/// `Err(why)` for anything else (empty, a NUL, a relative path).
pub fn program_kind(program: &str) -> Result<bool, String> {
    if program.is_empty() {
        return Err("the program is empty".into());
    }
    if program.contains('\0') {
        return Err("the program has a NUL byte".into());
    }
    if Path::new(program).is_absolute() {
        return Ok(true);
    }
    if program.contains('/') || program.contains('\\') || program == "." || program == ".." {
        return Err(format!(
            "the program `{program}` is a relative path, which would depend on the current directory"
        ));
    }
    Ok(false)
}

/// A `Proc:PROGRAM` grant's program, resolved when the grants are read: an absolute path to an
/// executable file, or a bare name found on the parent's `PATH` at that moment.
pub fn grant_program(program: &str) -> Result<PathBuf, String> {
    match program_kind(program)? {
        true => {
            let p = PathBuf::from(program);
            if executable(&p) {
                Ok(p)
            } else {
                Err(format!("`{program}` is not an executable file"))
            }
        }
        false => find_on_path(program, std::env::var_os("PATH").as_deref())
            .ok_or_else(|| format!("`{program}` was not found on PATH")),
    }
}

/// The program a call runs: in a sandboxed run, the path its grant fixed (R015 if none does);
/// otherwise, an absolute path as given, or a bare name looked up on the parent's `PATH`.
/// `Ok(None)` when it cannot be found: `run` is then `Err`.
fn program_path(c: &Command, grants: Option<&Grants>) -> Result<Option<PathBuf>, Failure> {
    let absolute = match program_kind(&c.program) {
        Ok(a) => a,
        Err(why) => {
            return stop(
                "R710",
                format!("`proc.run` refused the command: {why}"),
                Some("a program is an absolute path, or a bare name looked up on the absolute entries of `PATH`".into()),
                "name the program by its absolute path, as in `/usr/bin/git`, or by its bare name, as in `git`",
            );
        }
    };
    if let Some(g) = grants
        && let Some(p) = g.proc_program(&c.program)
    {
        return Ok(Some(p));
    }
    let found = if absolute {
        Some(PathBuf::from(&c.program))
    } else {
        find_on_path(&c.program, std::env::var_os("PATH").as_deref())
    };
    match grants {
        None => Ok(found),
        Some(g) if g.allows_any_proc() => Ok(found),
        Some(g) => match found.as_deref().and_then(|p| g.proc_path(p)) {
            Some(p) => Ok(Some(p)),
            None => stop(
                "R015",
                format!(
                    "`proc.run` was denied: `{}` is not one of the granted programs `{}`",
                    c.program,
                    g.proc_grants_shown()
                ),
                found.map(|p| format!("`{}` is `{}`", c.program, p.display())),
                &format!("grant it with `--allow Proc:{}`", c.program),
            ),
        },
    }
}

// ---------- checks ----------

/// The checks that need no process: what the command may hold, and, in a sandboxed run, the
/// grants for its program, its working directory and `PATH`. Run before the journal, so a
/// replay and `--fakes` check them too.
pub fn check(c: &Command, grants: Option<&Grants>) -> Result<(), Failure> {
    let refuse = |why: String| {
        stop::<()>(
            "R710",
            format!("`proc.run` refused the command: {why}"),
            Some("the program and its arguments go to the OS as a list, never through a shell; a NUL byte cannot be passed".into()),
            "remove the NUL byte, or the `=` from the variable's name",
        )
    };
    if let Err(why) = program_kind(&c.program) {
        return stop(
            "R710",
            format!("`proc.run` refused the command: {why}"),
            Some("a program is an absolute path, or a bare name looked up on the absolute entries of `PATH`".into()),
            "name the program by its absolute path, as in `/usr/bin/git`, or by its bare name, as in `git`",
        );
    }
    if let Some(i) = c.args.iter().position(|a| a.contains('\0')) {
        return refuse(format!("argument {} has a NUL byte", i + 1));
    }
    for (n, v) in &c.env {
        if n.is_empty() || n.contains('=') || n.contains('\0') {
            return refuse(format!(
                "the environment variable name `{}` is empty or has `=` or a NUL byte",
                n.replace('\0', "\\0")
            ));
        }
        if v.contains('\0') {
            return refuse(format!(
                "the value of the environment variable `{n}` has a NUL byte"
            ));
        }
    }
    if c.dir.as_deref().is_some_and(|d| d.contains('\0')) {
        return refuse("the working directory has a NUL byte".into());
    }
    let Some(g) = grants else {
        return Ok(());
    };
    program_path(c, Some(g))?;
    let dir = c.dir.clone().unwrap_or_else(|| ".".into());
    if !g.allows_path(&dir) {
        let (shown, real) = crate::sandbox::describe_path(&dir);
        let what = if c.dir.is_some() {
            format!("its working directory {shown}")
        } else {
            format!(
                "its working directory, the current directory `{}`,",
                crate::sandbox::resolve(Path::new(".")).display()
            )
        };
        let granted = g.file_grants_shown();
        return stop(
            "R015",
            format!(
                "`proc.run` was denied: {what} is not inside a `File` grant for reading and writing{}",
                if granted.is_empty() {
                    String::new()
                } else {
                    format!(" (`{granted}`)")
                }
            ),
            Some("a child process can read and change what is in its working directory".into()),
            &format!("grant it with `--allow File:{real}`, or set `dir` to a granted directory"),
        );
    }
    if c.inherit_path && !g.allows_env("PATH") {
        return stop(
            "R015",
            "`proc.run` was denied: `inherit_path` reads `PATH`, and this run does not grant `Env:PATH`".into(),
            None,
            "grant it with `--allow Env:PATH`, or set `PATH` in `env` yourself",
        );
    }
    Ok(())
}

// ---------- running ----------

/// Kills the child's whole process group (it leads one: `process_group(0)`), then the child.
/// The standard library cannot signal a group, so this runs the system's `kill` by its
/// absolute path, never through `PATH` or a shell. A group's id is not reused while a member
/// of it lives, so this cannot reach an unrelated process. Starting `kill` can fail when the
/// machine is short of memory or processes; it is tried again a few times, because a failure
/// would leave the group running (TASKS.md X04).
fn kill_group(child: &mut Child) {
    #[cfg(unix)]
    {
        if let Some(kill) = ["/bin/kill", "/usr/bin/kill"]
            .iter()
            .map(Path::new)
            .find(|p| executable(p))
        {
            let mut pause = Duration::from_millis(5);
            for _ in 0..6 {
                let started = std::process::Command::new(kill)
                    .args(["-s", "KILL", "--", &format!("-{}", child.id())])
                    .env_clear()
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                if started.is_ok() {
                    break;
                }
                std::thread::sleep(pause);
                pause *= 2;
            }
        }
    }
    let _ = child.kill();
}

/// What a reader thread has read so far, and whether the stream ended.
#[derive(Default)]
struct Stream {
    bytes: Vec<u8>,
    done: bool,
}

/// Reads a stream until its end into `into`, keeping at most `max` bytes; past that, sets
/// `over` and stops. The buffer is shared, so a call can give up on a stream that something
/// outside the process group keeps open.
fn reader(
    mut from: impl Read + Send + 'static,
    max: usize,
    over: Arc<AtomicBool>,
    into: Arc<Mutex<Stream>>,
) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 16 << 10];
        loop {
            let n = match from.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let mut s = into.lock().unwrap_or_else(|e| e.into_inner());
            if s.bytes.len() + n > max {
                let room = max - s.bytes.len();
                s.bytes.extend_from_slice(&buf[..room]);
                over.store(true, Ordering::SeqCst);
                break;
            }
            s.bytes.extend_from_slice(&buf[..n]);
        }
        into.lock().unwrap_or_else(|e| e.into_inner()).done = true;
    });
}

fn finished(s: &Mutex<Stream>) -> bool {
    s.lock().unwrap_or_else(|e| e.into_inner()).done
}

fn take(s: &Mutex<Stream>) -> Vec<u8> {
    std::mem::take(&mut s.lock().unwrap_or_else(|e| e.into_inner()).bytes)
}

/// R709: a stream over `max_output`.
fn over_limit<T>(c: &Command) -> Result<T, Failure> {
    stop(
        "R709",
        format!(
            "`proc.run`: the output of `{}` is over the limit of {} bytes",
            c.program, c.max_output
        ),
        Some("the program and what it started were killed".into()),
        "raise `max_output` (up to 1 GiB), or have the program write less, or write to a file",
    )
}

/// `proc.run` for real. `Err` only if the program could not be started; any exit, a signal
/// and a timeout included, is an `Output`.
pub fn run(c: &Command, grants: Option<&Grants>) -> Result<Output, Failure> {
    check(c, grants)?;
    if c.timeout_ms < 1 || c.timeout_ms > MAX_TIMEOUT_MS {
        return err(format!(
            "proc: `timeout_ms` is {}, and a command needs from 1 ms to {MAX_TIMEOUT_MS} (a day)",
            c.timeout_ms
        ));
    }
    if c.max_output < 0 || c.max_output > MAX_OUTPUT_LIMIT {
        return err(format!(
            "proc: `max_output` is {}, and a command takes from 0 to {MAX_OUTPUT_LIMIT} bytes (1 GiB)",
            c.max_output
        ));
    }
    let Some(path) = program_path(c, grants)? else {
        return err(format!("proc: `{}` was not found on PATH", c.program));
    };
    let mut cmd = std::process::Command::new(&path);
    cmd.args(&c.args)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if c.inherit_path
        && !c.env.iter().any(|(n, _)| n == "PATH")
        && let Some(p) = std::env::var_os("PATH")
    {
        cmd.env("PATH", p);
    }
    cmd.envs(c.env.iter().map(|(n, v)| (n, v)));
    if let Some(d) = &c.dir {
        // The directory that was checked, with its links resolved.
        cmd.current_dir(crate::sandbox::resolve(Path::new(d)));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own process group, so a timeout kills what it started too.
        cmd.process_group(0);
    }
    let mut child = match cmd.spawn() {
        Ok(ch) => ch,
        Err(e) => return err(format!("proc: cannot start `{}`: {e}", path.display())),
    };
    let max = c.max_output as usize;
    let over = Arc::new(AtomicBool::new(false));
    let (Some(out), Some(errs), Some(mut input)) =
        (child.stdout.take(), child.stderr.take(), child.stdin.take())
    else {
        kill_group(&mut child);
        let _ = child.wait();
        return err("proc: the pipes to the child could not be made");
    };
    let out_s = Arc::new(Mutex::new(Stream::default()));
    let err_s = Arc::new(Mutex::new(Stream::default()));
    reader(out, max, over.clone(), out_s.clone());
    reader(errs, max, over.clone(), err_s.clone());
    let data = c.stdin.clone();
    // A child that does not read its input closes the pipe: that is not an error. The thread
    // ends when the pipe closes, which killing the group does.
    std::thread::spawn(move || {
        let _ = input.write_all(&data);
    });
    let deadline = Instant::now() + Duration::from_millis(c.timeout_ms as u64);
    let mut timed_out = false;
    let mut exited_at: Option<Instant> = None;
    let mut status = None;
    let mut killed_at: Option<Instant> = None;
    let mut pause = Duration::from_millis(1);
    loop {
        if over.load(Ordering::SeqCst) {
            kill_group(&mut child);
            let _ = child.wait();
            return over_limit(c);
        }
        if status.is_none() {
            match child.try_wait() {
                Ok(Some(s)) => {
                    status = Some(s);
                    exited_at = Some(Instant::now());
                }
                Ok(None) => {}
                Err(e) => {
                    kill_group(&mut child);
                    let _ = child.wait();
                    return err(format!("proc: waiting for `{}`: {e}", c.program));
                }
            }
        }
        if status.is_some() && finished(&out_s) && finished(&err_s) {
            break;
        }
        let now = Instant::now();
        match killed_at {
            None if now >= deadline => {
                kill_group(&mut child);
                killed_at = Some(now);
                if status.is_none() {
                    timed_out = true;
                    status = child.wait().ok();
                }
            }
            // The program exited, and something it started still holds its output open.
            None if exited_at.is_some_and(|at| now.duration_since(at) >= GRACE) => {
                kill_group(&mut child);
                killed_at = Some(now);
            }
            // A process that left the group (`setsid`) can keep the output open after the
            // kill: the call then ends with what was read.
            Some(at) if now.duration_since(at) >= Duration::from_secs(1) => break,
            _ => {}
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(10));
    }
    // Whatever the program left running in its group, such as `sleep 60 &` with its output
    // sent elsewhere, ends with the call (G2).
    if killed_at.is_none() {
        kill_group(&mut child);
    }
    if over.load(Ordering::SeqCst) {
        return over_limit(c);
    }
    let (code, signal) = match status {
        Some(s) => exit_of(s),
        None => (128 + 9, Some(9)),
    };
    Ok(Output {
        code,
        signal,
        stdout: take(&out_s),
        stderr: take(&err_s),
        timed_out,
    })
}

/// The exit code and signal of a finished child.
fn exit_of(s: std::process::ExitStatus) -> (i64, Option<i64>) {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = s.signal() {
            return (128 + i64::from(sig), Some(i64::from(sig)));
        }
    }
    (i64::from(s.code().unwrap_or(1)), None)
}

// ---------- values ----------

fn str_val(s: &str) -> Value {
    Value::Str(Text::from(s.to_string()))
}

fn strs(v: &Value) -> Option<Vec<String>> {
    match v {
        Value::List(xs) => xs
            .iter()
            .map(|x| match x {
                Value::Str(s) => Some(s.as_str().to_string()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// A command from the intrinsic's arguments `(program, args, env, inherit_path, dir, stdin,
/// timeout_ms, max_output, secret)`.
pub fn command_of(args: &[Value]) -> Option<Command> {
    match args {
        [
            Value::Str(p),
            a,
            Value::List(env),
            Value::Bool(inherit),
            dir,
            Value::Bytes(stdin),
            Value::Int(t),
            Value::Int(m),
            s,
        ] => {
            let mut pairs = vec![];
            for e in env.iter() {
                match e {
                    Value::Tuple(kv) => match kv.as_slice() {
                        [Value::Str(n), Value::Str(v)] => {
                            pairs.push((n.as_str().to_string(), v.as_str().to_string()))
                        }
                        _ => return None,
                    },
                    _ => return None,
                }
            }
            let dir = match dir {
                Value::None => None,
                Value::Some(d) => match &**d {
                    Value::Str(d) => Some(d.as_str().to_string()),
                    _ => return None,
                },
                _ => return None,
            };
            Some(Command {
                program: p.as_str().to_string(),
                args: strs(a)?,
                env: pairs,
                inherit_path: *inherit,
                dir,
                stdin: stdin.to_vec(),
                timeout_ms: *t,
                max_output: *m,
                secret: strs(s)?,
            })
        }
        _ => None,
    }
}

/// Text from the child: UTF-8, with U+FFFD for what is not, and whether that happened.
fn decode(b: &[u8]) -> (String, bool) {
    match std::str::from_utf8(b) {
        Ok(s) => (s.to_string(), false),
        Err(_) => (String::from_utf8_lossy(b).into_owned(), true),
    }
}

/// `Ok((code, signal, stdout, stderr, timed_out, lossy))`, or `Err(text)`.
pub fn output_value(r: Result<Output, String>) -> Value {
    match r {
        Ok(o) => {
            let (out, l1) = decode(&o.stdout);
            let (errs, l2) = decode(&o.stderr);
            Value::Ok(Box::new(Value::Tuple(vec![
                Value::Int(o.code),
                match o.signal {
                    Some(s) => Value::Some(Box::new(Value::Int(s))),
                    None => Value::None,
                },
                str_val(&out),
                str_val(&errs),
                Value::Bool(o.timed_out),
                Value::Bool(l1 || l2),
            ])))
        }
        Err(e) => Value::Err(Box::new(str_val(&e))),
    }
}

// ---------- the journal (RFC 0011, 3.4) ----------

/// The secrets of a call's arguments: the values of `secret`, and the values of `env`
/// variables whose names look like secrets (empty values left out).
pub fn secrets_of(name: &str, args: &[Value]) -> Vec<String> {
    if name != "__proc_run" {
        return vec![];
    }
    let Some(c) = command_of(args) else {
        return vec![];
    };
    let mut out: Vec<String> = c.secret.into_iter().filter(|s| !s.is_empty()).collect();
    for (n, v) in c.env {
        if secret_name(&n) && !v.is_empty() {
            out.push(v);
        }
    }
    out
}

fn holds(text: &str, secrets: &[String]) -> bool {
    secrets.iter().any(|s| text.contains(s.as_str()))
}

fn holds_bytes(b: &[u8], secrets: &[String]) -> bool {
    secrets
        .iter()
        .any(|s| b.windows(s.len()).any(|w| w == s.as_bytes()))
}

/// The arguments of `proc.run` as a trace keeps them: the arguments, `env` values and stdin
/// that hold a secret as their SHA-256, and `secret` withheld.
pub fn journal_args(args: &[Value]) -> Vec<Value> {
    let secrets = secrets_of("__proc_run", args);
    let hide = |v: &Value| crate::journal::redact(v);
    args.iter()
        .enumerate()
        .map(|(i, a)| match (i, a) {
            (1, Value::List(xs)) => Value::List(Arc::new(
                xs.iter()
                    .map(|x| match x {
                        Value::Str(s) if holds(s.as_str(), &secrets) => hide(x),
                        other => other.clone(),
                    })
                    .collect(),
            )),
            (2, Value::List(xs)) => Value::List(Arc::new(
                xs.iter()
                    .map(|x| match x {
                        Value::Tuple(kv) => match kv.as_slice() {
                            [Value::Str(n), v @ Value::Str(s)]
                                if secret_name(n.as_str()) || holds(s.as_str(), &secrets) =>
                            {
                                Value::Tuple(vec![kv[0].clone(), hide(v)])
                            }
                            _ => x.clone(),
                        },
                        other => other.clone(),
                    })
                    .collect(),
            )),
            (5, Value::Bytes(b)) if holds_bytes(b, &secrets) => hide(&Value::Str(Text::from(
                String::from_utf8_lossy(b).into_owned(),
            ))),
            (8, Value::List(xs)) => Value::List(Arc::new(
                xs.iter()
                    .map(|_| crate::journal::redacted("withheld"))
                    .collect(),
            )),
            _ => a.clone(),
        })
        .collect()
}

/// A result of `proc.run` as a trace keeps it: stdout and stderr that hold a secret of the
/// call as their SHA-256.
pub fn journal_result(result: &Value, secrets: &[String]) -> Value {
    if secrets.is_empty() {
        return result.clone();
    }
    match result {
        Value::Ok(t) => match &**t {
            Value::Tuple(p) if p.len() == 6 => {
                let mut p = p.clone();
                for i in [2, 3] {
                    if let Value::Str(s) = &p[i]
                        && holds(s.as_str(), secrets)
                    {
                        p[i] = crate::journal::redact(&p[i]);
                    }
                }
                Value::Ok(Box::new(Value::Tuple(p)))
            }
            _ => result.clone(),
        },
        _ => result.clone(),
    }
}

/// The part of a call's (journal) arguments that `--fakes` matches on (RFC 0011, Appendix A):
/// the program and its arguments.
pub fn fakes_key(args: &[Value]) -> Vec<Value> {
    args.iter().take(2).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_absolute_paths_or_bare_names() {
        // An absolute path in the platform's own form. On Windows `/usr/bin/env` has no drive,
        // so it depends on the current drive and is refused like any relative path.
        #[cfg(unix)]
        assert_eq!(program_kind("/usr/bin/env"), Ok(true));
        #[cfg(windows)]
        {
            assert_eq!(program_kind(r"C:\Windows\System32\cmd.exe"), Ok(true));
            assert!(program_kind("/usr/bin/env").is_err());
        }
        assert_eq!(program_kind("git"), Ok(false));
        for bad in ["", "./tool", "bin/tool", ".", "..", "a\0b"] {
            assert!(program_kind(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn path_lookup_skips_relative_and_empty_entries() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/stdproc-path");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let tool = dir.join("bin").join("drics-tool");
        std::fs::write(&tool, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // The lists are joined with the platform's separator (`:`, or `;` on Windows), as
        // `PATH` is.
        let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/stdproc-path/nonexistent");
        let abs = std::env::join_paths([missing, dir.join("bin")]).unwrap();
        assert_eq!(find_on_path("drics-tool", Some(&abs)), Some(tool.clone()));
        // A relative entry (`bin`, `.`) or an empty one never answers.
        let rel = std::env::join_paths(["bin", ".", "", ""]).unwrap();
        assert_eq!(find_on_path("drics-tool", Some(&rel)), None);
        // A file that is not executable is passed over.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(find_on_path("drics-tool", Some(&abs)), None);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn secret_names_and_redaction() {
        for n in [
            "API_KEY",
            "GITHUB_TOKEN",
            "db_password",
            "AWS_SECRET_ACCESS_KEY",
            "SESSION",
        ] {
            assert!(secret_name(n), "{n}");
        }
        for n in ["PATH", "HOME", "LANG", "PWD", "COLUMNS"] {
            assert!(!secret_name(n), "{n}");
        }
        let args = vec![
            str_val("tool"),
            Value::List(Arc::new(vec![str_val("--token=hunter2"), str_val("plain")])),
            Value::List(Arc::new(vec![
                Value::Tuple(vec![str_val("API_KEY"), str_val("k-123")]),
                Value::Tuple(vec![str_val("MODE"), str_val("fast")]),
            ])),
            Value::Bool(false),
            Value::None,
            Value::Bytes(b"hunter2\n".to_vec().into()),
            Value::Int(1000),
            Value::Int(100),
            Value::List(Arc::new(vec![str_val("hunter2")])),
        ];
        let kept = journal_args(&args);
        let text: String = kept.iter().map(crate::json::value_to_json).collect();
        assert!(!text.contains("hunter2"), "{text}");
        assert!(!text.contains("k-123"), "{text}");
        assert!(text.contains("plain") && text.contains("fast"), "{text}");
        let secrets = secrets_of("__proc_run", &args);
        let out = output_value(Ok(Output {
            code: 0,
            signal: None,
            stdout: b"token is k-123\n".to_vec(),
            stderr: b"fine\n".to_vec(),
            timed_out: false,
        }));
        let r = crate::json::value_to_json(&journal_result(&out, &secrets));
        assert!(!r.contains("k-123") && r.contains("fine"), "{r}");
    }
}
