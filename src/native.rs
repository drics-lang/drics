//! `drics build` (RFC 0010, stage 3, an early stage): compiles a program to a native binary by
//! emitting C (`interp::emit_c`) and running the system C compiler as a subprocess, the way
//! `drics check --prove` runs z3. No crate is added, and `drics run` is unchanged.
//!
//! The compiler is `DRICS_CC` when set (a command, such as `gcc-14` or `zig cc`), else the
//! first of `cc`, `gcc`, `clang` and `zig cc` found on the PATH.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use crate::diag::{Diag, render_human};

/// A C compiler: the program and the arguments before ours (`zig` and `cc`).
#[derive(Debug, Clone)]
pub struct Compiler {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// How the user named it: `cc`, `zig cc`, or DRICS_CC's value.
    pub name: String,
}

/// The optimization levels `drics build` passes on.
pub const OPT_LEVELS: [&str; 4] = ["-O0", "-O1", "-O2", "-O3"];

/// How to install a C compiler, for E650.
const INSTALL: &str = "install a C compiler: on Debian or Ubuntu `sudo apt install gcc`, on Fedora \
`sudo dnf install gcc`, on Arch `sudo pacman -S gcc`, on Alpine `apk add gcc musl-dev`, on macOS \
`xcode-select --install`, on Windows MinGW-w64 or `zig` (https://ziglang.org); or set DRICS_CC to \
the compiler to use. `drics run` needs no C compiler";

/// E650: no C compiler. `tried` says where `drics build` looked.
pub fn no_compiler(tried: &str) -> Diag {
    Diag::error(
        "E650",
        format!("`drics build` needs a C compiler, and none was found ({tried})"),
        0,
    )
    .with_fix(INSTALL)
}

/// An executable named `name` on the PATH, or at `name` itself when it is a path.
fn which(name: &str) -> Option<PathBuf> {
    let is_exe = |p: &Path| -> bool {
        let Ok(m) = std::fs::metadata(p) else {
            return false;
        };
        if !m.is_file() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            m.permissions().mode() & 0o111 != 0
        }
        #[cfg(not(unix))]
        {
            true
        }
    };
    if name.contains('/') || name.contains('\\') {
        let p = PathBuf::from(name);
        return is_exe(&p).then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in ["", ".exe"] {
            let p = dir.join(format!("{name}{ext}"));
            if is_exe(&p) {
                return Some(p);
            }
        }
    }
    None
}

/// The C compiler to use: DRICS_CC, else `cc`, `gcc`, `clang`, then `zig cc`.
pub fn find_compiler() -> Result<Compiler, Diag> {
    if let Some(v) = std::env::var_os("DRICS_CC") {
        let v = v.to_string_lossy().into_owned();
        let mut words = v.split_whitespace();
        let Some(first) = words.next() else {
            return Err(no_compiler("DRICS_CC is set but empty"));
        };
        return match which(first) {
            Some(program) => Ok(Compiler {
                program,
                args: words.map(String::from).collect(),
                name: v.trim().to_string(),
            }),
            None => Err(no_compiler(&format!(
                "DRICS_CC is `{}`, and `{first}` is not a program on the PATH",
                v.trim()
            ))),
        };
    }
    for name in ["cc", "gcc", "clang"] {
        if let Some(program) = which(name) {
            return Ok(Compiler {
                program,
                args: vec![],
                name: name.to_string(),
            });
        }
    }
    if let Some(program) = which("zig") {
        return Ok(Compiler {
            program,
            args: vec!["cc".into()],
            name: "zig cc".into(),
        });
    }
    Err(no_compiler(
        "DRICS_CC is not set, and none of cc, gcc, clang and zig is on the PATH",
    ))
}

/// The C compiler of `drics build --target wasi` (0.9.29): `DRICS_WASI_CC` when set (a command
/// that compiles C for `wasm32-wasi`, such as `clang --target=wasm32-wasip1
/// --sysroot=/opt/wasi-sdk/share/wasi-sysroot`), else `zig cc -target wasm32-wasi`, since zig
/// carries the WASI C library. E650 when there is neither.
pub fn find_wasi_compiler() -> Result<Compiler, Diag> {
    if let Some(v) = std::env::var_os("DRICS_WASI_CC") {
        let v = v.to_string_lossy().into_owned();
        let mut words = v.split_whitespace();
        let Some(first) = words.next() else {
            return Err(no_wasi_compiler("DRICS_WASI_CC is set but empty"));
        };
        return match which(first) {
            Some(program) => Ok(Compiler {
                program,
                args: words.map(String::from).collect(),
                name: v.trim().to_string(),
            }),
            None => Err(no_wasi_compiler(&format!(
                "DRICS_WASI_CC is `{}`, and `{first}` is not a program on the PATH",
                v.trim()
            ))),
        };
    }
    match which("zig") {
        Some(program) => Ok(Compiler {
            program,
            args: vec!["cc".into(), "-target".into(), "wasm32-wasi".into()],
            name: "zig cc -target wasm32-wasi".into(),
        }),
        None => Err(no_wasi_compiler(
            "DRICS_WASI_CC is not set, and zig is not on the PATH",
        )),
    }
}

/// E650 for `--target wasi`: no C compiler for WebAssembly.
fn no_wasi_compiler(tried: &str) -> Diag {
    Diag::error(
        "E650",
        format!(
            "`drics build --target wasi` needs a C compiler for WebAssembly, and none was found ({tried})"
        ),
        0,
    )
    .with_fix(
        "install zig (https://ziglang.org; `brew install zig`, `snap install zig --classic` or `winget install zig.zig`), or set DRICS_WASI_CC to clang with a WASI sysroot",
    )
}

/// What `drics build --target wasi` passes the C compiler. `setjmp` and `longjmp`, which the
/// run-time library uses for a contract that fails while it is checked, need WebAssembly's
/// exception handling (the standard `exnref` form, which wasmtime and node run); the stack is
/// 64 MiB, the smallest stack native code gives `main`; `-s` leaves out names.
const WASI_FLAGS: &[&str] = &[
    "-mllvm",
    "-wasm-enable-sjlj",
    "-mllvm",
    "-wasm-use-legacy-eh=false",
    "-mexception-handling",
    "-Wl,-z,stack-size=67108864",
    "-s",
];

impl Compiler {
    /// Compiles the C source `c` into the WebAssembly module `out` (WASI 0.1), at `opt`.
    pub fn compile_wasi(&self, c: &str, out: &Path, opt: &str) -> Result<(), Diag> {
        let rt = wasi_runtime_lib()?;
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args)
            .args([
                "-std=c11",
                opt,
                "-fno-strict-aliasing",
                "-ffp-contract=off",
                "-w",
            ])
            .args(WASI_FLAGS)
            .arg("-o")
            .arg(out)
            .args(["-x", "c", "-", "-x", "none"])
            .arg(&rt)
            .arg("-lm");
        self.run(cmd, c)
    }

    /// The first line of `--version`, recorded in the build's output.
    pub fn version(&self) -> String {
        Command::new(&self.program)
            .args(&self.args)
            .arg("--version")
            .stdin(Stdio::null())
            .output()
            .ok()
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .next()
                    .map(|l| l.trim().to_string())
            })
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| self.name.clone())
    }

    /// Compiles the C source `c` into the executable `out`, at `opt` (one of
    /// `OPT_LEVELS`). E652 when the compiler fails, which is a bug in Drics.
    pub fn compile(&self, c: &str, out: &Path, opt: &str) -> Result<(), Diag> {
        self.compile_with(c, out, opt, false)
    }

    /// `compile`, and with `debug` (`drics build -g`) with `-g`, so the `#line` directives
    /// of the C become the DWARF line table. The working directory is mapped to `.` in the
    /// debug information (`-fdebug-prefix-map`), so the binary does not depend on where it
    /// was built, and the `-S` that strips debug information at link time is left out.
    pub fn compile_with(&self, c: &str, out: &Path, opt: &str, debug: bool) -> Result<(), Diag> {
        let rt = runtime_lib()?;
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args).args([
            "-std=c11",
            opt,
            "-fno-strict-aliasing",
            "-ffp-contract=off",
            "-w",
        ]);
        if debug {
            cmd.arg("-g");
            if let Ok(dir) = std::env::current_dir() {
                cmd.arg(format!("-fdebug-prefix-map={}=.", dir.display()));
            }
        }
        cmd.arg("-o")
            .arg(out)
            .args(["-x", "c", "-", "-x", "none"])
            .arg(&rt)
            .args(
                NATIVE_LIBS
                    .iter()
                    .filter(|a| !debug || !STRIP_DEBUG.contains(a)),
            );
        self.run(cmd, c)
    }

    /// Runs `cmd` with the C source on its standard input; E652 when it fails.
    fn run(&self, mut cmd: Command, c: &str) -> Result<(), Diag> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| failed(&self.name, &format!("it could not be started: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            // A compiler that stops reading early reports why on stderr.
            let _ = stdin.write_all(c.as_bytes());
        }
        let o = child
            .wait_with_output()
            .map_err(|e| failed(&self.name, &e.to_string()))?;
        if o.status.success() {
            return Ok(());
        }
        let err = String::from_utf8_lossy(&o.stderr);
        let first: Vec<&str> = err.lines().take(12).collect();
        Err(failed(&self.name, &first.join("\n")))
    }
}

/// The flag of `NATIVE_LIBS` that strips debug information, left out by `drics build -g`.
const STRIP_DEBUG: &[&str] = &["-Wl,-S"];

/// What `drics_rt` (a Rust static library) needs from the system, after it on the command line.
/// `-S` leaves out the debug information of Rust's standard library, which is most of the size
/// of a binary that uses the library; only `drics build -g` keeps debug information.
#[cfg(target_os = "macos")]
const NATIVE_LIBS: &[&str] = &["-Wl,-dead_strip", "-Wl,-S", "-lm", "-lpthread", "-lc"];
#[cfg(not(target_os = "macos"))]
const NATIVE_LIBS: &[&str] = &[
    "-Wl,--gc-sections",
    "-Wl,-S",
    "-pthread",
    "-lgcc_s",
    "-lutil",
    "-lrt",
    "-lpthread",
    "-lm",
    "-ldl",
    "-lc",
];

/// `libdrics_rt.a`, the run-time library every native binary links (build.rs), as bytes
/// inside `drics` itself (0.9.25, G3 row 9a). Before, `drics` held the absolute path where
/// cargo had built it, so two builds in two directories made two different binaries.
static RUNTIME: &[u8] = include_bytes!(env!("DRICS_RT_LIB"));

/// The same library built for `wasm32-wasip1`, for `drics build --target wasi` (0.9.29);
/// empty when this `drics` was built without that Rust target (build.rs).
static RUNTIME_WASI: &[u8] = include_bytes!(env!("DRICS_RT_WASI_LIB"));

/// The SHA-256 of `RUNTIME`, in hex, computed once.
pub fn runtime_sha256() -> &'static str {
    static HEX: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HEX.get_or_init(|| sha256_hex(RUNTIME))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, bytes);
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The directory `drics build` writes its run-time library to: `DRICS_CACHE_DIR`, else
/// `$XDG_CACHE_HOME/drics`, else `$HOME/.cache/drics`, else the system's temporary
/// directory; inside it, one directory per version and library.
pub fn runtime_cache_dir() -> PathBuf {
    let base = std::env::var_os("DRICS_CACHE_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("XDG_CACHE_HOME")
                .filter(|v| !v.is_empty())
                .map(|d| PathBuf::from(d).join("drics"))
        })
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".cache").join("drics"))
        })
        .unwrap_or_else(|| std::env::temp_dir().join("drics-cache"));
    base.join(format!(
        "rt-{}-{}",
        env!("CARGO_PKG_VERSION"),
        &runtime_sha256()[..16]
    ))
}

/// `libdrics_rt.a`, the run-time library every native binary links: `DRICS_RT` when set,
/// else the copy that `drics` carries, written to `runtime_cache_dir()` on first use and
/// checked against its SHA-256 at each use (a damaged or changed file is written again).
/// So `drics build` works from any directory, and from a `drics` copied anywhere on its
/// own (a frozen copy in `bench/timers/bin/`). E653 when it cannot be written.
pub fn runtime_lib() -> Result<PathBuf, Diag> {
    let mut notes = vec![];
    if let Some(p) = std::env::var_os("DRICS_RT") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Ok(p);
        }
        notes.push(format!(
            "`DRICS_RT` is `{}`, which is not a file",
            p.display()
        ));
    }
    runtime_lib_at(&runtime_cache_dir(), notes)
}

/// `runtime_lib` with the cache in `dir`: the library there if it is whole, else written
/// there. Public for the test that many threads at once each get a whole library.
pub fn runtime_lib_in(dir: &std::path::Path) -> Result<PathBuf, Diag> {
    runtime_lib_at(dir, vec![])
}

fn runtime_lib_at(dir: &std::path::Path, notes: Vec<String>) -> Result<PathBuf, Diag> {
    library_at(dir, "libdrics_rt.a", RUNTIME, runtime_sha256(), notes)
}

/// `libdrics_rt_wasi.a`, the run-time library of `drics build --target wasi`, written next to
/// the native one (the cache directory is named after the native library's hash, and both
/// come from the same build of `drics`). E654 when this `drics` carries none.
pub fn wasi_runtime_lib() -> Result<PathBuf, Diag> {
    if RUNTIME_WASI.is_empty() {
        return Err(Diag::error(
            "E654",
            "this `drics` was built without the WebAssembly run-time library, so `drics build --target wasi` cannot link",
            0,
        )
        .with_fix(
            "build `drics` again after `rustup target add wasm32-wasip1`, or use a release of `drics` that has it",
        ));
    }
    static HEX: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let sha = HEX.get_or_init(|| sha256_hex(RUNTIME_WASI));
    library_at(
        &runtime_cache_dir(),
        "libdrics_rt_wasi.a",
        RUNTIME_WASI,
        sha,
        vec![],
    )
}

/// The library `bytes` as `dir/name`: the file there if its SHA-256 is `sha`, else written.
fn library_at(
    dir: &std::path::Path,
    name: &str,
    bytes: &[u8],
    sha: &str,
    mut notes: Vec<String>,
) -> Result<PathBuf, Diag> {
    let path = dir.join(name);
    if std::fs::read(&path).is_ok_and(|b| sha256_hex(&b) == sha) {
        return Ok(path);
    }
    // Written under a name of its own, then renamed, so that builds running at the same
    // time never link a half-written library: the process id for other processes, and a
    // counter for other threads of this one (tests, `drics lsp`, `drics mcp`; 0.9.26).
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!("{name}.{}.{n}.tmp", std::process::id()));
    let written = std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&tmp, bytes))
        .and_then(|()| std::fs::rename(&tmp, &path));
    match written {
        Ok(()) => Ok(path),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            notes.push(format!(
                "it could not write its own copy to `{}`: {e}",
                path.display()
            ));
            let mut d = Diag::error(
                "E653",
                format!("`drics build` cannot find its run-time library, `{name}`"),
                0,
            );
            for n in notes {
                d = d.with_note(n);
            }
            Err(d.with_fix(
                "set DRICS_CACHE_DIR to a directory `drics` may write to, or DRICS_RT to the \
                 path of a `libdrics_rt.a` of this version",
            ))
        }
    }
}

/// E652: the C compiler did not compile what `drics build` made.
fn failed(name: &str, why: &str) -> Diag {
    let mut d = Diag::error(
        "E652",
        format!("the C compiler `{name}` failed on the C that `drics build` made: this is a bug in Drics"),
        0,
    )
    .with_fix(
        "please report it with the program; `drics run` runs the program meanwhile, and \
         `drics build --emit-c` writes the C for the report",
    );
    if !why.trim().is_empty() {
        d = d.with_note(format!("the compiler said: {}", why.trim()));
    }
    d
}

/// A diagnostic that has no place in the source, as main.rs prints them (E444, E445).
fn print_cli(d: &Diag) {
    let mut s = format!("error[{}]: {}\n --> drics build\n", d.code, d.msg);
    for n in &d.notes {
        s.push_str(&format!("  = note: {n}\n"));
    }
    if let Some(f) = &d.fix {
        s.push_str(&format!("  = fix: {f}\n"));
    }
    eprint!("{s}");
}

/// `drics build <file.drc> [-o OUT] [-O0..-O3] [-g] [--release] [--emit-c] [--target native|wasi]`. `-g` (0.9.23)
/// adds `#line` directives to the C and builds with the C compiler's `-g`, so gdb, lldb and
/// perf show `.drc` files and lines. `args` are the
/// words after `build`. `--release` is the release profile of contracts (RFC 0010, Section
/// 3.2, Q7): only the `requires` of public functions are checked, and no `ensures`; the
/// default, debug, checks every contract, as `drics run` does.
pub fn command(args: &[&str], emit_c: bool, release: bool, locked: bool, usage: &str) -> ExitCode {
    let mut path = None;
    let mut out = None;
    let mut opt = "-O2";
    let mut debug = false;
    let mut wasi = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "-o" => match it.next() {
                Some(o) => out = Some(o.to_string()),
                None => {
                    eprintln!("error: -o needs a value\n\n{usage}");
                    return ExitCode::from(2);
                }
            },
            o if OPT_LEVELS.contains(&o) => opt = o,
            "-g" => debug = true,
            "--target" => match it.next() {
                Some(&"wasi") => wasi = true,
                Some(&"native") => wasi = false,
                Some(t) => {
                    eprintln!(
                        "error: unknown target `{t}`: the targets are `native` (the default) and `wasi`\n\n{usage}"
                    );
                    return ExitCode::from(2);
                }
                None => {
                    eprintln!("error: --target needs a value: `native` or `wasi`\n\n{usage}");
                    return ExitCode::from(2);
                }
            },
            o if o.starts_with('-') && o.len() > 1 => {
                eprintln!("error: unknown option `{o}`\n\n{usage}");
                return ExitCode::from(2);
            }
            p if path.is_none() => path = Some(p.to_string()),
            _ => {
                eprintln!("error: `drics build` takes one file\n\n{usage}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(path) = path else {
        eprintln!("{usage}");
        return ExitCode::from(2);
    };
    if let Err(e) = std::fs::read_to_string(&path) {
        eprintln!("error: cannot read {path}: {e}");
        return ExitCode::from(2);
    }
    let loaded = match crate::modules::load(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let lock = loaded.lock;
    let (file, prog, diags) = (loaded.file, loaded.prog, loaded.diags);
    if !diags.iter().any(|d| d.is_error()) {
        match crate::lock::settle(lock.as_ref(), locked) {
            Ok(Some(msg)) => eprintln!("{msg}"),
            Ok(None) => {}
            Err(d) => {
                eprintln!("error[{}]: {}", d.code, d.msg);
                if let Some(f) = &d.fix {
                    eprintln!("  = fix: {f}");
                }
                return ExitCode::FAILURE;
            }
        }
    }
    let report = |ds: &[Diag]| {
        if !ds.is_empty() {
            let text: Vec<String> = ds.iter().map(|d| render_human(d, &file)).collect();
            eprintln!("{}", text.join("\n"));
        }
    };
    report(&diags);
    let Some(mut prog) = prog.filter(|_| !diags.iter().any(|d| d.is_error())) else {
        return ExitCode::FAILURE;
    };
    // Native code runs std.json's Drics reference: the Rust fast path is not linked into
    // `drics_rt` (stdjson.rs).
    crate::stdjson::use_reference(&mut prog);
    let c = match crate::interp::emit_c_with(&prog, &file, release, debug) {
        Ok(c) => c,
        Err(d) => {
            report(&[d]);
            return ExitCode::FAILURE;
        }
    };
    let stem = path.strip_suffix(".drc").unwrap_or(&path).to_string();
    if emit_c {
        let out = out.unwrap_or(format!("{stem}.c"));
        if let Err(e) = std::fs::write(&out, c) {
            eprintln!("error: cannot write {out}: {e}");
            return ExitCode::from(2);
        }
        eprintln!("wrote {out} (C, from `drics build`)");
        return ExitCode::SUCCESS;
    }
    if wasi {
        if debug {
            eprintln!("error: `-g` is not supported with `--target wasi` yet\n\n{usage}");
            return ExitCode::from(2);
        }
        let out = out.unwrap_or(format!("{stem}.wasm"));
        let cc = match find_wasi_compiler() {
            Ok(cc) => cc,
            Err(d) => {
                print_cli(&d);
                return ExitCode::from(2);
            }
        };
        if let Err(d) = cc.compile_wasi(&c, Path::new(&out), opt) {
            print_cli(&d);
            return ExitCode::from(2);
        }
        eprintln!(
            "built {out} (WebAssembly, WASI 0.1; {opt}, with {})",
            cc.version()
        );
        return ExitCode::SUCCESS;
    }
    let out = out.unwrap_or(if cfg!(windows) {
        format!("{stem}.exe")
    } else if stem == path {
        format!("{stem}.out")
    } else {
        stem
    });
    let cc = match find_compiler() {
        Ok(cc) => cc,
        Err(d) => {
            print_cli(&d);
            return ExitCode::from(2);
        }
    };
    if let Err(d) = cc.compile_with(&c, Path::new(&out), opt, debug) {
        print_cli(&d);
        return ExitCode::from(2);
    }
    let g = if debug { ", -g" } else { "" };
    eprintln!("built {out} (native; {opt}{g}, with {})", cc.version());
    ExitCode::SUCCESS
}
