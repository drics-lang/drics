//! `drics build --target wasi` (0.9.29, RFC 0010 1.5, route 1): Drics to WebAssembly through C,
//! with zig cc (or DRICS_WASI_CC), run with wasmtime. Each program runs on the VM (`drics run`)
//! too, and both must print the same, to stdout and stderr, and exit with the same code.
//! These tests need zig and wasmtime on the PATH and a `drics` built with the
//! `wasm32-wasip1` Rust target; the native fuzzer's DRICS_FUZZ_WASM=1 compares random programs.

use std::path::{Path, PathBuf};
use std::process::Command;

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wasm")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn drics(args: &[&str], cwd: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

/// What a run printed and how it ended.
type Shown = (Option<i32>, String, String);

fn shown(o: &std::process::Output) -> Shown {
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// Builds `src` with `--target wasi`, runs it with wasmtime and on the VM, and returns both.
fn both(name: &str, src: &str) -> (Shown, Shown) {
    let d = dir(name);
    std::fs::write(d.join("app.drc"), src).unwrap();
    let b = drics(&["build", "app.drc", "--target", "wasi"], &d);
    assert!(
        b.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&b.stderr)
    );
    let built = String::from_utf8_lossy(&b.stderr);
    assert!(
        built.starts_with("built app.wasm (WebAssembly, WASI 0.1; -O2, with "),
        "{built}"
    );
    let wasm = Command::new("wasmtime")
        .args(["run", "-W", "exceptions=y", "app.wasm"])
        .current_dir(&d)
        .output()
        .expect("wasmtime is on the PATH");
    let vm = drics(&["run", "app.drc"], &d);
    (shown(&wasm), shown(&vm))
}

#[test]
fn a_program_built_for_wasi_prints_what_the_vm_prints() {
    let (wasm, vm) = both(
        "agree",
        r#"type Item { name: Str, qty: Int }

enum Shape { Circle(Float), Rect(Float, Float) }

fn area(s: Shape) -> Float {
    match s {
        Circle(r) => 3.0 * r * r,
        Rect(w, h) => w * h,
    }
}

fn depth(n: Int) -> Int {
    if n == 0 { 0 } else { 1 + depth(n - 1) }
}

fn main() uses Io {
    let items = [Item { name: "a", qty: 2 }, Item { name: "b", qty: 5 }]
    let mut m: Map<Str, Int> = Map()
    for i in items {
        m[i.name] = i.qty * 10
    }
    print("${m} ${area(Rect(2.0, 3.5))} ${area(Circle(1.0))}")
    print("${big(4611686018427387904) * big(8)} ${[3, 1, 2].sort()}")
    print("deep ${depth(9000)}")
}
"#,
    );
    assert_eq!(wasm, vm);
    assert_eq!(wasm.0, Some(0));
    assert!(wasm.1.contains("deep 9000"), "{}", wasm.1);
}

#[test]
fn a_contract_that_fails_while_it_is_checked_is_reported_the_same_in_wasi() {
    // The run-time library reaches the contract's own report with setjmp and longjmp, which
    // WebAssembly runs as exceptions.
    let (wasm, vm) = both(
        "contract",
        "fn first(xs: List<Int>) -> Int\n    requires xs[0] > 0\n{\n    xs[0]\n}\n\n\
         fn main() uses Io {\n    print(\"ok ${first([3])}\")\n    print(\"bad ${first([])}\")\n}\n",
    );
    assert_eq!(wasm, vm);
    assert_eq!(wasm.0, Some(1));
    assert!(
        wasm.2.contains("error[R001]") && wasm.2.contains("error[R005]"),
        "{}",
        wasm.2
    );
}

#[test]
fn an_unknown_target_is_named_with_the_targets_there_are() {
    let d = dir("unknown");
    std::fs::write(d.join("app.drc"), "fn main() uses Io {\n    print(1)\n}\n").unwrap();
    let o = drics(&["build", "app.drc", "--target", "web"], &d);
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.starts_with(
            "error: unknown target `web`: the targets are `native` (the default) and `wasi`"
        ),
        "{err}"
    );
}

#[test]
fn without_a_webassembly_c_compiler_the_build_says_what_to_install() {
    let d = dir("nocc");
    std::fs::write(d.join("app.drc"), "fn main() uses Io {\n    print(1)\n}\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(["build", "app.drc", "--target", "wasi"])
        .env("DRICS_WASI_CC", "no-such-compiler-here")
        .current_dir(&d)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("error[E650]")
            && err.contains("needs a C compiler for WebAssembly")
            && err.contains("install zig"),
        "{err}"
    );
}
