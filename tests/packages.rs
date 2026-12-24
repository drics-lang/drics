//! Local dependencies (RFC 0012, A.1 and A.2; G3 row 11a, first stage): `[dependencies]`
//! with `path`, `[grants]`, and the checks E270, E274, E281, E282, E286, E600 and E613.
//! Each program is written to its own directory under `target/tmp`, the application in
//! `app/` and its dependencies beside it; their files are shown relative to the
//! application's root, as `../text_utils/lib.drc`.

use std::path::{Path, PathBuf};

use drics::diag::Diag;
use drics::interp::Interp;
use drics::modules::Loaded;

fn program(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("packages")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

fn load(dir: &Path) -> Loaded {
    drics::modules::load(dir.join("app/main.drc").to_str().unwrap()).expect("the entry can be read")
}

fn errors(l: &Loaded) -> Vec<(&'static str, String)> {
    l.diags
        .iter()
        .filter(|d| d.is_error())
        .map(|d| (d.code, d.msg.clone()))
        .collect()
}

/// The first diagnostic with `code`, with its file (under the directory) and line.
fn find<'l>(l: &'l Loaded, dir: &Path, code: &str) -> (&'l Diag, String, usize) {
    let d = l
        .diags
        .iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("no {code} in {:?}", l.diags));
    let file = l.file.file_name(d.at).replace('\\', "/");
    let prefix = format!("{}/", dir.to_string_lossy().replace('\\', "/"));
    let file = file.strip_prefix(&prefix).unwrap_or(&file).to_string();
    (d, file, l.file.line_col(d.at).0)
}

fn run(l: &Loaded) -> Vec<String> {
    assert!(errors(l).is_empty(), "unexpected errors: {:?}", errors(l));
    let mut it = Interp::new(l.prog.as_ref().unwrap(), false);
    it.run_main().expect("main runs");
    it.output
}

const LIB_TOML: &str = "[package]\nname = \"text_utils\"\nversion = \"0.1.0\"\n";
const LIB: &str = "import words\n\npub fn shout(s: Str) -> Str {\n    s.upper() + \"!\"\n}\n\npub fn count(s: Str) -> Int {\n    words.split_words(s).len()\n}\n";
const WORDS: &str = "pub fn split_words(s: Str) -> List<Str> {\n    s.split(\" \")\n}\n";
const MAIN: &str = "import text_utils\n\nfn main() uses Io {\n    print(text_utils.shout(\"hi\"))\n    print(text_utils.count(\"a b c\"))\n}\n";

fn app_toml(grants: &str) -> String {
    format!(
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n\n[dependencies]\ntext_utils = {{ path = \"../text_utils\" }}\n{grants}"
    )
}

#[test]
fn a_path_dependency_is_imported_by_its_key_with_its_own_modules() {
    let toml = app_toml("\n[grants]\n\"text_utils\" = []\n");
    let dir = program(
        "path-dep",
        &[
            ("app/drics.toml", &toml),
            ("app/main.drc", MAIN),
            ("text_utils/drics.toml", LIB_TOML),
            ("text_utils/lib.drc", LIB),
            ("text_utils/words.drc", WORDS),
        ],
    );
    let l = load(&dir);
    assert_eq!(run(&l), vec!["HI!", "3"]);
    // The package's modules are `text_utils` (lib.drc) and `text_utils.words`.
    let mut paths: Vec<&str> = l.modules.iter().map(|m| m.path.as_str()).collect();
    paths.sort();
    assert_eq!(paths, vec!["main", "text_utils", "text_utils.words"]);
    assert_eq!(l.packages.len(), 1);
    assert_eq!(l.packages[0].key, "text_utils");
    assert!(l.packages[0].grant.is_empty());
}

#[test]
fn e270_a_dependency_granted_nothing_cannot_use_an_effect() {
    let toml = app_toml("\n[grants]\n\"text_utils\" = []\n");
    let lib = format!("{LIB}\npub fn log(s: Str) uses Io {{\n    print(s)\n}}\n");
    let dir = program(
        "e270",
        &[
            ("app/drics.toml", &toml),
            ("app/main.drc", MAIN),
            ("text_utils/drics.toml", LIB_TOML),
            ("text_utils/lib.drc", &lib),
            ("text_utils/words.drc", WORDS),
        ],
    );
    let l = load(&dir);
    assert_eq!(
        errors(&l),
        vec![(
            "E270",
            "dependency `text_utils` uses `Io` in fn `log` (module `text_utils`), but drics.toml grants it nothing".to_string()
        )]
    );
    let (d, file, line) = find(&l, &dir, "E270");
    assert_eq!((file.as_str(), line), ("../text_utils/lib.drc", 11));
    assert!(
        d.notes
            .iter()
            .any(|n| n == "the grant is on line 10 of drics.toml"),
        "{d:?}"
    );
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("`Io` is used by: log → print")),
        "{d:?}"
    );
    assert!(d.fix.as_deref().unwrap().contains("no tool widens a grant"));
    assert!(d.edit.is_none(), "only a person widens a grant");
}

#[test]
fn a_granted_effect_is_allowed_and_runs() {
    let toml = app_toml("\n[grants]\n\"text_utils\" = [\"Io\"]\n");
    let lib = format!("{LIB}\npub fn log(s: Str) uses Io {{\n    print(s)\n}}\n");
    let main =
        "import text_utils\n\nfn main() uses Io {\n    text_utils.log(\"from the package\")\n}\n";
    let dir = program(
        "granted",
        &[
            ("app/drics.toml", &toml),
            ("app/main.drc", main),
            ("text_utils/drics.toml", LIB_TOML),
            ("text_utils/lib.drc", &lib),
            ("text_utils/words.drc", WORDS),
        ],
    );
    assert_eq!(run(&load(&dir)), vec!["from the package"]);
}

#[test]
fn e281_every_dependency_needs_a_grant_and_the_edit_adds_a_pure_one() {
    // No `[grants]` table: the edit adds it at the end.
    let toml = app_toml("");
    let dir = program(
        "e281",
        &[
            ("app/drics.toml", &toml),
            ("app/main.drc", MAIN),
            ("text_utils/drics.toml", LIB_TOML),
            ("text_utils/lib.drc", LIB),
            ("text_utils/words.drc", WORDS),
        ],
    );
    let l = load(&dir);
    assert_eq!(
        errors(&l),
        vec![(
            "E281",
            "dependency `text_utils` has no entry in `[grants]`".to_string()
        )]
    );
    let (d, file, line) = find(&l, &dir, "E281");
    assert_eq!((file.as_str(), line), ("app/drics.toml", 7));
    let edit = d.edit.as_ref().expect("an edit");
    assert_eq!(edit.id, "add-grant");
    assert_eq!(edit.edits[0].text, "\n[grants]\n\"text_utils\" = []\n");
    // With the edit applied, the program checks and runs.
    let fixed = format!("{toml}{}", edit.edits[0].text);
    std::fs::write(dir.join("app/drics.toml"), &fixed).unwrap();
    assert_eq!(run(&load(&dir)), vec!["HI!", "3"]);
    // With a `[grants]` table, the line goes right after its header.
    let toml = app_toml("\n[grants]\n# reviewed\n");
    std::fs::write(dir.join("app/drics.toml"), &toml).unwrap();
    let l = load(&dir);
    let (d, _, _) = find(&l, &dir, "E281");
    let e = &d.edit.as_ref().unwrap().edits[0];
    assert_eq!(e.text, "\"text_utils\" = []\n");
    let after = &l.file.text[..e.start];
    assert!(after.ends_with("[grants]\n"), "{after:?}");
}

#[test]
fn e274_a_grant_that_names_no_dependency_or_an_unknown_or_narrowed_effect() {
    let toml = app_toml(
        "\n[grants]\n\"text_utils\" = [\"Files\", \"Net:api.example.com:443\"]\n\"text_util\" = []\n\"other\" = \"Io\"\n",
    );
    let dir = program(
        "e274",
        &[
            ("app/drics.toml", &toml),
            ("app/main.drc", MAIN),
            ("text_utils/drics.toml", LIB_TOML),
            ("text_utils/lib.drc", LIB),
            ("text_utils/words.drc", WORDS),
        ],
    );
    let l = load(&dir);
    let msgs: Vec<String> = errors(&l)
        .into_iter()
        .map(|(c, m)| format!("{c} {m}"))
        .collect();
    assert_eq!(
        msgs,
        vec![
            "E274 drics.toml: the grant of `text_utils` names an unknown effect `Files`",
            "E274 drics.toml: the grant `Net:api.example.com:443` of `text_utils` is narrowed, which is not supported yet",
            "E274 drics.toml: the grant of `other` must be a list of effects",
            "E274 drics.toml: the grant `\"text_util\"` names no dependency",
        ]
    );
    let fixes: Vec<&str> = l.diags.iter().filter_map(|d| d.fix.as_deref()).collect();
    assert!(fixes.contains(&"did you mean `File`?"), "{fixes:?}");
    assert!(
        fixes.contains(&"did you mean `\"text_utils\"`?"),
        "{fixes:?}"
    );
    assert!(
        fixes.contains(&"grant `\"Net\"` after reviewing the package, or nothing"),
        "{fixes:?}"
    );
}

#[test]
fn e282_a_malformed_source_and_e612_for_sources_not_read_yet() {
    let cases = [
        (
            "text_utils = \"^1.2\"",
            "E282",
            "drics.toml: malformed version `^1.2` for `text_utils`",
        ),
        (
            "text_utils = { path = \"../text_utils\", version = \"1.0.0\" }",
            "E282",
            "drics.toml: the dependency `text_utils` has more than one source",
        ),
        (
            "text_utils = { rev = \"abc\" }",
            "E282",
            "drics.toml: the dependency `text_utils` has no source",
        ),
        (
            "text_utils = { version = \"2.1.0\", effects = [\"Net\"] }",
            "E282",
            "drics.toml: unknown key `effects` in the dependency `text_utils`",
        ),
        (
            "text_utils = { pth = \"../text_utils\" }",
            "E282",
            "drics.toml: unknown key `pth` in the dependency `text_utils`",
        ),
        (
            "text_utils = \"1.4.2\"",
            "E612",
            "drics.toml: registry dependencies are not supported yet (`text_utils`)",
        ),
        // Git sources are read since the fifth step; a short commit is E284.
        (
            "text_utils = { git = \"https://example.org/t.git\", rev = \"3f9c1e0\" }",
            "E284",
            "drics.toml: the git dependency `text_utils` must name a full 40-digit commit in `rev`: `rev = \"3f9c1e0\"` is not a full commit: tags and branches can be moved, and a short commit can match more than one",
        ),
    ];
    for (line, code, msg) in cases {
        let toml = format!(
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\n{line}\n\n[grants]\n\"text_utils\" = []\n"
        );
        let dir = program(
            "e282",
            &[
                ("app/drics.toml", &toml),
                ("app/main.drc", "fn main() {\n}\n"),
            ],
        );
        let l = load(&dir);
        let first = l
            .diags
            .iter()
            .find(|d| d.is_error())
            .unwrap_or_else(|| panic!("no error for {line}"));
        assert_eq!((first.code, first.msg.as_str()), (code, msg), "{line}");
    }
    // The `effects` of the old RFC 0003 form says where grants go now.
    let toml = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\ns = { version = \"2.1.0\", effects = [\"Net\"] }\n";
    let dir = program(
        "e282-effects",
        &[
            ("app/drics.toml", toml),
            ("app/main.drc", "fn main() {\n}\n"),
        ],
    );
    let l = load(&dir);
    let (d, _, _) = find(&l, &dir, "E282");
    assert_eq!(
        d.fix.as_deref(),
        Some("remove `effects` here, and write the grant as `\"s\" = [...]` under `[grants]`")
    );
}

#[test]
fn e270_a_grant_may_not_be_wider_than_the_packages_own_effects() {
    let toml = app_toml("\n[grants]\n\"text_utils\" = [\"Net\"]\n");
    let dir = program(
        "e270-ceiling",
        &[
            ("app/drics.toml", &toml),
            ("app/main.drc", MAIN),
            ("text_utils/drics.toml", LIB_TOML),
            ("text_utils/lib.drc", LIB),
            ("text_utils/words.drc", WORDS),
        ],
    );
    let l = load(&dir);
    assert_eq!(
        errors(&l),
        vec![(
            "E270",
            "the grant of `text_utils` allows `Net`, which the package's `effects` does not (drics.toml, line 4)".to_string()
        )]
    );
    let (d, file, line) = find(&l, &dir, "E270");
    assert_eq!((file.as_str(), line), ("app/drics.toml", 10));
    assert_eq!(
        d.notes,
        vec!["the package itself may not use `Net`, so it cannot pass it on"]
    );
}

#[test]
fn a_package_passes_on_only_what_it_was_granted() {
    // app grants mid `Io`; mid grants leaf `Io` and `File`; leaf uses `File`.
    let app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmid = { path = \"../mid\" }\n\n[grants]\n\"mid\" = [\"Io\"]\n";
    let mid = "[package]\nname = \"mid\"\nversion = \"0.1.0\"\n\n[dependencies]\nleaf = { path = \"../leaf\" }\n\n[grants]\n\"leaf\" = [\"Io\", \"File\"]\n";
    let leaf = "[package]\nname = \"leaf\"\nversion = \"0.1.0\"\n";
    let dir = program(
        "transitive",
        &[
            ("app/drics.toml", app),
            (
                "app/main.drc",
                "import mid\n\nfn main() uses Io {\n    mid.hello()\n}\n",
            ),
            ("mid/drics.toml", mid),
            (
                "mid/lib.drc",
                "import leaf\n\npub fn hello() uses Io {\n    leaf.say(\"hello\")\n}\n",
            ),
            ("leaf/drics.toml", leaf),
            (
                "leaf/lib.drc",
                "pub fn say(s: Str) uses Io {\n    print(s)\n}\n\npub fn keep(s: Str) uses File {\n    ()\n}\n",
            ),
        ],
    );
    let l = load(&dir);
    assert_eq!(
        errors(&l),
        vec![(
            "E270",
            "dependency `leaf` uses `File` in fn `keep` (module `leaf`), but `mid`'s drics.toml grants it only `Io`".to_string()
        )]
    );
    let (d, file, _) = find(&l, &dir, "E270");
    assert_eq!(file, "../leaf/lib.drc");
    assert!(
        d.notes.iter().any(|n| n.contains("[pkg.grant.transitive]")),
        "{d:?}"
    );
    // Without `keep`, the chain app → mid → leaf runs.
    std::fs::write(
        dir.join("leaf/lib.drc"),
        "pub fn say(s: Str) uses Io {\n    print(s)\n}\n",
    )
    .unwrap();
    assert_eq!(run(&load(&dir)), vec!["hello"]);
}

#[test]
fn a_missing_package_a_misnamed_one_and_a_key_that_is_a_local_module() {
    // No directory.
    let toml = app_toml("\n[grants]\n\"text_utils\" = []\n");
    let dir = program(
        "missing",
        &[("app/drics.toml", &toml), ("app/main.drc", MAIN)],
    );
    let l = load(&dir);
    let (d, file, line) = find(&l, &dir, "E600");
    assert_eq!(
        d.msg,
        "cannot find the package `text_utils`: there is no directory `../text_utils`"
    );
    assert_eq!((file.as_str(), line), ("app/main.drc", 1));
    assert_eq!(
        d.notes,
        vec!["drics.toml, line 7, gives `text_utils = { path = \"../text_utils\" }`"]
    );
    // A directory with no drics.toml, then one with no lib.drc.
    let dir = program(
        "no-manifest",
        &[
            ("app/drics.toml", &toml),
            ("app/main.drc", MAIN),
            ("text_utils/words.drc", WORDS),
        ],
    );
    let l = load(&dir);
    let (d, _, _) = find(&l, &dir, "E600");
    assert_eq!(
        d.msg,
        "cannot find the package `text_utils`: `../text_utils` has no drics.toml, so it is not a package"
    );
    std::fs::write(dir.join("text_utils/drics.toml"), LIB_TOML).unwrap();
    let l = load(&dir);
    let (d, _, _) = find(&l, &dir, "E600");
    assert_eq!(
        d.msg,
        "cannot find module `text_utils`: the package `text_utils` has no `lib.drc`, which `import text_utils` loads"
    );
    // The package's own name differs from its key.
    std::fs::write(
        dir.join("text_utils/drics.toml"),
        "[package]\nname = \"textutils\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("text_utils/lib.drc"), LIB).unwrap();
    let l = load(&dir);
    let (d, _, _) = find(&l, &dir, "E282");
    assert_eq!(
        d.msg,
        "the package at `../text_utils` is named `textutils`, not `text_utils`"
    );
    // A key that is also a module of the application.
    std::fs::write(dir.join("text_utils/drics.toml"), LIB_TOML).unwrap();
    std::fs::write(
        dir.join("app/text_utils.drc"),
        "pub fn f() -> Int {\n    1\n}\n",
    )
    .unwrap();
    let l = load(&dir);
    let (d, file, _) = find(&l, &dir, "E613");
    assert_eq!(
        d.msg,
        "`text_utils` is both a dependency and a local module"
    );
    assert_eq!(file, "app/drics.toml");
}

#[test]
fn e286_one_package_under_two_names() {
    let app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\ntext_utils = { path = \"../text_utils\" }\nmid = { path = \"../mid\" }\n\n[grants]\n\"text_utils\" = []\n\"mid\" = []\n";
    let mid = "[package]\nname = \"mid\"\nversion = \"0.1.0\"\n\n[dependencies]\ntu = { path = \"../text_utils\" }\n\n[grants]\n\"tu\" = []\n";
    let dir = program(
        "e286",
        &[
            ("app/drics.toml", app),
            (
                "app/main.drc",
                "import mid\nimport text_utils\n\nfn main() uses Io {\n    print(text_utils.shout(mid.name()))\n}\n",
            ),
            ("mid/drics.toml", mid),
            (
                "mid/lib.drc",
                "import tu\n\npub fn name() -> Str {\n    tu.shout(\"mid\")\n}\n",
            ),
            ("text_utils/drics.toml", LIB_TOML),
            ("text_utils/lib.drc", LIB),
            ("text_utils/words.drc", WORDS),
        ],
    );
    let l = load(&dir);
    let (d, file, _) = find(&l, &dir, "E286");
    assert_eq!(
        d.msg,
        "the package at `../text_utils` is imported under two names, `text_utils` and `tu`"
    );
    assert_eq!(file, "../mid/lib.drc");
}
