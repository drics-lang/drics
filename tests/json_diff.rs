//! The permanent differential test of std.json's Rust fast path (0.9.13; Hardik's JSON
//! decision 3, docs/APPROVALS.md). `src/stdjson.rs` parses and writes JSON in Rust on the
//! tree-walker and the VM; the Drics code in `src/std/json.drc` is the reference, and
//! `DRICS_JSON=reference` runs it instead. Fuzzed texts, valid and invalid, must give the same
//! values, the same texts and the same error messages on every path.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("json-diff-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `drics args` on `engine`, with the reference JSON code or the fast path.
fn drics(engine: &str, reference: bool, args: &[&str]) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_drics"));
    c.current_dir(repo())
        .args(args)
        .env("DRICS_ENGINE", engine)
        .env_remove("DRICS_VM_REPORT");
    if reference {
        c.env("DRICS_JSON", "reference");
    } else {
        c.env_remove("DRICS_JSON");
    }
    let out = c.output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A small, seeded generator (xorshift64*), so every run tests the same texts.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.below(xs.len())]
    }
}

fn space(r: &mut Rng) -> &'static str {
    ["", "", "", " ", "\n", "\t ", "\r\n  "][r.below(7)]
}

fn number(r: &mut Rng) -> String {
    r.pick(&[
        "0",
        "-0",
        "7",
        "-12",
        "3.25",
        "-0.5e-3",
        "1e9",
        "2E+2",
        "1e400",
        "-1e400",
        "9223372036854775807",
        "9223372036854775808",
        "-9223372036854775808",
        "-9223372036854775809",
        "123456789012345678901234567890",
        "0.1",
        "1.7976931348623157e308",
        "5e-324",
        "1e-400",
        "123456789.123456789e5",
        "01",
        "1.",
        ".5",
        "-",
        "1e",
        "1e+",
        "+1",
        "0x10",
    ])
    .to_string()
}

fn string(r: &mut Rng) -> String {
    let mut s = String::from("\"");
    for _ in 0..r.below(6) {
        s.push_str(r.pick(&[
            "a",
            "key",
            " ",
            "é",
            "😀",
            "\\n",
            "\\\"",
            "\\\\",
            "\\/",
            "\\b\\f\\r\\t",
            "\\u0041",
            "\\u00e9",
            "\\ud83d\\ude00",
            "\\ud83d",
            "\\ude00",
            "\\ud83dx",
            "\\u12",
            "\\x",
            "\u{1}",
            "\t",
            "/",
            "~",
            "${",
        ]));
    }
    if r.below(20) > 0 {
        s.push('"');
    }
    s
}

fn value(r: &mut Rng, depth: usize, out: &mut String) {
    let k = if depth > 4 { r.below(5) } else { r.below(9) };
    match k {
        0 => out.push_str(r.pick(&["null", "true", "false", "nul", "tru", "True"])),
        1 | 2 => out.push_str(&number(r)),
        3 | 4 => out.push_str(&string(r)),
        5 | 6 => {
            out.push('[');
            let n = r.below(4);
            for i in 0..n {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(space(r));
                value(r, depth + 1, out);
                out.push_str(space(r));
            }
            out.push(']');
        }
        _ => {
            out.push('{');
            let n = r.below(4);
            for i in 0..n {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(space(r));
                // Few key names, so that a key twice in one object is common.
                out.push_str(r.pick(&["\"x\"", "\"y\"", "\"tags\"", "\"big\"", "\"a/b\""]));
                out.push_str(space(r));
                out.push(':');
                out.push_str(space(r));
                value(r, depth + 1, out);
            }
            out.push('}');
        }
    }
}

/// A random edit, so that most texts have one mistake somewhere.
fn mutate(r: &mut Rng, text: &str) -> String {
    let mut cs: Vec<char> = text.chars().collect();
    let edits = r.below(3);
    for _ in 0..edits {
        let at = if cs.is_empty() { 0 } else { r.below(cs.len()) };
        match r.below(5) {
            0 if !cs.is_empty() => {
                cs.remove(at);
            }
            1 => {
                let c = r.pick(&[
                    ",", ":", "[", "]", "{", "}", "\"", "\\", "0", "-", "e", " ", "\n",
                ]);
                cs.insert(at, c.chars().next().unwrap());
            }
            2 => cs.truncate(at),
            3 if cs.len() > 1 => {
                let b = r.below(cs.len());
                cs.swap(at, b);
            }
            _ => {
                let seg: Vec<char> = cs[at..].iter().take(4).copied().collect();
                for (k, c) in seg.into_iter().enumerate() {
                    cs.insert(at + k, c);
                }
            }
        }
    }
    cs.into_iter().collect()
}

fn texts(seed: u64, n: usize) -> Vec<String> {
    let mut r = Rng(seed);
    let mut out = vec![
        String::new(),
        " ".into(),
        "[".repeat(128) + &"]".repeat(128),
        "[".repeat(129) + &"]".repeat(129),
        "{\"a\":".repeat(129) + "1" + &"}".repeat(129),
        "[".repeat(3000),
        "{\"x\": 1, \"tags\": [\"a\"], \"y\": 2, \"big\": 123456789012345678901234567890}".into(),
        "{\"x\": 99999999999999999999, \"tags\": []}".into(),
        "{\"x\": 1, \"x\": 2}".into(),
        "[1, 2,]".into(),
        "{\"a\" 1}".into(),
        "\"\\ud800\"".into(),
        "1 2".into(),
        "[1e999]".into(),
        "\u{feff}[]".into(),
    ];
    while out.len() < n {
        let mut t = String::new();
        t.push_str(space(&mut r));
        value(&mut r, 0, &mut t);
        t.push_str(space(&mut r));
        if r.below(2) == 0 {
            t = mutate(&mut r, &t);
        }
        out.push(t);
    }
    out
}

/// Base64 (RFC 4648), so that each text is one line whatever it holds.
fn base64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[test]
fn the_fast_path_and_the_reference_agree_on_fuzzed_texts() {
    let dir = workdir("fuzz");
    let all = texts(0x9e37_79b9_7f4a_7c15, 3000);
    let file = dir.join("texts.b64");
    let lines: Vec<String> = all.iter().map(|t| base64(t.as_bytes())).collect();
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let f = file.to_str().unwrap();
    let prog = "tests/json/diff.drc";
    let fast = drics("vm", false, &["run", prog, f]);
    assert_eq!(fast.0, 0, "{}", fast.2);
    let out = &fast.1;
    // The corpus has both kinds of text, and errors of many kinds.
    let ok = out
        .lines()
        .filter(|l| {
            l.starts_with('#') && l.split_once(' ').is_some_and(|(_, r)| r.starts_with("ok "))
        })
        .count();
    let errors = out.matches(" error at ").count();
    assert!(ok > 300, "{ok} valid texts");
    assert!(errors > 1000, "{errors} errors");
    for why in [
        "appears twice",
        "never closed",
        "lone surrogate",
        "too large for a Float",
        "nested deeper",
        "text after the value",
        "unknown escape",
        "a control character",
        "Big(",
    ] {
        assert!(out.contains(why), "no case with `{why}`");
    }
    for (engine, reference) in [("vm", true), ("tree", false), ("tree", true)] {
        let other = drics(engine, reference, &["run", prog, f]);
        if other != fast {
            let a: Vec<&str> = fast.1.split("\n#").collect();
            let b: Vec<&str> = other.1.split("\n#").collect();
            let first = a.iter().zip(&b).position(|(x, y)| x != y);
            panic!(
                "{engine} (reference: {reference}) differs from the VM's fast path at {:?}:\n{:?}\n{:?}\n{}",
                first,
                first.map(|i| a[i]),
                first.map(|i| b.get(i)),
                other.2
            );
        }
    }
}

#[test]
fn r701_comes_from_the_same_place_on_both_paths() {
    let dir = workdir("r701");
    let path = dir.join("main.drc");
    std::fs::write(
        &path,
        "import std.json\n\nfn main() uses Io {\n    let v = json.Obj([(\"a\", json.Arr([json.Int(1), json.Float((0.0 - 1.0).sqrt())]))])\n    print(json.pretty(v))\n}\n",
    )
    .unwrap();
    let p = path.to_str().unwrap();
    let fast = drics("vm", false, &["run", p]);
    assert_eq!(fast.0, 1);
    assert!(
        fast.2
            .contains("`json.pretty`: the Float at /a/1 is NaN, which JSON cannot represent"),
        "{}",
        fast.2
    );
    for (engine, reference) in [("vm", true), ("tree", false), ("tree", true)] {
        assert_eq!(
            drics(engine, reference, &["run", p]),
            fast,
            "{engine} {reference}"
        );
    }
}

#[test]
fn the_json_laws_hold_under_props_on_both_paths() {
    // The same seeds give the same cases, so the reports must be identical too.
    let prog = "tests/json/laws.drc";
    for seed in ["1", "7"] {
        let args = ["test", "--props", "--verbose", "--seed", seed, prog];
        let fast = drics("vm", false, &args);
        let all = fast.1.clone() + &fast.2;
        assert_eq!(fast.0, 0, "{all}");
        assert!(all.contains(", 0 failed"), "{all}");
        assert_eq!(drics("vm", true, &args), fast, "seed {seed}");
    }
}
