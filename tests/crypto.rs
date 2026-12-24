//! `std.hash` and `std.crypto` (RFC 0011, 2.5, 3.4, 9.5 and 11; release 0.9.16), on both
//! engines: the standards' known answers through the Drics API (the Rust-level ones are in
//! `src/stdcrypto.rs`), secrets that `--seed` never seeds, the hermetic `drics test` that does,
//! traces that keep secrets only as SHA-256 (W701) and replays and fakes that stop at them
//! (R700), grants and denial, and native code refusing both modules (E651).

use std::path::{Path, PathBuf};
use std::process::Command;

use drics::stdrandom::{Draw, Stream, base64_url};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("crypto-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drics(engine: &str, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drics"))
        .current_dir(repo())
        .args(args)
        .env("DRICS_ENGINE", engine)
        .env_remove("DRICS_VM_REPORT")
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn same(args: &[&str]) -> (i32, String, String) {
    let tree = drics("tree", args);
    let vm = drics("vm", args);
    assert_eq!(
        tree,
        vm,
        "`drics {}` differs between the engines",
        args.join(" ")
    );
    vm
}

fn program(name: &str, src: &str) -> String {
    let dir = workdir(name);
    let path = dir.join("main.drc");
    std::fs::write(&path, src).unwrap();
    path.to_string_lossy().into_owned()
}

const SUITE: &str = "tests/std/crypto_suite.drc";

#[test]
fn the_known_answers_pass_on_both_engines() {
    for seed in [None, Some("9")] {
        let mut args = vec!["test", SUITE];
        if let Some(s) = seed {
            args.extend(["--seed", s]);
        }
        let (code, out, err) = same(&args);
        assert_eq!(code, 0, "{out}{err}");
        assert!(out.contains("5 passed, 0 failed"), "{out}{err}");
    }
    let (code, out, err) = same(&["test", "--props", SUITE]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("props (seed 1): 1 passed, 0 failed"), "{out}");
    for engine in ["tree", "vm"] {
        let (code, out, err) = drics(engine, &["run", SUITE]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(
            out,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\ntrue\ntrue\nfalse\n"
        );
    }
}

const SECRETS: &str = "import std.crypto\nimport std.random\n\nfn main() uses Io, Random {\n    print(random.int(0, 1000000))\n    print(random.token(16))\n    print(crypto.password_hash(\"hunter2\"))\n}\n";

#[test]
fn secrets_are_never_seeded_outside_drics_test() {
    let path = program("never-seeded", SECRETS);
    for engine in ["tree", "vm"] {
        let (c1, a, e1) = drics(engine, &["run", &path, "--seed", "5"]);
        let (c2, b, _) = drics(engine, &["run", &path, "--seed", "5"]);
        assert_eq!((c1, c2), (0, 0), "{e1}");
        let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
        assert_eq!(a[0], b[0], "the seeded number repeats");
        assert_ne!(a[1], b[1], "a token never comes from --seed");
        assert_ne!(a[2], b[2], "a password salt never comes from --seed");
        assert_eq!(a[1].len(), 22);
        assert!(
            a[2].starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{}",
            a[2]
        );
        assert!(
            e1.contains("Random is seeded (--seed 5): not for secrets"),
            "{e1}"
        );
        for call in ["random.token", "crypto.password_hash"] {
            assert!(
                e1.contains(&format!(
                    "{call}: drawn from the operating system, not from --seed 5: a secret is never seeded"
                )),
                "{e1}"
            );
        }
        // Unseeded runs differ too, and say nothing about a seed.
        let (_, x, e) = drics(engine, &["run", &path]);
        let (_, y, _) = drics(engine, &["run", &path]);
        assert_ne!(x, y);
        assert!(!e.contains("seed"), "{e}");
    }
}

#[test]
fn drics_test_draws_secrets_from_its_seed() {
    // The first draw of each test is the seed's first: `random.token(12)` is base64 of the
    // seed's first 12 bytes, and a password's salt is its first 16.
    let token = |seed: u64| base64_url(&Stream::seeded(seed).bytes(12));
    let hashed =
        |seed: u64| drics::stdcrypto::password_hash("pw", &Stream::seeded(seed).bytes(16)).unwrap();
    let src = format!(
        "import std.crypto\nimport std.random\n\ntest \"token\" uses Random {{\n    expect random.token(12) == \"{}\"\n}}\n\ntest \"password\" uses Random {{\n    expect crypto.password_hash(\"pw\") == \"{}\"\n}}\n",
        token(1),
        hashed(1)
    );
    let path = program("hermetic", &src);
    let (code, out, err) = same(&["test", &path]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("2 passed, 0 failed"), "{out}");
    assert!(!err.contains("seed"), "{err}");
    let (code, out, err) = same(&["test", &path, "--seed", "2"]);
    assert_eq!(code, 1, "another seed makes other secrets");
    assert!(out.contains("0 passed, 2 failed"), "{out}");
    // `drics test --seed` says at each call that a seeded secret is no secret.
    assert!(
        err.contains("random.token: Random is seeded (--seed 2): not for secrets"),
        "{err}"
    );
    assert!(
        err.contains("crypto.password_hash: Random is seeded (--seed 2): not for secrets"),
        "{err}"
    );
}

#[test]
fn a_trace_keeps_secrets_only_as_their_sha_256() {
    let dir = workdir("trace");
    let prog = dir.join("p.drc");
    std::fs::write(
        &prog,
        "import std.crypto\nimport std.hash\nimport std.hex\nimport std.random\n\nfn main() uses Io, Random {\n    let t = random.token(16)\n    print(hex.encode(hash.sha256(t.bytes())))\n    let h = crypto.password_hash(\"hunter2\")\n    print(hex.encode(hash.sha256(h.bytes())))\n    print(crypto.password_verify(\"hunter2\", h))\n}\n\ntest \"faked\" uses Random {\n    expect random.token(4).len() == 6\n}\n",
    )
    .unwrap();
    let p = prog.to_str().unwrap();
    for engine in ["tree", "vm"] {
        let t = dir.join(format!("{engine}.json"));
        let t = t.to_str().unwrap();
        let (code, out, err) = drics(engine, &["run", p, "--record", t]);
        assert_eq!(code, 0, "{err}");
        assert!(
            err.contains(&format!("warning[W701]: the trace redacted the result of `random.token` and `crypto.password_hash`: a replay stops at the first such call (R700)\n --> {t}\n")),
            "{err}"
        );
        assert!(
            err.contains("= fix: a trace never keeps a secret in clear; test the code that makes it with `drics test`, where `Random` is seeded"),
            "{err}"
        );
        let text = std::fs::read_to_string(t).unwrap();
        let lines: Vec<&str> = out.lines().collect();
        // The recorded result is the SHA-256 of the secret, which the program printed.
        assert!(
            text.contains(&format!(
                "{{\"call\":\"random.token\",\"effect\":\"Random\",\"args\":[16],\"result\":{{\"$redacted\":\"sha256:{}\"}}",
                lines[0]
            )),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "{{\"call\":\"crypto.password_hash\",\"effect\":\"Random\",\"args\":[{{\"$redacted\":\"withheld\"}}],\"result\":{{\"$redacted\":\"sha256:{}\"}}",
                lines[1]
            )),
            "{text}"
        );
        assert!(!text.contains("hunter2"), "{text}");
        assert!(!text.contains("$argon2id"), "{text}");
        // The trace reads back, with its redactions.
        let trace = drics::journal::Trace::parse(&text).unwrap();
        assert_eq!(
            drics::journal::redacted_calls(&trace.events),
            ["random.token", "crypto.password_hash"]
        );
        // Replay stops at the first secret, on both engines (R700).
        for replayer in ["tree", "vm"] {
            let (code, _, err) = drics(replayer, &["replay", p, t]);
            assert_eq!(code, 1, "{err}");
            assert!(
                err.contains(
                    "error[R700]: the replay needs a value the trace redacted: `random.token(16)`"
                ),
                "{err}"
            );
            assert!(
                err.contains("= note: a trace keeps a secret (`random.token`, `crypto.password_hash`) only as its SHA-256, never in clear"),
                "{err}"
            );
            assert!(
                err.contains("= fix: test the code that makes the secret with `drics test`, where `Random` is seeded"),
                "{err}"
            );
            // And so do fakes.
            let (code, out, err) = drics(replayer, &["test", p, "--fakes", t]);
            assert_eq!(code, 1, "{out}{err}");
            assert!(out.contains("0 passed, 1 failed"), "{out}");
            assert!(
                err.contains(
                    "error[R700]: the fakes need a value the trace redacted: `random.token(4)`"
                ),
                "{err}"
            );
            assert!(
                err.contains(
                    "= fix: run this test without --fakes: `drics test` seeds `Random` itself"
                ),
                "{err}"
            );
        }
    }
    // A trace without secrets says nothing.
    let plain = program(
        "plain",
        "import std.hash\nimport std.hex\n\nfn main() uses Io {\n    print(hex.encode(hash.sha256(\"x\".bytes())))\n}\n",
    );
    let t = dir.join("plain.json");
    let (code, _, err) = drics("vm", &["run", &plain, "--record", t.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("W701"), "{err}");
    let (code, _, err) = drics("vm", &["replay", &plain, t.to_str().unwrap(), "--check"]);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn hashing_is_pure_and_the_password_hash_needs_random() {
    let pure = program(
        "pure",
        "import std.crypto\nimport std.hash\n\nfn digest(s: Str) -> Int\n    ensures result == 32\n{\n    hash.sha256(s.bytes()).len()\n}\n\nfn main() uses Io {\n    print(digest(\"a\"))\n    print(crypto.equal(crypto.hmac_sha256(\"k\".bytes(), \"m\".bytes()), hash.sha256(\"m\".bytes())))\n    print(crypto.password_verify(\"x\", \"y\"))\n}\n",
    );
    let (code, out, err) = same(&["run", &pure, "--allow", "Io"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "32\nfalse\nfalse\n");
    let (code, out, _) = drics("vm", &["capabilities", &pure]);
    assert_eq!(code, 0);
    assert!(out.starts_with("main: Io\n"), "{out}");
    assert!(out.contains("std.hash     none     pure"), "{out}");
    let path = program(
        "grants",
        "import std.crypto\n\nfn store(pw: Str) -> Str uses Random {\n    crypto.password_hash(pw)\n}\n\nfn main() uses Io, Random {\n    print(crypto.password_verify(\"pw\", store(\"pw\")))\n}\n",
    );
    let (code, out, err) = same(&["run", &path, "--allow", "Io,Random"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "true\n");
    let (code, _, err) = drics("vm", &["run", &path, "--allow", "Io"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E440]: this program needs `Random`, which this run does not grant"),
        "{err}"
    );
    assert!(
        err.contains("main → store (line 8) → crypto.password_hash (line 4)"),
        "{err}"
    );
    // A pure function cannot hash a password (E003): its salt is a draw.
    let bad = program(
        "pure-hash",
        "import std.crypto\n\nfn store(pw: Str) -> Str {\n    crypto.password_hash(pw)\n}\n\nfn main() uses Io {\n    print(store(\"x\"))\n}\n",
    );
    let (code, _, err) = drics("vm", &["check", &bad]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E003]"), "{err}");
    assert!(err.contains("`Random`"), "{err}");
    // There is no MD5 (no audited source of it is vendored).
    let md5 = program(
        "md5",
        "import std.hash\n\nfn main() uses Io {\n    print(hash.legacy_md5(\"x\".bytes()))\n}\n",
    );
    let (code, _, err) = drics("vm", &["check", &md5]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("legacy_md5"), "{err}");
}

#[test]
fn native_code_refuses_std_hash_and_std_crypto_with_e651() {
    let dir = workdir("native");
    let path = dir.join("main.drc");
    std::fs::write(
        &path,
        "import std.crypto\nimport std.hash\n\nfn main() uses Io, Random {\n    print(hash.sha256(\"a\".bytes()))\n    print(crypto.password_hash(\"pw\"))\n}\n",
    )
    .unwrap();
    let out = dir.join("main");
    let (code, _, err) = drics(
        "vm",
        &["build", path.to_str().unwrap(), "-o", out.to_str().unwrap()],
    );
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("error[E651]: `drics build` does not support `hash.sha256` (std.hash needs the `ring` crate, which native code does not link) yet"),
        "{err}"
    );
    assert!(
        err.contains("`crypto.password_hash` (std.crypto needs the `ring` and `argon2` crates, which native code does not link)"),
        "{err}"
    );
    assert!(!out.exists());
}
