//! Modules, imports and effect budgets (RFC 0009): programs of several files, each
//! written to its own directory under `target/tmp`, then loaded, checked and run.

use std::path::{Path, PathBuf};

use drics::diag::Diag;
use drics::interp::{Interp, TestResult};
use drics::modules::Loaded;

/// Writes the files of a program to a fresh directory and returns it.
fn program(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("modules")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

fn load(dir: &Path, entry: &str) -> Loaded {
    drics::modules::load(dir.join(entry).to_str().unwrap()).expect("the entry can be read")
}

fn codes(l: &Loaded) -> Vec<&'static str> {
    l.diags.iter().map(|d| d.code).collect()
}

/// The diagnostic with `code`, with its file (under the directory) and line.
fn find<'l>(l: &'l Loaded, dir: &Path, code: &str) -> (&'l Diag, String, usize) {
    let d = l
        .diags
        .iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("no {code} in {:?}", l.diags));
    let file = l.file.file_name(d.at);
    let prefix = format!("{}/", dir.to_string_lossy());
    let file = file.strip_prefix(&prefix).unwrap_or(file).to_string();
    (d, file, l.file.line_col(d.at).0)
}

/// Runs `main` and returns what it printed.
fn run(l: &Loaded) -> Vec<String> {
    let errors: Vec<&Diag> = l.diags.iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    let prog = l.prog.as_ref().unwrap();
    let mut it = Interp::new(prog, false);
    it.run_main().expect("main runs");
    it.output
}

/// Runs the tests: (name, passed).
fn tests(l: &Loaded) -> Vec<(String, bool)> {
    let prog = l.prog.as_ref().unwrap();
    let mut it = Interp::new(prog, false);
    prog.tests
        .iter()
        .map(|t| (t.name.clone(), matches!(it.run_test(t), TestResult::Pass)))
        .collect()
}

fn drics(args: &[&str]) -> (i32, String, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn shop_files() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/modules");
    ["drics.toml", "shop.drc", "catalog.drc", "pricing.drc"]
        .iter()
        .map(|f| {
            (
                f.to_string(),
                std::fs::read_to_string(root.join(f)).unwrap(),
            )
        })
        .collect()
}

fn as_refs(files: &[(String, String)]) -> Vec<(&str, &str)> {
    files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect()
}

const MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n";

// ---------- working programs ----------

#[test]
fn the_three_module_shop_runs_and_its_tests_are_named_by_module() {
    let (code, out, err) = drics(&["run", "examples/modules/shop.drc"]);
    assert_eq!((code, out.as_str()), (0, "total: 130\n"), "{err}");
    let (code, out, _) = drics(&["test", "examples/modules/shop.drc", "--verbose"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "test pricing: tax rounds half up ... ok\n\
         test catalog: a row needs two parts ... ok\n\
         test an unknown product is reported ... ok\n\
         \n3 passed, 0 failed\n"
    );
    let (code, _, err) = drics(&["check", "examples/modules/shop.drc"]);
    assert_eq!((code, err.as_str()), (0, "examples/modules/shop.drc: ok\n"));
}

#[test]
fn adding_uses_file_in_pricing_is_e610() {
    let mut files = shop_files();
    for (name, text) in files.iter_mut() {
        if name == "pricing.drc" {
            text.push_str(
                "\npub fn quote(path: Str) -> Int uses File {\n    match read_file(path) {\n        Ok(t) => t.len(),\n        Err(_) => 0,\n    }\n}\n",
            );
        }
    }
    let dir = program("shop-e610", &as_refs(&files));
    let l = load(&dir, "shop.drc");
    assert_eq!(codes(&l), vec!["E610"]);
    let (d, file, line) = find(&l, &dir, "E610");
    assert_eq!((file.as_str(), line), ("pricing.drc", 29));
    assert_eq!(
        d.msg,
        "module `pricing` may not use effects (drics.toml, line 8), but fn `quote` uses `File`"
    );
    assert_eq!(
        d.notes,
        vec!["`File` is used by: quote → read_file (line 30)"]
    );
    assert!(
        d.fix.as_deref().unwrap().starts_with(
            "keep the `File` code out of `pricing`: do it in a module that may use `File` (here `catalog` or `shop`)"
        ),
        "{:?}",
        d.fix
    );
    assert!(d.edit.is_none(), "a budget is never widened by a tool");
}

#[test]
fn a_diamond_loads_its_shared_module_once() {
    let dir = program(
        "diamond",
        &[
            (
                "main.drc",
                "import a\nimport b\n\nfn main() uses Io {\n    print(a.f() + b.g())\n}\n",
            ),
            (
                "a.drc",
                "import c\n\npub fn f() -> Int {\n    c.base() + 1\n}\n",
            ),
            (
                "b.drc",
                "import c\n\npub fn g() -> Int {\n    c.base() + 2\n}\n",
            ),
            ("c.drc", "pub fn base() -> Int {\n    10\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let paths: Vec<&str> = l.modules.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(paths, vec!["c", "a", "b", "main"]);
    assert_eq!(run(&l), vec!["23"]);
}

#[test]
fn two_modules_may_use_the_same_private_names() {
    let dir = program(
        "same-names",
        &[
            (
                "main.drc",
                "import x\nimport y\n\nfn main() uses Io {\n    print(x.run())\n    print(y.run())\n}\n",
            ),
            (
                "x.drc",
                "enum E { Missing, Here(Int) }\n\nfn helper() -> E {\n    Here(1)\n}\n\npub fn run() -> Int {\n    match helper() {\n        Here(n) => n,\n        Missing => 0,\n    }\n}\n",
            ),
            (
                "y.drc",
                "enum F { Missing(Str) }\n\nfn helper() -> F {\n    Missing(\"y\")\n}\n\npub fn run() -> Str {\n    match helper() {\n        Missing(s) => s,\n    }\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(run(&l), vec!["1", "y"]);
}

#[test]
fn records_variants_and_fields_cross_modules() {
    let dir = program(
        "records",
        &[
            (
                "main.drc",
                "import model\n\nfn describe(r: Result<model.Item, model.Problem>) -> Str {\n    match r {\n        Ok(i) => \"${i.sku} x${i.qty}\",\n        Err(model.Bad(Some(n))) => \"bad ${n}\",\n        Err(model.Gone) => \"gone\",\n        Err(_) => \"bad\",\n    }\n}\n\nfn main() uses Io {\n    let i = model.Item { sku: \"a1\", qty: 2 }\n    print(describe(Ok(i)))\n    print(describe(Err(model.Bad(Some(3)))))\n    print(describe(Err(model.Gone)))\n    print(model.Bad(None))\n    print(i)\n    print(model.twice(i).qty)\n}\n",
            ),
            (
                "model.drc",
                "pub type Item {\n    sku: Str\n    qty: Int\n}\n\npub enum Problem { Bad(Option<Int>), Gone }\n\npub fn twice(i: Item) -> Item {\n    Item { sku: i.sku, qty: i.qty * 2 }\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(
        run(&l),
        vec![
            "a1 x2",
            "bad 3",
            "gone",
            "Bad(None)",
            "Item { sku: \"a1\", qty: 2 }",
            "4"
        ]
    );
}

#[test]
fn a_generic_pub_fn_and_an_effect_variable_pass_through_a_pure_module() {
    let dir = program(
        "generic",
        &[
            (
                "drics.toml",
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n\n[modules]\n\"*\" = []\n\"main\" = [\"Io\"]\n",
            ),
            (
                "main.drc",
                "import stats\n\nfn main() uses Io {\n    print(stats.biggest([3, 9, 4]))\n    let n = stats.count_by([\"a\", \"b\", \"a\"], fn(s) {\n        print(s)\n        s\n    })\n    print(n)\n}\n",
            ),
            (
                "stats.drc",
                "pub fn biggest<T: Ord>(xs: List<T>) -> Option<T> {\n    xs.sort().last()\n}\n\npub fn count_by(xs: List<Str>, key: Fn(Str) -> Str uses e) -> Int uses e {\n    let mut seen: Map<Str, Int> = Map()\n    for x in xs {\n        seen[key(x)] = 1\n    }\n    seen.len()\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(run(&l), vec!["Some(9)", "a", "b", "a", "2"]);
}

#[test]
fn import_as_and_a_file_beside_a_directory_of_the_same_name() {
    let dir = program(
        "alias",
        &[
            (
                "main.drc",
                "import util\nimport util.text as t\n\nfn main() uses Io {\n    print(t.shout(util.name()))\n}\n",
            ),
            ("util.drc", "pub fn name() -> Str {\n    \"drics\"\n}\n"),
            (
                "util/text.drc",
                "pub fn shout(s: Str) -> Str {\n    \"${s}!\"\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(run(&l), vec!["drics!"]);
}

#[test]
fn a_single_file_program_is_loaded_exactly_as_before() {
    let path = format!("{}/examples/shop.drc", env!("CARGO_MANIFEST_DIR"));
    let l = drics::modules::load(&path).unwrap();
    assert!(l.is_single());
    let text = std::fs::read_to_string(&path).unwrap();
    let (_, diags) = drics::frontend(&text);
    assert_eq!(l.diags.len(), diags.len());
    assert_eq!(l.file.text, text);
    assert_eq!(l.file.name, path);
}

// ---------- each new code ----------

#[test]
fn e600_a_missing_module_with_did_you_mean() {
    let dir = program(
        "e600",
        &[
            (
                "main.drc",
                "import catalogue\n\nfn main() uses Io {\n    print(1)\n}\n",
            ),
            ("catalog.drc", "pub fn f() -> Int {\n    1\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, file, line) = find(&l, &dir, "E600");
    assert_eq!((file.as_str(), line), ("main.drc", 1));
    assert!(
        d.msg
            .starts_with("cannot find module `catalogue`: there is no file `catalogue.drc` under"),
        "{}",
        d.msg
    );
    assert_eq!(d.fix.as_deref(), Some("did you mean `import catalog`?"));
    assert!(d.edit.is_none());
}

#[test]
fn importing_an_item_or_writing_from_import_says_how_imports_work() {
    let dir = program(
        "e600-item",
        &[
            (
                "main.drc",
                "import pricing.line_total\n\nfn main() uses Io {\n    print(1)\n}\n",
            ),
            ("pricing.drc", "pub fn line_total() -> Int {\n    1\n}\n"),
            ("other.drc", "from pricing import line_total\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, _, _) = find(&l, &dir, "E600");
    assert_eq!(
        d.fix.as_deref(),
        Some("write `import pricing`, and use `pricing.line_total`")
    );
    assert_eq!(
        d.notes,
        vec!["an import names a module, never an item of one"]
    );
    let l = load(&dir, "other.drc");
    let (d, _, _) = find(&l, &dir, "P001");
    assert_eq!(
        d.fix.as_deref(),
        Some("Drics has no `from ... import ...`: write `import pricing`, and use `pricing.name`")
    );
}

#[test]
fn e601_an_item_the_module_does_not_have() {
    let dir = program(
        "e601",
        &[
            (
                "main.drc",
                "import cart\n\nfn main() uses Io {\n    print(cart.totl([1]))\n    print(cart.pricing.rate())\n}\n",
            ),
            (
                "cart.drc",
                "import pricing\n\npub fn total(xs: List<Int>) -> Int {\n    xs.sum() * pricing.rate()\n}\n",
            ),
            ("pricing.drc", "pub fn rate() -> Int {\n    2\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E601", "E601"]);
    let (d, file, line) = find(&l, &dir, "E601");
    assert_eq!((file.as_str(), line), ("main.drc", 4));
    assert_eq!(d.msg, "module `cart` has no `totl`");
    assert_eq!(d.fix.as_deref(), Some("did you mean `cart.total`?"));
    // Imports are not re-exported.
    assert_eq!(l.diags[1].msg, "module `cart` has no `pricing`");
}

#[test]
fn e602_a_private_item_of_another_module() {
    let dir = program(
        "e602",
        &[
            (
                "main.drc",
                "import pricing\n\nfn main() uses Io {\n    print(pricing.with_tax(100))\n}\n",
            ),
            (
                "pricing.drc",
                "pub fn total(c: Int) -> Int {\n    with_tax(c)\n}\n\nfn with_tax(c: Int) -> Int {\n    c + c / 10\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E602"]);
    let (d, file, line) = find(&l, &dir, "E602");
    assert_eq!((file.as_str(), line), ("main.drc", 4));
    assert_eq!(d.msg, "fn `with_tax` is private to module `pricing`");
    let fix = d.fix.as_deref().unwrap();
    assert!(
        fix.starts_with("make it public: `pub fn with_tax` in "),
        "{fix}"
    );
    assert!(fix.ends_with("pricing.drc, line 5"), "{fix}");
    assert!(
        d.edit.is_none(),
        "E602's fix changes another module: likely, not machine"
    );
}

#[test]
fn e603_a_cycle_of_three_and_a_module_that_imports_itself() {
    let dir = program(
        "e603",
        &[
            (
                "main.drc",
                "import report\n\nfn main() uses Io {\n    print(report.render())\n}\n",
            ),
            (
                "report.drc",
                "import stats\n\npub type Report {\n    n: Int\n}\n\npub fn render() -> Int {\n    stats.count()\n}\n",
            ),
            (
                "stats.drc",
                "import model\n\npub fn count() -> Int {\n    model.size()\n}\n",
            ),
            (
                "model.drc",
                "import report\n\npub fn size() -> Int {\n    let r = report.Report { n: 1 }\n    r.n\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E603"]);
    let (d, file, line) = find(&l, &dir, "E603");
    assert_eq!((file.as_str(), line), ("model.drc", 1));
    assert_eq!(
        d.msg,
        "these modules import each other: report → stats → model → report"
    );
    assert_eq!(d.notes.len(), 2);
    assert!(
        d.notes[0].ends_with("report.drc line 1 imports stats"),
        "{:?}",
        d.notes
    );
    assert_eq!(
        d.fix.as_deref(),
        Some(
            "move what both need (here `Report`) into a new module, such as `model`, and import it from both"
        )
    );
    let dir = program(
        "e603-self",
        &[
            (
                "main.drc",
                "import a\n\nfn main() uses Io {\n    print(a.f())\n}\n",
            ),
            ("a.drc", "import a\n\npub fn f() -> Int {\n    1\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, file, _) = find(&l, &dir, "E603");
    assert_eq!(file, "a.drc");
    assert_eq!(d.msg, "these modules import each other: a → a");
}

#[test]
fn e604_an_import_after_a_declaration_is_moved_up_by_fix() {
    let dir = program(
        "e604",
        &[
            (
                "main.drc",
                "// The entry.\nimport a\n\nfn main() uses Io {\n    print(a.f() + b.g())\n}\n\nimport b\n",
            ),
            ("a.drc", "pub fn f() -> Int {\n    1\n}\n"),
            ("b.drc", "pub fn g() -> Int {\n    2\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, file, line) = find(&l, &dir, "E604");
    assert_eq!((file.as_str(), line), ("main.drc", 8));
    assert_eq!(d.msg, "`import` must come before the first declaration");
    assert_eq!(d.edit.as_ref().map(|f| f.id), Some("move-import"));
    let entry = dir.join("main.drc");
    let out = drics::fix::fix_program(entry.to_str().unwrap(), None, false);
    assert_eq!(out.applied, vec![("E604", "move-import")]);
    assert_eq!(
        out.changed[0].2,
        "// The entry.\nimport a\nimport b\n\nfn main() uses Io {\n    print(a.f() + b.g())\n}\n\n"
    );
}

#[test]
fn e605_two_imports_that_bind_one_name() {
    let dir = program(
        "e605",
        &[
            (
                "main.drc",
                "import shop.cart\nimport cart\nimport cart\n\nfn main() uses Io {\n    print(cart.f())\n}\n",
            ),
            ("cart.drc", "pub fn f() -> Int {\n    1\n}\n"),
            ("shop/cart.drc", "pub fn f() -> Int {\n    2\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E605", "E605"]);
    assert_eq!(
        l.diags[0].msg,
        "two imports bind the name `cart`: `shop.cart` and `cart`"
    );
    assert!(
        l.diags[0]
            .fix
            .as_deref()
            .unwrap()
            .starts_with("add `as NAME` to one of them")
    );
    assert_eq!(l.diags[1].msg, "module `cart` is imported twice");
}

#[test]
fn e606_an_import_name_used_for_something_else() {
    let dir = program(
        "e606",
        &[
            (
                "main.drc",
                // 0.9.1: E606 for a parameter only when it is used with `.`, where
                // `cart.len()` could mean the module's `len` (it was `cart: Int`, used bare).
                "import cart\n\nfn checkout(cart: List<Int>) -> Int {\n    cart.len()\n}\n\nfn main() uses Io {\n    print(checkout([1]))\n}\n",
            ),
            ("cart.drc", "pub fn f() -> Int {\n    1\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E606", "W600"]);
    let (d, file, line) = find(&l, &dir, "E606");
    assert_eq!((file.as_str(), line), ("main.drc", 3));
    assert_eq!(
        d.msg,
        "`cart` is the imported module `cart`, and also a parameter of fn `checkout` in this file"
    );
    assert_eq!(
        d.fix.as_deref(),
        Some("rename the parameter, or `import cart as cart_mod`")
    );
}

#[test]
fn e607_a_pub_interface_that_mentions_a_private_item() {
    let dir = program(
        "e607",
        &[
            (
                "main.drc",
                "import stats\n\nfn main() uses Io {\n    print(stats.percentile([1, 2], 50))\n}\n",
            ),
            (
                "stats.drc",
                "type Sample {\n    v: Int\n}\n\npub fn percentile(xs: List<Int>, p: Int) -> Int\n    requires is_sorted(xs)\n{\n    xs[0] + p\n}\n\npub fn sample() -> Sample {\n    Sample { v: 1 }\n}\n\nfn is_sorted(xs: List<Int>) -> Bool {\n    xs == xs.sort()\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E607", "E607"]);
    let msgs: Vec<&str> = l.diags.iter().map(|d| d.msg.as_str()).collect();
    assert_eq!(
        msgs,
        vec![
            "`pub fn percentile` mentions the private fn `is_sorted` in its `requires`",
            "`pub fn sample` mentions the private type `Sample` in its return type",
        ]
    );
    assert_eq!(
        l.diags[0].fix.as_deref(),
        Some("make `is_sorted` public: `pub fn is_sorted`")
    );
    let (_, file, line) = find(&l, &dir, "E607");
    assert_eq!((file.as_str(), line), ("stats.drc", 6));
}

#[test]
fn e608_a_file_name_that_is_not_a_module_name() {
    let dir = program(
        "e608",
        &[
            (
                "main.drc",
                "import Cart\n\nfn main() uses Io {\n    print(1)\n}\n",
            ),
            ("Cart.drc", "pub fn f() -> Int {\n    1\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, file, line) = find(&l, &dir, "E608");
    assert_eq!((file.as_str(), line), ("main.drc", 1));
    assert_eq!(
        d.msg,
        "`Cart.drc` is not a valid module name: names are lowercase letters, digits and `_`, and not a keyword"
    );
    assert_eq!(
        d.fix.as_deref(),
        Some("rename it to `cart.drc`, and import it as `cart`")
    );
}

#[test]
fn e609_a_module_with_main_cannot_be_imported() {
    let dir = program(
        "e609",
        &[
            (
                "main.drc",
                "import tool\n\nfn main() uses Io {\n    print(tool.f())\n}\n",
            ),
            (
                "tool.drc",
                "pub fn f() -> Int {\n    1\n}\n\nfn main() uses Io {\n    print(2)\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E609"]);
    let (d, file, line) = find(&l, &dir, "E609");
    assert_eq!((file.as_str(), line), ("main.drc", 1));
    assert_eq!(
        d.msg,
        "module `tool` declares `main`, so it is a program and cannot be imported"
    );
}

#[test]
fn e610_covers_uses_function_types_fields_and_literals_but_not_tests() {
    let dir = program(
        "e610",
        &[
            (
                "drics.toml",
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [\"Io\", \"File\", \"Clock\"]\n\n[modules]\n\"lib\" = []\n",
            ),
            (
                "main.drc",
                "import lib\n\nfn main() uses Io, Clock {\n    print(lib.f())\n    print(lib.clock_reader()())\n}\n",
            ),
            (
                "lib.drc",
                "pub type Hook {\n    run: Fn() -> Unit uses Io\n}\n\npub fn f() -> Int {\n    let g = fn() -> Int uses Clock { now_ms() }\n    1\n}\n\npub fn clock_reader() -> Fn() -> Int uses Clock {\n    fn() { now_ms() }\n}\n\ntest \"a fixture file\" uses File {\n    expect read_file(\"nothing-here.txt\").is_err()\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    let msgs: Vec<String> = l
        .diags
        .iter()
        .filter(|d| d.code == "E610")
        .map(|d| d.msg.clone())
        .collect();
    assert_eq!(
        msgs,
        vec![
            "module `lib` may not use effects (drics.toml, line 7), but the field `run` of type `Hook` uses `Io`",
            "module `lib` may not use effects (drics.toml, line 7), but a function literal in fn `f` uses `Clock`",
            "module `lib` may not use effects (drics.toml, line 7), but the return type of fn `clock_reader` uses `Clock`",
        ],
        "{:?}",
        l.diags
    );
}

#[test]
fn e611_a_budget_wider_than_the_package() {
    let dir = program(
        "e611",
        &[
            (
                "drics.toml",
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n\n[modules]\n\"main\" = [\"Io\", \"Net\"]\n",
            ),
            ("main.drc", "fn main() uses Io {\n    print(1)\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E611"]);
    let (d, file, line) = find(&l, &dir, "E611");
    assert_eq!((file.as_str(), line), ("drics.toml", 7));
    assert_eq!(
        d.msg,
        "the budget of `main` allows `Net`, which the package's `effects` does not"
    );
}

#[test]
fn e612_what_the_manifest_cannot_say() {
    let dir = program(
        "e612",
        &[
            (
                "drics.toml",
                "[package]\nname = \"app\"\nversion = \"1.0\"\neffect = [\"Io\"]\n\n[modules]\n\"main\" = [\"Files\"]\n\"Bad-Name\" = []\n\n[dependencies]\nstripe = { version = \"2.1\", effects = [\"Net\"] }\n\n[tool]\n",
            ),
            ("main.drc", "fn main() uses Io {\n    print(1)\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let msgs: Vec<&str> = l.diags.iter().map(|d| d.msg.as_str()).collect();
    assert_eq!(
        msgs,
        vec![
            "drics.toml: bad version `1.0`",
            "drics.toml: unknown key `effect` in `[package]`",
            "drics.toml: unknown effect `Files`",
            "drics.toml: bad module pattern `Bad-Name`",
            "drics.toml: unknown key `effects` in the dependency `stripe`",
            "drics.toml: unknown table `[tool]`",
        ]
    );
    // Since 0.9.25 dependencies are read (RFC 0012): the old RFC 0003 form, with
    // `effects` in the dependency, is E282, which says grants go in `[grants]`.
    let codes: Vec<&str> = l.diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec!["E612", "E612", "E612", "E612", "E282", "E612"]);
    assert_eq!(
        l.diags[4].fix.as_deref(),
        Some("remove `effects` here, and write the grant as `\"stripe\" = [...]` under `[grants]`")
    );
    assert_eq!(l.diags[1].fix.as_deref(), Some("did you mean `effects`?"));
    assert_eq!(l.diags[2].fix.as_deref(), Some("did you mean `File`?"));
    let (_, file, line) = find(&l, &dir, "E612");
    assert_eq!((file.as_str(), line), ("drics.toml", 3));
}

#[test]
fn e613_a_standard_library_name() {
    let dir = program(
        "e613",
        &[
            (
                "main.drc",
                "import http\n\nfn main() uses Io {\n    print(http.get())\n}\n",
            ),
            ("http.drc", "pub fn get() -> Int {\n    1\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, file, line) = find(&l, &dir, "E613");
    assert_eq!((file.as_str(), line), ("main.drc", 1));
    assert_eq!(
        d.msg,
        "`http` is both a local module and a standard-library module"
    );
}

#[test]
fn e614_pub_on_a_test_or_main_is_removed_by_fix() {
    let src = "pub test \"t\" {\n    expect true\n}\n";
    let (_, d) = drics::frontend(src);
    assert_eq!(d[0].code, "E614");
    assert_eq!(d[0].msg, "`pub` cannot be used on a test");
    assert_eq!(d[0].edit.as_ref().map(|f| f.id), Some("remove-pub"));
    assert_eq!(
        drics::fix::fix_source(src, None).text,
        "test \"t\" {\n    expect true\n}\n"
    );
    let (_, d) = drics::frontend("pub fn main() uses Io {\n    print(1)\n}\n");
    assert_eq!(d[0].msg, "`pub` cannot be used on `main`");
}

#[test]
fn e615_the_full_path_after_an_import_is_fixed() {
    let dir = program(
        "e615",
        &[
            (
                "main.drc",
                "import shop.pricing\n\nfn main() uses Io {\n    print(shop.pricing.rate())\n    let l: shop.pricing.Line = shop.pricing.Line { n: 1 }\n    print(l.n)\n}\n",
            ),
            (
                "shop/pricing.drc",
                "pub type Line {\n    n: Int\n}\n\npub fn rate() -> Int {\n    2\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E615", "E615", "E615"]);
    let (d, file, line) = find(&l, &dir, "E615");
    assert_eq!((file.as_str(), line), ("main.drc", 4));
    assert_eq!(
        d.msg,
        "after `import shop.pricing`, the module is called `pricing`"
    );
    assert_eq!(d.fix.as_deref(), Some("write `pricing.rate`"));
    let entry = dir.join("main.drc");
    let out = drics::fix::fix_program(entry.to_str().unwrap(), None, false);
    assert_eq!(out.applied.len(), 3);
    assert_eq!(
        out.changed[0].2,
        "import shop.pricing\n\nfn main() uses Io {\n    print(pricing.rate())\n    let l: pricing.Line = pricing.Line { n: 1 }\n    print(l.n)\n}\n"
    );
}

#[test]
fn e616_a_module_used_without_an_import_gets_one() {
    let dir = program(
        "e616",
        &[
            (
                "main.drc",
                "// The entry.\n\nfn main() uses Io {\n    print(util.twice(2))\n}\n",
            ),
            ("drics.toml", MANIFEST),
            ("util.drc", "pub fn twice(n: Int) -> Int {\n    n * 2\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E616"]);
    let (d, _, line) = find(&l, &dir, "E616");
    assert_eq!(line, 4);
    assert_eq!(d.msg, "`util` is not an imported module");
    let entry = dir.join("main.drc");
    let out = drics::fix::fix_program(entry.to_str().unwrap(), None, false);
    assert_eq!(out.applied, vec![("E616", "add-import")]);
    assert_eq!(
        out.changed[0].2,
        "// The entry.\n\nimport util\nfn main() uses Io {\n    print(util.twice(2))\n}\n"
    );
    // A module that names itself.
    let dir = program(
        "e616-self",
        &[
            (
                "main.drc",
                "import util\n\nfn main() uses Io {\n    print(util.twice(2))\n}\n",
            ),
            (
                "util.drc",
                "pub fn twice(n: Int) -> Int {\n    util.add(n, n)\n}\n\nfn add(a: Int, b: Int) -> Int {\n    a + b\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, file, _) = find(&l, &dir, "E616");
    assert_eq!(file, "util.drc");
    assert_eq!(
        d.msg,
        "`util` is this module: write `add` without the module name"
    );
    let out = drics::fix::fix_program(dir.join("main.drc").to_str().unwrap(), None, false);
    assert_eq!(out.applied, vec![("E616", "own-module-name")]);
    assert!(
        out.changed[0].2.contains("    add(n, n)\n"),
        "{:?}",
        out.changed
    );
}

#[test]
fn w600_an_unused_import_is_deleted_by_fix() {
    let dir = program(
        "w600",
        &[
            (
                "main.drc",
                "import a\nimport b\n\nfn main() uses Io {\n    print(a.f())\n}\n",
            ),
            ("a.drc", "pub fn f() -> Int {\n    1\n}\n"),
            ("b.drc", "pub fn g() -> Int {\n    2\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["W600"]);
    let (d, _, line) = find(&l, &dir, "W600");
    assert_eq!((d.msg.as_str(), line), ("the import of `b` is not used", 2));
    let entry = dir.join("main.drc");
    let out = drics::fix::fix_program(entry.to_str().unwrap(), None, false);
    assert_eq!(out.applied, vec![("W600", "remove-import")]);
    assert_eq!(
        out.changed[0].2,
        "import a\n\nfn main() uses Io {\n    print(a.f())\n}\n"
    );
}

#[test]
fn w601_a_budget_for_no_module() {
    let dir = program(
        "w601",
        &[
            (
                "drics.toml",
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[modules]\n\"pricing\" = []\n\"report.*\" = []\n\"*\" = [\"Io\"]\n",
            ),
            ("main.drc", "fn main() uses Io {\n    print(1)\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["W601", "W601"]);
    assert_eq!(
        l.diags[0].msg,
        "drics.toml gives a budget to `pricing`, which matches no module"
    );
    assert!(!l.diags[0].is_error());
}

// ---------- budgets: which applies ----------

#[test]
fn the_most_specific_budget_applies() {
    let (m, d) = drics::manifest::parse(
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [\"Io\", \"File\"]\n\n[modules]\n\"*\" = []\n\"report.*\" = [\"Io\"]\n\"report.text.*\" = [\"File\"]\n\"report.text\" = [\"Io\", \"File\"]\n",
        0,
    );
    assert!(d.is_empty(), "{d:?}");
    let b = |p: &str| m.budget(p).map(|b| b.effects);
    assert_eq!(b("pricing"), Some(vec![]));
    assert_eq!(b("report.html"), Some(vec!["Io".to_string()]));
    assert_eq!(b("report.text.a"), Some(vec!["File".to_string()]));
    assert_eq!(
        b("report.text"),
        Some(vec!["Io".to_string(), "File".to_string()])
    );
    assert_eq!(b("report"), Some(vec![]));
    // No entry matches: the package's effects; no effects: no budget.
    let (m, _) = drics::manifest::parse(
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n",
        0,
    );
    assert!(m.budget("x").is_some_and(|b| b.package));
    let (m, _) = drics::manifest::parse(MANIFEST, 0);
    assert!(m.budget("x").is_none());
}

// ---------- the tools ----------

#[test]
fn capabilities_print_a_row_per_module_and_json() {
    let (code, out, _) = drics(&["capabilities", "examples/modules/shop.drc"]);
    assert_eq!(code, 0);
    assert!(
        out.ends_with(
            "module    budget                         declares   by\n\
             pricing   pure   (drics.toml:8)          pure\n\
             catalog   File   (drics.toml:9)          File       pub load\n\
             shop      Io, File   (package default)   File, Io   main\n"
        ),
        "{out}"
    );
    let (_, out, _) = drics(&["capabilities", "examples/modules/shop.drc", "--json"]);
    assert!(
        out.contains("{\"path\":\"pricing\",\"file\":\"examples/modules/pricing.drc\",\"budget\":[],\"budget_source\":\"drics.toml:8\",\"declares\":[],\"functions\":[{\"name\":\"line_total\",\"pub\":true,\"uses\":[]}"),
        "{out}"
    );
    assert!(out.contains("\"budget_source\":\"package\""), "{out}");
}

#[test]
fn fmt_sorts_the_imports_and_writes_pub_first() {
    let src = "// head\nimport zeta\nimport alpha.beta as ab // why\n\npub   fn f(x: ab.Item) -> zeta.T {\n    zeta.T { n: 1 }\n}\npub enum E { A, B }\n";
    let out = drics::fmt::format_source(src).unwrap();
    assert_eq!(
        out,
        "// head\nimport alpha.beta as ab // why\nimport zeta\n\npub fn f(x: ab.Item) -> zeta.T {\n    zeta.T { n: 1 }\n}\n\npub enum E { A, B }\n"
    );
    assert_eq!(drics::fmt::format_source(&out).unwrap(), out);
    // Every module of the examples and programs is formatted.
    let (code, _, err) = drics(&["fmt", "--check", "examples/modules"]);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn fix_never_adds_an_effect_past_a_budget() {
    let dir = program(
        "fix-budget",
        &[
            (
                "drics.toml",
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = [\"Io\", \"File\"]\n\n[modules]\n\"pricing\" = []\n",
            ),
            (
                "main.drc",
                "import pricing\n\nfn main() uses Io, File {\n    print(pricing.size(\"a.txt\"))\n}\n",
            ),
            (
                "pricing.drc",
                "pub fn size(path: Str) -> Int {\n    read_file(path).unwrap_or(\"\").len()\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E610"]);
    let (d, file, _) = find(&l, &dir, "E610");
    assert_eq!(file, "pricing.drc");
    assert_eq!(
        d.msg,
        "module `pricing` may not use effects (drics.toml, line 7), but fn `size` calls `read_file`, which uses effect `File`"
    );
    assert!(d.edit.is_none());
    let entry = dir.join("main.drc");
    let out = drics::fix::fix_program(entry.to_str().unwrap(), None, true);
    assert!(out.applied.is_empty() && out.changed.is_empty());
}

#[test]
fn fix_changes_another_modules_pub_signature_only_with_likely() {
    let dir = program(
        "fix-likely",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n",
            ),
            ("lib.drc", "pub fn f() -> Int {\n    print(1)\n    2\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E003"]);
    assert!(l.diags[0].edit.as_ref().is_some_and(|f| f.likely));
    let entry = dir.join("main.drc");
    let out = drics::fix::fix_program(entry.to_str().unwrap(), None, false);
    assert!(out.applied.is_empty());
    let out = drics::fix::fix_program(entry.to_str().unwrap(), None, true);
    assert_eq!(out.applied, vec![("E003", "add-uses")]);
    assert_eq!(
        out.changed[0].2,
        "pub fn f() -> Int uses Io {\n    print(1)\n    2\n}\n"
    );
}

#[test]
fn props_and_holes_see_the_other_modules() {
    let (code, out, err) = drics(&[
        "test",
        "examples/modules/shop.drc",
        "--props",
        "--only",
        "pricing.line_total",
        "--verbose",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("props pricing.line_total ... ok ("), "{out}");
    // A hole lists the public functions of an import, never its private ones.
    let dir = program(
        "holes",
        &[
            (
                "main.drc",
                "import stats\n\nfn f(n: Int) -> Int {\n    ?x\n}\n\nfn main() uses Io {\n    print(f(1))\n}\n",
            ),
            (
                "stats.drc",
                "pub fn permille(n: Int) -> Int {\n    n * 1000\n}\n\nfn secret(n: Int) -> Int {\n    n\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, _, _) = find(&l, &dir, "E031");
    let all = format!("{} {:?} {:?}", d.msg, d.notes, d.fix);
    assert!(all.contains("stats.permille"), "{all}");
    assert!(!all.contains("secret"), "{all}");
}

#[test]
fn the_split_loglens_gives_the_output_and_tests_of_the_one_file_version() {
    let (code, out, err) = drics(&["run", "programs/loglens/loglens.drc"]);
    assert_eq!(code, 0, "{err}");
    let want = std::fs::read_to_string(format!(
        "{}/tests/modules/loglens.out",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(out, want);
    let (code, out, _) = drics(&["test", "programs/loglens/loglens.drc", "--verbose"]);
    assert_eq!(code, 0);
    assert!(out.ends_with("\n18 passed, 0 failed\n"), "{out}");
    let (code, _, err) = drics(&["fmt", "--check", "programs/loglens"]);
    assert_eq!(code, 0, "{err}");
    let (code, out, _) = drics(&["capabilities", "programs/loglens/loglens.drc"]);
    assert_eq!(code, 0);
    assert!(out.contains("model     pure   (drics.toml:"), "{out}");
}

#[test]
fn tests_of_one_module_run_when_it_is_the_entry() {
    let dir = program(
        "entry-tests",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n\ntest \"main's\" {\n    expect lib.f() == 1\n}\n",
            ),
            (
                "lib.drc",
                "pub fn f() -> Int {\n    1\n}\n\ntest \"lib's\" {\n    expect f() == 1\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(
        tests(&l),
        vec![
            ("lib: lib's".to_string(), true),
            ("main's".to_string(), true)
        ]
    );
    let l = load(&dir, "lib.drc");
    assert_eq!(tests(&l), vec![("lib's".to_string(), true)]);
}

#[test]
fn a_recorded_trace_names_the_module_of_each_call_and_replays() {
    let trace = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("shop-trace.json");
    let trace = trace.to_str().unwrap();
    let (code, _, err) = drics(&["run", "examples/modules/shop.drc", "--record", trace]);
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(trace).unwrap();
    assert!(text.contains("\"call\":\"read_file\""), "{text}");
    assert!(text.contains("\"module\":\"catalog\""), "{text}");
    assert!(text.contains("\"module\":\"shop\""), "{text}");
    let (code, _, err) = drics(&["replay", "examples/modules/shop.drc", trace, "--check"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("replay: matches the trace (2 of 2 effect call(s))"),
        "{err}"
    );
}

#[test]
fn e606_only_where_a_local_named_like_an_import_is_used_with_a_dot() {
    // 0.9.1: a parameter or local named like an import, never used with `.`, cannot be
    // misread, so it is allowed; with `.` it is E606, with an edit that renames the import.
    let codes_mod = (
        "codes.drc",
        "pub fn find(c: Str) -> Int {\n    c.len()\n}\n",
    );
    let dir = program(
        "e606_bare",
        &[
            (
                "main.drc",
                "import codes\n\nfn count(codes: List<Str>) -> Int {\n    let n = codes[0]\n    codes.len() + n.len()\n}\n\nfn total(codes: List<Str>) -> Int {\n    let mut t = 0\n    for c in codes {\n        t += codes.find(c)\n    }\n    t\n}\n\nfn main() uses Io {\n    print(count([\"ab\"]))\n}\n",
            ),
            codes_mod,
        ],
    );
    let l = load(&dir, "main.drc");
    // `count` uses `codes.len()`: ambiguous. `total` too, in `codes.find(c)`, which
    // means the parameter there, so the module is not used (W600).
    assert_eq!(codes(&l), vec!["E606", "E606", "W600"]);
    let (d, _, line) = find(&l, &dir, "E606");
    assert_eq!(line, 3);
    assert!(
        d.notes.iter().any(|n| n.contains("could mean either")),
        "{d:?}"
    );
    assert_eq!(d.edit.as_ref().unwrap().id, "rename-import");
    // Without `.`, a parameter, a `let` and a loop variable named `codes` are fine.
    let dir = program(
        "e606_fine",
        &[
            (
                "main.drc",
                "import codes\n\nfn first(codes: List<Str>) -> Str {\n    codes[0]\n}\n\nfn main() uses Io {\n    let codes = [\"abc\"]\n    for c in codes {\n        print(c)\n    }\n    print(first(codes))\n}\n\nfn uses_module() -> Int {\n    codes.find(\"x\")\n}\n",
            ),
            codes_mod,
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), Vec::<&str>::new());
    assert_eq!(run(&l), vec!["abc".to_string(), "abc".to_string()]);
    // The edit renames the import and its uses as a module, and nothing else.
    let dir = program(
        "e606_fix",
        &[
            (
                "main.drc",
                "import codes\n\nfn count(codes: List<Str>) -> Int {\n    codes.len()\n}\n\nfn main() uses Io {\n    print(count([\"ab\"]) + codes.find(\"abc\"))\n}\n",
            ),
            codes_mod,
        ],
    );
    let main = dir.join("main.drc");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
        .args(["fix", main.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&main).unwrap(),
        "import codes as codes_mod\n\nfn count(codes: List<Str>) -> Int {\n    codes.len()\n}\n\nfn main() uses Io {\n    print(count([\"ab\"]) + codes_mod.find(\"abc\"))\n}\n"
    );
    let l = load(&dir, "main.drc");
    assert_eq!(run(&l), vec!["4".to_string()]);
}

#[test]
fn e610_in_a_test_says_to_declare_the_effect_and_adds_it() {
    // 0.9.1: tests are exempt from budgets only when they declare the effect; one that
    // does not gets E610 with the fix and the edit that add `uses` to the test.
    let dir = program(
        "e610_test",
        &[
            (
                "drics.toml",
                "[package]\nname = \"p\"\nversion = \"0.1.0\"\neffects = [\"Io\", \"File\"]\n\n[modules]\n\"store\" = []\n",
            ),
            (
                "main.drc",
                "import store\n\nfn main() uses Io {\n    print(store.n())\n}\n",
            ),
            (
                "store.drc",
                "pub fn n() -> Int {\n    1\n}\n\ntest \"save\" {\n    expect write_file(\"x.txt\", \"a\").is_ok()\n}\n\ntest \"declared\" uses File {\n    expect write_file(\"y.txt\", \"a\").is_ok()\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E610"]);
    let (d, file, line) = find(&l, &dir, "E610");
    assert_eq!((file.as_str(), line), ("store.drc", 6));
    assert_eq!(
        d.fix.as_deref(),
        Some(
            "add `uses File` to the test: tests may use effects their module may not, but must declare them"
        )
    );
    assert_eq!(d.edit.as_ref().unwrap().id, "add-uses");
    let main = dir.join("main.drc");
    let (code, _, err) = drics(&["fix", main.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert!(
        std::fs::read_to_string(dir.join("store.drc"))
            .unwrap()
            .contains("test \"save\" uses File {")
    );
    assert_eq!(codes(&load(&dir, "main.drc")), Vec::<&str>::new());
}

#[test]
fn a_module_function_may_shadow_a_built_in_function() {
    let dir = program(
        "shadow-builtin",
        &[
            (
                "util.drc",
                "pub fn big(n: Int) -> Int { n + 1 }\npub fn twice(n: Int) -> Int { big(big(n)) }\n",
            ),
            (
                "main.drc",
                "import util\nfn main() uses Io {\n    print(\"${util.big(1)} ${util.twice(1)} ${big(5)}\")\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(run(&l), vec!["2 3 5"]);
}

// ---------- Reference conformance (docs/reference/modules.md) ----------

// [mod.root]
#[test]
fn the_root_is_the_nearest_directory_above_the_entry_with_a_drics_toml() {
    let dir = program(
        "root-above",
        &[
            ("drics.toml", MANIFEST),
            (
                "app/cli/main.drc",
                "import util.text\n\nfn main() uses Io {\n    print(text.shout(\"a\"))\n}\n",
            ),
            (
                "util/text.drc",
                "pub fn shout(s: Str) -> Str {\n    \"${s}!\"\n}\n\ntest \"s\" {\n    expect shout(\"\") == \"!\"\n}\n",
            ),
        ],
    );
    let l = load(&dir, "app/cli/main.drc");
    let paths: Vec<&str> = l.modules.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(paths, vec!["util.text", "app.cli.main"]);
    assert_eq!(run(&l), vec!["a!"]);
    assert_eq!(tests(&l), vec![("util.text: s".to_string(), true)]);
    // Without a drics.toml, the root is the entry file's directory.
    std::fs::remove_file(dir.join("drics.toml")).unwrap();
    let l = load(&dir, "app/cli/main.drc");
    let (d, _, _) = find(&l, &dir, "E600");
    assert!(
        d.msg
            .starts_with("cannot find module `util.text`: there is no file `util/text.drc` under"),
        "{}",
        d.msg
    );
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("with no drics.toml, the root is the entry file's directory")),
        "{:?}",
        d.notes
    );
}

// [mod.single]
#[test]
fn one_file_with_a_drics_toml_is_a_program_of_modules() {
    // No import and no drics.toml: one file, as before modules, so `util.x` is not a
    // module name at all.
    let dir = program(
        "single-no-manifest",
        &[
            (
                "main.drc",
                "fn main() uses Io {\n    print(util.twice(2))\n}\n",
            ),
            ("util.drc", "pub fn twice(n: Int) -> Int {\n    n * 2\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert!(l.is_single());
    assert_eq!(codes(&l), vec!["E001", "E015"]);
    // With a drics.toml, the one file is a module: the trace names it, and
    // `drics capabilities` prints its row.
    let dir = program(
        "single-manifest",
        &[
            ("drics.toml", MANIFEST),
            ("one.drc", "fn main() uses Io {\n    print(1)\n}\n"),
        ],
    );
    let l = load(&dir, "one.drc");
    assert!(!l.is_single());
    let entry = dir.join("one.drc");
    let entry = entry.to_str().unwrap();
    let (code, out, _) = drics(&["capabilities", entry]);
    assert_eq!(code, 0);
    assert!(
        out.ends_with("module   budget   declares   by\none      none     Io         main\n"),
        "{out}"
    );
    let trace = dir.join("t.json");
    let (code, _, err) = drics(&["run", entry, "--record", trace.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(
        text.contains("{\"call\":\"print\",\"effect\":\"Io\",\"args\":[\"1\"],\"result\":null,\"module\":\"one\"}"),
        "{text}"
    );
}

// [mod.check]
#[test]
fn an_error_in_one_module_stops_the_checks_that_come_after_it() {
    // A module that does not parse: its error alone, with its own file.
    let dir = program(
        "check-parse",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f() + \"a\")\n}\n",
            ),
            ("lib.drc", "pub fn f() -> Int {\n    1 +\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["P001"]);
    let (_, file, line) = find(&l, &dir, "P001");
    assert_eq!((file.as_str(), line), ("lib.drc", 3));
    // An error about modules (E601) hides the type errors of every module.
    let dir = program(
        "check-resolve",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f() + \"a\")\n    print(lib.g())\n}\n",
            ),
            ("lib.drc", "pub fn f() -> Int {\n    \"x\"\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E601"]);
    // Without it, the type errors of both modules are reported, each in its file.
    let dir = program(
        "check-types",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f() + \"a\")\n}\n",
            ),
            ("lib.drc", "pub fn f() -> Int {\n    \"x\"\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E101", "E101"]);
    let files: Vec<String> = l
        .diags
        .iter()
        .map(|d| {
            let f = l.file.file_name(d.at);
            f.rsplit('/').next().unwrap_or(f).to_string()
        })
        .collect();
    assert_eq!(files, vec!["lib.drc", "main.drc"]);
}

// [mod.pub]
#[test]
fn pub_goes_only_before_fn_type_or_enum() {
    for (src, found) in [("pub let x = 1\n", "let"), ("pub import lib\n", "import")] {
        let (_, d) = drics::frontend(src);
        assert_eq!(d[0].code, "P001", "{src}");
        assert_eq!(
            d[0].msg,
            format!("expected `fn`, `type` or `enum` after `pub`, found `{found}`")
        );
    }
}

// [mod.fix]
#[test]
fn an_edit_in_a_program_of_modules_names_its_file_and_a_likely_one_says_so() {
    let dir = program(
        "edit-json",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n",
            ),
            ("lib.drc", "pub fn f() -> Int {\n    print(1)\n    2\n}\n"),
        ],
    );
    let entry = dir.join("main.drc");
    let (code, out, _) = drics(&["check", entry.to_str().unwrap(), "--json"]);
    assert_eq!(code, 1);
    assert!(
        out.contains("\"edit\":{\"fix_id\":\"add-uses\",\"edits\":[{\"file\":\"")
            && out.contains("lib.drc\",\"line\":1,\"column\":18,\"end_line\":1,\"end_column\":18,\"replacement\":\" uses Io\"}],\"applicability\":\"likely\"}"),
        "{out}"
    );
    // Without --likely, `drics fix` leaves it; the dry run with it shows the diff.
    let (code, out, err) = drics(&["fix", entry.to_str().unwrap(), "--dry-run"]);
    assert_eq!((code, out.as_str()), (0, ""), "{err}");
    assert!(err.ends_with("main.drc: nothing to fix\n"), "{err}");
    let (code, out, err) = drics(&["fix", entry.to_str().unwrap(), "--dry-run", "--likely"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("+pub fn f() -> Int uses Io {\n"), "{out}");
    assert!(
        err.ends_with("main.drc: 1 fix(es) would be applied\n"),
        "{err}"
    );
}

// [mod.show]
#[test]
fn call_paths_name_another_modules_function_by_its_module_path() {
    let dir = program(
        "call-paths",
        &[
            (
                "main.drc",
                "import shop.cart as c\n\nfn main() uses Io, Env {\n    print(c.port())\n}\n",
            ),
            (
                "shop/cart.drc",
                "pub fn port() -> Str uses Env {\n    env_var(\"PORT\").unwrap_or(\"80\")\n}\n",
            ),
        ],
    );
    let entry = dir.join("main.drc");
    let (code, out, _) = drics(&["capabilities", entry.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with(
            "main: Env, Io\n  Env    main → shop.cart.port (line 4) → env_var (line 2)\n"
        ),
        "{out}"
    );
}

// ---------- 0.9.4: errata E52 to E54 and E56 of the 0.9.3 reference review ----------

// [mod.effects.fix], erratum E53
#[test]
fn an_e003_in_a_test_after_a_pub_fn_is_the_tests_own_and_not_likely() {
    let dir = program(
        "e53-test-after-pub",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n",
            ),
            (
                "lib.drc",
                "pub fn f() -> Int {\n    1\n}\n\ntest \"t\" {\n    expect read_file(\"x\").is_err()\n}\n",
            ),
            (
                "drics.toml",
                "[package]\nname = \"b\"\nversion = \"0.1.0\"\neffects = [\"Io\", \"File\"]\n\n[modules]\n\"lib\" = [\"File\"]\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, file, line) = find(&l, &dir, "E003");
    assert_eq!((file.as_str(), line), ("lib.drc", 6));
    assert_eq!(
        d.msg,
        "test lib: t calls `read_file`, which uses effect `File`, but test lib: t does not declare it"
    );
    assert!(d.notes.is_empty(), "{:?}", d.notes);
    let fix = d.edit.as_ref().expect("an edit");
    assert!(!fix.likely, "the edit is to the test, not to `pub fn f`");
    assert_eq!(fix.edits[0].text, " uses File");
    // `drics fix`, without --likely, adds `uses File` to the test.
    let entry = dir.join("main.drc");
    let (code, _, err) = drics(&["fix", entry.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(dir.join("lib.drc")).unwrap();
    assert!(text.contains("test \"t\" uses File {\n"), "{text}");
    assert!(text.starts_with("pub fn f() -> Int {\n"), "{text}");
    // A `pub fn` after the test is still the function's own.
    let dir = program(
        "e53-pub-after-test",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n",
            ),
            (
                "lib.drc",
                "test \"t\" {\n    expect true\n}\n\npub fn f() -> Int {\n    print(1)\n    2\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, _, _) = find(&l, &dir, "E003");
    assert!(d.edit.as_ref().is_some_and(|f| f.likely), "{d:?}");
}

// [mod.test], erratum E53: a test of another module is named as `drics test` names it.
#[test]
fn messages_name_a_test_of_another_module_by_its_module_path_without_quotes() {
    let dir = program(
        "e53-names",
        &[
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n\ntest \"m\" uses File {\n    expect read_file(\"x\").is_err()\n}\n",
            ),
            (
                "lib.drc",
                "pub fn f() -> Int {\n    1\n}\n\ntest \"t\" uses File {\n    expect read_file(\"x\").is_err()\n}\n",
            ),
        ],
    );
    let entry = dir.join("main.drc");
    let (code, out, err) = drics(&["capabilities", entry.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("test \"m\": File\n"), "{out}");
    assert!(out.contains("test lib: t: File\n"), "{out}");
    assert!(out.contains("test lib: t → read_file (line 6)"), "{out}");
    let (code, out, _) = drics(&["test", entry.to_str().unwrap(), "--verbose"]);
    assert_eq!(code, 0);
    assert!(out.contains("test lib: t ... ok\n"), "{out}");
}

// [mod.budget.tests], erratum E52
#[test]
fn a_tests_uses_must_stay_within_the_packages_effects() {
    let toml = "[package]\nname = \"one\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n";
    let dir = program(
        "e52-declared",
        &[
            ("drics.toml", toml),
            (
                "one.drc",
                "fn main() uses Io {\n    print(1)\n}\n\ntest \"t\" uses File {\n    expect read_file(\"nope\").is_err()\n}\n\ntest \"u\" uses Io {\n    expect true\n}\n",
            ),
        ],
    );
    let l = load(&dir, "one.drc");
    assert_eq!(codes(&l), vec!["E617"]);
    let (d, file, line) = find(&l, &dir, "E617");
    assert_eq!((file.as_str(), line), ("one.drc", 5));
    assert_eq!(
        d.msg,
        "test \"t\" uses `File`, which the package's `effects` does not allow (drics.toml, line 4)"
    );
    assert_eq!(
        d.fix.as_deref(),
        Some(
            "remove `File` from the test's `uses`, or add it to `[package] effects` in drics.toml"
        )
    );
    assert!(d.edit.is_none());
    // Undeclared: E610, whose fix no longer suggests an effect the package does not allow.
    let dir = program(
        "e52-undeclared",
        &[
            ("drics.toml", toml),
            (
                "one.drc",
                "fn main() uses Io {\n    print(1)\n}\n\ntest \"t\" {\n    expect read_file(\"nope\").is_err()\n}\n",
            ),
        ],
    );
    let l = load(&dir, "one.drc");
    assert_eq!(codes(&l), vec!["E610"]);
    let (d, _, _) = find(&l, &dir, "E610");
    assert!(d.edit.is_none(), "{d:?}");
    assert_eq!(
        d.fix.as_deref(),
        Some(
            "add `File` to `[package] effects` in drics.toml, then `uses File` to the test: a test may use only effects the package allows. Changing drics.toml is a change the owner of the package reviews"
        )
    );
    // In a module with a budget of [], an effect the package allows keeps its edit.
    let dir = program(
        "e52-allowed",
        &[
            (
                "drics.toml",
                "[package]\nname = \"b\"\nversion = \"0.1.0\"\neffects = [\"Io\", \"File\"]\n\n[modules]\n\"lib\" = []\n",
            ),
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n",
            ),
            (
                "lib.drc",
                "pub fn f() -> Int {\n    1\n}\n\ntest \"t\" {\n    expect read_file(\"x\").is_err()\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E610"]);
    let (d, _, _) = find(&l, &dir, "E610");
    let fix = d.edit.as_ref().expect("the add-uses edit");
    assert_eq!(
        (fix.id, fix.edits[0].text.as_str()),
        ("add-uses", " uses File")
    );
    // ... and a test of another module past the package's effects is E617 too.
    let dir = program(
        "e52-module",
        &[
            (
                "drics.toml",
                "[package]\nname = \"b\"\nversion = \"0.1.0\"\neffects = [\"Io\"]\n",
            ),
            (
                "main.drc",
                "import lib\n\nfn main() uses Io {\n    print(lib.f())\n}\n",
            ),
            (
                "lib.drc",
                "pub fn f() -> Int {\n    1\n}\n\ntest \"t\" uses Env {\n    expect env_var(\"X\").is_none()\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E617"]);
    let (d, file, _) = find(&l, &dir, "E617");
    assert_eq!(file, "lib.drc");
    assert!(d.msg.starts_with("test lib: t uses `Env`"), "{}", d.msg);
}

// [mod.single], [mod.qualified.unimported], erratum E54
#[test]
fn e616_is_for_a_program_of_modules_and_a_lone_file_gets_e001() {
    let files = [
        (
            "main.drc",
            "fn main() uses Io {\n    print(util.twice(2))\n}\n",
        ),
        ("util.drc", "pub fn twice(n: Int) -> Int {\n    n * 2\n}\n"),
    ];
    let dir = program("e54-lone", &files);
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E001", "E015"]);
    let dir = program(
        "e54-manifest",
        &[
            files[0],
            files[1],
            (
                "drics.toml",
                "[package]\nname = \"u\"\nversion = \"0.1.0\"\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["E616"]);
    assert_eq!(
        find(&l, &dir, "E616").0.edit.as_ref().map(|f| f.id),
        Some("add-import")
    );
}

// [mod.import.unused], erratum E56
#[test]
fn w600_keeps_an_import_that_a_holes_suggestion_needs() {
    let dir = program(
        "e56-hole",
        &[
            (
                "main.drc",
                "import stats as st\n\nfn f(n: Int) -> Int {\n    ?x\n}\n\nfn main() uses Io {\n    print(f(1))\n}\n",
            ),
            (
                "stats.drc",
                "pub fn permille(n: Int) -> Int {\n    n * 1000\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    assert_eq!(codes(&l), vec!["W600", "E031"]);
    let (d, _, _) = find(&l, &dir, "W600");
    assert_eq!(d.msg, "the import of `stats` is not used");
    assert!(d.edit.is_none(), "{d:?}");
    assert_eq!(
        d.fix.as_deref(),
        Some(
            "delete the line, unless you fill the hole `?x` with `st.permille(n)`, which needs it"
        )
    );
    // `drics fix` leaves the import.
    let entry = dir.join("main.drc");
    let _ = drics(&["fix", entry.to_str().unwrap()]);
    let text = std::fs::read_to_string(&entry).unwrap();
    assert!(text.starts_with("import stats as st\n"), "{text}");
    // A hole whose suggestions do not need the import leaves W600 its edit.
    let dir = program(
        "e56-other",
        &[
            (
                "main.drc",
                "import stats\n\nfn f(n: Str) -> Str {\n    ?x\n}\n\nfn main() uses Io {\n    print(f(\"a\"))\n}\n",
            ),
            (
                "stats.drc",
                "pub fn permille(n: Int) -> Int {\n    n * 1000\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, _, _) = find(&l, &dir, "W600");
    assert_eq!(
        d.edit.as_ref().map(|f| f.id),
        Some("remove-import"),
        "{d:?}"
    );
}

#[test]
fn a_variant_named_after_a_built_in_type_resolves_when_qualified() {
    // programs/DOGFOOD.md, F5: `m.Bool(false)` was E014 "unknown function `m.Bool`" (with the
    // wrong fix "did you mean `Bool`?"), while `m.Num(1)` worked.
    let dir = program(
        "builtin-type-variants",
        &[
            (
                "main.drc",
                "import m\n\nfn main() uses Io {\n    print(m.flip(m.Bool(false)))\n    print(m.flip(m.Unit))\n    print(m.Num(1))\n    match m.flip(m.Bool(true)) {\n        m.Bool(b) => print(b),\n        _ => print(0),\n    }\n}\n",
            ),
            (
                "m.drc",
                "pub enum J { Bool(Bool), Num(Int), Str(Str), Unit }\n\npub fn flip(j: J) -> J {\n    match j {\n        Bool(b) => Bool(not b),\n        Unit => Str(\"u\"),\n        other => other,\n    }\n}\n",
            ),
        ],
    );
    let l = load(&dir, "main.drc");
    let want = vec!["Bool(true)", "Str(\"u\")", "Num(1)", "false"];
    assert_eq!(run(&l), want);
    for engine in ["tree", "vm"] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
            .args(["run", "main.drc"])
            .current_dir(&dir)
            .env("DRICS_ENGINE", engine)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(stdout.lines().collect::<Vec<_>>(), want, "{engine}");
    }
}

#[test]
fn e612_a_toml_syntax_error_is_reported_as_one() {
    // programs/DOGFOOD.md, F13: a stray quote was "the value of effects must be a string or
    // a list of strings", which reads as a type error.
    let cases = [
        (
            "[\"Io\", \"Env\"\"]",
            "drics.toml: TOML syntax error in the value of `effects`: expected `,` or `]` after a list item, found `\"`",
            Some("remove the stray `\"`"),
            23,
        ),
        (
            "[\"Io\" \"Env\"]",
            "drics.toml: TOML syntax error in the value of `effects`: expected `,` or `]` after a list item, found `\"`",
            Some("add `,` between the items of the list"),
            17,
        ),
        (
            "\"Io",
            "drics.toml: TOML syntax error in the value of `effects`: the string is not closed on its line",
            Some("add a closing `\"`"),
            11,
        ),
        (
            "3",
            "drics.toml: the value of `effects` must be a string or a list of strings",
            None,
            11,
        ),
    ];
    for (i, (value, msg, fix, col)) in cases.into_iter().enumerate() {
        let dir = program(
            &format!("e612-syntax-{i}"),
            &[
                (
                    "drics.toml",
                    &format!("[package]\nname = \"app\"\nversion = \"0.1.0\"\neffects = {value}\n"),
                ),
                ("main.drc", "fn main() uses Io {\n    print(1)\n}\n"),
            ],
        );
        let l = load(&dir, "main.drc");
        let (d, file, line) = find(&l, &dir, "E612");
        assert_eq!(d.msg, msg, "{value}");
        assert_eq!(d.fix.as_deref(), fix, "{value}");
        assert_eq!((file.as_str(), line), ("drics.toml", 4), "{value}");
        assert_eq!(l.file.line_col(d.at).1, col, "{value}");
    }
}

// ---------- 0.9.10: the standard library prefix (RFC 0011, 2.1 to 2.3) ----------

#[test]
fn std_modules_load_from_the_toolchain() {
    let dir = program(
        "std-hex",
        &[(
            "main.drc",
            "import std.hex\n\nfn main() uses Io {\n    let h = hex.encode(\"hi!\".bytes())\n    print(h)\n    print(hex.decode(h))\n    print(hex.decode(\"FF0a\"))\n    print(hex.decode(\"abc\"))\n    print(hex.decode(\"0g\"))\n}\n\ntest \"round trip\" {\n    expect hex.decode(hex.encode(\"é\".bytes())) == Ok(\"é\".bytes())\n}\n",
        )],
    );
    let l = load(&dir, "main.drc");
    let want = vec![
        "686921",
        "Ok(b\"68 69 21\")",
        "Ok(b\"ff 0a\")",
        "Err(\"hex: 3 digits, but each byte needs two\")",
        "Err(\"hex: character 2, \\\"g\\\", is not a hex digit\")",
    ];
    assert_eq!(run(&l), want);
    // The standard library's own tests are not the program's: only "round trip" runs.
    assert_eq!(tests(&l), vec![("round trip".to_string(), true)]);
    // Both engines, through the command.
    for engine in ["tree", "vm"] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_drics"))
            .args(["run", dir.join("main.drc").to_str().unwrap()])
            .env("DRICS_ENGINE", engine)
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .collect::<Vec<_>>(),
            want
        );
    }
    // The module names its file as `<std>/hex.drc`, and it is pure.
    assert!(l.file.text.contains("pub fn encode(b: Bytes) -> Str"));
    let caps = drics::modules::module_caps(&l);
    assert!(caps.iter().any(|m| m.path == "std.hex"));
    // Every standard module parses, checks, and is formatted as `drics fmt` would.
    for (name, src) in drics::modules::STD_MODULES {
        assert!(
            drics::fmt::format_std_source(src).is_ok_and(|f| f == *src),
            "std/{name}.drc is not formatted"
        );
    }
}

#[test]
fn e600_and_e613_for_the_std_prefix() {
    let dir = program(
        "std-missing",
        &[(
            "main.drc",
            "import std.hx\n\nfn main() uses Io {\n    print(1)\n}\n",
        )],
    );
    let l = load(&dir, "main.drc");
    let (d, _, line) = find(&l, &dir, "E600");
    assert_eq!(line, 1);
    assert_eq!(
        d.msg,
        "cannot find module `std.hx`: the standard library has no module `hx`"
    );
    assert_eq!(d.fix.as_deref(), Some("did you mean `import std.hex`?"));
    assert!(d.notes.iter().any(|n| n.contains("`std.hex`")));
    // A local `std` takes the name the standard library reserves.
    let dir = program(
        "std-local",
        &[
            (
                "main.drc",
                "import std.hex\n\nfn main() uses Io {\n    print(1)\n}\n",
            ),
            ("std/hex.drc", "pub fn encode() -> Int {\n    1\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, _, _) = find(&l, &dir, "E613");
    assert_eq!(
        d.msg,
        "`std` is both a local module and the standard library"
    );
}

#[test]
fn e703_a_standard_module_used_without_its_import() {
    // One file: the checker reports it, and `drics fix` adds the import.
    let src = "fn main() uses Io {\n    print(hex.encode(\"a\".bytes()))\n}\n";
    let (_, d) = drics::frontend(src);
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), vec!["E703"]);
    assert_eq!(d[0].msg, "`hex` is a standard module but is not imported");
    assert_eq!(
        d[0].fix.as_deref(),
        Some("add `import std.hex` at the top of the file")
    );
    let fixed = drics::fix::fix_source(src, None);
    assert_eq!(fixed.applied, vec![("E703", "add-import")]);
    assert!(fixed.text.starts_with("import std.hex\n\nfn main()"));
    // A program of modules: the resolver reports it, with the import after the others.
    let dir = program(
        "std-e703",
        &[
            (
                "main.drc",
                "import util\n\nfn main() uses Io {\n    print(hex.encode(\"a\".bytes()) + util.x())\n}\n",
            ),
            ("util.drc", "pub fn x() -> Str {\n    \"x\"\n}\n"),
        ],
    );
    let l = load(&dir, "main.drc");
    let (d, file, line) = find(&l, &dir, "E703");
    assert_eq!((file.as_str(), line), ("main.drc", 4));
    let edit = &d.edit.as_ref().unwrap().edits[0];
    assert_eq!(edit.text, "import std.hex\n");
    assert_eq!(l.file.line_col(edit.start).0, 2);
    // A local variable of that name is not the module.
    let src = "fn main() uses Io {\n    let hex = \"ab\"\n    print(hex.len())\n}\n";
    assert_eq!(drics::frontend(src).1.len(), 0);
}
