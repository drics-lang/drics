//! Regression tests for `drics build`, the native backend (RFC 0010): programs that the
//! native binary once ran wrongly, built with the system C compiler at `-O0` and `-O2`, run
//! with the leak check on, and compared with `drics run` on the VM, byte for byte (stdout,
//! stderr and the exit code), the way `tests/vm_fuzz.rs` compares them. When the compiler
//! can build with `-fsanitize=address,undefined`, each program is also built and run that
//! way, so a memory bug that does not crash is found too. Each test is skipped, with a note,
//! when no C compiler is found.

use drics::interp::Interp;

type Shown = (i32, String, String);

/// What `drics run` shows on the VM, warnings left out (`drics build` prints those when it
/// builds, not when the program runs).
fn vm_shown(prog: &drics::ast::Program, file: &drics::diag::SourceFile) -> Shown {
    let mut it = Interp::new(prog, false);
    it.engine = drics::interp::Engine::Vm;
    it.set_source_file(file);
    let r = it.run_main();
    let out: String = it.output.iter().map(|l| format!("{l}\n")).collect();
    match r {
        Ok(_) => (0, out, String::new()),
        Err(d) => (1, out, drics::diag::render_human(&d, file) + "\n"),
    }
}

/// Runs the native binary `exe` and removes it.
fn run(exe: &std::path::Path, sanitized: bool) -> Shown {
    let mut cmd = std::process::Command::new(exe);
    cmd.env("DRICS_LEAK_CHECK", "1");
    if sanitized {
        cmd.env("ASAN_OPTIONS", "detect_leaks=1:exitcode=97");
    }
    let o = cmd.output().expect("the native binary runs");
    let _ = std::fs::remove_file(exe);
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// Builds `src` natively at `-O0` and `-O2` (and sanitized, when the compiler can) and checks
/// that each binary shows what the VM shows. `name` names the binaries.
fn agrees(name: &str, src: &str) {
    agrees_in(name, src, false)
}

/// `agrees` for a program with `import` lines: loaded from a file, as `drics build` loads it.
fn agrees_with_imports(name: &str, src: &str) {
    agrees_in(name, src, true)
}

fn agrees_in(name: &str, src: &str, imports: bool) {
    let cc = match drics::native::find_compiler() {
        Ok(cc) => cc,
        Err(d) => {
            eprintln!(
                "note: no C compiler, so `{name}` was not built natively ({})",
                d.msg
            );
            return;
        }
    };
    let (prog, file) = if imports {
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("native-regress-src");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.drc"));
        std::fs::write(&path, src).unwrap();
        let loaded = drics::modules::load(path.to_str().unwrap()).unwrap();
        let errors: Vec<_> = loaded.diags.iter().filter(|d| d.is_error()).collect();
        assert!(errors.is_empty(), "{name} does not check: {errors:?}");
        (loaded.prog.expect("the program parses"), loaded.file)
    } else {
        let (prog, diags) = drics::frontend(src);
        let errors: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
        assert!(errors.is_empty(), "{name} does not check: {errors:?}");
        let prog = prog.expect("the program parses");
        let file = drics::diag::SourceFile::new(format!("{name}.drc"), src.to_string());
        (prog, file)
    };
    let vm = vm_shown(&prog, &file);
    let c = drics::interp::emit_c(&prog, &file, false).expect("`drics build` takes the program");
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("native-regress");
    std::fs::create_dir_all(&dir).unwrap();
    for opt in ["-O0", "-O2"] {
        let exe = dir.join(format!("{name}{opt}"));
        cc.compile(&c, &exe, opt)
            .unwrap_or_else(|d| panic!("{name} does not compile at {opt}: {d:?}"));
        let native = run(&exe, false);
        assert_eq!(
            native, vm,
            "{name} at {opt}: native (left) and the VM (right) differ"
        );
    }
    let mut asan = cc.clone();
    asan.args.extend(
        [
            "-g",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=all",
        ]
        .map(String::from),
    );
    let exe = dir.join(format!("{name}-asan"));
    if let Err(d) = asan.compile(&c, &exe, "-O1") {
        eprintln!(
            "note: `{}` cannot build with -fsanitize=address,undefined, so `{name}` was not run sanitized ({})",
            cc.name, d.msg
        );
        return;
    }
    let native = run(&exe, true);
    assert_eq!(
        native, vm,
        "{name} sanitized: native (left) and the VM (right) differ"
    );
}

/// The smallest form of fuzz seed 1000012597: `return a` of a parameter took the caller's
/// reference instead of copying it, so the caller's list was freed twice.
#[test]
fn returning_a_list_parameter_copies_it() {
    agrees(
        "return_list_param",
        "fn f(a: List<Int>) -> List<Int> {\n    return a\n}\n\n\
         fn main() uses Io {\n    print(f([1, 2]))\n}\n",
    );
}

/// The same from inside an `if`, with a value after it (seed 1000012597's `f4`).
#[test]
fn returning_a_map_parameter_early_copies_it() {
    agrees(
        "return_map_param_early",
        "fn mk_map(k: Str, v: Int) -> Map<Str, Int> {\n    let mut m: Map<Str, Int> = Map()\n    m[k] = v\n    m\n}\n\n\
         fn f4(a11: Int, a12: Map<Str, Int>) -> Map<Str, Int> {\n    if true {\n        return a12\n    }\n    let out = mk_map(\"x\", a11)\n    out\n}\n\n\
         fn main() uses Io {\n    let m = f4(1, mk_map(\"Z\", 2))\n    print(m)\n    print(m)\n}\n",
    );
}

/// `return` of a parameter of every counted type, of a field and a payload of one, from a
/// generic function, from inside a `match` and a `for` over the parameter, and of a variable
/// that a function literal captures; the caller uses each value again afterwards.
#[test]
fn returning_parameters_of_every_counted_type_copies_them() {
    agrees(
        "return_params",
        r#"type P { x: Int, s: Str }
enum Sh { A(Int), B(Str, List<Int>), C }

fn rs(a: Str) -> Str {
    if a.len() > 100 {
        return "long"
    }
    return a
}

fn rp(p: P) -> P {
    return p
}

fn rf(p: P) -> Str {
    return p.s
}

fn re(e: Sh) -> Sh {
    match e {
        C => return C,
        _ => return e,
    }
}

fn rb(e: Sh) -> List<Int> {
    match e {
        B(s, xs) => return xs,
        _ => return [],
    }
}

fn rg<T>(c: Bool, a: T, b: T) -> T {
    if c {
        return a
    }
    return b
}

fn rt(t: (Str, List<Int>)) -> (Str, List<Int>) {
    return t
}

fn rm(m: Map<Str, Int>, k: Str) -> Map<Str, Int> {
    if m.contains(k) {
        return m
    }
    m
}

fn ro(o: Option<Str>) -> Option<Str> {
    return o
}

fn rr(r: Result<Str, Str>) -> Result<Str, Str> {
    let v = r?
    return Ok(v)
}

fn rl(xs: List<Str>) -> Fn() -> List<Str> {
    let f = fn() {
        return xs
    }
    f
}

fn rloop(xs: List<Str>) -> List<Str> {
    for x in xs {
        if x == "b" {
            return xs
        }
    }
    return xs
}

fn main() uses Io {
    let s = "hé" + "llo"
    print(rs(s))
    print(s)
    let p = P { x: 1, s: "p" + "q" }
    print(rp(p))
    print(rf(p))
    print(p)
    let e = B("z" + "z", [1, 2])
    print(re(e))
    print(rb(e))
    print(e)
    print(rg(true, [1], [2]))
    print(rg(false, "a" + "b", "c" + "d"))
    print(rg(true, p, p))
    let t = ("t" + "u", [5])
    print(rt(t))
    print(t)
    let mut m: Map<Str, Int> = Map()
    m["k"] = 1
    print(rm(m, "k"))
    print(m)
    print(ro(Some("o" + "p")))
    print(rr(Ok("y" + "x")))
    print(rr(Err("e" + "r")))
    let xs = ["a", "b" + ""]
    let f = rl(xs)
    print(f())
    print(f())
    print(rloop(xs))
    print(xs)
}
"#,
    );
}

/// Fuzz seed 1000012597 as the native fuzz (frozen at 0.9.15) made it: the native binary
/// aborted with `tcache_thread_shutdown(): unaligned tcache chunk detected` at -O0 and -O2.
#[test]
fn the_native_backend_and_the_vm_agree_at_seed_1000012597() {
    agrees("seed_1000012597", SEED_1000012597);
}

const SEED_1000012597: &str = r#"type P { x: Int, s: Str }

type Big { a: Int, b: Int, c: Int, d: Int, e: Float, name: Str }

enum Sh { A(Int), B(Str, List<Int>), C }

fn pick<T>(c: Bool, a: T, b: T) -> T {
    if c {
        a
    } else {
        b
    }
}

fn firsts<T>(xs: List<T>, d: T) -> T {
    match xs.first() {
        Some(v) => v,
        None => d,
    }
}

fn swap<A, B>(t: (A, B)) -> (B, A) {
    (t.1, t.0)
}

fn half(n: Int) -> Int
    requires n % 2 == 0
    ensures result * 2 == n
{
    n / 2
}

fn third(n: Int) -> Int
    ensures result * 3 == n
{
    n / 3
}

fn twice(f: Fn(Int) -> Int, x: Int) -> Int {
    f(f(x))
}

fn inc(n: Int) -> Int {
    n % 1000 + 1
}

fn mix(a: Int, b: Int) -> Int {
    (a % 1000) * 3 + b % 1000
}

fn apply2(f: Fn(Int, Int) -> Int, a: Int, b: Int) -> Int {
    f(a, b)
}

fn total_by(xs: List<Int>, f: Fn(Int) -> Int uses e) -> Int uses e {
    let mut t = 0
    for x in xs {
        t = (t + f(x)) % 1000003
    }
    t
}

fn mk_map(k: Str, v: Int) -> Map<Str, Int> {
    let mut m: Map<Str, Int> = Map()
    m[k] = v
    m["z"] = v % 1000
    m
}

fn mk_heap(x: Int) -> Heap<Int> {
    let mut h: Heap<Int> = Heap()
    h.push(x)
    h.push(3)
    h
}

fn rec(n: Int) -> Int {
    if n <= 0 {
        return 1
    }
    n % 10 + rec(n - 1)
}

fn f0() {
    let out = (if (if (if true { true } else { false }) { (if false { true } else { false }) } else { true }) { () } else { (if range(0, 2).all(fn(x1) { false }) { ({
 let b2 = Some(5)
 let w3 = ()
 w3
 }) } else { () }) })
    out
}

fn f1(a4: Float) -> Bool {
    for x5 in [4, (if false { 4 } else { 7 })] {
        if false {
            break
        }
    }
    if (B("12", [4]) != B("x,y", [1000000007, 3, 7])) {
        return (firsts([false], false) != true)
    }
    let out = false
    out
}

fn f2(a6: Float) -> List<Int> {
    if let Some(x7) = ([0] + [0]).min() {
        let mut v8: Map<Str, Int> = mk_map("a", x7)
    }
    let out = [(-3)]
    out
}

fn f3(a9: Float) -> Unit {
    let v10 = mk_map("a", 2).get("héllo")
    let out = ()
    out
}

fn f4(a11: Int, a12: Map<Str, Int>) -> Map<Str, Int> uses Io {
    print(mk_map((match A(a11) {
        A(m13) => "Z",
        B(m14, m15) => m14,
        C => "12",
    }), (0 / a11)))
    let v16 = "Z".slice(0, 0).index_of("ab,".split(",").get(0).unwrap_or("z"))
    if true {
        return a12
    }
    let out = pick(mk_heap(a11).is_empty(), mk_map((-2.25).fixed(3), third(a11)), (if "b a".contains("x,y") { mk_map("x,y", a11) } else { (if true { mk_map("12", a11) } else { a12 }) }))
    out
}

fn main() uses Io {
    print((-(7.0 * (3.0 * 0.2))))
    let mut v17 = mk_map(range(0, 1).sort_by(fn(x18) { (x18) % 1000 + (6) % 7 - ((-9223372036854775807 - 1)) % 5 }).to_str(), (if mk_heap(2).is_empty() { 5 } else { rec(((-3)) % 20) }))
    if (if (big(3).to_int().unwrap_or(-1) > v17.get_or("ab,", 11)) { false } else { firsts([true], true) }) {
        f4((-6), mk_map("Z", (4611686018427387904 - 9223372036854775807)))
    }
    print((((-10) - ((-3) / 11)) * ({
 let b19 = pick(false, B("x,y", [10]), C)
 let w20 = 3
 w20
 })))
    v17 = (if f1(100000000000000000000.0.floor()) { mk_map(swap((8, "a")).0, 6) } else { (if (big(1000000007) < big(6)) { mk_map("b a", 3) } else { mk_map("b a", 3) }) })
    let mut c21 = 0
    while c21 < 2 {
        c21 += 1
        if mk_heap(4).is_empty() {
            print(Big { a: (-3), b: 2, c: 6, d: 4, e: 0.000001, name: "" })
            let (t22, t23) = (9223372036854775807, "x,y")
        } else {
            print(9)
            print((0.000001 + 1.5))
        }
    }
    let v24 = Some(7).is_some()
}

"#;

/// Native fuzz seed 1000050644 (December 24, 2026): at -O2 the C compiler folded
/// `cos(floor(123456.789))` to the correctly rounded value, one bit from the C library's,
/// which the VM uses. The float methods that are not exact now go through `drc_rt_float_math`.
#[test]
fn float_math_with_known_arguments_agrees_at_every_optimization_level() {
    agrees(
        "seed_1000050644",
        r#"fn main() uses Io {
    print(123456.789.floor().cos())
    print((0.000001 / 123456.789.floor().cos()))
    print(123456.0.sin())
    print(10000000000000000000000.0.sin())
    print(0.7.exp())
    print(10.0.ln())
    print(2.0.pow(0.5))
    print(1.0000001.pow(1000000.0))
    print(2.5.floor() + 2.5.ceil() + 2.5.round() + 2.0.sqrt())
}
"#,
    );
}

/// 0.9.25: a map's `remove` is B-tree deletion (borrowing from a sibling, merging, the
/// predecessor or successor of an inner key), where 0.9.24 rebuilt the whole tree, and `m[k] = v`
/// walks down once. Random inserts and removes, on maps of a few to thousands of keys, with Int
/// and Str keys, and a copy that must not change when the original does.
#[test]
fn map_removal_keeps_the_tree_sorted_and_the_copies_apart() {
    agrees(
        "map_remove",
        r#"fn run(n: Int, keys: Int, seed0: Int) -> Int {
    let mut m: Map<Int, Int> = Map()
    let mut s: Map<Str, Int> = Map()
    let mut seed = seed0
    let mut acc = 0
    let mut i = 0
    while i < n {
        seed = (seed * 1103515245 + 12345) % 2147483648
        let k = seed % keys
        if seed % 3 == 0 {
            match m.remove(k) {
                Some(v) => acc = (acc * 31 + v + 1) % 1000000007,
                None => acc = (acc * 31 + 7) % 1000000007,
            }
            s.remove("k${k}")
        } else {
            m[k] = i
            s["k${k}"] = i
        }
        if i % 397 == 0 {
            for e in m.keys() {
                acc = (acc * 131 + e) % 1000000007
            }
            acc = (acc + s.len() * 7 + m.len()) % 1000000007
        }
        i += 1
    }
    for v in s.values() {
        acc = (acc * 17 + v) % 1000000007
    }
    acc
}

fn main() uses Io {
    print(run(3000, 40, 1))
    print(run(3000, 400, 2))
    print(run(4000, 3000, 3))
    let mut a: Map<Int, Int> = Map()
    for i in range(0, 200) {
        a[i] = i * i
    }
    let mut b = a
    for i in range(0, 200) {
        if i % 3 != 0 {
            b.remove(i)
        }
    }
    b.remove(1000)
    print("${a.len()} ${b.len()} ${a.get(5)} ${b.get(5)} ${b.get(6)}")
    print(b.keys().slice(0, 5))
}
"#,
    );
}

/// 0.9.26: records and tuples of up to eight words are flat C structs (four before). Records
/// of five to eight words holding strings, lists and maps are copied, changed through a copy,
/// kept in lists and maps, returned and dropped; the copies must stay apart, with nothing leaked.
#[test]
fn records_of_up_to_eight_words_are_flat_and_still_copied_apart() {
    agrees(
        "flat8",
        r#"type Five {
    a: Int
    b: Str
    c: List<Int>
    d: Float
    e: Bool
}

type Eight {
    name: Str
    tags: List<Str>
    m: Map<Str, Int>
    x: Float
    y: Float
    z: Float
    n: Int
    five: Option<Int>
}

type Nine {
    a: Int
    b: Int
    c: Int
    d: Int
    e: Int
    f: Int
    g: Int
    h: Int
    i: Str
}

fn grow(e: Eight, k: Str) -> Eight {
    let mut out = e
    out.tags.push(k)
    out.m[k] = out.n
    out.n += 1
    out
}

fn main() uses Io {
    let f = Five { a: 1, b: "one", c: [1, 2], d: 1.5, e: true }
    let mut g = f
    g.c.push(3)
    g.b = "two"
    print("${f.b} ${f.c} ${g.b} ${g.c}")
    let mut e = Eight { name: "e", tags: [], m: Map(), x: 1.0, y: 2.0, z: 3.0, n: 0, five: Some(5) }
    let keep = e
    let mut all = []
    for k in ["a", "b", "c"] {
        e = grow(e, k)
        all.push(e)
    }
    print("${keep.tags} ${keep.m} ${e.tags} ${e.m} ${e.n} ${all.len()} ${all[0].tags}")
    let mut byname: Map<Str, Eight> = Map()
    byname["x"] = e
    byname["x"].name = "renamed"
    print("${e.name} ${byname["x"].name} ${byname["x"].five}")
    let t = (e, f, "t")
    let (e2, f2, s) = t
    print("${e2.n} ${f2.a} ${s}")
    let nine = Nine { a: 1, b: 2, c: 3, d: 4, e: 5, f: 6, g: 7, h: 8, i: "nine" }
    let mut nine2 = nine
    nine2.i = "changed"
    print("${nine.i} ${nine2.i} ${nine == nine2}")
}
"#,
    );
}

/// 0.9.26: records, enum values and map nodes up to 128 bytes come from a free list per size.
/// Boxes of several sizes are made and dropped interleaved, reused for new values of their
/// type, kept in lists and maps while others are freed, and the leak check counts them all.
#[test]
fn boxes_from_the_free_lists_are_reused_without_mixing_sizes() {
    agrees(
        "boxpool",
        r#"enum Tree {
    Leaf,
    Node(Tree, Tree),
}

enum Shape {
    Dot,
    Line(Int, Int),
    Poly(Int, Int, Int, Int, Int, Int, Int, Int, Int, Str),
}

type Big {
    a: Int
    b: Int
    c: Int
    d: Int
    e: Int
    f: Int
    g: Int
    h: Int
    i: Str
}

fn make(d: Int) -> Tree {
    if d == 0 { Leaf } else { Node(make(d - 1), make(d - 1)) }
}

fn count(t: Tree) -> Int {
    match t { Leaf => 1, Node(l, r) => count(l) + count(r) }
}

fn shape(i: Int) -> Shape {
    if i % 3 == 0 {
        Dot
    } else if i % 3 == 1 {
        Line(i, i + 1)
    } else {
        Poly(i, 1, 2, 3, 4, 5, 6, 7, 8, "p${i}")
    }
}

fn size(s: Shape) -> Int {
    match s { Dot => 0, Line(a, b) => a + b, Poly(a, _, _, _, _, _, _, _, h, t) => a + h + t.len() }
}

fn main() uses Io {
    let mut total = 0
    let mut keep: List<Shape> = []
    let mut bigs: List<Big> = []
    let mut m: Map<Int, Tree> = Map()
    for i in range(0, 300) {
        let t = make(i % 7)
        total += count(t)
        let s = shape(i)
        total += size(s)
        if i % 5 == 0 {
            keep.push(s)
        }
        let mut b = Big { a: i, b: 0, c: 0, d: 0, e: 0, f: 0, g: 0, h: 0, i: "b${i}" }
        b.b = count(make(3))
        if i % 4 == 0 {
            bigs.push(b)
        }
        m[i % 40] = make(i % 5)
        if i % 7 == 0 {
            m.remove(i % 40)
        }
    }
    let mut n = 0
    for k in m.keys() {
        n += count(m[k])
    }
    print("${total} ${keep.len()} ${size(keep[3])} ${bigs.len()} ${bigs[10].i} ${bigs[10].b} ${m.len()} ${n}")
}
"#,
    );
}

/// 0.9.26: `Int.to_str()` and `${}` of an Int write their digits by hand (no snprintf), a
/// string that `+` grows keeps a power-of-two block, and `==` and `<` on one-character strings
/// compare the byte directly. The extremes of Int, signs, zero, and orders between strings of
/// one character and longer ones.
#[test]
fn integers_print_and_short_strings_compare_as_on_the_vm() {
    agrees(
        "ints_strs",
        r#"fn main() uses Io {
    let xs = [0, 7, -7, 10, -10, 9223372036854775807, -9223372036854775807 - 1, 1000000, -45]
    let mut all = ""
    for x in xs {
        print("${x} ${x.to_str()} ${x.to_str().len()}")
        all = all + x.to_str() + ","
    }
    print("${all} ${all.len()}")
    print(["a" < "b", "b" < "a", "a" == "a", "a" < "ab", "ab" < "a", "b" > "ab", "" < "a", "é" > "z"])
    let cs = "a1 é".chars()
    print([cs[0] == "a", cs[1] >= "0" and cs[1] <= "9", cs[2] == " ", cs[3] == "é", cs[0] == "ab"])
}
"#,
    );
}

/// `s[i]`, `slice` and `len` in native code start from the last position found in the same string
/// and remember the last count (0.9.26; they counted from the start every time, so a loop over them
/// was quadratic). Forward, backward and jumping reads and slices, two strings in turn, strings
/// freed and rebuilt in a loop (a new string can take the old one's address), a string grown in
/// place by `+`, and the index error still agree.
#[test]
fn string_indexes_agree_in_every_order() {
    agrees(
        "str_index",
        r#"fn main() uses Io {
    let s = "aé€😀b" + "xyé".repeat(50) + "z"
    let n = s.len()
    let mut fwd = ""
    for i in range(0, n) {
        fwd = fwd + s[i]
    }
    let mut back = ""
    for i in range(0, n).reverse() {
        back = back + s[i]
    }
    print("${fwd == s} ${back.len()} ${back[0]}${back[n - 1]}")
    let jumps = [3, 150, 0, 2, 151, 1, 75, 4, 76, 3, 152, 152, 0]
    let mut picked = ""
    for j in jumps {
        picked = picked + s[j] + "|"
    }
    print(picked)
    let t = "ünï"
    let mut mixed = ""
    for i in range(0, 3) {
        mixed = mixed + s[i] + t[2 - i]
    }
    print(mixed)
    let mut out = ""
    for k in range(0, 40) {
        let w = "é".repeat(k % 5) + "x".repeat(30 + k % 3) + k.to_str() + "ß"
        out = out + w[w.len() - 1] + w[k % 5] + w.len().to_str() + w.slice(k % 5, k % 5 + 2)
    }
    print(out)
    let mut g = "ä"
    for k in range(0, 30) {
        let before = g[g.len() - 1]
        g = g + "ö" + k.to_str()
        out = before + g[g.len() - 2]
    }
    print("${g.len()} ${out} ${g[1]} ${g[g.len() - 1]}")
    print(s.chars().get(n).is_none())
    let mut parts = ""
    for i in range(0, n - 2) {
        parts = parts + s.slice(i, i + 2).len().to_str() + s.slice(i, i + 1)
    }
    print("${parts.len()} ${s.slice(n - 3, n)} ${s.slice_from(n - 4)} ${s.slice(2, 2)}|")
    for i in [150, 3, 151, 0, 152] {
        print("${s.slice(i, n)} ${s.slice(0, i).len()} ${s.len()}")
    }
    print(s[n - 1])
    print(s[n])
}
"#,
    );
}

/// RFC 0013 stage 2: `hashmap.HashMap` natively against the VM, with the leak check and
/// AddressSanitizer: the index grows, entries are removed (backward-shift deletion) and inserted
/// again, the entry array is compacted, copies are made on write, and a missing key stops the
/// program with the VM's R013.
#[test]
fn hashmaps_agree_with_the_vm() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/engines/hashmap.drc"),
    )
    .unwrap();
    agrees_with_imports("hashmap_engines", &src);
    agrees_with_imports(
        "hashmap_churn",
        "import std.hashmap\n\n\
         fn main() uses Io {\n    let mut m: hashmap.HashMap<Str, List<Int>> = hashmap.HashMap()\n    let mut keep = m\n    let mut i = 0\n    while i < 4000 {\n        let k = \"k${(i * 7919) % 613}\"\n        if i % 3 == 0 {\n            m.remove(k)\n        } else if m.contains(k) {\n            m[k].push(i)\n        } else {\n            m[k] = [i]\n        }\n        if i % 997 == 0 {\n            keep = m\n        }\n        i += 1\n    }\n    print(m.len())\n    print(keep.len())\n    print(m.keys().slice(0, 4))\n    print(m.to_map().keys().slice(0, 4))\n    print(keep == m)\n    let mut e: hashmap.HashMap<Int, Int> = hashmap.HashMap()\n    e[1] = 1\n    e.remove(1)\n    e[2] = 2\n    print(e)\n    print(m[\"none\"])\n}\n",
    );
}

/// `contains` in native code uses Rust's substring search, as the VM does (0.9.26; glibc's
/// `memmem` was about 8 times slower on a long text without a match). Empty, one-byte,
/// multi-byte and non-ASCII needles, at the start and the very end, near misses, and needles
/// longer than the text.
#[test]
fn contains_agrees_for_every_kind_of_needle() {
    agrees(
        "contains",
        r#"fn main() uses Io {
    let s = "ab cd".repeat(2000) + "é€😀xyz"
    let needles = ["", "a", "z", "é", "😀", "€😀x", "xyz", "xyzz", "ab cdab", "dc", "cd ab", "ab cd".repeat(2001), "😀y", "é€😀xyz", "ab"]
    for q in needles {
        print("${q.len()} ${s.contains(q)} ${"".contains(q)} ${"é".contains(q)}")
    }
}
"#,
    );
}

/// The run-time library cache, written by many threads of one process at once (the native
/// fuzzer builds on every core): each must get a whole library. With a temporary name of
/// the process id alone, the threads wrote one file, and a thread could truncate it after
/// another had renamed it into place; the first fuzz run after a runtime change then
/// linked half-written libraries (fixed in 91deb23, December 25, 2026).
#[test]
fn threads_writing_the_runtime_cache_at_once_each_get_a_whole_library() {
    let base = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rt-cache-race");
    let reference = base.join("reference");
    let _ = std::fs::remove_dir_all(&base);
    let whole = std::fs::read(drics::native::runtime_lib_in(&reference).unwrap()).unwrap();
    for round in 0..4 {
        let dir = base.join(format!("round{round}"));
        let bad: Vec<String> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..16)
                .map(|_| {
                    s.spawn(|| match drics::native::runtime_lib_in(&dir) {
                        Ok(p) => match std::fs::read(&p) {
                            Ok(b) if b == whole => None,
                            Ok(b) => Some(format!("{} of {} bytes", b.len(), whole.len())),
                            Err(e) => Some(e.to_string()),
                        },
                        Err(d) => Some(d.msg),
                    })
                })
                .collect();
            hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
        });
        assert!(bad.is_empty(), "round {round}: {bad:?}");
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(left.is_empty(), "temporary files left: {left:?}");
    }
    let _ = std::fs::remove_dir_all(&base);
}
