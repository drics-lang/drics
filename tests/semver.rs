//! `drics semver` (RFC 0012, A.4, stage 0.9.(N+5)): the API diff of two versions of one
//! package, and the version number the changes need (E288).

use std::path::{Path, PathBuf};
use std::process::Command;

use drics::semver::{Bump, api_of, diff};

const MANIFEST: &str = "[package]\nname = \"geo\"\nversion = \"VERSION\"\neffects = [\"Io\"]\n\n[modules]\n\"*\" = [\"Io\"]\n";

/// Writes one version of the package `geo`: its `lib.drc`, and other modules as
/// (name, text) pairs.
fn write(dir: &Path, version: &str, lib: &str, others: &[(&str, &str)]) -> PathBuf {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("drics.toml"), MANIFEST.replace("VERSION", version)).unwrap();
    std::fs::write(dir.join("lib.drc"), lib).unwrap();
    for (n, t) in others {
        std::fs::write(dir.join(format!("{n}.drc")), t).unwrap();
    }
    dir.join("lib.drc")
}

/// The size of the change from `old` to `new`, by the library: None for no change.
fn bump_of(dir: &Path, old: (&str, &[(&str, &str)]), new: (&str, &[(&str, &str)])) -> Option<Bump> {
    let a = write(&dir.join("a"), "1.0.0", old.0, old.1);
    let b = write(&dir.join("b"), "1.0.0", new.0, new.1);
    let (_, x) = api_of(a.to_str().unwrap()).unwrap();
    let (_, y) = api_of(b.to_str().unwrap()).unwrap();
    let changes = diff(&x, &y);
    changes.iter().map(|c| c.bump).max()
}

const NONE: &[(&str, &str)] = &[];

/// One version: its `lib.drc`, and its other modules.
type Version = (&'static str, &'static [(&'static str, &'static str)]);
/// A labelled pair: what changes, the two versions, and the verdict.
type Pair = (&'static str, Version, Version, Option<Bump>);

/// The hand-labelled set of the stage's exit check: 50 pairs of versions, each with the
/// verdict a person gave it from the rules of RFC 0012, A.4 (None: nothing changed).
fn pairs() -> Vec<Pair> {
    use Bump::*;
    let shape0: &[(&str, &str)] = &[(
        "shape",
        "pub enum Shape { Circle(Float), Rect(Float, Float) }\npub type Point { x: Float, y: Float }\n",
    )];
    let f = "pub fn f(x: Int) -> Int {\n    x + 1\n}\n";
    vec![
        ("identical", (f, NONE), (f, NONE), None),
        (
            "a body changes",
            (f, NONE),
            ("pub fn f(x: Int) -> Int {\n    x + 2\n}\n", NONE),
            Some(Patch),
        ),
        (
            "a comment changes",
            (f, NONE),
            (
                "// adds one\npub fn f(x: Int) -> Int {\n    x + 1\n}\n",
                NONE,
            ),
            Some(Patch),
        ),
        (
            "a parameter is renamed",
            (f, NONE),
            ("pub fn f(n: Int) -> Int {\n    n + 1\n}\n", NONE),
            Some(Patch),
        ),
        (
            "a private function is added",
            (f, NONE),
            (
                "fn g(x: Int) -> Int {\n    x\n}\n\npub fn f(x: Int) -> Int {\n    g(x) + 1\n}\n",
                NONE,
            ),
            Some(Patch),
        ),
        (
            "a test is added",
            (f, NONE),
            (
                "pub fn f(x: Int) -> Int {\n    x + 1\n}\n\ntest \"f\" {\n    expect f(1) == 2\n}\n",
                NONE,
            ),
            Some(Patch),
        ),
        (
            "a pub function is added",
            (f, NONE),
            (
                "pub fn f(x: Int) -> Int {\n    x + 1\n}\n\npub fn g() -> Int {\n    0\n}\n",
                NONE,
            ),
            Some(Minor),
        ),
        (
            "a pub function is removed",
            (
                "pub fn f(x: Int) -> Int {\n    x + 1\n}\n\npub fn g() -> Int {\n    0\n}\n",
                NONE,
            ),
            (f, NONE),
            Some(Major),
        ),
        (
            "a pub function becomes private",
            (
                "pub fn f(x: Int) -> Int {\n    x + 1\n}\n\npub fn g() -> Int {\n    0\n}\n",
                NONE,
            ),
            (
                "pub fn f(x: Int) -> Int {\n    x + 1 + g()\n}\n\nfn g() -> Int {\n    0\n}\n",
                NONE,
            ),
            Some(Major),
        ),
        (
            "a private function becomes pub",
            (
                "pub fn f(x: Int) -> Int {\n    x + g()\n}\n\nfn g() -> Int {\n    0\n}\n",
                NONE,
            ),
            (
                "pub fn f(x: Int) -> Int {\n    x + g()\n}\n\npub fn g() -> Int {\n    0\n}\n",
                NONE,
            ),
            Some(Minor),
        ),
        (
            "a pub function is renamed",
            (f, NONE),
            ("pub fn inc(x: Int) -> Int {\n    x + 1\n}\n", NONE),
            Some(Major),
        ),
        (
            "a parameter's type changes",
            (f, NONE),
            ("pub fn f(x: Float) -> Float {\n    x + 1.0\n}\n", NONE),
            Some(Major),
        ),
        (
            "a parameter is added",
            (f, NONE),
            ("pub fn f(x: Int, y: Int) -> Int {\n    x + y\n}\n", NONE),
            Some(Major),
        ),
        (
            "a parameter is removed",
            ("pub fn f(x: Int, y: Int) -> Int {\n    x + y\n}\n", NONE),
            ("pub fn f(x: Int) -> Int {\n    x\n}\n", NONE),
            Some(Major),
        ),
        (
            "parameters are swapped",
            (
                "pub fn f(x: Int, s: Str) -> Int {\n    x + s.len()\n}\n",
                NONE,
            ),
            (
                "pub fn f(s: Str, x: Int) -> Int {\n    x + s.len()\n}\n",
                NONE,
            ),
            Some(Major),
        ),
        (
            "the return type changes",
            (f, NONE),
            ("pub fn f(x: Int) -> Str {\n    \"${x}\"\n}\n", NONE),
            Some(Major),
        ),
        (
            "a list's element type changes",
            ("pub fn f(xs: List<Int>) -> Int {\n    xs.len()\n}\n", NONE),
            (
                "pub fn f(xs: List<Float>) -> Int {\n    xs.len()\n}\n",
                NONE,
            ),
            Some(Major),
        ),
        (
            "an effect is added",
            ("pub fn say(s: Str) -> Int {\n    s.len()\n}\n", NONE),
            (
                "pub fn say(s: Str) -> Int uses Io {\n    print(s)\n    s.len()\n}\n",
                NONE,
            ),
            Some(Major),
        ),
        (
            "an effect is removed",
            (
                "pub fn say(s: Str) -> Int uses Io {\n    print(s)\n    s.len()\n}\n",
                NONE,
            ),
            ("pub fn say(s: Str) -> Int {\n    s.len()\n}\n", NONE),
            Some(Minor),
        ),
        (
            "an effect is added to a private function only",
            (
                "pub fn say(s: Str) uses Io {\n    print(s)\n}\n\nfn g() -> Int {\n    0\n}\n",
                NONE,
            ),
            (
                "pub fn say(s: Str) uses Io {\n    print(s)\n    g()\n}\n\nfn g() uses Io {\n    print(\"g\")\n}\n",
                NONE,
            ),
            Some(Patch),
        ),
        (
            "a requires is added",
            (f, NONE),
            (
                "pub fn f(x: Int) -> Int\n    requires x > 0\n{\n    x + 1\n}\n",
                NONE,
            ),
            Some(Major),
        ),
        (
            "a requires is removed",
            (
                "pub fn f(x: Int) -> Int\n    requires x > 0\n{\n    x + 1\n}\n",
                NONE,
            ),
            (f, NONE),
            Some(Minor),
        ),
        (
            "a requires is reformatted",
            (
                "pub fn f(x: Int) -> Int\n    requires x > 0\n{\n    x + 1\n}\n",
                NONE,
            ),
            (
                "pub fn f(x: Int) -> Int\n    requires x   >   0\n{\n    x + 1\n}\n",
                NONE,
            ),
            Some(Patch),
        ),
        (
            "a requires is rewritten",
            (
                "pub fn f(x: Int) -> Int\n    requires x > 0\n{\n    x + 1\n}\n",
                NONE,
            ),
            (
                "pub fn f(x: Int) -> Int\n    requires x >= 1\n{\n    x + 1\n}\n",
                NONE,
            ),
            Some(Major),
        ),
        (
            "an ensures is added",
            (f, NONE),
            (
                "pub fn f(x: Int) -> Int\n    ensures result > x\n{\n    x + 1\n}\n",
                NONE,
            ),
            Some(Minor),
        ),
        (
            "an ensures is removed",
            (
                "pub fn f(x: Int) -> Int\n    ensures result > x\n{\n    x + 1\n}\n",
                NONE,
            ),
            (f, NONE),
            Some(Major),
        ),
        (
            "a type parameter is renamed",
            (
                "pub fn first<T>(xs: List<T>, d: T) -> T {\n    if xs.len() > 0 { xs[0] } else { d }\n}\n",
                NONE,
            ),
            (
                "pub fn first<U>(xs: List<U>, d: U) -> U {\n    if xs.len() > 0 { xs[0] } else { d }\n}\n",
                NONE,
            ),
            Some(Patch),
        ),
        (
            "a bound is added",
            (
                "pub fn first<T>(xs: List<T>, d: T) -> T {\n    if xs.len() > 0 { xs[0] } else { d }\n}\n",
                NONE,
            ),
            (
                "pub fn first<T: Ord>(xs: List<T>, d: T) -> T {\n    if xs.len() > 0 { xs[0] } else { d }\n}\n",
                NONE,
            ),
            Some(Major),
        ),
        (
            "a bound is dropped",
            (
                "pub fn first<T: Ord>(xs: List<T>, d: T) -> T {\n    if xs.len() > 0 { xs[0] } else { d }\n}\n",
                NONE,
            ),
            (
                "pub fn first<T>(xs: List<T>, d: T) -> T {\n    if xs.len() > 0 { xs[0] } else { d }\n}\n",
                NONE,
            ),
            Some(Minor),
        ),
        (
            "a type parameter is added",
            ("pub fn n(xs: List<Int>) -> Int {\n    xs.len()\n}\n", NONE),
            ("pub fn n<T>(xs: List<T>) -> Int {\n    xs.len()\n}\n", NONE),
            Some(Major),
        ),
        (
            "a pub type is added",
            (f, shape0),
            (
                "pub fn f(x: Int) -> Int {\n    x + 1\n}\n\npub type Size { w: Int }\n",
                shape0,
            ),
            Some(Minor),
        ),
        (
            "a field is added",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Float), Rect(Float, Float) }\npub type Point { x: Float, y: Float, z: Float }\n",
                )],
            ),
            Some(Major),
        ),
        (
            "a field is removed",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Float), Rect(Float, Float) }\npub type Point { x: Float }\n",
                )],
            ),
            Some(Major),
        ),
        (
            "a field's type changes",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Float), Rect(Float, Float) }\npub type Point { x: Float, y: Int }\n",
                )],
            ),
            Some(Major),
        ),
        (
            "fields are reordered",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Float), Rect(Float, Float) }\npub type Point { y: Float, x: Float }\n",
                )],
            ),
            Some(Patch),
        ),
        (
            "a variant is added",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Float), Rect(Float, Float), Empty }\npub type Point { x: Float, y: Float }\n",
                )],
            ),
            Some(Major),
        ),
        (
            "a variant is removed",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Float) }\npub type Point { x: Float, y: Float }\n",
                )],
            ),
            Some(Major),
        ),
        (
            "a variant's payload changes",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Int), Rect(Float, Float) }\npub type Point { x: Float, y: Float }\n",
                )],
            ),
            Some(Major),
        ),
        (
            "variants are reordered",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Rect(Float, Float), Circle(Float) }\npub type Point { x: Float, y: Float }\n",
                )],
            ),
            Some(Patch),
        ),
        (
            "a pub type becomes private",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Float), Rect(Float, Float) }\ntype Point { x: Float, y: Float }\n",
                )],
            ),
            Some(Major),
        ),
        (
            "a record becomes an enum",
            (f, shape0),
            (
                f,
                &[(
                    "shape",
                    "pub enum Shape { Circle(Float), Rect(Float, Float) }\npub enum Point { Origin }\n",
                )],
            ),
            Some(Major),
        ),
        (
            "a private type changes",
            (
                f,
                &[(
                    "shape",
                    "type Hidden { a: Int }\npub type Point { x: Float, y: Float }\n",
                )],
            ),
            (
                f,
                &[(
                    "shape",
                    "type Hidden { a: Int, b: Int }\npub type Point { x: Float, y: Float }\n",
                )],
            ),
            Some(Patch),
        ),
        (
            "a type parameter is added to a pub type",
            (f, &[("shape", "pub type Box { v: Int }\n")]),
            (f, &[("shape", "pub type Box<T> { v: T }\n")]),
            Some(Major),
        ),
        (
            "a type's parameter is renamed",
            (f, &[("shape", "pub type Box<T> { v: T }\n")]),
            (f, &[("shape", "pub type Box<U> { v: U }\n")]),
            Some(Patch),
        ),
        (
            "a module with a pub function is added",
            (f, NONE),
            (f, &[("extra", "pub fn g() -> Int {\n    0\n}\n")]),
            Some(Minor),
        ),
        (
            "a module is removed",
            (f, &[("extra", "pub fn g() -> Int {\n    0\n}\n")]),
            (f, NONE),
            Some(Major),
        ),
        (
            "a function moves to another module",
            (
                "pub fn f(x: Int) -> Int {\n    x + 1\n}\n",
                &[("extra", "pub fn g() -> Int {\n    0\n}\n")],
            ),
            (
                "pub fn f(x: Int) -> Int {\n    x + 1\n}\n\npub fn g() -> Int {\n    0\n}\n",
                &[("extra", "pub fn h() -> Int {\n    0\n}\n")],
            ),
            Some(Major),
        ),
        (
            "two minor changes",
            (f, NONE),
            (
                "pub fn f(x: Int) -> Int\n    ensures result > x\n{\n    x + 1\n}\n\npub fn g() -> Int {\n    0\n}\n",
                NONE,
            ),
            Some(Minor),
        ),
        (
            "a callback may now use an effect",
            (
                "pub fn each(xs: List<Int>, f: Fn(Int) -> Int) -> Int {\n    xs.len()\n}\n",
                NONE,
            ),
            (
                "pub fn each(xs: List<Int>, f: Fn(Int) -> Int uses Io) -> Int {\n    xs.len()\n}\n",
                NONE,
            ),
            Some(Major),
        ),
        (
            "an optional result's type is renamed with its parameter",
            (
                "pub fn pick<T>(x: T) -> Option<T> {\n    Some(x)\n}\n",
                NONE,
            ),
            (
                "pub fn pick<V>(x: V) -> Option<V> {\n    Some(x)\n}\n",
                NONE,
            ),
            Some(Patch),
        ),
    ]
}

#[test]
fn the_semver_checker_agrees_with_fifty_hand_labelled_pairs() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("semver-pairs");
    let ps = pairs();
    assert_eq!(ps.len(), 50, "the exit check is a set of 50 pairs");
    let mut wrong = vec![];
    for (i, (label, old, new, want)) in ps.into_iter().enumerate() {
        let got = bump_of(&root.join(i.to_string()), old, new);
        if got != want {
            wrong.push(format!(
                "{label}: labelled {want:?}, drics semver says {got:?}"
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn drics(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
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
fn drics_semver_lists_every_change_and_e288_refuses_a_version_too_small() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("semver-cli");
    let shape0 = "pub enum Shape { Circle(Float), Rect(Float, Float) }\n";
    let a = write(
        &root.join("a"),
        "0.3.1",
        "pub fn f(x: Int) -> Int\n    requires x > 0\n{\n    x + 1\n}\n\npub fn gone() -> Int {\n    1\n}\n",
        &[("shape", shape0)],
    );
    let lib = "pub fn f(x: Int) -> Int {\n    x + 1\n}\n\npub fn say(s: Str) uses Io {\n    print(s)\n}\n";
    let shape1 = "pub enum Shape { Circle(Float), Rect(Float, Float), Empty }\n";
    let b = write(&root.join("b"), "0.3.2", lib, &[("shape", shape1)]);
    let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());

    let (code, out, err) = drics(&["semver", a, b]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(
        out,
        "geo 0.3.1 -> 0.3.2\n  \
         major  geo: fn gone is removed, or no longer `pub`\n  \
         major  geo.shape: type Shape gains the variant `Empty` (code that can match it must change)\n  \
         minor  geo: fn f drops `requires x > 0` (weaker)\n  \
         minor  geo: fn say is new\n\
         a major change: it needs 0.4.0 or later, and drics.toml says 0.3.2\n"
    );
    assert!(
        err.contains(
            "error[E288]: version 0.3.2 is too small: geo: fn gone is removed, or no longer `pub` is a major change, which needs 0.4.0 or later (for 0.y.z, the minor counts as the major)"
        ),
        "{err}"
    );
    assert!(err.contains("drics.toml:3:1"), "{err}");
    assert!(err.contains("= fix: version = \"0.4.0\""), "{err}");

    let (code, out, _) = drics(&["semver", a, b, "--json"]);
    assert_eq!(code, 1);
    assert!(
        out.starts_with("{\"package\":\"geo\",\"old\":\"0.3.1\",\"new\":\"0.3.2\",\"needs\":\"major\",\"at_least\":\"0.4.0\",\"ok\":false,\"changes\":[{\"bump\":\"major\",\"module\":\"geo\",\"item\":\"fn gone\",\"change\":\"is removed, or no longer `pub`\"}"),
        "{out}"
    );
    assert!(
        out.contains("\"diagnostics\":[{\"severity\":\"error\",\"code\":\"E288\""),
        "{out}"
    );

    // 0.4.0 is enough; so is 1.0.0.
    for v in ["0.4.0", "1.0.0"] {
        write(&root.join("b"), v, lib, &[("shape", shape1)]);
        let (code, out, err) = drics(&["semver", a, b]);
        assert_eq!(code, 0, "{v}: {out}{err}");
        assert!(out.ends_with(&format!("drics.toml says {v}\n")), "{out}");
        assert_eq!(err, "");
    }

    // No change at all needs no new version.
    let (code, out, _) = drics(&["semver", a, a]);
    assert_eq!((code, out.as_str()), (0, "geo 0.3.1 -> 0.3.1\nno change\n"));

    // Two different packages, and a version that does not check, are refused (exit 2).
    let other = root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(
        other.join("drics.toml"),
        "[package]\nname = \"plane\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    std::fs::write(other.join("lib.drc"), "pub fn f() -> Int {\n    1\n}\n").unwrap();
    let (code, _, err) = drics(&["semver", a, other.join("lib.drc").to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(
        err.contains(
            "drics semver compares two versions of one package, but these are `geo` and `plane`"
        ),
        "{err}"
    );
    std::fs::write(
        other.join("lib.drc"),
        "pub fn f() -> Int {\n    \"no\"\n}\n",
    )
    .unwrap();
    let (code, _, err) = drics(&["semver", other.join("lib.drc").to_str().unwrap(), a]);
    assert_eq!(code, 2);
    assert!(
        err.contains("does not check, so its API cannot be compared"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
