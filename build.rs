//! Builds `drics_rt`, the static library that `drics build` links into every native binary
//! (RFC 0010, Section 5.2 and open question 4): `src/text.rs`, `src/bigint.rs` and
//! `src/rt.rs`, the interpreter's own text and BigInt code and its C interface, compiled by the same `rustc` that
//! builds `drics`, with `std` only and no crate, as `--crate-type staticlib` with
//! `panic=abort`. The library goes to `OUT_DIR/libdrics_rt.a`, and `DRICS_RT_LIB` names it
//! for `include_bytes!` in `native.rs`: `drics` carries the library's bytes, not its path,
//! and writes them out on first use (0.9.25, G3 row 9a, reproducible builds).
//!
//! The library is built with `--remap-path-prefix`, so that the paths of its sources (in the
//! panic locations a `panic=abort` library keeps) are `drics/src/...` and `drics-out/...`
//! wherever the tree and `OUT_DIR` are. The `drics` crate's own paths are relative already;
//! docs/RELEASE.md gives the `RUSTFLAGS` that map the vendored crates' absolute paths.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let src =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it")).join("src");
    println!("cargo:rerun-if-changed=src/text.rs");
    println!("cargo:rerun-if-changed=src/rt.rs");
    println!("cargo:rerun-if-changed=src/bigint.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let root = out.join("drics_rt.rs");
    let path = |f: &str| src.join(f).display().to_string().replace('\\', "/");
    std::fs::write(
        &root,
        format!(
            "//! drics_rt, made by build.rs.\n#[path = {:?}]\npub mod text;\n#[path = {:?}]\npub mod bigint;\n#[path = {:?}]\npub mod rt;\n",
            path("text.rs"),
            path("bigint.rs"),
            path("rt.rs")
        ),
    )
    .expect("OUT_DIR is writable");
    let lib = out.join("libdrics_rt.a");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut cmd = Command::new(&rustc);
    cmd.args([
        "--edition=2024",
        "--crate-type=staticlib",
        "--crate-name=drics_rt",
        "-Cpanic=abort",
        "-Copt-level=2",
        "-Cdebuginfo=0",
        "--cap-lints=allow",
    ])
    .arg(remap(&src, "drics/src"))
    .arg(remap(&out, "drics-out"))
    .arg("-o")
    .arg(&lib)
    .arg(&root);
    if let (Ok(target), Ok(host)) = (std::env::var("TARGET"), std::env::var("HOST"))
        && target != host
    {
        cmd.args(["--target", &target]);
    }
    let status = cmd.status().expect("rustc runs");
    assert!(status.success(), "building drics_rt failed");
    println!("cargo:rustc-env=DRICS_RT_LIB={}", lib.display());
    wasi_runtime(&rustc, &src, &out, &root);
}

/// The same library for `drics build --target wasi` (0.9.29): built for `wasm32-wasip1` when
/// that target's standard library is installed (`rustup target add wasm32-wasip1`), and
/// otherwise an empty file, which `drics build --target wasi` reports as E654.
fn wasi_runtime(
    rustc: &std::ffi::OsStr,
    src: &std::path::Path,
    out: &std::path::Path,
    root: &std::path::Path,
) {
    const TARGET: &str = "wasm32-wasip1";
    let lib = out.join("libdrics_rt_wasi.a");
    let installed = Command::new(rustc)
        .args(["--print", "target-libdir", "--target", TARGET])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .is_some_and(|d| d.is_dir());
    let built = installed
        && Command::new(rustc)
            .args([
                "--edition=2024",
                "--crate-type=staticlib",
                "--crate-name=drics_rt",
                "-Cpanic=abort",
                "-Copt-level=2",
                "-Cdebuginfo=0",
                "--cap-lints=allow",
                "--target",
                TARGET,
            ])
            .arg(remap(src, "drics/src"))
            .arg(remap(out, "drics-out"))
            .arg("-o")
            .arg(&lib)
            .arg(root)
            .status()
            .is_ok_and(|s| s.success());
    if !built {
        std::fs::write(&lib, b"").expect("OUT_DIR is writable");
    }
    println!("cargo:rustc-env=DRICS_RT_WASI_LIB={}", lib.display());
}

/// `--remap-path-prefix=FROM=TO`, with `FROM` as rustc sees the path.
fn remap(from: &std::path::Path, to: &str) -> String {
    format!("--remap-path-prefix={}={to}", from.display())
}
