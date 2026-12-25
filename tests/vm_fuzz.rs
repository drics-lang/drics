//! Differential fuzzing of the two engines: random typed programs run on the tree-walker
//! (`Engine::Tree`, the reference semantics) and on the bytecode VM (`Engine::Vm`), which
//! must agree on everything: printed output, `main`'s value, every run-time error (code,
//! message, span, notes, fix) and every test's result.
//!
//! The generator is a small grammar over Int, Bool, Str, `List<Int>`, a record, `Option<Int>`,
//! `Result<Int, Str>`, a tuple, an enum and `Fn(Int) -> Int`: arithmetic that can overflow or
//! divide by zero, indexes that can be out of bounds, `if`, `while`, `for`, `match`, `break`,
//! `continue`, `return`, `?`, compound assignment into lists and records, closures that
//! capture, functions with contracts, and tests with `expect`. Loops are bounded by
//! construction and functions only call earlier ones (plus one recursive function whose
//! argument shrinks), so every program ends.
//!
//! `DRICS_FUZZ_SEEDS=N` and `DRICS_FUZZ_START=S` run seeds `S..S+N` instead of the fixed set,
//! for a longer run: `DRICS_FUZZ_SEEDS=20000 cargo test --release --test vm_fuzz -- --nocapture`.
//! A mismatch prints the program and both outcomes; `DRICS_FUZZ_PRINT=1` prints each program
//! before it runs (for a seed that never finishes, or runs out of memory).
//!
//! The third engine, `Engine::Native`, is `drics build` (RFC 0010, stages 1 and 2): a second
//! generator makes programs in its subset (Int, Float, Bool and Unit, functions, `if`, `while`,
//! `for ... in range`, `return`, `print`; and since 0.9.6 strings, lists, records flat and boxed,
//! an enum, tuples, Option, Result, `match`, `if let`, `?`, changes in place and `for` over
//! collections; since 0.9.7 functions as values, generics, contracts, `Map`, `BigInt` and
//! `Heap`; since 0.9.27 `hashmap.HashMap`, so each program starts with `import std.hashmap` and
//! is loaded as `drics run` loads it), and each is built with the system C compiler at `-O0` and at `-O2` and run,
//! with the leak check on; stdout, stderr and the exit code must be what `drics run` gives on
//! the VM, byte for byte. `cargo test` runs a fixed set of seeds when a C compiler is found, and
//! says so when none is; `DRICS_FUZZ_NATIVE=1` runs the long campaign (10,000 programs, or
//! `DRICS_FUZZ_SEEDS`, from `DRICS_FUZZ_START`), on every core, and `DRICS_FUZZ_SANITIZE=1`
//! also builds each with AddressSanitizer, UndefinedBehaviorSanitizer and LeakSanitizer.

use std::fmt::Write;

use drics::interp::{Interp, TestResult};

/// The engines this file compares: the two of `drics::interp`, and `drics build`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Engine {
    Tree,
    Vm,
    Native,
}

impl Engine {
    fn interp(self) -> drics::interp::Engine {
        match self {
            Engine::Tree => drics::interp::Engine::Tree,
            Engine::Vm | Engine::Native => drics::interp::Engine::Vm,
        }
    }
}

/// splitmix64: a small, good, std-only generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn chance(&mut self, pct: usize) -> bool {
        self.below(100) < pct
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Int,
    Bool,
    Str,
    List,
    Point,
    Opt,
    Res,
    Pair,
    Shape,
    Fun,
}

const TYPES: &[Ty] = &[
    Ty::Int,
    Ty::Int,
    Ty::Int,
    Ty::Bool,
    Ty::Str,
    Ty::List,
    Ty::List,
    Ty::Point,
    Ty::Opt,
    Ty::Res,
    Ty::Pair,
    Ty::Shape,
    Ty::Fun,
];

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Int => "Int",
            Ty::Bool => "Bool",
            Ty::Str => "Str",
            Ty::List => "List<Int>",
            Ty::Point => "Point",
            Ty::Opt => "Option<Int>",
            Ty::Res => "Result<Int, Str>",
            Ty::Pair => "(Int, Int)",
            Ty::Shape => "Shape",
            Ty::Fun => "Fn(Int) -> Int",
        }
    }
}

struct Var {
    name: String,
    ty: Ty,
    mutable: bool,
}

struct Sig {
    name: String,
    params: Vec<Ty>,
    ret: Ty,
}

struct Gen {
    rng: Rng,
    vars: Vec<Var>,
    /// Variables below this index belong to an enclosing function and cannot be changed
    /// (a function literal's captures), or are loop counters.
    frozen: Vec<bool>,
    fns: Vec<Sig>,
    fresh: usize,
    loops: usize,
    /// The return type of the function being generated; None in `main` and tests.
    ret: Option<Ty>,
    /// Whether `print` may be used.
    io: bool,
    /// Inside `${...}`, where a string literal cannot appear.
    no_str: bool,
}

impl Gen {
    fn new(seed: u64) -> Self {
        Gen {
            rng: Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0x1234_5678),
            vars: vec![],
            frozen: vec![],
            fns: vec![],
            fresh: 0,
            loops: 0,
            ret: None,
            io: false,
            no_str: false,
        }
    }

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    fn define(&mut self, name: &str, ty: Ty, mutable: bool, frozen: bool) {
        self.vars.push(Var {
            name: name.to_string(),
            ty,
            mutable,
        });
        self.frozen.push(frozen);
    }

    fn vars_of(&self, ty: Ty) -> Vec<usize> {
        (0..self.vars.len())
            .filter(|&i| self.vars[i].ty == ty)
            .collect()
    }

    fn mutables_of(&self, ty: Ty) -> Vec<usize> {
        (0..self.vars.len())
            .filter(|&i| self.vars[i].ty == ty && self.vars[i].mutable && !self.frozen[i])
            .collect()
    }

    fn var(&mut self, ty: Ty) -> Option<String> {
        let vs = self.vars_of(ty);
        if vs.is_empty() {
            return None;
        }
        let i = vs[self.rng.below(vs.len())];
        Some(self.vars[i].name.clone())
    }

    fn int_lit(&mut self) -> String {
        match self.rng.below(24) {
            0 => "4611686018427387904".into(),
            1 => "9223372036854775807".into(),
            2 | 3 => "(-3)".into(),
            4 => "1000000007".into(),
            _ => self.rng.below(12).to_string(),
        }
    }

    /// Functions of the program, generated so far, that return `ty`.
    fn fns_returning(&self, ty: Ty) -> Vec<usize> {
        (0..self.fns.len())
            .filter(|&i| self.fns[i].ret == ty)
            .collect()
    }

    fn call(&mut self, ty: Ty, d: usize) -> Option<String> {
        let fs = self.fns_returning(ty);
        if fs.is_empty() {
            return None;
        }
        let f = fs[self.rng.below(fs.len())];
        let params = self.fns[f].params.clone();
        let name = self.fns[f].name.clone();
        let args: Vec<String> = params.iter().map(|t| self.expr(*t, d)).collect();
        // `rec` mostly shallow; now and then deep enough for R009.
        if name == "rec" && self.rng.chance(97) {
            return Some(format!("rec(({}) % 20)", args[0]));
        }
        Some(format!("{name}({})", args.join(", ")))
    }

    fn leaf(&mut self, ty: Ty) -> String {
        if self.rng.chance(55)
            && let Some(v) = self.var(ty)
        {
            return v;
        }
        match ty {
            Ty::Int => self.int_lit(),
            Ty::Bool => if self.rng.chance(50) { "true" } else { "false" }.into(),
            Ty::Str if self.no_str => format!("{}.to_str()", self.rng.below(5)),
            Ty::Str => format!("\"s{}\"", self.rng.below(5)),
            Ty::List => {
                let n = self.rng.below(5);
                let items: Vec<String> = (0..n).map(|_| self.int_lit()).collect();
                format!("[{}]", items.join(", "))
            }
            Ty::Point => format!("(Point {{ x: {}, y: {} }})", self.int_lit(), self.int_lit()),
            Ty::Opt => {
                if self.rng.chance(30) {
                    "None".into()
                } else {
                    format!("Some({})", self.int_lit())
                }
            }
            Ty::Res => {
                if self.rng.chance(30) && !self.no_str {
                    format!("Err(\"e{}\")", self.rng.below(5))
                } else {
                    format!("Ok({})", self.int_lit())
                }
            }
            Ty::Pair => format!("({}, {})", self.int_lit(), self.int_lit()),
            Ty::Shape => match self.rng.below(3) {
                0 => format!("Circle({})", self.int_lit()),
                1 => format!("Rect({}, {})", self.int_lit(), self.int_lit()),
                _ => "Empty".into(),
            },
            Ty::Fun => format!("fn(q: Int) -> Int {{ q + {} }}", self.int_lit()),
        }
    }

    /// An expression of type `ty`, of depth at most `d`.
    fn expr(&mut self, ty: Ty, d: usize) -> String {
        if d == 0 || self.rng.chance(25) {
            return self.leaf(ty);
        }
        let d = d - 1;
        if self.rng.chance(12)
            && let Some(c) = self.call(ty, d)
        {
            return c;
        }
        if self.rng.chance(8) {
            let c = self.expr(Ty::Bool, d);
            let a = self.expr(ty, d);
            let b = self.expr(ty, d);
            return format!("(if {c} {{ {a} }} else {{ {b} }})");
        }
        if self.rng.chance(5) {
            // A block with a variable of its own.
            let t = TYPES[self.rng.below(TYPES.len())];
            let v = self.name("b");
            let e = self.expr(t, d);
            self.define(&v, t, false, false);
            let body = self.expr(ty, d);
            self.vars.pop();
            self.frozen.pop();
            let w = self.name("w");
            return format!("({{\n let {v} = {e}\n let {w} = {body}\n {w}\n }})");
        }
        match ty {
            Ty::Int => match self.rng.below(16) {
                0..=3 => {
                    let op = ["+", "-", "*", "/", "%", "+", "-", "*"][self.rng.below(8)];
                    let a = self.expr(Ty::Int, d);
                    let b = self.expr(Ty::Int, d);
                    format!("({a} {op} {b})")
                }
                4 => format!("(-{})", self.expr(Ty::Int, d)),
                5 => format!("{}.len()", self.expr(Ty::List, d)),
                6 => {
                    let l = self.expr(Ty::List, d);
                    let i = if self.rng.chance(80) {
                        self.rng.below(3).to_string()
                    } else {
                        self.expr(Ty::Int, d)
                    };
                    format!("{l}[{i}]")
                }
                7 => {
                    let p = self.expr(Ty::Point, d);
                    let f = if self.rng.chance(50) { "x" } else { "y" };
                    format!("{p}.{f}")
                }
                8 => {
                    let o = self.expr(Ty::Opt, d);
                    let v = self.name("m");
                    self.define(&v, Ty::Int, false, false);
                    let a = self.expr(Ty::Int, d);
                    self.vars.pop();
                    self.frozen.pop();
                    let b = self.expr(Ty::Int, d);
                    format!("match {o} {{\n Some({v}) => {a},\n None => {b},\n }}")
                }
                9 => format!(
                    "{}.unwrap_or({})",
                    self.expr(Ty::Opt, d),
                    self.expr(Ty::Int, d)
                ),
                10 => {
                    let f = self.expr(Ty::Fun, d);
                    let a = self.expr(Ty::Int, d);
                    match self.var(Ty::Fun) {
                        Some(g) if self.rng.chance(50) => format!("{g}({a})"),
                        _ => format!("({f})({a})"),
                    }
                }
                11 => {
                    let s = self.expr(Ty::Shape, d);
                    let (r, w, h) = (self.name("r"), self.name("w"), self.name("h"));
                    self.define(&r, Ty::Int, false, false);
                    let a = self.expr(Ty::Int, d);
                    self.vars.pop();
                    self.frozen.pop();
                    self.define(&w, Ty::Int, false, false);
                    self.define(&h, Ty::Int, false, false);
                    let b = self.expr(Ty::Int, d);
                    self.vars.truncate(self.vars.len() - 2);
                    self.frozen.truncate(self.frozen.len() - 2);
                    let c = self.expr(Ty::Int, d);
                    format!(
                        "match {s} {{\n Circle({r}) => {a},\n Rect({w}, {h}) => {b},\n Empty => {c},\n }}"
                    )
                }
                12 => format!(
                    "{}.fold({}, fn(acc: Int, z: Int) -> Int {{ acc + z }})",
                    self.expr(Ty::List, d),
                    self.expr(Ty::Int, d)
                ),
                13 => {
                    let f = ["min", "max"][self.rng.below(2)];
                    format!("{f}({}, {})", self.expr(Ty::Int, d), self.expr(Ty::Int, d))
                }
                14 => format!("{}.len()", self.expr(Ty::Str, d)),
                _ => {
                    let p = self.expr(Ty::Pair, d);
                    format!("{p}.{}", self.rng.below(2))
                }
            },
            Ty::Bool => match self.rng.below(8) {
                0..=2 => {
                    let op = ["<", "<=", ">", ">=", "==", "!="][self.rng.below(6)];
                    let a = self.expr(Ty::Int, d);
                    let b = self.expr(Ty::Int, d);
                    format!("({a} {op} {b})")
                }
                3 => {
                    let op = ["and", "or"][self.rng.below(2)];
                    let a = self.expr(Ty::Bool, d);
                    let b = self.expr(Ty::Bool, d);
                    format!("({a} {op} {b})")
                }
                4 => format!("(not {})", self.expr(Ty::Bool, d)),
                5 => format!(
                    "{}.contains({})",
                    self.expr(Ty::List, d),
                    self.expr(Ty::Int, d)
                ),
                6 => {
                    let t = [Ty::Str, Ty::Point, Ty::List, Ty::Opt, Ty::Pair][self.rng.below(5)];
                    let a = self.expr(t, d);
                    let b = self.expr(t, d);
                    format!("({a} == {b})")
                }
                _ => format!("{}.is_some()", self.expr(Ty::Opt, d)),
            },
            Ty::Str => match self.rng.below(4) {
                0 | 3 if !self.no_str => {
                    let t = TYPES[self.rng.below(TYPES.len() - 1)];
                    self.no_str = true;
                    let x = self.expr(t, d);
                    self.no_str = false;
                    format!("\"<${{{x}}}>\"")
                }
                1 => format!("({} + {})", self.expr(Ty::Str, d), self.expr(Ty::Str, d)),
                _ => format!("{}.to_str()", self.expr(Ty::Int, d)),
            },
            Ty::List => match self.rng.below(8) {
                0 => {
                    let n = 1 + self.rng.below(3);
                    let items: Vec<String> = (0..n).map(|_| self.expr(Ty::Int, d)).collect();
                    format!("[{}]", items.join(", "))
                }
                1 => format!("({} + {})", self.expr(Ty::List, d), self.expr(Ty::List, d)),
                2 => {
                    let l = self.expr(Ty::List, d);
                    let body = self.lambda_body(Ty::Int, d);
                    format!("{l}.map(fn(z: Int) -> Int {{ {body} }})")
                }
                3 => {
                    let l = self.expr(Ty::List, d);
                    let body = self.lambda_body(Ty::Bool, d);
                    format!("{l}.filter(fn(z: Int) -> Bool {{ {body} }})")
                }
                4 => format!("range(0, {})", self.rng.below(7)),
                5 => format!("{}.reverse()", self.expr(Ty::List, d)),
                6 => format!("{}.sort()", self.expr(Ty::List, d)),
                _ => format!("{}.slice(0, {})", self.expr(Ty::List, d), self.rng.below(3)),
            },
            Ty::Point => {
                let (a, b) = (self.expr(Ty::Int, d), self.expr(Ty::Int, d));
                if self.rng.chance(50) {
                    format!("(Point {{ x: {a}, y: {b} }})")
                } else {
                    format!("(Point {{ y: {a}, x: {b} }})")
                }
            }
            Ty::Opt => match self.rng.below(4) {
                0 => format!("Some({})", self.expr(Ty::Int, d)),
                1 => format!("{}.get({})", self.expr(Ty::List, d), self.expr(Ty::Int, d)),
                2 => format!("{}.first()", self.expr(Ty::List, d)),
                _ => {
                    let l = self.expr(Ty::List, d);
                    let body = self.lambda_body(Ty::Bool, d);
                    format!("{l}.find(fn(z: Int) -> Bool {{ {body} }})")
                }
            },
            Ty::Res => {
                if self.rng.chance(50) {
                    format!("Ok({})", self.expr(Ty::Int, d))
                } else {
                    format!("Err({})", self.expr(Ty::Str, d))
                }
            }
            Ty::Pair => format!("({}, {})", self.expr(Ty::Int, d), self.expr(Ty::Int, d)),
            Ty::Shape => match self.rng.below(3) {
                0 => format!("Circle({})", self.expr(Ty::Int, d)),
                1 => format!("Rect({}, {})", self.expr(Ty::Int, d), self.expr(Ty::Int, d)),
                _ => "Empty".into(),
            },
            Ty::Fun => {
                let body = self.lambda_body(Ty::Int, d);
                format!("fn(z: Int) -> Int {{ {body} }}")
            }
        }
    }

    /// The body of a function literal with an Int parameter `z`: it captures what it uses,
    /// and cannot change it.
    fn lambda_body(&mut self, ty: Ty, d: usize) -> String {
        let saved: Vec<bool> = self.frozen.clone();
        self.frozen.iter_mut().for_each(|f| *f = true);
        self.define("z", Ty::Int, false, true);
        let e = self.expr(ty, d);
        self.vars.pop();
        self.frozen = saved;
        e
    }

    fn block(&mut self, n: usize, d: usize, ind: usize) -> String {
        let mark = self.vars.len();
        let mut out = String::new();
        for _ in 0..n {
            out.push_str(&self.stmt(d, ind));
        }
        self.vars.truncate(mark);
        self.frozen.truncate(mark);
        out
    }

    fn stmt(&mut self, d: usize, ind: usize) -> String {
        let pad = "    ".repeat(ind);
        let e = d.min(3);
        match self.rng.below(22) {
            0..=4 => {
                let t = TYPES[self.rng.below(TYPES.len())];
                let v = self.name("v");
                let value = self.expr(t, e);
                let mutable = self.rng.chance(50);
                let annotate = matches!(t, Ty::List | Ty::Opt | Ty::Res) || self.rng.chance(30);
                self.define(&v, t, mutable, false);
                let m = if mutable { "mut " } else { "" };
                if annotate {
                    format!("{pad}let {m}{v}: {} = {value}\n", t.name())
                } else {
                    format!("{pad}let {m}{v} = {value}\n")
                }
            }
            5 | 6 => {
                let t = TYPES[self.rng.below(TYPES.len())];
                let ms = self.mutables_of(t);
                if ms.is_empty() {
                    return String::new();
                }
                let v = self.vars[ms[self.rng.below(ms.len())]].name.clone();
                if t == Ty::Int && self.rng.chance(60) {
                    let op = ["+=", "-=", "*=", "/="][self.rng.below(4)];
                    format!("{pad}{v} {op} {}\n", self.expr(Ty::Int, e))
                } else {
                    format!("{pad}{v} = {}\n", self.expr(t, e))
                }
            }
            7 => {
                let ms = self.mutables_of(Ty::List);
                if ms.is_empty() {
                    return String::new();
                }
                let v = self.vars[ms[self.rng.below(ms.len())]].name.clone();
                match self.rng.below(4) {
                    0 => format!(
                        "{pad}{v}[{}] = {}\n",
                        self.rng.below(3),
                        self.expr(Ty::Int, e)
                    ),
                    1 => format!(
                        "{pad}{v}[{}] += {}\n",
                        self.expr(Ty::Int, 1),
                        self.expr(Ty::Int, e)
                    ),
                    2 => {
                        let p = self.name("p");
                        self.define(&p, Ty::Opt, false, false);
                        format!("{pad}let {p}: Option<Int> = {v}.pop()\n")
                    }
                    _ => format!("{pad}{v}.push({})\n", self.expr(Ty::Int, e)),
                }
            }
            8 => {
                let ms = self.mutables_of(Ty::Point);
                if ms.is_empty() {
                    return String::new();
                }
                let v = self.vars[ms[self.rng.below(ms.len())]].name.clone();
                let f = if self.rng.chance(50) { "x" } else { "y" };
                let op = ["=", "+=", "*="][self.rng.below(3)];
                format!("{pad}{v}.{f} {op} {}\n", self.expr(Ty::Int, e))
            }
            9 | 10 if d > 0 => {
                let c = self.expr(Ty::Bool, e);
                let a = {
                    let k = 1 + self.rng.below(3);
                    self.block(k, d - 1, ind + 1)
                };
                if self.rng.chance(50) {
                    let b = {
                        let k = 1 + self.rng.below(2);
                        self.block(k, d - 1, ind + 1)
                    };
                    format!("{pad}if {c} {{\n{a}{pad}}} else {{\n{b}{pad}}}\n")
                } else {
                    format!("{pad}if {c} {{\n{a}{pad}}}\n")
                }
            }
            11 if d > 0 => {
                // The counter goes up first, so that `continue` cannot skip it.
                let c = self.name("c");
                let k = self.rng.below(6);
                self.define(&c, Ty::Int, true, true);
                self.loops += 1;
                let body = {
                    let k = 1 + self.rng.below(3);
                    self.block(k, d - 1, ind + 1)
                };
                self.loops -= 1;
                format!(
                    "{pad}let mut {c} = 0\n{pad}while {c} < {k} {{\n{pad}    {c} += 1\n{body}{pad}}}\n"
                )
            }
            12 if d > 0 => {
                let i = self.name("i");
                let iter = if self.rng.chance(60) {
                    format!("range({}, {})", self.rng.below(3), self.rng.below(7))
                } else {
                    self.expr(Ty::List, e)
                };
                let mark = self.vars.len();
                self.define(&i, Ty::Int, false, true);
                self.loops += 1;
                let body = {
                    let k = 1 + self.rng.below(3);
                    self.block(k, d - 1, ind + 1)
                };
                self.loops -= 1;
                self.vars.truncate(mark);
                self.frozen.truncate(mark);
                format!("{pad}for {i} in {iter} {{\n{body}{pad}}}\n")
            }
            13 if self.loops > 0 => {
                let c = self.expr(Ty::Bool, e);
                let k = if self.rng.chance(50) {
                    "break"
                } else {
                    "continue"
                };
                format!("{pad}if {c} {{\n{pad}    {k}\n{pad}}}\n")
            }
            14 if self.ret.is_some() => {
                let t = self.ret.unwrap_or(Ty::Int);
                let c = self.expr(Ty::Bool, e);
                let v = self.expr(t, e);
                format!("{pad}if {c} {{\n{pad}    return {v}\n{pad}}}\n")
            }
            15 if self.io => {
                let t = TYPES[self.rng.below(TYPES.len() - 1)];
                format!("{pad}print({})\n", self.expr(t, e))
            }
            16 => {
                let (a, b) = (self.name("a"), self.name("b"));
                let p = self.expr(Ty::Pair, e);
                self.define(&a, Ty::Int, false, false);
                self.define(&b, Ty::Int, false, false);
                format!("{pad}let ({a}, {b}) = {p}\n")
            }
            17 if d > 0 => {
                let o = self.expr(Ty::Opt, e);
                let v = self.name("s");
                let mark = self.vars.len();
                self.define(&v, Ty::Int, false, false);
                let a = {
                    let k = 1 + self.rng.below(2);
                    self.block(k, d - 1, ind + 1)
                };
                self.vars.truncate(mark);
                self.frozen.truncate(mark);
                let b = self.block(1, d - 1, ind + 1);
                format!("{pad}if let Some({v}) = {o} {{\n{a}{pad}}} else {{\n{b}{pad}}}\n")
            }
            18 if self.ret == Some(Ty::Res) => {
                // `?` on a function returning Result.
                let v = self.name("t");
                let r = self.expr(Ty::Res, e);
                self.define(&v, Ty::Int, false, false);
                format!("{pad}let {v} = {r}?\n")
            }
            19 if d > 0 => {
                let s = self.expr(Ty::Shape, e);
                let (r, w, h) = (self.name("r"), self.name("w"), self.name("h"));
                let mark = self.vars.len();
                self.define(&r, Ty::Int, false, false);
                let a = self.block(1, d - 1, ind + 1);
                self.vars.truncate(mark);
                self.frozen.truncate(mark);
                self.define(&w, Ty::Int, false, false);
                self.define(&h, Ty::Int, false, false);
                let b = self.block(1, d - 1, ind + 1);
                self.vars.truncate(mark);
                self.frozen.truncate(mark);
                let c = self.block(1, d - 1, ind + 1);
                format!(
                    "{pad}match {s} {{\n{pad}    Circle({r}) => {{\n{a}{pad}    }},\n{pad}    Rect({w}, {h}) => {{\n{b}{pad}    }},\n{pad}    Empty => {{\n{c}{pad}    }},\n{pad}}}\n"
                )
            }
            20 | 21 if d > 0 && self.rng.chance(60) => {
                // Rebind, change, reassign (DOGFOOD.md, F2): the VM moves a variable on
                // its last use, so a change through one name must never show through the
                // other while both are still read.
                let t =
                    [Ty::List, Ty::List, Ty::Str, Ty::Point, Ty::Shape, Ty::Opt][self.rng.below(6)];
                let ms = self.mutables_of(t);
                if ms.is_empty() {
                    return String::new();
                }
                let v = self.vars[ms[self.rng.below(ms.len())]].name.clone();
                let w = self.name("w");
                let (x, y) = (self.name("x"), self.name("y"));
                let change = match t {
                    Ty::List => format!("{w}.push({})", self.expr(Ty::Int, e)),
                    // Only while short: `w += (v + v)`, then `v = w`, in a loop triples
                    // the string each round, and 25 rounds of that (seed 1000074103) want
                    // terabytes on either engine. The guard keeps the random draws, so every
                    // other seed makes the same program as before.
                    Ty::Str => format!(
                        "if {w}.len() < 1000 {{\n{pad}    {w} += {}\n{pad}}}",
                        self.expr(Ty::Str, e)
                    ),
                    Ty::Point => format!("{w}.x += {}", self.expr(Ty::Int, e)),
                    Ty::Shape => format!(
                        "{w} = match {w} {{\n{pad}    Circle({x}) => Circle({x} % 1000 + 1),\n{pad}    Rect({x}, {y}) => Rect({y}, {x}),\n{pad}    Empty => Empty,\n{pad}}}"
                    ),
                    _ => format!(
                        "{w} = match {w} {{\n{pad}    Some({x}) => Some({x} % 1000 + 1),\n{pad}    None => None,\n{pad}}}"
                    ),
                };
                let back = match self.rng.below(3) {
                    0 => format!("{pad}{v} = {w}\n"),
                    1 if self.io => format!("{pad}print({v})\n{pad}print({w})\n"),
                    _ => String::new(),
                };
                let out = format!("{pad}let mut {w} = {v}\n{pad}{change}\n{back}");
                self.define(&w, t, true, false);
                out
            }
            _ => {
                if self.io {
                    format!("{pad}print({})\n", self.expr(Ty::Int, e))
                } else {
                    String::new()
                }
            }
        }
    }

    fn function(&mut self, idx: usize) -> String {
        let name = format!("f{idx}");
        let np = self.rng.below(3);
        let params: Vec<Ty> = (0..np)
            .map(|_| TYPES[self.rng.below(TYPES.len())])
            .collect();
        let ret = [
            Ty::Int,
            Ty::Int,
            Ty::List,
            Ty::Str,
            Ty::Point,
            Ty::Res,
            Ty::Bool,
        ][self.rng.below(7)];
        self.vars.clear();
        self.frozen.clear();
        let mut ps = vec![];
        for t in &params {
            let p = self.name("a");
            self.define(&p, *t, false, false);
            ps.push(format!("{p}: {}", t.name()));
        }
        let mut contracts = String::new();
        if let Some(i) = params.iter().position(|t| *t == Ty::Int)
            && self.rng.chance(25)
        {
            let p = self.vars[i].name.clone();
            let k = self.rng.below(5);
            let _ = writeln!(contracts, "    requires {p} != {k}");
        }
        if ret == Ty::Int && self.rng.chance(25) {
            let _ = writeln!(contracts, "    ensures result >= (-100)");
        }
        self.ret = Some(ret);
        self.io = false;
        let n = 1 + self.rng.below(4);
        let body = self.block_keep(n, 2);
        let last = self.expr(ret, 3);
        self.ret = None;
        self.fns.push(Sig {
            name: name.clone(),
            params,
            ret,
        });
        format!(
            "fn {name}({}) -> {}\n{contracts}{{\n{body}    let out = {last}\n    out\n}}\n\n",
            ps.join(", "),
            ret.name()
        )
    }

    /// A function's statements, whose variables stay in scope for its last expression.
    fn block_keep(&mut self, n: usize, d: usize) -> String {
        let mut out = String::new();
        for _ in 0..n {
            out.push_str(&self.stmt(d, 1));
        }
        out
    }

    fn program(&mut self) -> String {
        let mut src = String::from(
            "type Point {\n    x: Int\n    y: Int\n}\n\nenum Shape {\n    Circle(Int),\n    Rect(Int, Int),\n    Empty,\n}\n\n",
        );
        // A recursive function whose argument shrinks.
        src.push_str(
            "fn rec(n: Int) -> Int {\n    if n <= 0 {\n        return 1\n    }\n    n % 10 + rec(n - 1)\n}\n\n",
        );
        self.fns.push(Sig {
            name: "rec".into(),
            params: vec![Ty::Int],
            ret: Ty::Int,
        });
        let nf = 1 + self.rng.below(4);
        for i in 0..nf {
            src.push_str(&self.function(i));
        }
        self.vars.clear();
        self.frozen.clear();
        self.io = true;
        let n = 3 + self.rng.below(6);
        let body = self.block_keep(n, 3);
        let _ = write!(src, "fn main() uses Io {{\n{body}}}\n\n");
        for t in 0..1 + self.rng.below(2) {
            self.vars.clear();
            self.frozen.clear();
            self.io = false;
            let body = {
                let k = 1 + self.rng.below(3);
                self.block_keep(k, 2)
            };
            let a = self.expr(Ty::Int, 2);
            let b = self.expr(Ty::Int, 2);
            let _ = write!(
                src,
                "test \"t{t}\" {{\n{body}    expect {a} == {b}\n    expect {} \n}}\n\n",
                self.expr(Ty::Bool, 2)
            );
        }
        src
    }
}

/// Everything a run shows: `main`'s outcome and output, then each test's result.
fn outcome(prog: &drics::ast::Program, engine: Engine) -> String {
    let mut out = String::new();
    let mut it = Interp::new(prog, false);
    it.engine = engine.interp();
    let r = it.run_main();
    let _ = writeln!(out, "main: {:?}", r.map(|v| v.repr()));
    let _ = writeln!(out, "output: {:?}", it.output);
    let mut it = Interp::new(prog, false);
    it.engine = engine.interp();
    for t in &prog.tests {
        match it.run_test(t) {
            TestResult::Pass => {
                let _ = writeln!(out, "test {}: pass", t.name);
            }
            TestResult::Fail(d) => {
                let _ = writeln!(out, "test {}: {d:?}", t.name);
            }
        }
    }
    out
}

struct Tally {
    checked: usize,
    rejected: usize,
    failed_main: usize,
    mismatches: Vec<u64>,
    codes: std::collections::BTreeMap<String, usize>,
}

fn fuzz(seeds: std::ops::Range<u64>) -> Tally {
    let mut t = Tally {
        checked: 0,
        rejected: 0,
        failed_main: 0,
        mismatches: vec![],
        codes: Default::default(),
    };
    for seed in seeds {
        let src = Gen::new(seed).program();
        let (prog, diags) = drics::frontend(&src);
        let Some(prog) = prog.filter(|_| diags.iter().all(|d| !d.is_error())) else {
            t.rejected += 1;
            if std::env::var_os("DRICS_FUZZ_SHOW_REJECTED").is_some() {
                let errs: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
                eprintln!("seed {seed} rejected: {errs:?}\n{src}");
            }
            continue;
        };
        t.checked += 1;
        if std::env::var_os("DRICS_FUZZ_PRINT").is_some() {
            eprintln!("--- seed {seed}\n{src}");
        }
        let tree = outcome(&prog, Engine::Tree);
        let vm = outcome(&prog, Engine::Vm);
        if let Some(code) = tree.lines().next().and_then(|l| l.split("code: \"").nth(1)) {
            t.failed_main += 1;
            *t.codes.entry(code[..4].to_string()).or_default() += 1;
        }
        if tree != vm {
            eprintln!(
                "MISMATCH for seed {seed}\n--- program\n{src}\n--- tree\n{tree}\n--- vm\n{vm}"
            );
            t.mismatches.push(seed);
        }
    }
    t
}

/// Seed 1000074103 (0.9.14's tree = VM clock) made a program whose string tripled 25 times,
/// over 700 MiB within seconds on both engines: the generator broke its own promise that
/// every program ends. Now its strings grow only while short, so the seed runs at once.
#[test]
fn the_generator_keeps_strings_short_at_seed_1000074103() {
    let src = Gen::new(1_000_074_103).program();
    assert!(src.contains(".len() < 1000 {"), "{src}");
    let t = std::time::Instant::now();
    let tally = fuzz(1_000_074_103..1_000_074_104);
    assert_eq!((tally.checked, tally.mismatches.len()), (1, 0));
    let secs = t.elapsed().as_secs_f64();
    assert!(secs < 20.0, "{secs:.1} s");
}

/// Seed 1000012858 (0.9.14's tree = VM clock): the tree-walker moved a tuple out of a
/// variable that a later statement still read, because a `break` in a loop between them
/// ended its scan for reads (`dead_after`); it then stopped with R006 where the VM printed
/// the tuple.
#[test]
fn the_engines_agree_at_seed_1000012858() {
    let tally = fuzz(1_000_012_858..1_000_012_859);
    assert_eq!((tally.checked, tally.mismatches), (1, vec![]));
}

#[test]
fn the_vm_and_the_tree_walker_agree_on_random_programs() {
    let n: u64 = std::env::var("DRICS_FUZZ_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    let start: u64 = std::env::var("DRICS_FUZZ_START")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let t = fuzz(start..start + n);
    eprintln!(
        "fuzz: seeds {start}..{}: {} programs checked and run on both engines, {} rejected by the checker, {} stopped with a run-time error {:?}, {} mismatches",
        start + n,
        t.checked,
        t.rejected,
        t.failed_main,
        t.codes,
        t.mismatches.len()
    );
    assert!(t.mismatches.is_empty(), "mismatches: {:?}", t.mismatches);
    // The generator must make mostly valid programs, or this tests little.
    assert!(
        t.checked * 10 >= n as usize * 9,
        "only {} of {n} programs checked",
        t.checked
    );
}

// ---------- `Engine::Native`: `drics build` against the VM ----------

/// The types of `drics build`'s subset: its first stage's scalars (0.9.5), and the memory
/// model's (0.9.6): strings, lists, a flat record, a boxed one, an enum, a tuple, `Option`
/// and `Result`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum STy {
    Int,
    Float,
    Bool,
    Unit,
    Str,
    LInt,
    LStr,
    Opt,
    Res,
    /// `P`, a record of two fields: flat.
    Pt,
    /// `Big`, a record of six fields: boxed, so changed in place by copy-on-write.
    Big,
    /// `Sh`, an enum with a payload that holds a string and a list.
    Sh,
    Tup,
    /// 0.9.7: `Fn(Int) -> Int`, a function value: a literal that captures, or a named one.
    FInt,
    /// 0.9.7: `Map<Str, Int>`.
    MStr,
    /// 0.9.7: `BigInt`.
    BInt,
    /// 0.9.7: `Heap<Int>`.
    HInt,
    /// 0.9.27: `hashmap.HashMap<Str, Int>` (RFC 0013 stage 2), in insertion order.
    HMap,
}

const STYPES: &[STy] = &[
    STy::Int,
    STy::Int,
    STy::Int,
    STy::Float,
    STy::Float,
    STy::Bool,
    STy::Unit,
    STy::Str,
    STy::Str,
    STy::Str,
    STy::LInt,
    STy::LInt,
    STy::LStr,
    STy::Opt,
    STy::Res,
    STy::Pt,
    STy::Big,
    STy::Sh,
    STy::Tup,
    STy::FInt,
    STy::MStr,
    STy::BInt,
    STy::HInt,
    STy::HMap,
];

/// The declarations every generated program starts with, and (0.9.7) the functions that use
/// what stage 3 added: generic functions (`pick`, `firsts`, `swap`), contracts (`half`, `third`),
/// function values (`twice`, `inc`, `mix`, `apply2`), an effect variable (`total_by`), maps and heaps,
/// and (0.9.27) hash maps, whose `mk_hmap` inserts `k` before or after `"z"` so both orders occur.
const SUBSET_TYPES: &str = "import std.hashmap\n\ntype P { x: Int, s: Str }\n\ntype Big { a: Int, b: Int, c: Int, d: Int, e: Float, name: Str }\n\nenum Sh { A(Int), B(Str, List<Int>), C }\n\n\
fn pick<T>(c: Bool, a: T, b: T) -> T {\n    if c {\n        a\n    } else {\n        b\n    }\n}\n\n\
fn firsts<T>(xs: List<T>, d: T) -> T {\n    match xs.first() {\n        Some(v) => v,\n        None => d,\n    }\n}\n\n\
fn swap<A, B>(t: (A, B)) -> (B, A) {\n    (t.1, t.0)\n}\n\n\
fn half(n: Int) -> Int\n    requires n % 2 == 0\n    ensures result * 2 == n\n{\n    n / 2\n}\n\n\
fn third(n: Int) -> Int\n    ensures result * 3 == n\n{\n    n / 3\n}\n\n\
fn twice(f: Fn(Int) -> Int, x: Int) -> Int {\n    f(f(x))\n}\n\n\
fn inc(n: Int) -> Int {\n    n % 1000 + 1\n}\n\n\
fn mix(a: Int, b: Int) -> Int {\n    (a % 1000) * 3 + b % 1000\n}\n\n\
fn apply2(f: Fn(Int, Int) -> Int, a: Int, b: Int) -> Int {\n    f(a, b)\n}\n\n\
fn total_by(xs: List<Int>, f: Fn(Int) -> Int uses e) -> Int uses e {\n    let mut t = 0\n    for x in xs {\n        t = (t + f(x)) % 1000003\n    }\n    t\n}\n\n\
fn mk_map(k: Str, v: Int) -> Map<Str, Int> {\n    let mut m: Map<Str, Int> = Map()\n    m[k] = v\n    m[\"z\"] = v % 1000\n    m\n}\n\n\
fn mk_heap(x: Int) -> Heap<Int> {\n    let mut h: Heap<Int> = Heap()\n    h.push(x)\n    h.push(3)\n    h\n}\n\n\
fn mk_hmap(k: Str, v: Int) -> hashmap.HashMap<Str, Int> {\n    let mut m: hashmap.HashMap<Str, Int> = hashmap.HashMap()\n    if v % 2 == 0 {\n        m[k] = v\n        m[\"z\"] = v % 1000\n    } else {\n        m[\"z\"] = v % 1000\n        m[k] = v\n    }\n    m\n}\n\n";

/// String literals with ASCII and non-ASCII text, separators and digits.
const STR_LITS: &[&str] = &[
    "\"\"",
    "\"a\"",
    "\"héllo\"",
    "\"x,y\"",
    "\"12\"",
    "\"b a\"",
    "\"Z\"",
    "\"ab,\"",
];

impl STy {
    fn name(self) -> &'static str {
        match self {
            STy::Int => "Int",
            STy::Float => "Float",
            STy::Bool => "Bool",
            STy::Unit => "Unit",
            STy::Str => "Str",
            STy::LInt => "List<Int>",
            STy::LStr => "List<Str>",
            STy::Opt => "Option<Int>",
            STy::Res => "Result<Int, Str>",
            STy::Pt => "P",
            STy::Big => "Big",
            STy::Sh => "Sh",
            STy::Tup => "(Int, Str)",
            STy::FInt => "Fn(Int) -> Int",
            STy::MStr => "Map<Str, Int>",
            STy::BInt => "BigInt",
            STy::HInt => "Heap<Int>",
            STy::HMap => "hashmap.HashMap<Str, Int>",
        }
    }
}

struct SSig {
    name: String,
    params: Vec<STy>,
    ret: STy,
    io: bool,
}

/// A generator of programs in the native subset: the same shape as `Gen`'s (functions that
/// only call earlier ones, a recursive `rec`, bounded loops), over Int, Float, Bool and Unit,
/// and (0.9.6) the memory model's types and operations (`STy`, `memory_expr`, `memory_stmt`).
struct SubsetGen {
    rng: Rng,
    vars: Vec<(String, STy, bool)>,
    fns: Vec<SSig>,
    fresh: usize,
    loops: usize,
    ret: Option<STy>,
    /// A Unit function without `-> Unit`, where `return` takes no value (E021).
    bare: bool,
    io: bool,
}

impl SubsetGen {
    fn new(seed: u64) -> Self {
        SubsetGen {
            rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xC0DE_D00D),
            vars: vec![],
            fns: vec![],
            fresh: 0,
            loops: 0,
            ret: None,
            bare: false,
            io: false,
        }
    }

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    fn ty(&mut self) -> STy {
        STYPES[self.rng.below(STYPES.len())]
    }

    fn var(&mut self, ty: STy) -> Option<String> {
        let vs: Vec<usize> = (0..self.vars.len())
            .filter(|&i| self.vars[i].1 == ty)
            .collect();
        if vs.is_empty() {
            return None;
        }
        Some(self.vars[vs[self.rng.below(vs.len())]].0.clone())
    }

    fn int_lit(&mut self) -> String {
        match self.rng.below(24) {
            0 => "4611686018427387904".into(),
            1 => "9223372036854775807".into(),
            2 | 3 => "(-3)".into(),
            4 => "1000000007".into(),
            5 => "(-9223372036854775807 - 1)".into(),
            _ => self.rng.below(12).to_string(),
        }
    }

    fn float_lit(&mut self) -> String {
        const LITS: &[&str] = &[
            "0.0",
            "1.0",
            "1.5",
            "(-2.25)",
            "0.1",
            "0.2",
            "3.0",
            "7.0",
            "1000000.0",
            "0.333",
            "(-0.0)",
            "123456.789",
            "100000000000000000000.0",
            "0.000001",
            "2.5",
            "10.0",
        ];
        LITS[self.rng.below(LITS.len())].into()
    }

    fn leaf(&mut self, ty: STy) -> String {
        if self.rng.chance(55)
            && let Some(v) = self.var(ty)
        {
            return v;
        }
        match ty {
            STy::Int => self.int_lit(),
            STy::Float => self.float_lit(),
            STy::Bool => if self.rng.chance(50) { "true" } else { "false" }.into(),
            STy::Unit => "()".into(),
            STy::Str => self.str_lit(),
            STy::LInt => match self.rng.below(3) {
                0 => format!("range(0, {})", self.rng.below(5)),
                _ => {
                    let n = 1 + self.rng.below(3);
                    let xs: Vec<String> = (0..n).map(|_| self.leaf(STy::Int)).collect();
                    format!("[{}]", xs.join(", "))
                }
            },
            STy::LStr => match self.rng.below(2) {
                0 => format!("{}.split(\",\")", self.str_lit()),
                _ => format!("[{}, {}]", self.leaf(STy::Str), self.leaf(STy::Str)),
            },
            STy::Opt => format!("Some({})", self.leaf(STy::Int)),
            STy::Res => format!("{}.parse_int()", self.str_lit()),
            STy::Pt => format!(
                "P {{ x: {}, s: {} }}",
                self.leaf(STy::Int),
                self.leaf(STy::Str)
            ),
            STy::Big => format!(
                "Big {{ a: {}, b: {}, c: 3, d: 4, e: {}, name: {} }}",
                self.leaf(STy::Int),
                self.leaf(STy::Int),
                self.leaf(STy::Float),
                self.leaf(STy::Str)
            ),
            STy::Sh => match self.rng.below(3) {
                0 => "C".into(),
                1 => format!("A({})", self.leaf(STy::Int)),
                _ => format!("B({}, {})", self.leaf(STy::Str), self.leaf(STy::LInt)),
            },
            STy::Tup => format!("({}, {})", self.leaf(STy::Int), self.leaf(STy::Str)),
            STy::FInt => match self.rng.below(3) {
                0 => "inc".into(),
                _ => {
                    let x = self.name("x");
                    let k = self.leaf(STy::Int);
                    format!("fn({x}: Int) -> Int {{ {x} % 100 + {k} % 100 }}")
                }
            },
            STy::MStr => format!("mk_map({}, {})", self.str_lit(), self.leaf(STy::Int)),
            STy::BInt => format!("big({})", self.leaf(STy::Int)),
            STy::HInt => format!("mk_heap({})", self.leaf(STy::Int)),
            STy::HMap => format!("mk_hmap({}, {})", self.str_lit(), self.leaf(STy::Int)),
        }
    }

    /// A function literal `fn(x) { .. }` whose body has type `body` and may use `x` (an Int)
    /// and the variables around it, which it captures.
    fn lambda(&mut self, body: STy, d: usize, annotate: bool) -> String {
        let x = self.name("x");
        let mark = self.vars.len();
        self.vars.push((x.clone(), STy::Int, false));
        let mut e = self.expr(body, d.min(2));
        self.vars.truncate(mark);
        if body == STy::Int && self.rng.chance(50) {
            // Captures of more than one variable.
            let a = self.var(STy::Int).unwrap_or_else(|| self.int_lit());
            let b = self.var(STy::Int).unwrap_or_else(|| self.int_lit());
            e = format!("({e}) % 1000 + ({a}) % 7 - ({b}) % 5");
        }
        if annotate {
            format!("fn({x}: Int) -> {} {{ {e} }}", body.name())
        } else {
            format!("fn({x}) {{ {e} }}")
        }
    }

    /// 0.9.7: an expression of `ty` from stage 3's constructs: generic functions, contracts,
    /// function values and the list methods that take one, `sort`, maps, heaps and BigInt.
    fn stage3_expr(&mut self, ty: STy, d: usize) -> Option<String> {
        if self.rng.chance(12) {
            let c = self.expr(STy::Bool, d);
            let a = self.expr(ty, d);
            let b = self.expr(ty, d);
            return Some(format!("pick({c}, {a}, {b})"));
        }
        if self.rng.chance(6) {
            let a = self.expr(ty, d);
            let b = self.expr(ty, d);
            return Some(format!("firsts([{a}], {b})"));
        }
        Some(match ty {
            STy::Int => match self.rng.below(17) {
                0 => format!("half({} * 2)", self.expr(STy::Int, d)),
                1 => format!("half({})", self.expr(STy::Int, d)),
                2 => format!(
                    "twice({}, {})",
                    self.expr(STy::FInt, d),
                    self.expr(STy::Int, d)
                ),
                3 => format!("({})({})", self.expr(STy::FInt, d), self.expr(STy::Int, d)),
                4 => {
                    let (a, x) = (self.name("acc"), self.name("x"));
                    let mark = self.vars.len();
                    self.vars.push((a.clone(), STy::Int, false));
                    self.vars.push((x.clone(), STy::Int, false));
                    let body = self.expr(STy::Int, d.min(1));
                    self.vars.truncate(mark);
                    format!(
                        "{}.fold(0, fn({a}, {x}) {{ ({body}) % 1000 }})",
                        self.expr(STy::LInt, d)
                    )
                }
                5 => format!(
                    "{}.count({})",
                    self.expr(STy::LInt, d),
                    self.lambda(STy::Bool, d, false)
                ),
                6 => format!(
                    "{}.get_or({}, {})",
                    self.any_map(d),
                    self.str_lit(),
                    self.expr(STy::Int, d)
                ),
                7 => format!("{}.len()", self.any_map(d)),
                8 => format!("{}[{}]", self.any_map(d), self.str_lit()),
                9 => format!("{}.to_int().unwrap_or(-1)", self.expr(STy::BInt, d)),
                10 => format!("{}.len()", self.expr(STy::HInt, d)),
                11 if self.io => format!(
                    "total_by({}, fn(x) {{ print(x)\n x }})",
                    self.expr(STy::LInt, d)
                ),
                11 => format!(
                    "total_by({}, {})",
                    self.expr(STy::LInt, d),
                    self.expr(STy::FInt, d)
                ),
                12 => format!("swap(({}, {})).0", self.str_lit(), self.expr(STy::Int, d)),
                13 => format!("third({})", self.expr(STy::Int, d)),
                15 => {
                    // A literal that captures two variables, of the same type, set just before.
                    let (ca, cb, x) = (self.name("ca"), self.name("cb"), self.name("x"));
                    let (e1, e2) = (self.expr(STy::Int, d), self.expr(STy::Int, d));
                    let e3 = self.expr(STy::Int, d);
                    format!(
                        "({{\n let {ca} = {e1}\n let {cb} = {e2}\n twice(fn({x}: Int) -> Int {{ ({x} % 1000) * 3 + {ca} % 100 - {cb} % 50 }}, {e3})\n }})"
                    )
                }
                14 => format!(
                    "apply2(mix, {}, {})",
                    self.expr(STy::Int, d),
                    self.expr(STy::Int, d)
                ),
                _ => format!("{}.peek().unwrap_or(0)", self.expr(STy::HInt, d)),
            },
            STy::Bool => match self.rng.below(6) {
                0 => format!(
                    "{}.any({})",
                    self.expr(STy::LInt, d),
                    self.lambda(STy::Bool, d, false)
                ),
                1 => format!(
                    "{}.all({})",
                    self.expr(STy::LInt, d),
                    self.lambda(STy::Bool, d, false)
                ),
                2 => format!("{}.contains({})", self.any_map(d), self.str_lit()),
                3 => format!(
                    "({} < {})",
                    self.expr(STy::BInt, d),
                    self.expr(STy::BInt, d)
                ),
                4 if self.rng.chance(50) => format!(
                    "({} == {})",
                    self.expr(STy::HMap, d),
                    self.expr(STy::HMap, d)
                ),
                4 => format!("{}.is_empty()", self.any_map(d)),
                _ => format!("{}.is_empty()", self.expr(STy::HInt, d)),
            },
            STy::Str => match self.rng.below(3) {
                0 => format!("{}.to_str()", self.expr(STy::BInt, d)),
                1 => format!("{}.keys().join(\"+\")", self.any_map(d)),
                _ => format!(
                    "swap(({}, {})).0",
                    self.expr(STy::Int, d),
                    self.expr(STy::Str, d)
                ),
            },
            STy::LInt => match self.rng.below(7) {
                0 => format!(
                    "{}.map({})",
                    self.expr(STy::LInt, d),
                    self.lambda(STy::Int, d, false)
                ),
                1 => format!(
                    "{}.filter({})",
                    self.expr(STy::LInt, d),
                    self.lambda(STy::Bool, d, false)
                ),
                2 => format!("{}.sort()", self.expr(STy::LInt, d)),
                3 => format!(
                    "{}.sort_by({})",
                    self.expr(STy::LInt, d),
                    self.lambda(STy::Int, d, false)
                ),
                6 => self.ties_sort(),
                4 => format!("{}.values()", self.any_map(d)),
                _ => format!(
                    "{}.map({})",
                    self.expr(STy::LInt, d),
                    self.expr(STy::FInt, d)
                ),
            },
            STy::LStr => match self.rng.below(2) {
                0 => format!("{}.keys()", self.any_map(d)),
                _ => format!("{}.sort()", self.expr(STy::LStr, d)),
            },
            STy::Opt => match self.rng.below(4) {
                0 => format!(
                    "{}.find({})",
                    self.expr(STy::LInt, d),
                    self.lambda(STy::Bool, d, false)
                ),
                1 => format!(
                    "{}.map({})",
                    self.expr(STy::Opt, d),
                    self.lambda(STy::Int, d, false)
                ),
                2 => format!("{}.get({})", self.any_map(d), self.str_lit()),
                _ => format!("{}.peek()", self.expr(STy::HInt, d)),
            },
            STy::Res => format!(
                "{}.map({})",
                self.expr(STy::Res, d),
                self.lambda(STy::Int, d, false)
            ),
            STy::FInt => match self.rng.below(2) {
                0 => self.lambda(STy::Int, d, true),
                _ => "inc".into(),
            },
            STy::MStr if self.rng.chance(25) => format!("{}.to_map()", self.expr(STy::HMap, d)),
            STy::MStr => format!(
                "mk_map({}, {})",
                self.expr(STy::Str, d),
                self.expr(STy::Int, d)
            ),
            STy::HMap if self.rng.chance(25) => {
                format!("hashmap.from_map({})", self.expr(STy::MStr, d))
            }
            STy::HMap => format!(
                "mk_hmap({}, {})",
                self.expr(STy::Str, d),
                self.expr(STy::Int, d)
            ),
            STy::BInt => {
                let op = ["+", "-", "*", "/", "%", "*"][self.rng.below(6)];
                match self.rng.below(4) {
                    0 => format!("(-{})", self.expr(STy::BInt, d)),
                    1 => format!("big({})", self.expr(STy::Int, d)),
                    _ => format!(
                        "({} {op} {})",
                        self.expr(STy::BInt, d),
                        self.expr(STy::BInt, d)
                    ),
                }
            }
            STy::HInt => format!("mk_heap({})", self.expr(STy::Int, d)),
            _ => return None,
        })
    }

    /// A `Map<Str, Int>` or a `hashmap.HashMap<Str, Int>`: the reads they share.
    fn any_map(&mut self, d: usize) -> String {
        let t = if self.rng.chance(50) {
            STy::MStr
        } else {
            STy::HMap
        };
        self.expr(t, d)
    }

    /// `.sort_by()` of a literal list with a key that has ties, to see that the sort is stable.
    fn ties_sort(&mut self) -> String {
        let x = self.name("x");
        let xs: Vec<String> = (0..3 + self.rng.below(6))
            .map(|_| self.rng.below(12).to_string())
            .collect();
        format!("[{}].sort_by(fn({x}) {{ {x} % 3 }})", xs.join(", "))
    }

    fn str_lit(&mut self) -> String {
        STR_LITS[self.rng.below(STR_LITS.len())].into()
    }

    /// A small index: mostly 0, so that most programs run on past it.
    fn small(&mut self) -> usize {
        if self.rng.chance(60) {
            0
        } else {
            self.rng.below(4)
        }
    }

    /// A `match` of type `ty` on an enum, an Option, a Result, an Int or a Str, its arms
    /// using what they bind.
    fn match_expr(&mut self, ty: STy, d: usize) -> String {
        let mark = self.vars.len();
        let arm = |g: &mut SubsetGen, pat: String, binds: &[(String, STy)]| {
            for (n, t) in binds {
                g.vars.push((n.clone(), *t, false));
            }
            let body = g.expr(ty, d);
            g.vars.truncate(mark);
            format!("        {pat} => {body},\n")
        };
        let (scrut, arms) = match self.rng.below(5) {
            0 => {
                let sc = self.expr(STy::Sh, d);
                let (n, m, k) = (self.name("m"), self.name("m"), self.name("m"));
                let mut a = arm(self, format!("A({n})"), &[(n.clone(), STy::Int)]);
                a += &arm(
                    self,
                    format!("B({m}, {k})"),
                    &[(m.clone(), STy::Str), (k.clone(), STy::LInt)],
                );
                if self.rng.chance(50) {
                    a += &arm(self, "C".into(), &[]);
                } else {
                    a += &arm(self, "_".into(), &[]);
                }
                (sc, a)
            }
            1 => {
                let sc = self.expr(STy::Opt, d);
                let n = self.name("m");
                let mut a = arm(self, format!("Some({n})"), &[(n.clone(), STy::Int)]);
                a += &arm(self, "None".into(), &[]);
                (sc, a)
            }
            2 => {
                let sc = self.expr(STy::Res, d);
                let (n, m) = (self.name("m"), self.name("m"));
                let mut a = arm(self, format!("Ok({n})"), &[(n.clone(), STy::Int)]);
                a += &arm(self, format!("Err({m})"), &[(m.clone(), STy::Str)]);
                (sc, a)
            }
            3 => {
                let sc = self.expr(STy::Int, d);
                let k = self.small();
                let mut a = arm(self, k.to_string(), &[]);
                a += &arm(self, "1 | 2".into(), &[]);
                a += &arm(self, "_".into(), &[]);
                (sc, a)
            }
            _ => {
                let sc = self.expr(STy::Str, d);
                let lit = self.str_lit();
                let n = self.name("m");
                let mut a = arm(self, lit, &[]);
                a += &arm(self, n.clone(), &[(n, STy::Str)]);
                (sc, a)
            }
        };
        format!("(match {scrut} {{\n{arms}    }})")
    }

    /// An expression of `ty` from the memory model's operations (strings, lists, records,
    /// enums, Option, Result); None for the scalars that have none here.
    fn memory_expr(&mut self, ty: STy, d: usize) -> Option<String> {
        Some(match ty {
            STy::Int => match self.rng.below(16) {
                0 => format!("{}.len()", self.expr(STy::Str, d)),
                1 => format!("{}.len()", self.expr(STy::LInt, d)),
                2 => format!("{}[{}]", self.expr(STy::LInt, d), self.small()),
                3 => format!("{}.sum()", self.expr(STy::LInt, d)),
                4 => format!(
                    "{}.unwrap_or({})",
                    self.expr(STy::Opt, d),
                    self.expr(STy::Int, d)
                ),
                5 => format!(
                    "{}.unwrap_or({})",
                    self.expr(STy::Res, d),
                    self.expr(STy::Int, d)
                ),
                6 => format!("{}.x", self.expr(STy::Pt, d)),
                7 => format!("{}.a", self.expr(STy::Big, d)),
                8 => format!("{}.0", self.expr(STy::Tup, d)),
                9 => {
                    let f = ["min", "max"][self.rng.below(2)];
                    format!(
                        "{f}({}, {})",
                        self.expr(STy::Int, d),
                        self.expr(STy::Int, d)
                    )
                }
                10 => format!("{}.len()", self.expr(STy::LStr, d)),
                11 => format!(
                    "{}.index_of({}).unwrap_or(-1)",
                    self.expr(STy::Str, d),
                    self.str_lit()
                ),
                12 => format!("{}.abs()", self.expr(STy::Int, d)),
                // 0.9.10: `.pow()` (which may overflow, R003) and `.clamp()`.
                13 => format!("{}.pow({})", self.expr(STy::Int, d), self.rng.below(4)),
                14 => format!("{}.clamp(-3, {})", self.expr(STy::Int, d), self.small()),
                _ => self.match_expr(ty, d),
            },
            STy::Float => match self.rng.below(5) {
                0 => format!("{}.to_float()", self.expr(STy::Int, d)),
                1 => format!("{}.e", self.expr(STy::Big, d)),
                // 0.9.10: the Float methods, on libm as the VM calls them.
                2 => {
                    let m = ["floor", "ceil", "round", "sqrt", "ln", "exp", "sin", "cos"]
                        [self.rng.below(8)];
                    format!("{}.{m}()", self.expr(STy::Float, d))
                }
                3 => format!("{}.pow(1.5)", self.expr(STy::Float, d)),
                _ => return None,
            },
            STy::Bool => match self.rng.below(12) {
                0 => format!("({} == {})", self.expr(STy::Str, d), self.expr(STy::Str, d)),
                1 => {
                    let op = ["<", ">=", "!="][self.rng.below(3)];
                    format!(
                        "({} {op} {})",
                        self.expr(STy::Str, d),
                        self.expr(STy::Str, d)
                    )
                }
                2 => format!(
                    "({} == {})",
                    self.expr(STy::LInt, d),
                    self.expr(STy::LInt, d)
                ),
                3 => format!(
                    "{}.contains({})",
                    self.expr(STy::LInt, d),
                    self.expr(STy::Int, d)
                ),
                4 => format!("{}.contains({})", self.expr(STy::Str, d), self.str_lit()),
                5 => format!("{}.is_some()", self.expr(STy::Opt, d)),
                6 => format!("{}.is_ok()", self.expr(STy::Res, d)),
                7 => format!("({} == {})", self.expr(STy::Pt, d), self.expr(STy::Pt, d)),
                8 => format!("({} != {})", self.expr(STy::Sh, d), self.expr(STy::Sh, d)),
                9 => format!("({} == {})", self.expr(STy::Big, d), self.expr(STy::Big, d)),
                10 => format!("{}.starts_with({})", self.expr(STy::Str, d), self.str_lit()),
                _ => format!("({} < {})", self.expr(STy::Tup, d), self.expr(STy::Tup, d)),
            },
            STy::Unit => return None,
            STy::Str => match self.rng.below(18) {
                0 | 1 => {
                    // The right operand is short, so that a loop cannot double a string.
                    let r = if self.rng.chance(50) {
                        self.str_lit()
                    } else {
                        format!("{}.to_str()", self.leaf(STy::Int))
                    };
                    format!("({} + {r})", self.expr(STy::Str, d))
                }
                2 => {
                    let t = self.ty();
                    format!("{}.to_str()", self.expr(t, d))
                }
                3 => {
                    let t = self.ty();
                    match self.var(t) {
                        Some(v) => format!("\"<${{{v}}}>\""),
                        None => self.str_lit(),
                    }
                }
                4 => {
                    let m = ["upper", "lower", "trim", "reverse"][self.rng.below(4)];
                    format!("{}.{m}()", self.expr(STy::Str, d))
                }
                5 => format!("{}.replace(\"a\", \"b\")", self.expr(STy::Str, d)),
                6 => format!("{}.join(\"-\")", self.expr(STy::LStr, d)),
                7 => match self.rng.below(3) {
                    0 => format!("{}.s", self.expr(STy::Pt, d)),
                    1 => format!("{}.name", self.expr(STy::Big, d)),
                    _ => format!("{}.1", self.expr(STy::Tup, d)),
                },
                8 => self.match_expr(ty, d),
                9 => format!("{}.slice(0, {})", self.expr(STy::Str, d), self.small()),
                10 => format!(
                    "{}.get({}).unwrap_or(\"z\")",
                    self.expr(STy::LStr, d),
                    self.small()
                ),
                11 => format!("\"ab\".repeat({})", self.small()),
                12 => format!("{}[{}]", self.expr(STy::Str, d), self.small()),
                // 0.9.10: the new Str and Float methods.
                13 => {
                    let m = ["trim_start", "trim_end"][self.rng.below(2)];
                    format!("{}.{m}()", self.expr(STy::Str, d))
                }
                14 => {
                    let m = ["pad_start", "pad_end"][self.rng.below(2)];
                    format!("{}.{m}({}, \"*\")", self.expr(STy::Str, d), self.small())
                }
                15 => {
                    let m = ["strip_prefix", "strip_suffix"][self.rng.below(2)];
                    format!(
                        "{}.{m}({}).unwrap_or(\"-\")",
                        self.expr(STy::Str, d),
                        self.str_lit()
                    )
                }
                16 => format!("{}.fixed({})", self.expr(STy::Float, d), self.rng.below(4)),
                _ => format!("from_code({})", 65 + self.rng.below(200)),
            },
            STy::LInt => match self.rng.below(8) {
                0 | 1 => format!(
                    "({} + [{}])",
                    self.expr(STy::LInt, d),
                    self.expr(STy::Int, d)
                ),
                2 => format!("{}.reverse()", self.expr(STy::LInt, d)),
                3 => format!("{}.slice_from({})", self.expr(STy::LInt, d), self.small()),
                4 => format!("[{}, {}]", self.expr(STy::Int, d), self.expr(STy::Int, d)),
                // 0.9.10: `.take()`, `.drop()` and `.concat()`.
                5 => {
                    let m = ["take", "drop"][self.rng.below(2)];
                    format!("{}.{m}({})", self.expr(STy::LInt, d), self.small())
                }
                6 => format!(
                    "[{}, {}].concat()",
                    self.expr(STy::LInt, d),
                    self.expr(STy::LInt, d)
                ),
                _ => self.match_expr(ty, d),
            },
            STy::LStr => match self.rng.below(5) {
                0 => format!("{}.split(\",\")", self.expr(STy::Str, d)),
                1 => format!("{}.chars()", self.expr(STy::Str, d)),
                2 => format!("{}.words()", self.expr(STy::Str, d)),
                3 => format!("[{}, {}]", self.expr(STy::Str, d), self.expr(STy::Str, d)),
                _ => format!("({} + [{}])", self.expr(STy::LStr, d), self.str_lit()),
            },
            STy::Opt => match self.rng.below(6) {
                0 => format!("Some({})", self.expr(STy::Int, d)),
                1 => format!(
                    "{}.get({})",
                    self.expr(STy::LInt, d),
                    self.expr(STy::Int, d)
                ),
                2 => {
                    let m = ["first", "last", "max", "min"][self.rng.below(4)];
                    format!("{}.{m}()", self.expr(STy::LInt, d))
                }
                3 => format!(
                    "{}.index_of({})",
                    self.expr(STy::Str, d),
                    self.expr(STy::Str, d)
                ),
                4 => format!("{}.ok()", self.expr(STy::Res, d)),
                _ => self.match_expr(ty, d),
            },
            STy::Res => match self.rng.below(4) {
                0 => {
                    let c = self.expr(STy::Bool, d);
                    let a = self.expr(STy::Int, d);
                    let b = self.expr(STy::Str, d);
                    format!("(if {c} {{ Ok({a}) }} else {{ Err({b}) }})")
                }
                1 => format!("{}.parse_int()", self.expr(STy::Str, d)),
                2 => format!(
                    "{}.ok_or({})",
                    self.expr(STy::Opt, d),
                    self.expr(STy::Str, d)
                ),
                _ => self.match_expr(ty, d),
            },
            STy::Pt => format!(
                "P {{ x: {}, s: {} }}",
                self.expr(STy::Int, d),
                self.expr(STy::Str, d)
            ),
            STy::Big => format!(
                "Big {{ a: {}, b: 2, c: {}, d: 4, e: {}, name: {} }}",
                self.expr(STy::Int, d),
                self.expr(STy::Int, d),
                self.expr(STy::Float, d),
                self.expr(STy::Str, d)
            ),
            STy::Sh => match self.rng.below(3) {
                0 => format!("A({})", self.expr(STy::Int, d)),
                1 => format!("B({}, {})", self.expr(STy::Str, d), self.expr(STy::LInt, d)),
                _ => self.match_expr(ty, d),
            },
            STy::Tup => format!("({}, {})", self.expr(STy::Int, d), self.expr(STy::Str, d)),
            STy::FInt | STy::MStr | STy::BInt | STy::HInt | STy::HMap => return None,
        })
    }

    fn call(&mut self, ty: STy, d: usize) -> Option<String> {
        let fs: Vec<usize> = (0..self.fns.len())
            .filter(|&i| self.fns[i].ret == ty && (self.io || !self.fns[i].io))
            .collect();
        if fs.is_empty() {
            return None;
        }
        let f = fs[self.rng.below(fs.len())];
        let params = self.fns[f].params.clone();
        let name = self.fns[f].name.clone();
        let args: Vec<String> = params.iter().map(|t| self.expr(*t, d)).collect();
        // `rec` mostly shallow; now and then deep enough for R009.
        if name == "rec" && self.rng.chance(97) {
            return Some(format!("rec(({}) % 20)", args[0]));
        }
        Some(format!("{name}({})", args.join(", ")))
    }

    fn expr(&mut self, ty: STy, d: usize) -> String {
        if d == 0 || self.rng.chance(25) {
            return self.leaf(ty);
        }
        let d = d - 1;
        if self.rng.chance(12)
            && let Some(c) = self.call(ty, d)
        {
            return c;
        }
        if self.rng.chance(8) {
            let c = self.expr(STy::Bool, d);
            let a = self.expr(ty, d);
            let b = self.expr(ty, d);
            return format!("(if {c} {{ {a} }} else {{ {b} }})");
        }
        if self.rng.chance(5) {
            let t = self.ty();
            let v = self.name("b");
            let e = self.expr(t, d);
            self.vars.push((v.clone(), t, false));
            let body = self.expr(ty, d);
            self.vars.pop();
            let w = self.name("w");
            return format!("({{\n let {v} = {e}\n let {w} = {body}\n {w}\n }})");
        }
        let stage3 = matches!(
            ty,
            STy::FInt | STy::MStr | STy::BInt | STy::HInt | STy::HMap
        );
        if (stage3 || self.rng.chance(20))
            && let Some(e) = self.stage3_expr(ty, d)
        {
            return e;
        }
        let scalar = matches!(ty, STy::Int | STy::Float | STy::Bool | STy::Unit);
        if (!scalar || self.rng.chance(30))
            && let Some(e) = self.memory_expr(ty, d)
        {
            return e;
        }
        match ty {
            STy::Int => match self.rng.below(5) {
                0..=3 => {
                    let op = ["+", "-", "*", "/", "%", "+", "-", "*"][self.rng.below(8)];
                    let a = self.expr(STy::Int, d);
                    let b = self.expr(STy::Int, d);
                    format!("({a} {op} {b})")
                }
                _ => format!("(-{})", self.expr(STy::Int, d)),
            },
            STy::Float => match self.rng.below(5) {
                0..=3 => {
                    let op = ["+", "-", "*", "/", "%", "+", "*", "/"][self.rng.below(8)];
                    let a = self.expr(STy::Float, d);
                    let b = self.expr(STy::Float, d);
                    format!("({a} {op} {b})")
                }
                _ => format!("(-{})", self.expr(STy::Float, d)),
            },
            STy::Bool => match self.rng.below(7) {
                0..=2 => {
                    let op = ["<", "<=", ">", ">=", "==", "!="][self.rng.below(6)];
                    let t = [STy::Int, STy::Int, STy::Float, STy::Bool][self.rng.below(4)];
                    let a = self.expr(t, d);
                    let b = self.expr(t, d);
                    format!("({a} {op} {b})")
                }
                3 | 4 => {
                    let op = ["and", "or"][self.rng.below(2)];
                    let a = self.expr(STy::Bool, d);
                    let b = self.expr(STy::Bool, d);
                    format!("({a} {op} {b})")
                }
                5 => format!("(not {})", self.expr(STy::Bool, d)),
                _ => {
                    let op = ["==", "!="][self.rng.below(2)];
                    format!(
                        "({} {op} {})",
                        self.expr(STy::Unit, d),
                        self.expr(STy::Unit, d)
                    )
                }
            },
            _ => self.leaf(ty),
        }
    }

    fn block(&mut self, n: usize, d: usize, ind: usize) -> String {
        let mark = self.vars.len();
        let mut out = String::new();
        for _ in 0..n {
            out.push_str(&self.stmt(d, ind));
        }
        self.vars.truncate(mark);
        out
    }

    /// A mutable variable of type `ty`, when there is one.
    fn mut_var(&mut self, ty: STy) -> Option<String> {
        let ms: Vec<usize> = (0..self.vars.len())
            .filter(|&i| self.vars[i].2 && self.vars[i].1 == ty)
            .collect();
        if ms.is_empty() {
            return None;
        }
        Some(self.vars[ms[self.rng.below(ms.len())]].0.clone())
    }

    /// The memory model's statements: changes in place, loops over collections, `if let`,
    /// a tuple pattern, and `?`.
    fn memory_stmt(&mut self, d: usize, ind: usize) -> String {
        let pad = "    ".repeat(ind);
        let e = d.min(2);
        match self.rng.below(16) {
            0 | 1 => match self.mut_var(STy::LInt) {
                Some(v) => format!("{pad}{v}.push({})\n", self.expr(STy::Int, e)),
                None => String::new(),
            },
            2 => match self.mut_var(STy::LInt) {
                Some(v) => {
                    let k = self.small();
                    format!("{pad}{v}[{k}] = {}\n", self.expr(STy::Int, e))
                }
                None => String::new(),
            },
            3 => {
                if let Some(v) = self.mut_var(STy::Pt) {
                    format!("{pad}{v}.x = {}\n", self.expr(STy::Int, e))
                } else if let Some(v) = self.mut_var(STy::Big) {
                    if self.rng.chance(50) {
                        format!("{pad}{v}.name = {}\n", self.expr(STy::Str, e))
                    } else {
                        format!("{pad}{v}.c = {}\n", self.expr(STy::Int, e))
                    }
                } else {
                    String::new()
                }
            }
            4 => match self.mut_var(STy::LInt) {
                Some(v) => {
                    let o = self.name("o");
                    self.vars.push((o.clone(), STy::Opt, false));
                    format!("{pad}let {o} = {v}.pop()\n")
                }
                None => String::new(),
            },
            5 => match self.mut_var(STy::LInt) {
                Some(v) if self.rng.chance(50) => {
                    let k = self.small();
                    format!("{pad}{v}.insert({k}, {})\n", self.expr(STy::Int, e))
                }
                Some(v) => {
                    let x = self.name("x");
                    let k = self.small();
                    self.vars.push((x.clone(), STy::Int, false));
                    format!("{pad}let {x} = {v}.remove({k})\n")
                }
                None => String::new(),
            },
            6 | 7 if d > 0 => {
                // `for` over a list, a string, or a list of strings.
                let (iter, t) = match self.rng.below(3) {
                    0 => (self.expr(STy::LInt, e), STy::Int),
                    1 => (self.expr(STy::Str, e), STy::Str),
                    _ => (self.expr(STy::LStr, e), STy::Str),
                };
                let x = self.name("x");
                let mark = self.vars.len();
                self.vars.push((x.clone(), t, false));
                self.loops += 1;
                let n = 1 + self.rng.below(3);
                let body = self.block(n, d - 1, ind + 1);
                self.loops -= 1;
                self.vars.truncate(mark);
                format!("{pad}for {x} in {iter} {{\n{body}{pad}}}\n")
            }
            8 if d > 0 => {
                let o = self.expr(STy::Opt, e);
                let x = self.name("x");
                let mark = self.vars.len();
                self.vars.push((x.clone(), STy::Int, false));
                let n = 1 + self.rng.below(2);
                let body = self.block(n, d - 1, ind + 1);
                self.vars.truncate(mark);
                format!("{pad}if let Some({x}) = {o} {{\n{body}{pad}}}\n")
            }
            9 => {
                let t = self.expr(STy::Tup, e);
                let (a, b) = (self.name("t"), self.name("t"));
                self.vars.push((a.clone(), STy::Int, false));
                self.vars.push((b.clone(), STy::Str, false));
                format!("{pad}let ({a}, {b}) = {t}\n")
            }
            11 | 12 => {
                // 0.9.7: a change of a map or a heap in place, or a loop over a map.
                let first = if self.rng.chance(50) {
                    STy::MStr
                } else {
                    STy::HMap
                };
                let other = if first == STy::MStr {
                    STy::HMap
                } else {
                    STy::MStr
                };
                let map = self.mut_var(first).or_else(|| self.mut_var(other));
                if let Some(v) = map {
                    match self.rng.below(5) {
                        0 => {
                            let k = self.str_lit();
                            format!("{pad}{v}[{k}] = {}\n", self.expr(STy::Int, e))
                        }
                        // A key that may be missing: R013 on every engine.
                        3 => {
                            let k = self.str_lit();
                            format!("{pad}{v}[{k}] += {}\n", self.expr(STy::Int, e))
                        }
                        1 => {
                            let k = self.expr(STy::Str, e);
                            format!("{pad}{v}.insert({k}, {})\n", self.expr(STy::Int, e))
                        }
                        2 => {
                            let o = self.name("o");
                            self.vars.push((o.clone(), STy::Opt, false));
                            format!("{pad}let {o} = {v}.remove({})\n", self.str_lit())
                        }
                        _ if d > 0 => {
                            let k = self.name("k");
                            let mark = self.vars.len();
                            self.vars.push((k.clone(), STy::Str, false));
                            self.loops += 1;
                            let n = 1 + self.rng.below(2);
                            let body = self.block(n, d - 1, ind + 1);
                            self.loops -= 1;
                            self.vars.truncate(mark);
                            format!("{pad}for {k} in {v} {{\n{body}{pad}}}\n")
                        }
                        _ => String::new(),
                    }
                } else if let Some(v) = self.mut_var(STy::HInt) {
                    if self.rng.chance(50) {
                        format!("{pad}{v}.push({})\n", self.expr(STy::Int, e))
                    } else {
                        let o = self.name("o");
                        self.vars.push((o.clone(), STy::Opt, false));
                        format!("{pad}let {o} = {v}.pop()\n")
                    }
                } else if self.io {
                    format!("{pad}print({})\n", self.ties_sort())
                } else {
                    String::new()
                }
            }
            10 if matches!(self.ret, Some(STy::Res) | Some(STy::Opt)) => {
                let t = self.ret.unwrap_or(STy::Res);
                let x = self.name("q");
                let v = self.expr(t, e);
                self.vars.push((x.clone(), STy::Int, false));
                format!("{pad}let {x} = {v}?\n")
            }
            _ => {
                // A copy, a change in place of the copy (or of the original, when it is
                // mutable), and both shown: value semantics, which copy-on-write must keep.
                let t = [STy::LInt, STy::Big, STy::Pt, STy::LStr][self.rng.below(4)];
                let Some(v) = self.var(t) else {
                    return String::new();
                };
                let c = self.name("c");
                let orig_mut = self.vars.iter().any(|(n, _, m)| *n == v && *m);
                let target = if orig_mut && self.rng.chance(40) {
                    v.clone()
                } else {
                    c.clone()
                };
                let change = match t {
                    STy::LInt => match self.rng.below(3) {
                        0 => format!("{target}.push({})", self.expr(STy::Int, 1)),
                        1 => format!("{target}[0] = {}", self.expr(STy::Int, 1)),
                        _ => format!("{target}.insert(0, {})", self.expr(STy::Int, 1)),
                    },
                    STy::LStr => format!("{target}.push({})", self.str_lit()),
                    STy::Big => format!("{target}.name = {}", self.expr(STy::Str, 1)),
                    _ => format!("{target}.x = {}", self.expr(STy::Int, 1)),
                };
                self.vars.push((c.clone(), t, true));
                let show = if self.io {
                    format!("{pad}print(\"${{{v}}} ${{{c}}}\")\n")
                } else {
                    String::new()
                };
                format!("{pad}let mut {c} = {v}\n{pad}{change}\n{show}")
            }
        }
    }

    fn stmt(&mut self, d: usize, ind: usize) -> String {
        let pad = "    ".repeat(ind);
        let e = d.min(3);
        if self.rng.chance(30) {
            return self.memory_stmt(d, ind);
        }
        match self.rng.below(18) {
            0..=4 => {
                let t = self.ty();
                let v = self.name("v");
                let value = self.expr(t, e);
                let mutable = self.rng.chance(50);
                let annotate = self.rng.chance(30);
                self.vars.push((v.clone(), t, mutable));
                let m = if mutable { "mut " } else { "" };
                if annotate {
                    format!("{pad}let {m}{v}: {} = {value}\n", t.name())
                } else {
                    format!("{pad}let {m}{v} = {value}\n")
                }
            }
            5 | 6 => {
                let ms: Vec<usize> = (0..self.vars.len()).filter(|&i| self.vars[i].2).collect();
                if ms.is_empty() {
                    return String::new();
                }
                let (v, t, _) = self.vars[ms[self.rng.below(ms.len())]].clone();
                match t {
                    STy::Int if self.rng.chance(60) => {
                        let op = ["+=", "-=", "*=", "/="][self.rng.below(4)];
                        format!("{pad}{v} {op} {}\n", self.expr(STy::Int, e))
                    }
                    STy::Float if self.rng.chance(60) => {
                        let op = ["+=", "-=", "*=", "/="][self.rng.below(4)];
                        format!("{pad}{v} {op} {}\n", self.expr(STy::Float, e))
                    }
                    _ => format!("{pad}{v} = {}\n", self.expr(t, e)),
                }
            }
            7 | 8 if d > 0 => {
                let c = self.expr(STy::Bool, e);
                let k = 1 + self.rng.below(3);
                let a = self.block(k, d - 1, ind + 1);
                if self.rng.chance(50) {
                    let k = 1 + self.rng.below(2);
                    let b = self.block(k, d - 1, ind + 1);
                    format!("{pad}if {c} {{\n{a}{pad}}} else {{\n{b}{pad}}}\n")
                } else {
                    format!("{pad}if {c} {{\n{a}{pad}}}\n")
                }
            }
            9 if d > 0 => {
                // The counter goes up first, so that `continue` cannot skip it. It is not
                // in `vars`, so nothing else changes it.
                let c = self.name("c");
                let k = self.rng.below(6);
                self.loops += 1;
                let n = 1 + self.rng.below(3);
                let body = self.block(n, d - 1, ind + 1);
                self.loops -= 1;
                format!(
                    "{pad}let mut {c} = 0\n{pad}while {c} < {k} {{\n{pad}    {c} += 1\n{body}{pad}}}\n"
                )
            }
            10 if d > 0 => {
                let i = self.name("i");
                let (a, b) = match self.rng.below(40) {
                    0 => ("0".to_string(), "20000000".to_string()),
                    1 => ((-3).to_string(), self.expr(STy::Int, 1)),
                    _ => (self.rng.below(3).to_string(), self.rng.below(7).to_string()),
                };
                let mark = self.vars.len();
                self.vars.push((i.clone(), STy::Int, false));
                self.loops += 1;
                let n = 1 + self.rng.below(3);
                // A big range must fail (R010) before its body, so give it a small body.
                let body = self.block(n, d - 1, ind + 1);
                self.loops -= 1;
                self.vars.truncate(mark);
                format!("{pad}for {i} in range({a}, {b}) {{\n{body}{pad}}}\n")
            }
            11 if self.loops > 0 => {
                let c = self.expr(STy::Bool, e);
                let k = if self.rng.chance(50) {
                    "break"
                } else {
                    "continue"
                };
                format!("{pad}if {c} {{\n{pad}    {k}\n{pad}}}\n")
            }
            12 if self.ret.is_some() => {
                let t = self.ret.unwrap_or(STy::Int);
                let c = self.expr(STy::Bool, e);
                if t == STy::Unit && (self.bare || self.rng.chance(50)) {
                    return format!("{pad}if {c} {{\n{pad}    return\n{pad}}}\n");
                }
                let v = self.expr(t, e);
                format!("{pad}if {c} {{\n{pad}    return {v}\n{pad}}}\n")
            }
            13 | 14 if self.io => {
                let t = self.ty();
                format!("{pad}print({})\n", self.expr(t, e))
            }
            15 if self.io => {
                // A call of a function with effects, its value thrown away.
                let fs: Vec<usize> = (0..self.fns.len()).filter(|&i| self.fns[i].io).collect();
                if fs.is_empty() {
                    return String::new();
                }
                let f = fs[self.rng.below(fs.len())];
                let params = self.fns[f].params.clone();
                let name = self.fns[f].name.clone();
                let args: Vec<String> = params.iter().map(|t| self.expr(*t, e)).collect();
                format!("{pad}{name}({})\n", args.join(", "))
            }
            _ => {
                if self.io {
                    let t = [STy::Int, STy::Float][self.rng.below(2)];
                    format!("{pad}print({})\n", self.expr(t, e))
                } else {
                    String::new()
                }
            }
        }
    }

    fn function(&mut self, idx: usize) -> String {
        let name = format!("f{idx}");
        let np = self.rng.below(4);
        let params: Vec<STy> = (0..np)
            .map(|_| {
                if self.rng.chance(50) {
                    [STy::Int, STy::Int, STy::Float, STy::Bool][self.rng.below(4)]
                } else {
                    self.ty()
                }
            })
            .collect();
        let ret = if self.rng.chance(50) {
            [STy::Int, STy::Int, STy::Float, STy::Bool, STy::Unit][self.rng.below(5)]
        } else {
            self.ty()
        };
        let io = self.rng.chance(30);
        self.vars.clear();
        let mut ps = vec![];
        for t in &params {
            let p = self.name("a");
            self.vars.push((p.clone(), *t, false));
            ps.push(format!("{p}: {}", t.name()));
        }
        self.ret = Some(ret);
        self.bare = ret == STy::Unit && self.rng.chance(50);
        self.io = io;
        let n = 1 + self.rng.below(4);
        let mut body = String::new();
        for _ in 0..n {
            body.push_str(&self.stmt(2, 1));
        }
        let last = self.expr(ret, 3);
        self.ret = None;
        self.fns.push(SSig {
            name: name.clone(),
            params,
            ret,
            io,
        });
        let uses = if io { " uses Io" } else { "" };
        let sig = if self.bare {
            String::new()
        } else {
            format!(" -> {}", ret.name())
        };
        self.bare = false;
        format!(
            "fn {name}({}){sig}{uses} {{\n{body}    let out = {last}\n    out\n}}\n\n",
            ps.join(", ")
        )
    }

    fn program(&mut self) -> String {
        let mut src = String::from(SUBSET_TYPES);
        src.push_str(
            "fn rec(n: Int) -> Int {\n    if n <= 0 {\n        return 1\n    }\n    n % 10 + rec(n - 1)\n}\n\n",
        );
        self.fns.push(SSig {
            name: "rec".into(),
            params: vec![STy::Int],
            ret: STy::Int,
            io: false,
        });
        let nf = 1 + self.rng.below(5);
        for i in 0..nf {
            src.push_str(&self.function(i));
        }
        self.vars.clear();
        self.io = true;
        let n = 3 + self.rng.below(7);
        let mut body = String::new();
        for _ in 0..n {
            body.push_str(&self.stmt(3, 1));
        }
        let _ = write!(src, "fn main() uses Io {{\n{body}}}\n");
        src
    }
}

/// What a run shows on the outside: the exit code, stdout and stderr.
type Shown = (i32, String, String);

/// What `drics run fuzz.drc` shows on the VM, warnings left out (`drics build` prints those
/// when it builds, not when the program runs).
fn vm_shown(prog: &drics::ast::Program, file: &drics::diag::SourceFile) -> Shown {
    let mut it = Interp::new(prog, false);
    it.engine = Engine::Vm.interp();
    it.set_source_file(file);
    let r = it.run_main();
    let out: String = it.output.iter().map(|l| format!("{l}\n")).collect();
    match r {
        Ok(_) => (0, out, String::new()),
        Err(d) => (1, out, drics::diag::render_human(&d, file) + "\n"),
    }
}

/// The opt level that `native_one` builds with AddressSanitizer, UndefinedBehaviorSanitizer and
/// LeakSanitizer, when DRICS_FUZZ_SANITIZE=1.
const SANITIZED: &str = "-O1 sanitized";

/// What the native binary shows, built at `opt` from the C in `c`, and run with the leak
/// check on. At `SANITIZED`, the C compiler builds it with `-fsanitize=address,undefined`,
/// and LeakSanitizer checks a run that ends normally (a run-time error exits at once, with
/// no cleanup, by design).
fn native_shown(
    cc: &drics::native::Compiler,
    c: &str,
    exe: &std::path::Path,
    opt: &str,
) -> Result<Shown, String> {
    let mut run = std::process::Command::new(exe);
    if opt == SANITIZED {
        let src = exe.with_extension("c");
        std::fs::write(&src, c).map_err(|e| e.to_string())?;
        let rt = drics::native::runtime_lib().map_err(|d| d.msg)?;
        let o = std::process::Command::new(&cc.program)
            .args(&cc.args)
            .args(["-std=c11", "-O1", "-g", "-fsanitize=address,undefined"])
            .args([
                "-fno-sanitize-recover=all",
                "-fno-strict-aliasing",
                "-w",
                "-o",
            ])
            .arg(exe)
            .arg(&src)
            .arg(rt)
            .args([
                "-lgcc_s",
                "-lutil",
                "-lrt",
                "-lpthread",
                "-lm",
                "-ldl",
                "-lc",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&src);
        if !o.status.success() {
            return Err(String::from_utf8_lossy(&o.stderr).into_owned());
        }
        run.env("ASAN_OPTIONS", "detect_leaks=1:exitcode=97");
    } else {
        cc.compile(c, exe, opt).map_err(|d| format!("{d:?}"))?;
    }
    let o = run
        .env("DRICS_LEAK_CHECK", "1")
        .output()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(exe);
    Ok((
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    ))
}

#[derive(Default)]
struct NativeTally {
    checked: usize,
    rejected: usize,
    refused: Vec<u64>,
    failed_main: usize,
    codes: std::collections::BTreeMap<String, usize>,
    mismatches: Vec<(u64, String)>,
}

/// Builds and runs one subset program at `-O0` and `-O2`, against the VM.
fn native_one(cc: &drics::native::Compiler, seed: u64, dir: &std::path::Path, t: &mut NativeTally) {
    let src = SubsetGen::new(seed).program();
    // Through the module loader, as `drics run` does, for `import std.hashmap`.
    let path = dir.join(format!("p{seed}.drc"));
    if let Err(e) = std::fs::write(&path, &src) {
        panic!("cannot write {}: {e}", path.display());
    }
    let loaded = drics::modules::load(path.to_str().unwrap_or_default());
    let _ = std::fs::remove_file(&path);
    let (prog, diags, file) = match loaded {
        Ok(l) => (l.prog, l.diags, l.file),
        Err(e) => panic!("seed {seed}: cannot load the program: {e}"),
    };
    let Some(prog) = prog.filter(|_| diags.iter().all(|d| !d.is_error())) else {
        t.rejected += 1;
        if std::env::var_os("DRICS_FUZZ_SHOW_REJECTED").is_some() {
            let errs: Vec<_> = diags.iter().filter(|d| d.is_error()).collect();
            eprintln!("seed {seed} rejected: {errs:?}\n{src}");
        }
        return;
    };
    t.checked += 1;
    if std::env::var_os("DRICS_FUZZ_PRINT").is_some() {
        eprintln!("--- seed {seed}\n{src}");
    }
    let vm = vm_shown(&prog, &file);
    if vm.0 != 0 {
        t.failed_main += 1;
        if let Some(code) = vm.2.strip_prefix("error[") {
            *t.codes.entry(code[..4].to_string()).or_default() += 1;
        }
    }
    let c = match drics::interp::emit_c(&prog, &file, false) {
        Ok(c) => c,
        Err(d) => {
            eprintln!("REFUSED seed {seed}: {d:?}\n{src}");
            t.refused.push(seed);
            return;
        }
    };
    let sanitize = std::env::var("DRICS_FUZZ_SANITIZE").as_deref() == Ok("1");
    let opts: &[&str] = if sanitize {
        &["-O0", "-O2", SANITIZED]
    } else {
        &["-O0", "-O2"]
    };
    for &opt in opts {
        if opt == SANITIZED && vm.0 != 0 {
            // Exits on an error skip the cleanup, which LeakSanitizer would report.
            continue;
        }
        let exe = dir.join(format!("p{seed}{}", opt.replace(' ', "-")));
        let native = native_shown(cc, &c, &exe, opt);
        if native.as_ref() != Ok(&vm) {
            eprintln!(
                "NATIVE MISMATCH for seed {seed} at {opt}\n--- program\n{src}\n--- vm\n{vm:?}\n--- native\n{native:?}"
            );
            t.mismatches.push((seed, opt.to_string()));
        }
    }
}

/// The seeds `seeds`, split over `threads` threads.
fn native_fuzz(
    cc: &drics::native::Compiler,
    seeds: std::ops::Range<u64>,
    threads: usize,
) -> NativeTally {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("native-fuzz");
    std::fs::create_dir_all(&dir).unwrap();
    let all: Vec<u64> = seeds.collect();
    let per = all.len().div_ceil(threads.max(1)).max(1);
    let parts: Vec<NativeTally> = std::thread::scope(|s| {
        let handles: Vec<_> = all
            .chunks(per)
            .map(|chunk| {
                let dir = &dir;
                s.spawn(move || {
                    let mut t = NativeTally::default();
                    for &seed in chunk {
                        native_one(cc, seed, dir, &mut t);
                    }
                    t
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut t = NativeTally::default();
    for p in parts {
        t.checked += p.checked;
        t.rejected += p.rejected;
        t.refused.extend(p.refused);
        t.failed_main += p.failed_main;
        for (k, v) in p.codes {
            *t.codes.entry(k).or_default() += v;
        }
        t.mismatches.extend(p.mismatches);
    }
    t
}

#[test]
fn the_native_backend_and_the_vm_agree_on_random_programs() {
    let cc = match drics::native::find_compiler() {
        Ok(cc) => cc,
        Err(d) => {
            eprintln!(
                "note: no C compiler, so `drics build` was not fuzzed against the VM ({})",
                d.msg
            );
            return;
        }
    };
    let long = std::env::var("DRICS_FUZZ_NATIVE").as_deref() == Ok("1");
    let n: u64 = if long {
        std::env::var("DRICS_FUZZ_SEEDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(10_000)
    } else {
        48
    };
    let start: u64 = if long {
        std::env::var("DRICS_FUZZ_START")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    } else {
        0
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let t0 = std::time::Instant::now();
    let t = native_fuzz(&cc, start..start + n, threads);
    eprintln!(
        "native fuzz ({}){}: seeds {start}..{}: {} programs checked, built at -O0 and -O2 and run, {} rejected by the checker, {} refused by `drics build`, {} stopped with a run-time error {:?}, {} mismatches, in {:.1} s",
        cc.name,
        if std::env::var("DRICS_FUZZ_SANITIZE").as_deref() == Ok("1") {
            ", and those that end normally also with -fsanitize=address,undefined (LeakSanitizer on)"
        } else {
            ""
        },
        start + n,
        t.checked,
        t.rejected,
        t.refused.len(),
        t.failed_main,
        t.codes,
        t.mismatches.len(),
        t0.elapsed().as_secs_f64()
    );
    assert!(t.refused.is_empty(), "refused: {:?}", t.refused);
    assert!(t.mismatches.is_empty(), "mismatches: {:?}", t.mismatches);
    assert!(
        t.checked * 10 >= n as usize * 9,
        "only {} of {n} programs checked",
        t.checked
    );
    let _ = Engine::Native;
}
