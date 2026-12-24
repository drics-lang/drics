//! The second wall for every run of `drics mcp` (RFC 0012, B.2, security model 3):
//! each run is a child process of the `drics` binary itself, with a time limit, an
//! output limit, an address-space limit, an empty environment and, on Linux when
//! bubblewrap is installed, no network and no files outside the server's root.
//!
//! Why bubblewrap: the Rust standard library has no `unshare(2)`, `landlock_*(2)` or
//! `seccomp(2)`, and the project takes no crates (not even `libc`). A plain
//! `unshare --net` needs unprivileged user namespaces, which many distributions turn
//! off or restrict (Ubuntu since 24.04); `bwrap` is built for exactly this and works
//! there. Where neither is possible, the server says so when it starts and in every
//! result (`"os_sandbox"`), and the effect check (the first wall) still holds.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The interpreter reserves 2 GiB of stack for deep recursion (`interp.rs`,
/// `STACK_BYTES`), and since 0.9.15 every command runs on a thread with 256 MiB of stack
/// (`main.rs`, `CLI_STACK_BYTES`, for the deepest syntax tree the parser makes); both count
/// towards an address-space limit although they are mostly never touched. The limit is
/// those plus 512 MiB, as before.
pub const MEMORY_KB: u64 = (2048 + 256 + 512) * 1024;

/// The OS layer: bubblewrap, or none and why.
#[derive(Debug, Clone)]
pub enum Wall {
    Bwrap(PathBuf),
    Off(String),
}

impl Wall {
    /// Finds `bwrap` and checks that it can really start the server's binary with the
    /// options every run uses (it cannot in some containers).
    pub fn detect(exe: &Path, root: &Path) -> Wall {
        if !cfg!(target_os = "linux") {
            return Wall::Off(
                "the OS sandbox is built for Linux only (bubblewrap); here only the effect check and the limits apply".into(),
            );
        }
        let Some(bwrap) = on_path("bwrap") else {
            return Wall::Off(
                "`bwrap` (bubblewrap) is not installed, so runs have no network and file isolation from the OS; install bubblewrap for the second wall".into(),
            );
        };
        let wall = Wall::Bwrap(bwrap);
        let probe = Job {
            exe,
            root,
            writable: false,
            extra_ro: &[],
            wall: &wall,
        };
        let mut cmd = probe.command(&["version".to_string()], &[]);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match cmd.status() {
            Ok(s) if s.success() => wall,
            _ => Wall::Off(
                "`bwrap` is installed but cannot create a sandbox here (user namespaces may be disabled); runs have no OS isolation".into(),
            ),
        }
    }

    /// For the start message and every run result.
    pub fn describe(&self) -> String {
        match self {
            Wall::Bwrap(_) => {
                "bubblewrap: no network, only the root and the system's read-only files visible, an empty environment".into()
            }
            Wall::Off(why) => format!("none: {why}"),
        }
    }

    pub fn on(&self) -> bool {
        matches!(self, Wall::Bwrap(_))
    }
}

/// The first `name` on PATH.
pub fn on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// The limits of one run.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    /// Bytes kept of each of stdout and stderr; more stops the run.
    pub output: usize,
}

/// What a run gave back.
#[derive(Debug, Default)]
pub struct Outcome {
    pub stdout: String,
    pub stderr: String,
    /// None when the process was killed or ended by a signal.
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub truncated: bool,
    pub elapsed_ms: u128,
}

/// One child process to start.
pub struct Job<'a> {
    pub exe: &'a Path,
    pub root: &'a Path,
    /// The root is mounted writable (`drics mcp --write`).
    pub writable: bool,
    /// More files the child may read, such as z3.
    pub extra_ro: &'a [PathBuf],
    pub wall: &'a Wall,
}

impl Job<'_> {
    fn command(&self, args: &[String], env: &[(&str, String)]) -> Command {
        let mut argv: Vec<String> = vec![];
        if let Wall::Bwrap(b) = self.wall {
            argv.push(b.display().to_string());
            for a in [
                "--unshare-all",
                "--die-with-parent",
                "--new-session",
                "--cap-drop",
                "ALL",
            ] {
                argv.push(a.into());
            }
            for d in ["/usr", "/lib", "/lib64", "/lib32", "/bin", "/sbin"] {
                argv.extend(["--ro-bind-try".into(), d.into(), d.into()]);
            }
            argv.extend([
                "--ro-bind-try".into(),
                "/etc/ld.so.cache".into(),
                "/etc/ld.so.cache".into(),
            ]);
            argv.extend(["--proc".into(), "/proc".into()]);
            argv.extend(["--dev".into(), "/dev".into()]);
            argv.extend(["--tmpfs".into(), "/tmp".into()]);
            let root = self.root.display().to_string();
            let bind = if self.writable { "--bind" } else { "--ro-bind" };
            argv.extend([bind.into(), root.clone(), root.clone()]);
            // After the root, so that the binary stays read-only even inside it.
            let exe = self.exe.display().to_string();
            argv.extend(["--ro-bind".into(), exe.clone(), exe]);
            for p in self.extra_ro {
                let p = p.display().to_string();
                argv.extend(["--ro-bind-try".into(), p.clone(), p]);
            }
            argv.extend(["--chdir".into(), root, "--".into()]);
        }
        argv.push(self.exe.display().to_string());
        argv.extend(args.iter().cloned());
        // The address-space limit, through the shell's `ulimit`, since std cannot call
        // setrlimit. Without /bin/sh the run has the other limits only.
        let mut cmd = if cfg!(unix) && Path::new("/bin/sh").is_file() {
            let mut c = Command::new("/bin/sh");
            c.arg("-c")
                .arg(format!("ulimit -v {MEMORY_KB} 2>/dev/null; exec \"$@\""))
                .arg("sh")
                .args(&argv);
            c
        } else {
            let mut c = Command::new(&argv[0]);
            c.args(&argv[1..]);
            c
        };
        cmd.current_dir(self.root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin");
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd
    }

    /// Runs `drics ARGS...`, and kills it at the time limit or when an output stream
    /// grows past the output limit.
    pub fn run(
        &self,
        args: &[String],
        env: &[(&str, String)],
        limits: Limits,
    ) -> Result<Outcome, String> {
        let mut cmd = self.command(args, env);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let start = Instant::now();
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("cannot start the child process: {e}"))?;
        let over = Arc::new(AtomicBool::new(false));
        let out = reader(child.stdout.take(), limits.output, &over);
        let err = reader(child.stderr.take(), limits.output, &over);
        let mut o = Outcome::default();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) => {}
                Err(_) => break None,
            }
            if start.elapsed() >= limits.time {
                o.timed_out = true;
            }
            if over.load(Ordering::SeqCst) {
                o.truncated = true;
            }
            if o.timed_out || o.truncated {
                let _ = child.kill();
                break child.wait().ok();
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        o.elapsed_ms = start.elapsed().as_millis();
        let (so, t1) = out.finish();
        let (se, t2) = err.finish();
        o.truncated |= t1 || t2;
        // A child whose output was cut may have ended by itself, before the kill: `drics`
        // ends quietly with status 0 when its stdout is closed. It did not finish its work.
        o.exit_code = if o.timed_out || o.truncated {
            None
        } else {
            status.and_then(|s| s.code())
        };
        o.stdout = so;
        o.stderr = se;
        Ok(o)
    }
}

/// A thread reading one pipe into a buffer of at most `limit` bytes.
struct Reader {
    buf: Arc<Mutex<(Vec<u8>, bool)>>,
    done: Arc<AtomicBool>,
}

fn reader(
    pipe: Option<impl Read + Send + 'static>,
    limit: usize,
    over: &Arc<AtomicBool>,
) -> Reader {
    let buf = Arc::new(Mutex::new((Vec::new(), false)));
    let done = Arc::new(AtomicBool::new(false));
    let (b, d, over) = (buf.clone(), done.clone(), over.clone());
    std::thread::spawn(move || {
        if let Some(mut p) = pipe {
            let mut chunk = [0u8; 8192];
            loop {
                match p.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let mut g = b.lock().unwrap_or_else(|e| e.into_inner());
                        let room = limit.saturating_sub(g.0.len());
                        if n > room {
                            g.0.extend_from_slice(&chunk[..room]);
                            g.1 = true;
                            over.store(true, Ordering::SeqCst);
                            break;
                        }
                        g.0.extend_from_slice(&chunk[..n]);
                    }
                }
            }
        }
        d.store(true, Ordering::SeqCst);
    });
    Reader { buf, done }
}

impl Reader {
    /// The text read, and whether it was cut. Waits briefly for the pipe to close,
    /// since a grandchild could keep it open.
    fn finish(self) -> (String, bool) {
        let until = Instant::now() + Duration::from_millis(500);
        while !self.done.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        let g = self.buf.lock().unwrap_or_else(|e| e.into_inner());
        (String::from_utf8_lossy(&g.0).into_owned(), g.1)
    }
}
