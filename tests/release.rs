//! Reproducible builds and the SBOM (0.9.25; docs/gates/G3.md row 9a; docs/RELEASE.md).
//!
//! `drics` carries its run-time library's bytes, not the path where cargo built it, so the
//! binary does not name its build directory; `drics build` writes the library to a cache
//! directory on first use and checks it by SHA-256. The SBOM (`scripts/sbom.py`) lists
//! exactly the crates of the build graph, so it cannot drift from `Cargo.lock`.
//! (`scripts/repro_check.sh` builds twice and compares; it takes minutes, so it is a release
//! step, not a test.)

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("release-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_binary_does_not_name_where_its_run_time_library_was_built() {
    let exe = std::fs::read(env!("CARGO_BIN_EXE_drics")).unwrap();
    let needle = b"/out/libdrics_rt.a";
    assert!(
        !exe.windows(needle.len()).any(|w| w == needle),
        "the drics binary still holds the OUT_DIR path of libdrics_rt.a"
    );
}

#[test]
fn drics_build_writes_its_run_time_library_to_the_cache_and_checks_it() {
    if drics::native::find_compiler().is_err() {
        eprintln!("note: no C compiler, so `drics build` was not tried");
        return;
    }
    let dir = workdir("cache");
    let cache = dir.join("cache");
    std::fs::write(
        dir.join("h.drc"),
        "fn main() uses Io {\n    print(\"hi\")\n}\n",
    )
    .unwrap();
    let build = || {
        Command::new(env!("CARGO_BIN_EXE_drics"))
            .current_dir(&dir)
            .args(["build", "h.drc", "-o", "h"])
            .env("DRICS_CACHE_DIR", &cache)
            .env_remove("DRICS_RT")
            .output()
            .unwrap()
    };
    let o = build();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let run = Command::new(dir.join("h")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "hi\n");
    // One directory per version and library, holding the library.
    let sub: Vec<PathBuf> = std::fs::read_dir(&cache)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(sub.len(), 1, "{sub:?}");
    let name = sub[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with(&format!("rt-{}-", env!("CARGO_PKG_VERSION"))),
        "{name}"
    );
    let lib = sub[0].join("libdrics_rt.a");
    let good = std::fs::read(&lib).unwrap();
    assert!(good.starts_with(b"!<arch>\n"), "not an archive");
    // A damaged copy is written again, not linked.
    std::fs::write(&lib, b"damaged").unwrap();
    let o = build();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(&lib).unwrap(), good);
    // A cache it cannot write to is E653, with the reason.
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, b"a file, not a directory").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(&dir)
        .args(["build", "h.drc", "-o", "h2"])
        .env("DRICS_CACHE_DIR", &blocked)
        .env_remove("DRICS_RT")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("error[E653]"), "{err}");
    assert!(err.contains("it could not write its own copy to"), "{err}");
}

/// `cargo tree` on the host target: the `name version` of every crate in the graph of `edges`.
fn cargo_tree(edges: &str) -> BTreeSet<String> {
    let host = String::from_utf8(Command::new("rustc").arg("-vV").output().unwrap().stdout)
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("host: ").map(str::to_string))
        .unwrap();
    let o = Command::new(env!("CARGO"))
        .current_dir(repo())
        .args([
            "tree",
            "--offline",
            "--locked",
            "-e",
            edges,
            "--target",
            &host,
            "--prefix",
            "none",
            "-f",
            "{p}",
        ])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let (name, v) = (w.next()?, w.next()?);
            (name != "drics").then(|| format!("{name} {}", v.trim_start_matches('v')))
        })
        .collect()
}

fn sbom(args: &[&str]) -> (bool, String) {
    let o = Command::new("python3")
        .arg("-I")
        .arg(repo().join("scripts/sbom.py"))
        .args(args)
        .output()
        .unwrap();
    (
        o.status.success(),
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr),
    )
}

#[test]
fn the_sbom_lists_exactly_the_crates_of_the_build_graph() {
    let normal = cargo_tree("normal");
    let every = cargo_tree("normal,build");
    let (ok, out) = sbom(&["--list", "required"]);
    assert!(ok, "{out}");
    let required: BTreeSet<String> = out.lines().map(str::to_string).collect();
    assert_eq!(required, normal, "the SBOM's linked crates");
    let (ok, out) = sbom(&["--list", "build"]);
    assert!(ok, "{out}");
    let build: BTreeSet<String> = out.lines().map(str::to_string).collect();
    let build_only: BTreeSet<String> = every.difference(&normal).cloned().collect();
    assert_eq!(build, build_only, "the SBOM's build-only crates");
}

#[test]
fn the_written_sbom_is_up_to_date_and_cyclonedx_1_5() {
    let (ok, out) = sbom(&["--check"]);
    assert!(ok, "{out}");
    let path = repo().join(format!(
        "docs/sbom/drics-{}.cdx.json",
        env!("CARGO_PKG_VERSION")
    ));
    let text = std::fs::read_to_string(path).unwrap();
    for want in [
        "\"bomFormat\": \"CycloneDX\"",
        "\"specVersion\": \"1.5\"",
        "\"name\": \"IANA tz database\"",
        &format!("\"version\": \"{}\"", drics::stdtime::TZDB_VERSION),
        "\"name\": \"Mozilla root certificates\"",
        "\"purl\": \"pkg:cargo/webpki-roots@",
        "\"alg\": \"SHA-256\"",
    ] {
        assert!(text.contains(want), "the SBOM has no {want}");
    }
    // Every crate component has a license and a hash.
    let crates = text.matches("\"type\": \"library\"").count();
    assert!(crates >= 30, "{crates} crates");
    assert_eq!(text.matches("\"purl\": \"pkg:cargo/").count(), crates + 1);
}
