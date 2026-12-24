//! `std.path` and `std.fs` (RFC 0011, 2.1, 3.3 and Appendix A; release 0.9.12): every function
//! on the tree-walker and the VM (which must agree), `drics build` (std.path compiles, std.fs is
//! E651), the `File.read:` and `File.write:` grants for every function, the escapes by `..`
//! and symbolic links (erratum E39, extended to every function), the journal, `drics mcp`'s
//! read-only rule, `drics capabilities`, and the laws of `std.path` under `--props`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh directory under `target/`, for one test, as a canonical path.
fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fs-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(&dir).unwrap()
}

/// `drics args` on one engine, in the repository: (exit code, stdout, stderr).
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

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn have_cc() -> bool {
    ["cc", "gcc", "clang"].iter().any(|c| {
        Command::new(c)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

// ---------- every function, on every engine ----------

const EVERY: &str = "Ok(())
b\"68 69 21 0a\"
hi!
[\"a.txt\", \"sub\"]
[\"D/a.txt\", \"D/sub\", \"D/sub/deep\", \"D/sub/log.txt\"]
(true, false, false, 4, true)
(false, true, false)
true
(true, false)
[\"c.txt\", \"deep\", \"log.txt\"]
hi!
D/nothing: not found
D/a.txt: is not a directory
D/nothing: not found
D/sub: the directory is not empty
D/sub: is a directory
D/nothing -> D/a.txt: not found
D/nothing -> D/a.txt: not found
D/a.txt/x: is not a directory
D/nothing: not found
[]
([], false, true)
false
";

#[test]
fn every_fs_function_works_and_the_engines_agree() {
    for engine in ["tree", "vm"] {
        let dir = workdir(&format!("every-{engine}"));
        let (code, out, err) = drics(engine, &["run", "tests/fs/every.drc", &s(&dir)]);
        assert_eq!(code, 0, "{engine}: {err}");
        assert_eq!(out, EVERY, "{engine}");
    }
}

#[cfg(unix)]
#[test]
fn walk_goes_on_past_a_folder_it_cannot_read() {
    // programs/DOGFOOD.md, F18 (0.9.13): the folder is listed, one `Err` stands where its
    // entries would be, and the walk goes on; only an unreadable root is the outer `Err`.
    use std::os::unix::fs::PermissionsExt;
    let dir = workdir("walk-unreadable");
    for p in ["a/x.md", "b/secret.md", "c/y.md"] {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "x").unwrap();
    }
    let locked = dir.join("b");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    // A process that may read the folder anyway (root) cannot test this.
    let readable = std::fs::read_dir(&locked).is_ok();
    let prog = dir.join("w.drc");
    std::fs::write(
        &prog,
        "import std.fs\n\nfn main() uses Io, File, Env {\n    let d = args()[0]\n    match fs.walk(d) {\n        Ok(rs) => for r in rs {\n            match r {\n                Ok(p) => print(\"ok \" + p.replace(d, \"D\")),\n                Err(e) => print(\"err \" + e.replace(d, \"D\")),\n            }\n        },\n        Err(e) => print(\"walk failed: \" + e.replace(d, \"D\")),\n    }\n}\n",
    )
    .unwrap();
    let mut outs = vec![];
    for engine in ["tree", "vm"] {
        for root in [s(&dir), s(&locked)] {
            outs.push(drics(engine, &["run", &s(&prog), &root]));
        }
    }
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if readable {
        eprintln!("skipped: this process can read a folder with mode 000");
        return;
    }
    let want = "ok D/a\nok D/a/x.md\nok D/b\nerr D/b: permission denied\nok D/c\nok D/c/y.md\nok D/w.drc\n";
    assert_eq!(outs[0], (0, want.to_string(), String::new()));
    // The root itself is `D` there.
    assert_eq!(
        outs[1],
        (
            0,
            "walk failed: D: permission denied\n".to_string(),
            String::new()
        )
    );
    assert_eq!(outs[0], outs[2]);
    assert_eq!(outs[1], outs[3]);
}

#[test]
fn every_path_function_gives_the_documented_answers() {
    let dir = workdir("path");
    let prog = dir.join("p.drc");
    let cases: &[(&str, &str)] = &[
        ("path.join(\"docs\", \"a.md\")", "docs/a.md"),
        ("path.join(\"docs/\", \"a.md\")", "docs/a.md"),
        ("path.join(\"docs\", \"/etc\")", "/etc"),
        ("path.join(\"\", \"a\")", "a"),
        ("path.join(\"a\", \"\")", "a"),
        ("path.join(\"a\", \"../b\")", "a/../b"),
        ("path.parent(\"a/b/c.md\")", "a/b"),
        ("path.parent(\"a/b/\")", "a"),
        ("path.parent(\"a\")", "."),
        ("path.parent(\"\")", "."),
        ("path.parent(\"/a\")", "/"),
        ("path.parent(\"/\")", "/"),
        ("path.parent(\"a//b\")", "a"),
        ("path.name(\"a/b.md\")", "b.md"),
        ("path.name(\"a/b/\")", "b"),
        ("path.name(\"/\")", ""),
        ("path.name(\"\")", ""),
        ("path.stem(\"a/b.tar.gz\")", "b.tar"),
        ("path.ext(\"a/b.tar.gz\")", ".gz"),
        ("path.stem(\".bashrc\")", ".bashrc"),
        ("path.ext(\".bashrc\")", ""),
        ("path.ext(\"Makefile\")", ""),
        ("path.ext(\"a.\")", "."),
        ("path.normalize(\"a/./b/../c/\")", "a/c"),
        ("path.normalize(\"\")", "."),
        ("path.normalize(\"./\")", "."),
        ("path.normalize(\"../../x/..\")", "../.."),
        ("path.normalize(\"/../a//b\")", "/a/b"),
        ("path.normalize(\"//\")", "/"),
        ("path.glob_match(\"docs/**/*.md\", \"docs/a.md\")", "true"),
        (
            "path.glob_match(\"docs/**/*.md\", \"docs/x/y/a.md\")",
            "true",
        ),
        ("path.glob_match(\"docs/*.md\", \"docs/x/a.md\")", "false"),
        ("path.glob_match(\"*.md\", \".hidden.md\")", "true"),
        ("path.glob_match(\"a?c\", \"abc\")", "true"),
        ("path.glob_match(\"a?c\", \"a/c\")", "false"),
        ("path.glob_match(\"[a-c]x[!0-9]\", \"bxy\")", "true"),
        ("path.glob_match(\"[a-c]x[!0-9]\", \"bx1\")", "false"),
        ("path.glob_match(\"[ab\", \"[ab\")", "true"),
        ("path.glob_match(\"**\", \"\")", "true"),
        ("path.glob_match(\"*a*b*c\", \"xaxxbxxc\")", "true"),
        ("path.glob_match(\"*a*b*c\", \"xaxxbxx\")", "false"),
        ("path.glob_match(\"a/**\", \"a\")", "true"),
        ("path.glob_match(\"a/**/b\", \"a/b\")", "true"),
    ];
    let mut src = "import std.path\n\nfn main() uses Io {\n".to_string();
    for (e, _) in cases {
        src.push_str(&format!("    print({e})\n"));
    }
    src.push_str("}\n");
    std::fs::write(&prog, &src).unwrap();
    let want: String = cases.iter().map(|(_, w)| format!("{w}\n")).collect();
    for engine in ["tree", "vm"] {
        let (code, out, err) = drics(engine, &["run", &s(&prog)]);
        assert_eq!(code, 0, "{err}");
        for (got, (e, w)) in out.lines().zip(cases) {
            assert_eq!(got, *w, "{engine}: {e}");
        }
        assert_eq!(out, want, "{engine}");
    }
    // std.path is pure Drics, so `drics build` compiles it, with the same answers.
    if have_cc() {
        let bin = dir.join("p");
        let (code, _, err) = drics("vm", &["build", &s(&prog), "-o", &s(&bin)]);
        assert_eq!(code, 0, "{err}");
        let out = Command::new(&bin).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), want);
    }
}

#[test]
fn the_laws_of_std_path_hold_under_props() {
    for seed in ["1", "2", "3"] {
        for engine in ["tree", "vm"] {
            let (code, out, err) = drics(
                engine,
                &["test", "--props", "--seed", seed, "tests/fs/path_props.drc"],
            );
            assert_eq!(code, 0, "{out}{err}");
            assert!(
                (out.clone() + &err).contains("6 passed, 0 failed, 0 skipped"),
                "{out}{err}"
            );
        }
    }
}

#[test]
fn drics_build_refuses_each_fs_function_with_e651() {
    let (code, _, err) = drics("vm", &["build", "tests/fs/every.drc", "-o", "/dev/null"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E651]: `drics build` does not support `fs.make_dir` (std.fs needs the `File` sandbox, which native code does not have) yet"),
        "{err}"
    );
    for f in [
        "fs.write_bytes",
        "fs.append",
        "fs.read_bytes",
        "fs.list",
        "fs.walk",
        "fs.stat",
    ] {
        assert!(err.contains(&format!("`{f}` (std.fs needs")), "{f}: {err}");
    }
}

#[test]
fn the_intrinsics_belong_to_std_fs_only() {
    let dir = workdir("intrinsic");
    let p = dir.join("m.drc");
    std::fs::write(
        &p,
        "import std.fs\n\nfn main() uses Io, File {\n    print(__fs_list(\".\"))\n}\n",
    )
    .unwrap();
    let (code, _, err) = drics("vm", &["check", &s(&p)]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E014]: unknown function `__fs_list`"),
        "{err}"
    );
    // A trace cannot name an intrinsic either; it names `fs.list`.
    let t = dir.join("t.json");
    std::fs::write(
        &t,
        "{\"drics_trace\":1,\"drics\":\"0\",\"program\":\"m\",\"events\":[{\"call\":\"__fs_list\",\"effect\":\"File\",\"args\":[\".\"],\"result\":{\"Ok\":[]}}]}",
    )
    .unwrap();
    let (code, _, err) = drics("vm", &["replay", "tests/fs/op.drc", &s(&t)]);
    assert_eq!(code, 2);
    assert!(
        err.contains("E445") && err.contains("not a built-in"),
        "{err}"
    );
    assert_eq!(drics::modules::intrinsic_mismatches(), Vec::<String>::new());
}

// ---------- the grants (RFC 0011, 3.3) ----------

#[test]
fn narrow_file_grants_parse_and_describe_themselves() {
    use drics::sandbox::{Access, Grants};
    let g = Grants::parse(["Io,File.read:docs,File.write:out/"]).unwrap();
    assert!(g.has("File"));
    assert_eq!(g.describe(), "File.read:docs,File.write:out/,Io");
    assert!(g.allows_file("docs/a.md", Access::Read));
    assert!(!g.allows_file("docs/a.md", Access::Write));
    assert!(g.allows_file("out/x", Access::Write));
    assert!(!g.allows_file("out/x", Access::Read));
    assert!(!g.allows_path("docs/a.md"));
    // `File:` grants both; with the whole of `File`, narrow grants add nothing.
    let both = Grants::parse(["File:data,File.read:docs"]).unwrap();
    assert!(both.allows_path("data/x"));
    assert!(both.allows_file("docs/x", Access::Read));
    let all = Grants::parse(["File.read:docs,File"]).unwrap();
    assert!(all.allows_file("/anything", Access::Write));
    assert!(!all.has_narrow_file());
    // A path is required, and only these two halves exist.
    for bad in ["File.read", "File.write:", "File.exec:x", "Env.read:x"] {
        let e = Grants::parse([bad]).unwrap_err().to_diag();
        assert_eq!(e.code, "E444", "{bad}");
    }
    let e = Grants::parse(["File.read"]).unwrap_err().to_diag();
    assert_eq!(
        e.fix.as_deref(),
        Some(
            "name a path after `File.read:`, as in `File.read:./data`; to grant every path, write `File.read:/`"
        )
    );
}

#[test]
fn grants_match_whole_path_components() {
    use drics::sandbox::{Access, Grants};
    let dir = workdir("prefix");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::create_dir_all(dir.join("database")).unwrap();
    for spec in [
        format!("File.read:{}", s(&dir.join("data"))),
        format!("File.read:{}/", s(&dir.join("data"))),
        format!("File.read:{}//", s(&dir.join("data"))),
        format!("File.read:{}/.", s(&dir.join("data"))),
    ] {
        let g = Grants::parse([spec.as_str()]).unwrap();
        let ok = |p: &Path| g.allows_file(&s(p), Access::Read);
        assert!(ok(&dir.join("data")), "{spec}");
        assert!(ok(&dir.join("data/")), "{spec}");
        assert!(ok(&dir.join("data/x/y.txt")), "{spec}");
        assert!(!ok(&dir.join("database")), "{spec}: /data is not /database");
        assert!(!ok(&dir.join("database/x")), "{spec}");
        assert!(!ok(&dir.join("dat")), "{spec}");
        assert!(!ok(&dir), "{spec}: the parent");
        assert!(!ok(&dir.join("data/../database")), "{spec}");
    }
}

/// The tree for the grant tests: `data/` (granted) with a file, a directory, a link out to a
/// directory, a link out to a file, a link out that does not exist yet, and a link out that a
/// `..` follows (E39); `outside/` beside it; `dest/` for the second path of rename and copy.
fn tree(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    for d in ["data/sub", "outside/sub", "dest", "database"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(dir.join("data/f.txt"), "f").unwrap();
    std::fs::write(dir.join("data/sub/g.txt"), "g").unwrap();
    std::fs::write(dir.join("outside/secret.txt"), "s").unwrap();
    std::fs::write(dir.join("database/x.txt"), "x").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(dir.join("outside"), dir.join("data/out")).unwrap();
        symlink(dir.join("outside/secret.txt"), dir.join("data/outf")).unwrap();
        symlink(dir.join("outside/new.txt"), dir.join("data/dangling")).unwrap();
        symlink(dir.join("outside/sub"), dir.join("data/deep")).unwrap();
    }
}

const READS: &[&str] = &["read_file", "list", "walk", "stat", "exists", "read_bytes"];
const WRITES: &[&str] = &[
    "write_file",
    "write_bytes",
    "append",
    "make_dir",
    "remove",
    "remove_tree",
];

/// A path inside `data/` that the function can act on, and one in `dest/` for a second path.
fn inside(op: &str, d: &Path) -> String {
    match op {
        "list" | "walk" | "make_dir" | "remove_tree" => s(&d.join("data/sub")),
        _ => s(&d.join("data/f.txt")),
    }
}

/// Runs `tests/fs/op.drc OP PATHS` with `allow` on one engine: Ok(stdout) or Err(stderr) when
/// the run stopped with R015. Anything else fails the test.
fn op(engine: &str, allow: &str, args: &[&str]) -> Result<String, String> {
    let mut all = vec!["run", "tests/fs/op.drc"];
    all.extend(args);
    all.extend(["--allow", allow]);
    let (code, out, err) = drics(engine, &all);
    if code == 0 {
        return Ok(out);
    }
    assert!(err.contains("error[R015]"), "{args:?} under {allow}: {err}");
    Err(err)
}

#[test]
fn every_fs_function_is_allowed_inside_its_grant_and_denied_outside() {
    let d = workdir("grants");
    for engine in ["tree", "vm"] {
        let data = s(&d.join("data"));
        let whole = format!("Io,Env:X,File:{data}");
        let reading = format!("Io,Env:X,File.read:{data}");
        let writing = format!("Io,Env:X,File.write:{data}");
        for f in READS.iter().chain(WRITES) {
            let writes = WRITES.contains(f);
            // Inside: `File:` allows both; each narrow grant allows its own half only.
            tree(&d);
            assert!(op(engine, &whole, &[f, &inside(f, &d)]).is_ok(), "{f}");
            tree(&d);
            let r = op(engine, &reading, &[f, &inside(f, &d)]);
            tree(&d);
            let w = op(engine, &writing, &[f, &inside(f, &d)]);
            if writes {
                let e = r.expect_err(f);
                assert!(
                    e.contains(&format!("the granted paths `File.read:{data}` (writing)"))
                        && e.contains("grant it with `--allow File.write:"),
                    "{f}: {e}"
                );
                assert!(w.is_ok(), "{f}");
            } else {
                assert!(r.is_ok(), "{f}");
                let e = w.expect_err(f);
                assert!(
                    e.contains(&format!("the granted paths `File.write:{data}` (reading)"))
                        && e.contains("grant it with `--allow File.read:"),
                    "{f}: {e}"
                );
            }
            let grant = if writes { &writing } else { &reading };
            // Outside, by every route: a plain path, a sibling sharing the prefix, `..`, a
            // link to a directory, a link to a file, a link to a file not there yet, and a
            // `..` after a link (E39).
            let escapes = [
                s(&d.join("outside/secret.txt")),
                s(&d.join("database/x.txt")),
                s(&d.join("data/../outside/secret.txt")),
                s(&d.join("data/sub/../../outside/secret.txt")),
                s(&d.join("data/out/secret.txt")),
                s(&d.join("data/outf")),
                s(&d.join("data/dangling")),
                s(&d.join("data/deep/../secret.txt")),
            ];
            for p in &escapes {
                tree(&d);
                let e = op(engine, grant, &[f, p]).expect_err(&format!("{f} {p}"));
                let name = if f.ends_with("_file") {
                    f.to_string()
                } else {
                    format!("fs.{f}")
                };
                assert!(e.contains(&format!("`{name}` was denied")), "{e}");
                // The fix never suggests granting a path spelled with `..`.
                let fix = e.lines().find(|l| l.contains("fix:")).unwrap_or("");
                assert!(!fix.contains(".."), "{fix}");
            }
            // Nothing outside changed.
            assert_eq!(
                std::fs::read_to_string(d.join("outside/secret.txt")).unwrap(),
                "s",
                "{f}"
            );
            assert!(!d.join("outside/new.txt").exists(), "{f}");
        }
    }
}

#[test]
fn rename_writes_both_paths_and_copy_reads_its_source() {
    let d = workdir("two-paths");
    for engine in ["tree", "vm"] {
        let data = s(&d.join("data"));
        let dest = s(&d.join("dest"));
        let f = s(&d.join("data/f.txt"));
        let to = s(&d.join("dest/f.txt"));
        let read_data = format!("Io,Env:X,File.read:{data},File.write:{dest}");
        tree(&d);
        assert_eq!(
            op(engine, &read_data, &["copy", &f, &to]).unwrap(),
            "Ok(())\n"
        );
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "f");
        tree(&d);
        let e = op(engine, &read_data, &["copy", &to, &f]).unwrap_err();
        assert!(e.contains("(reading)"), "{e}");
        tree(&d);
        let e = op(engine, &read_data, &["rename", &f, &to]).unwrap_err();
        assert!(
            e.contains("`fs.rename` was denied") && e.contains("(writing)"),
            "{e}"
        );
        assert!(d.join("data/f.txt").exists());
        let both = format!("Io,Env:X,File.write:{data},File.write:{dest}");
        tree(&d);
        assert_eq!(op(engine, &both, &["rename", &f, &to]).unwrap(), "Ok(())\n");
        assert!(!d.join("data/f.txt").exists());
        // The second path escaping by a link is refused too.
        tree(&d);
        let out = s(&d.join("data/out/f.txt"));
        assert!(op(engine, &both, &["copy", &f, &out]).is_err());
        assert!(op(engine, &both, &["rename", &f, &out]).is_err());
        assert!(!d.join("outside/f.txt").exists());
    }
}

#[test]
fn temp_dir_needs_the_system_temporary_directory_for_writing() {
    let tmp = s(&std::env::temp_dir());
    let d = workdir("temp");
    let e = op("vm", &format!("Io,Env:X,File:{}", s(&d)), &["temp_dir"]).unwrap_err();
    assert!(e.contains("`fs.temp_dir` was denied"), "{e}");
    let e = op("vm", &format!("Io,Env:X,File.read:{tmp}"), &["temp_dir"]).unwrap_err();
    assert!(e.contains("(writing)"), "{e}");
    for engine in ["tree", "vm"] {
        assert_eq!(
            op(engine, &format!("Io,Env:X,File.write:{tmp}"), &["temp_dir"]).unwrap(),
            "true\n"
        );
    }
}

#[test]
fn a_denial_stops_the_run_with_r015_and_points_at_the_call() {
    // RFC 0011, 3.3: the run-time check of every `File` grant is R015, as for `read_file`.
    let d = workdir("denied");
    tree(&d);
    let prog = d.join("m.drc");
    std::fs::write(
        &prog,
        "import std.fs\n\nfn main() uses Io, File, Env {\n    let p = args()[0]\n    print(\"before\")\n    print(fs.list(p))\n    print(\"after\")\n}\n",
    )
    .unwrap();
    let grant = format!("Io,Env:X,File.read:{}", s(&d.join("data")));
    for engine in ["tree", "vm"] {
        let (code, out, err) = drics(
            engine,
            &["run", &s(&prog), &s(&d.join("outside")), "--allow", &grant],
        );
        assert_eq!(code, 1);
        assert_eq!(out, "before\n");
        assert!(
            err.contains(&format!(
                "error[R015]: `fs.list` was denied: `{}` (which leads to `target/tmp/fs-denied/outside`) is outside the granted paths `File.read:{}` (reading)",
                s(&d.join("outside")),
                s(&d.join("data"))
            )),
            "{err}"
        );
        assert!(err.contains("m.drc:6:11"), "{err}");
        assert!(
            err.contains(
                "fix: change the path, or grant it with `--allow File.read:target/tmp/fs-denied/outside`"
            ),
            "{err}"
        );
    }
}

#[test]
fn e442_checks_literal_paths_of_every_fs_function_for_their_access() {
    let d = workdir("e442");
    let prog = d.join("m.drc");
    std::fs::write(
        &prog,
        "import std.fs\n\nfn main() -> Result<Unit, Str> uses Io, File {\n    print(fs.list(\"data\")?)\n    fs.write_bytes(\"data/x.bin\", \"x\".bytes())?\n    fs.copy(\"data/a\", \"elsewhere/a\")?\n    Ok(())\n}\n",
    )
    .unwrap();
    let (code, _, err) = drics("vm", &["run", &s(&prog), "--allow", "Io,File.read:data"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("error[E442]: the path `data/x.bin` at line 5 is outside the granted `File` paths `File.read:data` (writing)"),
        "{err}"
    );
    assert!(
        err.contains("note: `fs.write_bytes` would be denied at run time (R015)"),
        "{err}"
    );
    assert!(
        err.contains("fix: change the path, or grant it with `--allow File.write:data/x.bin`"),
        "{err}"
    );
    // `copy` reads its first path, which is granted, and writes its second, which is not.
    assert!(err.contains("the path `elsewhere/a` at line 6"), "{err}");
    assert!(!err.contains("the path `data/a`"), "{err}");
    assert!(!err.contains("the path `data` at"), "{err}");
    // With plain `File:` grants, E442 reads as it always has.
    let (_, _, err) = drics("vm", &["run", &s(&prog), "--allow", "Io,File:data"]);
    assert!(
        err.contains("error[E442]: the path `elsewhere/a` at line 6 is outside the granted `File` paths `data`\n"),
        "{err}"
    );
    // The E440 path ends at the library function the program called.
    let (_, _, err) = drics("vm", &["run", &s(&prog), "--allow", "Io"]);
    assert!(
        err.contains("`File` is used by: main → fs.list (line 4)"),
        "{err}"
    );
    assert!(
        err.contains("remove the call to `fs.list` at line 4"),
        "{err}"
    );
}

#[test]
fn a_broken_link_cannot_lead_a_write_out_of_a_grant() {
    use drics::sandbox::{Access, Grants};
    let d = workdir("dangling");
    tree(&d);
    let g = Grants::parse([format!("File:{}", s(&d.join("data"))).as_str()]).unwrap();
    assert!(!g.allows_file(&s(&d.join("data/dangling")), Access::Write));
    assert!(!g.allows_file(&s(&d.join("data/dangling/x")), Access::Write));
    assert!(g.allows_file(&s(&d.join("data/new.txt")), Access::Write));
    let shown = drics::sandbox::real_location(&s(&d.join("data/dangling")));
    assert!(shown.ends_with("fs-dangling/outside/new.txt"), "{shown}");
    // A loop of links resolves to something, and grants nothing outside.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(d.join("data/l2"), d.join("data/l1")).unwrap();
        std::os::unix::fs::symlink(d.join("data/l1"), d.join("data/l2")).unwrap();
        let _ = g.allows_file(&s(&d.join("data/l1")), Access::Write);
    }
    // write_file, through the CLI, on both engines.
    for engine in ["tree", "vm"] {
        tree(&d);
        let r = op(
            engine,
            &format!("Io,Env:X,File:{}", s(&d.join("data"))),
            &["write_file", &s(&d.join("data/dangling"))],
        );
        assert!(r.is_err());
        assert!(!d.join("outside/new.txt").exists());
    }
}

// 0.9.24 security review, G1: a link outside a grant that points into it. The grant check
// resolved the link, so `fs.remove` deleted the outside link and `fs.rename` replaced it with
// a file whose contents the program chose. The calls that act on the entry itself are now
// checked where the entry is, too.
#[cfg(unix)]
#[cfg(unix)]
#[test]
fn a_link_outside_a_grant_that_points_into_it_cannot_be_removed_or_replaced() {
    use drics::sandbox::{Access, Grants};
    let d = workdir("entry");
    for engine in ["tree", "vm"] {
        tree(&d);
        let data = s(&d.join("data"));
        let lnk = d.join("outside/lnk");
        std::os::unix::fs::symlink(d.join("data/f.txt"), &lnk).unwrap();
        std::os::unix::fs::symlink(d.join("data/sub"), d.join("outside/dlnk")).unwrap();
        for grant in [
            format!("Io,Env:X,File:{data}"),
            format!("Io,Env:X,File.write:{data}"),
        ] {
            for args in [
                vec!["remove".to_string(), s(&lnk)],
                vec!["remove_tree".to_string(), s(&d.join("outside/dlnk"))],
                vec!["rename".to_string(), s(&d.join("data/f.txt")), s(&lnk)],
                vec!["rename".to_string(), s(&lnk), s(&d.join("data/moved"))],
                vec!["remove".to_string(), s(&d.join("data/../outside/lnk"))],
            ] {
                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                let e = op(engine, &grant, &a).expect_err(&format!("{args:?}"));
                assert!(e.contains("acts on the link itself"), "{e}");
            }
            assert!(
                std::fs::symlink_metadata(&lnk)
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
            assert!(d.join("outside/dlnk").exists());
            assert_eq!(std::fs::read_to_string(d.join("data/f.txt")).unwrap(), "f");
        }
        // What the entry rule leaves alone: the same calls inside the grant, and a link inside
        // the grant (whose target outside is still denied, as before).
        let g = Grants::parse([format!("File:{data}").as_str()]).unwrap();
        assert!(g.allows_file_op("__fs_remove", &s(&d.join("data/f.txt")), Access::Write));
        assert!(!g.allows_file_op("__fs_remove", &s(&lnk), Access::Write));
        assert!(g.allows_file_op("read_file", &s(&lnk), Access::Read));
        assert!(!g.allows_file_op("__fs_exists", &s(&lnk), Access::Read));
        assert!(!g.allows_file_op("__fs_remove", &s(&d.join("data/out")), Access::Write));
        assert!(
            op(
                engine,
                &format!("Io,Env:X,File:{data}"),
                &["remove", &s(&d.join("data/f.txt"))]
            )
            .is_ok()
        );
    }
}

// 0.9.24 security review, G3: `fs.walk` checked that an entry was a directory, then listed
// it by its path, so a directory swapped for a link to outside the grant in between was
// listed. Another thread swaps them as fast as it can while the walk runs; no walk may ever
// list what is outside.
#[cfg(target_os = "linux")]
#[test]
fn walk_never_lists_through_a_link_swapped_in_while_it_runs() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let d = workdir("walk-race");
    tree(&d);
    let root = d.join("data/race");
    std::fs::create_dir_all(root.join("sw")).unwrap();
    std::fs::write(root.join("sw/inside.txt"), "i").unwrap();
    std::fs::create_dir_all(root.join("held")).unwrap();
    std::os::unix::fs::symlink(d.join("outside"), root.join("lnk")).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let swapper = {
        let (stop, root) = (stop.clone(), root.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                // `sw` is a directory, then the link to outside, then a directory again.
                let _ = std::fs::rename(root.join("sw"), root.join("held/sw"));
                let _ = std::fs::rename(root.join("lnk"), root.join("sw"));
                let _ = std::fs::rename(root.join("sw"), root.join("lnk"));
                let _ = std::fs::rename(root.join("held/sw"), root.join("sw"));
            }
        })
    };
    let arg = drics::interp::Value::Str(drics::interp::Text::from(s(&root)));
    let mut leaked = vec![];
    for _ in 0..3000 {
        let v = drics::stdfs::call("__fs_walk", vec![arg.clone()]).unwrap();
        let shown = format!("{v:?}");
        if shown.contains("secret.txt") {
            leaked.push(shown);
            break;
        }
    }
    stop.store(true, Ordering::SeqCst);
    swapper.join().unwrap();
    assert!(leaked.is_empty(), "the walk went outside: {leaked:?}");
}

// ---------- the journal ----------

#[test]
fn every_fs_result_is_recorded_and_replayed() {
    for engine in ["tree", "vm"] {
        let dir = workdir(&format!("journal-{engine}"));
        let trace = workdir(&format!("journal-trace-{engine}")).join("t.json");
        let (code, out, err) = drics(
            engine,
            &[
                "run",
                "tests/fs/every.drc",
                &s(&dir),
                "--record",
                &s(&trace),
            ],
        );
        assert_eq!(code, 0, "{err}");
        assert_eq!(out, EVERY);
        let text = std::fs::read_to_string(&trace).unwrap();
        for call in [
            "fs.make_dir",
            "fs.write_bytes",
            "fs.append",
            "fs.read_bytes",
            "fs.list",
            "fs.walk",
            "fs.stat",
            "fs.exists",
            "fs.copy",
            "fs.rename",
            "fs.remove",
            "fs.remove_tree",
            "fs.temp_dir",
        ] {
            assert!(
                text.contains(&format!("{{\"call\":\"{call}\",\"effect\":\"File\"")),
                "{call}: {text}"
            );
        }
        assert!(!text.contains("__fs_"), "{text}");
        // The directory is gone: the replay touches nothing and gives the same output, on
        // the other engine too.
        std::fs::remove_dir_all(&dir).unwrap();
        for other in ["tree", "vm"] {
            let (code, out, err) = drics(other, &["replay", "tests/fs/every.drc", &s(&trace)]);
            assert_eq!(code, 0, "{other}: {err}");
            assert_eq!(out, EVERY, "{other}");
            assert!(!dir.exists(), "the replay touched the file system");
            let (code, _, err) = drics(
                other,
                &["replay", "tests/fs/every.drc", &s(&trace), "--check"],
            );
            assert_eq!(code, 0, "{err}");
        }
    }
}

#[test]
fn a_replay_that_calls_another_fs_function_diverges_and_fakes_answer_writes_by_path() {
    let dir = workdir("diverge");
    tree(&dir);
    let trace = dir.join("t.json");
    let f = s(&dir.join("data/f.txt"));
    let (code, _, err) = drics(
        "vm",
        &[
            "run",
            "tests/fs/op.drc",
            "read_bytes",
            &f,
            "--record",
            &s(&trace),
        ],
    );
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(text.contains("\"call\":\"fs.read_bytes\""), "{text}");
    std::fs::write(&trace, text.replace("fs.read_bytes", "fs.stat")).unwrap();
    for engine in ["tree", "vm"] {
        let (code, _, err) = drics(engine, &["replay", "tests/fs/op.drc", &s(&trace)]);
        assert_eq!(code, 1, "{err}");
        assert!(
            err.contains("error[R016]: the replay diverged at effect call 2: the program called `fs.read_bytes("),
            "{err}"
        );
        assert!(err.contains("but the trace has `fs.stat("), "{err}");
    }
    // `--fakes`: fs.write_bytes is answered by its path, whatever it writes.
    let target = s(&dir.join("never/x.bin"));
    let prog = dir.join("w.drc");
    std::fs::write(
        &prog,
        format!(
            "import std.fs\n\nfn save(x: Str) -> Result<Unit, Str> uses File {{\n    fs.write_bytes(\"{target}\", x.bytes())\n}}\n\nfn main() uses Io, File {{\n    print(save(\"a\"))\n}}\n\ntest \"saves\" uses File {{\n    expect save(\"something else\") == Ok(())\n}}\n"
        ),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("never")).unwrap();
    let t2 = dir.join("w.json");
    let (code, _, err) = drics("vm", &["run", &s(&prog), "--record", &s(&t2)]);
    assert_eq!(code, 0, "{err}");
    std::fs::remove_dir_all(dir.join("never")).unwrap();
    for engine in ["tree", "vm"] {
        let (code, out, err) = drics(engine, &["test", &s(&prog), "--fakes", &s(&t2)]);
        assert_eq!(code, 0, "{engine}: {out}{err}");
        assert!(!dir.join("never").exists());
    }
}

// ---------- drics capabilities and drics test ----------

#[test]
fn capabilities_name_the_library_call_and_the_narrowest_grant() {
    let (code, out, err) = drics("vm", &["capabilities", "tests/fs/every.drc"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("  File   main → read_file (line 23)\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "         reading and writing: the narrowest grant is `File.read:PATH,File.write:PATH`"
        ),
        "{out}"
    );
    assert!(!out.contains("__fs_"), "{out}");
    let dir = workdir("caps");
    let p = dir.join("r.drc");
    std::fs::write(
        &p,
        "import std.fs\n\nfn main() -> Result<Unit, Str> uses Io, File {\n    print(fs.walk(\".\")?)\n    Ok(())\n}\n\ntest \"writes\" uses File {\n    expect fs.append(\"x\", \"y\").is_ok()\n}\n",
    )
    .unwrap();
    let (_, out, _) = drics("vm", &["capabilities", &s(&p)]);
    assert!(
        out.contains("main: File, Io\n  File   main → fs.walk (line 4)\n         reading: the narrowest grant is `File.read:PATH`\n"),
        "{out}"
    );
    assert!(
        out.contains("         writing: the narrowest grant is `File.write:PATH`"),
        "{out}"
    );
    let (_, out, _) = drics("vm", &["capabilities", &s(&p), "--json"]);
    assert!(out.contains("\"file_access\":[\"read\"]"), "{out}");
    assert!(out.contains("\"file_access\":[\"write\"]"), "{out}");
    // `drics test` keeps `File` as it was (RFC 0011, 3.5): granted unless `--allow` says not.
    let (code, out, err) = drics("vm", &["test", &s(&p), "--allow", "File.read:."]);
    assert_eq!(code, 1, "{out}");
    assert!(
        err.contains("error[E442]: the path `x` at line 9 is outside the granted `File` paths `File.read:.` (writing)"),
        "{err}"
    );
}

// ---------- drics mcp ----------

fn mcp(root: &Path, flags: &[&str], calls: &[(&str, &str)]) -> Vec<String> {
    use std::io::Write as _;
    let mut lines = vec![
        r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#.to_string(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
    ];
    for (k, (tool, args)) in calls.iter().enumerate() {
        lines.push(format!(
            r#"{{"jsonrpc":"2.0","id":{},"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#,
            k + 1
        ));
    }
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_drics"));
    cmd.arg("mcp").arg("--root").arg(root).args(flags);
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all((lines.join("\n") + "\n").as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    (1..=calls.len())
        .map(|k| {
            stdout
                .lines()
                .find(|l| {
                    l.contains(&format!("\"id\":{k},")) || l.contains(&format!("\"id\":{k}}}"))
                })
                .unwrap_or_else(|| panic!("no reply {k}: {stdout}"))
                .to_string()
        })
        .collect()
}

#[test]
fn mcp_reads_with_std_fs_and_never_writes_without_write() {
    let root = workdir("mcp");
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("docs/a.md"), "# A\n").unwrap();
    std::fs::write(
        root.join("lister.drc"),
        "import std.fs\n\nfn main() -> Result<Unit, Str> uses Io, File {\n    print(fs.walk(\"docs\")?)\n    Ok(())\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("writer.drc"),
        "import std.fs\n\nfn main() uses Io, File {\n    print(fs.make_dir(\"made\"))\n}\n",
    )
    .unwrap();
    // A write whose path is computed at run time is refused before the run all the same; and
    // the grant itself is `File.read:` (r[0]), so the sandbox would refuse it too.
    std::fs::write(
        root.join("sneaky.drc"),
        "import std.fs\n\nfn main() uses Io, File, Env {\n    let p = \"docs/\" + \"b.md\"\n    print(fs.append(p, \"x\"))\n}\n",
    )
    .unwrap();
    let r = mcp(
        &root,
        &[],
        &[
            ("run", r#"{"path":"lister.drc"}"#),
            ("run", r#"{"path":"writer.drc"}"#),
            ("run", r#"{"path":"sneaky.drc"}"#),
            (
                "run",
                r#"{"path":"lister.drc","allow":["Io","File.write:."]}"#,
            ),
        ],
    );
    assert!(
        r[0].contains("docs/a.md") && r[0].contains("File.read:"),
        "{}",
        r[0]
    );
    assert!(
        r[1].contains("E447") && r[1].contains("fs.make_dir"),
        "{}",
        r[1]
    );
    assert!(
        r[2].contains("E447") && r[2].contains("fs.append"),
        "{}",
        r[2]
    );
    assert!(r[3].contains("E447"), "{}", r[3]);
    assert!(!root.join("made").exists());
    assert!(!root.join("docs/b.md").exists());
    // With --write, std.fs may change files under the root, and only there.
    std::fs::write(
        root.join("far.drc"),
        "import std.fs\n\nfn main() uses Io, File {\n    let p = \"../\" + \"far-made\"\n    print(fs.make_dir(p))\n}\n",
    )
    .unwrap();
    let r = mcp(
        &root,
        &["--write"],
        &[
            ("run", r#"{"path":"writer.drc"}"#),
            ("run", r#"{"path":"far.drc"}"#),
        ],
    );
    assert!(r[0].contains("Ok(())"), "{}", r[0]);
    assert!(root.join("made").is_dir());
    assert!(r[1].contains("R015"), "{}", r[1]);
    assert!(!root.parent().unwrap().join("far-made").exists());
}

/// proofs/FINDINGS.md, F-16, M1: `fs.temp_dir` read `$TMPDIR` (the environment) and the clock
/// (for its name) under a grant of `File` alone. Now it reads `TMPDIR` only when the run may
/// (no `--allow`, `Env` or `Env:TMPDIR`), else uses `/tmp`, and the name is
/// `drics-<16 random hex digits>-<n>`, with nothing from the clock or the process id.
#[test]
fn temp_dir_reads_tmpdir_only_with_env_and_names_by_os_randomness() {
    let dir = workdir("temp-grants");
    let secret = dir.join("tmpsecret_ABC");
    std::fs::create_dir_all(&secret).unwrap();
    let prog = dir.join("t.drc");
    std::fs::write(
        &prog,
        "import std.fs\n\nfn main() uses Io, File {\n    match fs.temp_dir() {\n        Ok(p) => {\n            print(p)\n            let _ = fs.remove_tree(p)\n        }\n        Err(e) => print(e),\n    }\n}\n",
    )
    .unwrap();
    let run = |engine: &str, allow: Option<&str>| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_drics"));
        c.current_dir(&dir)
            .args(["run", "t.drc"])
            .env("DRICS_ENGINE", engine)
            .env("TMPDIR", &secret);
        if let Some(a) = allow {
            c.args(["--allow", a]);
        }
        let out = c.output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let named = |p: &str| {
        let name = Path::new(p)
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        let parts: Vec<&str> = name.split('-').collect();
        parts.len() == 3
            && parts[0] == "drics"
            && parts[1].len() == 16
            && parts[1].chars().all(|c| c.is_ascii_hexdigit())
            && parts[2].parse::<u64>().is_ok()
    };
    let pid_free = |p: &str| !p.contains(&format!("-{}-", std::process::id()));
    for engine in ["tree", "vm"] {
        for allow in ["Io,File", "Io,File,Env:HOME"] {
            let p = run(engine, Some(allow));
            assert!(p.starts_with("/tmp/drics-"), "{engine} {allow}: {p}");
            assert!(!p.contains("tmpsecret"), "{p}");
            assert!(named(&p) && pid_free(&p), "{p}");
        }
        for allow in [Some("Io,File,Env"), Some("Io,File,Env:TMPDIR"), None] {
            let p = run(engine, allow);
            assert!(
                Path::new(&p).starts_with(&secret),
                "{engine} {allow:?}: {p}"
            );
            assert!(named(&p), "{p}");
        }
    }
    // Two calls never give the same name.
    let (a, b) = (run("vm", Some("Io,File")), run("vm", Some("Io,File")));
    assert_ne!(a, b);
}
