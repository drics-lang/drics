//! The C emitter of `drics build` (RFC 0010; stage 1 in 0.9.5, stage 2, the memory model, in
//! 0.9.6, stage 3, maps, closures and generic functions, in 0.9.7): a whole program in the
//! native subset becomes one C11 file, which `crate::native` hands to the system C compiler.
//!
//! The subset is Int, Float, Bool, Unit, Str, `List<T>`, `Option`, `Result`, tuples, and the
//! records and enums of the program that have no type parameters; functions of the program,
//! `if`, `match`, `?`, `while`, `for` over a range, a list or a string, `break`, `continue`,
//! `return`, `let`, `let mut`, assignments to variables, fields and items, `print`, and the
//! methods of these types; and (stage 3) `Map`, `Heap`, `BigInt`, function literals and named
//! functions as values (a `Q` struct with the code, a free function, and an effect mask),
//! effect variables, generic functions (one C function for each set of type arguments, from
//! a worklist of units), contracts (checked by profile: all in a debug build, only the
//! `requires` of `pub` functions with `--release`) and the reuse of a dead value's memory for
//! a new record or enum of its type (Perceus). A program that uses anything else is
//! refused as a whole (E651), naming every construct outside the subset and its place:
//! native code is never mixed with the VM.
//!
//! The C is made from the VM's own code: each function is lowered by `lower.rs`, exactly as
//! the VM runs it, and every instruction becomes C. `native_ty.rs` finds the static type of
//! every register write, so a register is a C variable of one C type (`native_c.rs`).
//!
//! Memory (RFC 0010, Section 2): the VM's registers own their values, and so do the C
//! variables. A copy counts one more reference, a move does not, and a write drops what the
//! variable held. The last read of a variable is a move (liveness, `native_ty::analyse`).
//! Parameters are borrowed: a function never drops them, and a call passes a variable itself
//! when it is not changed before the call. A change in place (`xs.push(v)`, `xs[i] = v`,
//! `p.x = v` on a boxed record) first makes the value unique, copying it when it is shared,
//! so a copy that was made before still sees the old value: Drics's value semantics.
//!
//! The run-time errors are the VM's by construction: the emitter asks the interpreter's own
//! helpers for each diagnostic and renders it with `render_human`, at the place the VM would
//! report it, when the program is built. The C code prints the rendered text, with the
//! operands filled in, or a message that `drics_rt` makes with the interpreter's own code.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;
use std::sync::Arc;

use crate::ast::*;
use crate::diag::{Diag, SourceFile, render_human};

use super::lower::{self, Chunk, Op, Part, PathSeg, Reg};
use super::native_c::Types;
use super::native_ty::{self as nt, Decls, Shape, Ty, Uf};
use super::{
    CONTRACT_STEPS, Flow, Interp, MAX_DEPTH, MAX_RANGE, Seg, Value, binary_values, index_of,
    mutate, navigate,
};

/// The run-time support, copied at the top of every emitted file.
const RUNTIME: &str = include_str!("native_rt.h");

/// What `drics build` (this stage) compiles, for the note of E651.
pub const SUBSET: &str = "Int, Float, Bool, Unit, Str, List, Option, Result, tuples, Map, Heap, \
BigInt, function values, and records and enums without type parameters; functions (generic ones \
too, but not as values), contracts, `if`, `match`, `?`, `while`, `for` over a range, a list, a \
map or a string, `break`, `continue`, `return`, `let`, `let mut`, assignments, `print`, `args`, \
`exit`, `read_line`, `read_stdin`, `cwd`, `env_vars`, and the methods of these types (not `Set`, \
`Bytes`, or `.chunks()`, `.windows()`, `.unique()`, `.flat_map()`, `.filter_map()`, `.group_by()` and \
`.sum_by()`)";

/// E651: the program uses `what`, at `at`, which this stage does not compile.
fn refuse(what: impl std::fmt::Display, at: Span) -> Diag {
    Diag::error(
        "E651",
        format!("`drics build` does not support {what} yet"),
        at,
    )
    .with_note(format!(
        "`drics build` is in an early stage (RFC 0010, stage 3): it compiles only programs whose every \
         function reachable from `main` uses {SUBSET}, and it never mixes native code with the VM"
    ))
    .with_fix("run the program with `drics run`, which supports the whole language")
}

/// The methods of the subset (each on some of its types).
const METHODS: &[&str] = &[
    "len",
    "to_str",
    "to_float",
    "to_int",
    "abs",
    "is_empty",
    "upper",
    "lower",
    "trim",
    "contains",
    "starts_with",
    "ends_with",
    "split",
    "chars",
    "words",
    "lines",
    "replace",
    "repeat",
    "is_digit",
    "is_alpha",
    "is_space",
    "code",
    "slice",
    "slice_from",
    "index_of",
    "parse_int",
    "reverse",
    "split_once",
    "get",
    "first",
    "last",
    "join",
    "sum",
    "min",
    "max",
    "unwrap_or",
    "is_some",
    "is_none",
    "is_ok",
    "is_err",
    "ok",
    "ok_or",
    "or_err",
    "push",
    "pop",
    "insert",
    "remove",
    // 0.9.7
    "map",
    "filter",
    "fold",
    "any",
    "all",
    "find",
    "count",
    "sort",
    "sort_by",
    "map_err",
    "and_then",
    "or_else",
    "keys",
    "values",
    "get_or",
    "peek",
    "parse_big",
    // 0.9.10 (RFC 0011, 9.1 and 9.3)
    "floor",
    "ceil",
    "round",
    "sqrt",
    "ln",
    "exp",
    "sin",
    "cos",
    "pow",
    "fixed",
    "clamp",
    "trim_start",
    "trim_end",
    "strip_prefix",
    "strip_suffix",
    "pad_start",
    "pad_end",
    "parse_float",
    "take",
    "drop",
    "enumerate",
    "zip",
    "concat",
    "entries",
    // RFC 0013 stage 2: `hashmap.HashMap`
    "to_map",
];

/// The C file for a checked program, or the diagnostic that stops the build: R000 when the
/// program has no `main`, as `drics run` reports it, or E651.
pub fn emit_c(prog: &Program, file: &SourceFile, release: bool) -> Result<String, Diag> {
    emit_c_with(prog, file, release, false)
}

/// `emit_c`, and with `debug` (`drics build -g`, 0.9.23) a `#line N "file.drc"` directive
/// (C11, 6.10.4) before the C of each instruction whose `.drc` line differs from the one
/// before, and before each function, so the C compiler's DWARF line table maps the machine
/// code to `.drc` lines. Nothing else in the C changes but the place of `drc_main`, which
/// comes before the functions, so that only C made from Drics follows a `#line`.
pub fn emit_c_with(
    prog: &Program,
    file: &SourceFile,
    release: bool,
    debug: bool,
) -> Result<String, Diag> {
    let mut it = Interp::new(prog, false);
    it.set_source_file(file);
    let Some(main) = prog.fns.iter().find(|f| f.name == "main") else {
        return Err(super::no_main());
    };
    let decls = Decls::new(prog);
    reachable(&it, prog, &decls, main).map_err(|found| refusals(found, file))?;
    let typed = crate::types::check(prog);
    let main_idx = prog
        .fns
        .iter()
        .position(|f| std::ptr::eq(f, main))
        .unwrap_or(0);
    let mut cx = Cx {
        file,
        prog,
        decls: &decls,
        types: Types::new(&decls),
        consts: String::new(),
        texts: HashMap::new(),
        lits: HashMap::new(),
        lambda_types: &typed.facts.lambdas,
        release,
        debug,
        units: vec![],
        unit_ids: HashMap::new(),
        sites: HashMap::new(),
        lam_defs: String::new(),
    };
    let main_unit = cx.unit_fn(main_idx, vec![], main.at)?;
    let mut protos = String::new();
    let mut bodies = String::new();
    let mut k = 0;
    while k < cx.units.len() {
        let (sig, body) = cx.emit_unit(&mut it, k)?;
        let _ = writeln!(protos, "static {sig};");
        // In a debug build the body starts with the `#line` of the function, which goes
        // before its signature, so that the function itself is at its `.drc` line.
        let (head, body) = match body.strip_prefix("#line ") {
            Some(rest) => {
                let (l, b) = rest.split_once('\n').unwrap_or((rest, ""));
                (format!("#line {l}\n"), b.to_string())
            }
            None => (String::new(), body),
        };
        let _ = write!(
            bodies,
            "/* {} */\n{head}static {sig} {{\n{body}}}\n\n",
            cx.units[k].what
        );
        k += 1;
    }
    let main_ret = cx.units[main_unit].ret.clone();
    let main_name = cx.units[main_unit].name.clone();
    let mut call_main = String::new();
    let rc = cx.types.c(&main_ret);
    let _ = writeln!(call_main, "    {rc} r = {main_name}(d);");
    if let Ty::Res(_, e) = &main_ret {
        let repr = cx.types.f("repr", e);
        let drop = cx.types.drop(&main_ret, "r");
        let _ = writeln!(
            call_main,
            "    if (!r.ok) {{\n        DBuf b = {{0}};\n        fflush(stdout);\n        drc_buf_c(&b, \"main returned Err(\");\n        {repr}(&b, r.e);\n        drc_buf_c(&b, \")\");\n        drc_buf_print(&b, stderr);\n        drc_status = 1;\n    }}\n    {drop}"
        );
    } else {
        let drop = cx.types.drop(&main_ret, "r");
        let _ = writeln!(call_main, "    {drop}\n    (void)r;");
    }
    let mut c = String::new();
    let _ = writeln!(
        c,
        "/* Made by `drics build` {} (RFC 0010, stage 3, {} profile) from {}. */",
        env!("CARGO_PKG_VERSION"),
        if release { "release" } else { "debug" },
        file.name.replace("*/", "* /")
    );
    c.push_str("#define _GNU_SOURCE 1\n");
    let _ = writeln!(c, "#define DRC_MAX_DEPTH {MAX_DEPTH}");
    let _ = writeln!(c, "#define DRC_CONTRACT_STEPS {CONTRACT_STEPS}");
    c.push_str(RUNTIME);
    c.push('\n');
    c.push_str(&cx.types.finish());
    c.push('\n');
    c.push_str(&cx.lam_defs);
    c.push('\n');
    c.push_str(&cx.consts);
    c.push('\n');
    c.push_str(&protos);
    c.push('\n');
    let drc_main = format!("static U drc_main(uint32_t d) {{\n{call_main}    return 0;\n}}\n");
    if debug {
        c.push_str(&drc_main);
        c.push('\n');
        c.push_str(&bodies);
    } else {
        c.push_str(&bodies);
        c.push_str(&drc_main);
    }
    Ok(c)
}

// ---------- the subset, checked on the syntax tree ----------

/// The functions reachable from `main` (its index first), each checked to be in the subset.
fn reachable(
    it: &Interp<'_>,
    prog: &Program,
    decls: &Decls,
    main: &FnDecl,
) -> Result<Vec<usize>, Vec<Diag>> {
    let index = |f: &FnDecl| prog.fns.iter().position(|g| std::ptr::eq(g, f));
    let mut order = vec![];
    let mut seen = HashSet::new();
    let mut todo = vec![main];
    let mut found = vec![];
    while let Some(f) = todo.pop() {
        let Some(idx) = index(f) else { continue };
        if !seen.insert(idx) {
            continue;
        }
        order.push(idx);
        let mut s = Subset {
            it,
            prog,
            decls,
            locals: vec![],
            calls: vec![],
            found: vec![],
        };
        s.function(f);
        found.append(&mut s.found);
        // Callees in the order they are called, so the first refusal is the first in the text.
        for c in s.calls.into_iter().rev() {
            todo.push(c);
        }
    }
    if found.is_empty() {
        Ok(order)
    } else {
        Err(found)
    }
}

/// The most refusals E651 lists, after the first.
const MORE_REFUSALS: usize = 10;

/// One E651 for every construct outside the subset, in the order of the text: the first is the
/// diagnostic, and each of the others (up to `MORE_REFUSALS`, then a count) is a note with
/// its place, so that one build names everything to change (programs/DOGFOOD.md, 1.5).
fn refusals(found: Vec<Diag>, file: &SourceFile) -> Diag {
    let mut seen = HashSet::new();
    let mut found: Vec<Diag> = found
        .into_iter()
        .filter(|d| seen.insert((d.msg.clone(), d.at)))
        .collect();
    found.sort_by_key(|d| d.at);
    let mut first = found.remove(0);
    if found.is_empty() {
        return first;
    }
    let mut notes = vec![format!(
        "it also does not support {} more construct(s) of this program:",
        found.len()
    )];
    for d in found.iter().take(MORE_REFUSALS) {
        let what = d
            .msg
            .strip_prefix("`drics build` does not support ")
            .and_then(|m| m.strip_suffix(" yet"))
            .unwrap_or(&d.msg);
        let (line, col) = file.line_col(d.at);
        notes.push(format!("{what}, at {}:{line}:{col}", file.file_name(d.at)));
    }
    if found.len() > MORE_REFUSALS {
        notes.push(format!("and {} more", found.len() - MORE_REFUSALS));
    }
    notes.append(&mut first.notes);
    first.notes = notes;
    first
}

/// The names a pattern binds.
fn pat_binds(p: &Pat, out: &mut Vec<String>) {
    match p {
        Pat::Bind(n) => out.push(n.clone()),
        Pat::Ok(i) | Pat::Err(i) | Pat::Some(i) => pat_binds(i, out),
        Pat::Variant(_, subs, _) | Pat::Tuple(subs, _) | Pat::Or(subs, _) => {
            for s in subs {
                pat_binds(s, out);
            }
        }
        Pat::Wild | Pat::Int(_) | Pat::Str(_) | Pat::Bool(_) | Pat::None => {}
    }
}

struct Subset<'a, 'p> {
    it: &'a Interp<'p>,
    prog: &'p Program,
    decls: &'a Decls,
    locals: Vec<String>,
    calls: Vec<&'p FnDecl>,
    /// Every refusal, one for each statement at most: a statement that is refused is
    /// skipped, and the check goes on with the next.
    found: Vec<Diag>,
}

impl<'p> Subset<'_, 'p> {
    /// The signature of `f`: checked where `f` is called, before its arguments, and again
    /// with its body.
    fn signature(&self, f: &FnDecl) -> Result<(), Diag> {
        // A generic function is compiled once for each list of types it is called with; its
        // signature is checked with a stand-in for each type parameter.
        let sub: HashMap<String, Ty> = f
            .type_params
            .iter()
            .map(|p| (p.name.clone(), Ty::Unit))
            .collect();
        nt::signature_in(self.prog, self.decls, f, &sub).map_err(|(w, at)| refuse(w, at))?;
        Ok(())
    }

    /// Checks `f`, adding every refusal to `found`.
    fn function(&mut self, f: &'p FnDecl) {
        if let Err(d) = self.signature(f) {
            self.found.push(d);
        }
        for p in &f.params {
            self.locals.push(p.name.clone());
        }
        for c in &f.requires {
            if let Err(d) = self.contract(&c.expr) {
                self.found.push(d);
            }
        }
        self.locals.push("result".into());
        for c in &f.ensures {
            if let Err(d) = self.contract(&c.expr) {
                self.found.push(d);
            }
        }
        self.locals.pop();
        let _ = self.block(&f.body);
    }

    /// Checks the sub-expression `e`, adding a refusal to `found` and going on, so that
    /// one build names every construct outside the subset.
    fn sub(&mut self, e: &'p Expr) {
        if let Err(d) = self.expr(e) {
            self.found.push(d);
        }
    }

    /// A contract: an expression, compiled as a function of the parameters.
    fn contract(&mut self, e: &'p Expr) -> Result<(), Diag> {
        self.expr(e)
    }

    /// Checks each statement of `b`; a refused one goes to `found`, with the names it binds
    /// still bound, so that the statements after it are checked as they are.
    fn block(&mut self, b: &'p Block) -> Result<(), Diag> {
        let mark = self.locals.len();
        for s in b {
            if let Err(d) = self.stmt(s) {
                self.found.push(d);
                match s {
                    Stmt::Let { name, .. } => self.locals.push(name.clone()),
                    Stmt::LetPat { pat, .. } => {
                        let mut binds = vec![];
                        pat_binds(pat, &mut binds);
                        self.locals.extend(binds);
                    }
                    _ => {}
                }
            }
        }
        self.locals.truncate(mark);
        Ok(())
    }

    fn local(&self, name: &str) -> bool {
        self.locals.iter().any(|l| l == name)
    }

    fn ty(&self, t: &TypeRef) -> Result<(), Diag> {
        self.decls
            .ty(self.prog, t)
            .map(|_| ())
            .map_err(|why| refuse(format!("a variable of {why}"), t.at))
    }

    fn pat(&mut self, p: &Pat) -> Result<(), Diag> {
        match p {
            Pat::Bind(n) => self.locals.push(n.clone()),
            Pat::Ok(i) | Pat::Err(i) | Pat::Some(i) => self.pat(i)?,
            Pat::Variant(name, subs, vat) => {
                if self.decls.variant(name).is_none() {
                    return Err(refuse(format!("the enum variant `{name}`"), *vat));
                }
                for s in subs {
                    self.pat(s)?;
                }
            }
            Pat::Tuple(subs, _) => {
                for s in subs {
                    self.pat(s)?;
                }
            }
            Pat::Or(alts, _) => {
                for a in alts {
                    self.pat(a)?;
                }
            }
            Pat::Wild | Pat::Int(_) | Pat::Str(_) | Pat::Bool(_) | Pat::None => {}
        }
        Ok(())
    }

    fn stmt(&mut self, s: &'p Stmt) -> Result<(), Diag> {
        match s {
            Stmt::Let {
                name, ty, value, ..
            } => {
                if let Some(t) = ty {
                    self.ty(t)?;
                }
                self.sub(value);
                self.locals.push(name.clone());
            }
            Stmt::LetPat { pat, value, .. } => {
                self.sub(value);
                self.pat(pat)?;
            }
            Stmt::Assign { target, value, at } => {
                let mut cur = target;
                loop {
                    match &cur.kind {
                        ExprKind::Var(n) if self.local(n) => break,
                        ExprKind::Field { recv, .. } => cur = recv,
                        ExprKind::Index { recv, index } => {
                            self.sub(index);
                            cur = recv;
                        }
                        _ => return Err(refuse("this assignment", *at)),
                    }
                }
                self.sub(value);
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.sub(v);
                }
            }
            Stmt::While { cond, body } => {
                self.sub(cond);
                self.block(body)?;
            }
            Stmt::For {
                var,
                pat,
                iter,
                body,
                ..
            } => {
                if let Some(p) = pat {
                    self.pat(p)?;
                }
                match &iter.kind {
                    ExprKind::Call { name, args }
                        if name == "range"
                            && args.len() == 2
                            && !self.local(name)
                            && !self.it.fns.contains_key("range")
                            && !self.it.variants.contains_key("range") =>
                    {
                        self.sub(&args[0]);
                        self.sub(&args[1]);
                    }
                    _ => self.sub(iter),
                }
                let mark = self.locals.len();
                self.locals.push(var.clone());
                self.block(body)?;
                self.locals.truncate(mark);
            }
            Stmt::Expect { at, .. } => return Err(refuse("`expect`", *at)),
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Expr(e) | Stmt::Discard(e) => self.sub(e),
        }
        Ok(())
    }

    fn expr(&mut self, e: &'p Expr) -> Result<(), Diag> {
        let at = e.at;
        match &e.kind {
            ExprKind::Unit | ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => Ok(()),
            ExprKind::Str(pieces) => {
                for p in pieces {
                    if let StrPiece::Expr(x) = p {
                        self.sub(x);
                    }
                }
                Ok(())
            }
            ExprKind::Tuple(items) | ExprKind::List(items) => {
                for x in items {
                    self.sub(x);
                }
                Ok(())
            }
            ExprKind::StructLit { name, fields } => {
                if !self.decls.recs.contains_key(name) {
                    return Err(refuse(format!("the record type `{name}`"), at));
                }
                for (_, v, _) in fields {
                    self.sub(v);
                }
                Ok(())
            }
            ExprKind::Hole(_) => Err(refuse("holes", at)),
            ExprKind::Lambda(l) => {
                let mark = self.locals.len();
                for p in &l.params {
                    if let Some(t) = &p.ty {
                        self.ty(t)?;
                    }
                    self.locals.push(p.name.clone());
                }
                let r = self.block(&l.body);
                self.locals.truncate(mark);
                r
            }
            ExprKind::Apply { callee, args } => {
                self.sub(callee);
                for a in args {
                    self.sub(a);
                }
                Ok(())
            }
            ExprKind::Method {
                recv,
                name,
                args,
                name_at,
            } => {
                if !METHODS.contains(&name.as_str()) {
                    return Err(refuse(format!("the method `.{name}()`"), *name_at));
                }
                self.sub(recv);
                for a in args {
                    self.sub(a);
                }
                Ok(())
            }
            ExprKind::Field { recv, .. } => self.expr(recv),
            ExprKind::Index { recv, index } => {
                self.sub(recv);
                self.expr(index)
            }
            ExprKind::Try(x) => self.expr(x),
            ExprKind::Match { scrut, arms } => {
                self.sub(scrut);
                for a in arms {
                    let mark = self.locals.len();
                    self.pat(&a.pat)?;
                    self.sub(&a.body);
                    self.locals.truncate(mark);
                }
                Ok(())
            }
            ExprKind::Var(name) => {
                if self.local(name) || name == "None" {
                    Ok(())
                } else if let Some(f) = self.prog.fns.iter().find(|f| f.name == *name) {
                    if !f.type_params.is_empty() {
                        return Err(refuse(
                            format!("the generic function `{name}` used as a value"),
                            at,
                        ));
                    }
                    self.signature(f)?;
                    self.calls.push(f);
                    Ok(())
                } else if self.decls.variant(name).is_some() {
                    Ok(())
                } else {
                    Err(refuse(format!("`{name}`"), at))
                }
            }
            ExprKind::Call { name, args } => {
                if self.local(name) {
                    for a in args {
                        self.sub(a);
                    }
                    return Ok(());
                }
                // `std.fs` reaches the file system, and native code has no sandbox to check
                // its grants yet (RFC 0011, 10), so it is refused where the program calls it.
                if let Some(f) = name.strip_prefix("std.fs.") {
                    for a in args {
                        self.sub(a);
                    }
                    return Err(refuse(
                        format!(
                            "`fs.{f}` (std.fs needs the `File` sandbox, which native code does not have)"
                        ),
                        at,
                    ));
                }
                // `std.regex` runs on the `regex` crate, which `drics_rt` does not link yet.
                if let Some(f) = name.strip_prefix("std.regex.") {
                    for a in args {
                        self.sub(a);
                    }
                    return Err(refuse(
                        format!(
                            "`regex.{f}` (std.regex needs the `regex` crate, which native code does not link)"
                        ),
                        at,
                    ));
                }
                // `std.time` converts zones with the `jiff` crate and reads the clock through
                // the journal, and `std.random` draws through the journal and `--seed`: native
                // code has neither yet (0.9.14), so each call is refused where the program makes it.
                for (module, why) in [
                    (
                        "time",
                        "std.time needs the `jiff` crate and the clock's journal, which native code does not have",
                    ),
                    (
                        "random",
                        "std.random needs the `Random` journal and `--seed`, which native code does not have",
                    ),
                    // `std.hash` and `std.crypto` (0.9.16) run on `ring` and `argon2`, which
                    // `drics_rt` does not link: ring's C and assembly need its own build script.
                    (
                        "hash",
                        "std.hash needs the `ring` crate, which native code does not link",
                    ),
                    (
                        "crypto",
                        "std.crypto needs the `ring` and `argon2` crates, which native code does not link",
                    ),
                    // `std.http` and `std.url` (0.9.19): the client needs the `Net` sandbox,
                    // `rustls` and the journal, and the URL parser is the one in `stdurl.rs`.
                    (
                        "http",
                        "std.http needs the `Net` sandbox, the `rustls` crate and the journal, which native code does not have",
                    ),
                    (
                        "url",
                        "std.url's parser is the Rust one that the `Net` sandbox uses, which native code does not link",
                    ),
                    // `std.proc` (0.9.20): the `Proc` sandbox and the journal.
                    (
                        "proc",
                        "std.proc needs the `Proc` sandbox and the journal, which native code does not have",
                    ),
                    // `std.tcp` (0.9.21): the `Net` sandbox, its listen grants and the journal.
                    (
                        "tcp",
                        "std.tcp needs the `Net` sandbox, `rustls` and the journal, which native code does not have",
                    ),
                ] {
                    if let Some(f) = name.strip_prefix(&format!("std.{module}.")) {
                        for a in args {
                            self.sub(a);
                        }
                        return Err(refuse(format!("`{module}.{f}` ({why})"), at));
                    }
                }
                if let Some(f) = self.prog.fns.iter().find(|f| f.name == *name) {
                    self.signature(f)?;
                    for a in args {
                        self.sub(a);
                    }
                    self.calls.push(f);
                    return Ok(());
                }
                if self.it.variants.contains_key(name.as_str()) {
                    if self.decls.variant(name).is_none() {
                        return Err(refuse(format!("the enum variant `{name}`"), at));
                    }
                } else if !matches!(
                    (name.as_str(), args.len()),
                    ("Ok" | "Err" | "Some", 1)
                        | ("print" | "eprint" | "from_code" | "big" | "__r701", 1)
                        | ("Map" | "Heap" | crate::types::HASHMAP, 0)
                        | ("min" | "max" | "range", 2)
                        | ("args" | "env_vars" | "cwd" | "read_line" | "read_stdin", 0)
                        | ("exit", 1)
                ) {
                    return Err(refuse(format!("the built-in function `{name}`"), at));
                }
                for a in args {
                    self.sub(a);
                }
                Ok(())
            }
            ExprKind::Unary { expr, .. } => self.expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.sub(left);
                self.expr(right)
            }
            ExprKind::If { cond, then, els } => {
                self.sub(cond);
                self.block(then)?;
                if let Some(b) = els {
                    self.block(b)?;
                }
                Ok(())
            }
            ExprKind::Block(b) => self.block(b),
        }
    }
}

// ---------- the emitter ----------

/// The span an instruction reports, when it has one.
fn span_of(op: &Op) -> Option<Span> {
    match *op {
        Op::Bin { at, .. }
        | Op::BinK { at, .. }
        | Op::Branch { at, .. }
        | Op::CmpBranch { at, .. }
        | Op::CmpBranchK { at, .. }
        | Op::Logic { at, .. }
        | Op::LogicEnd { at, .. }
        | Op::Not { at, .. }
        | Op::Neg { at, .. }
        | Op::Call { at, .. }
        | Op::CallBuiltin { at, .. }
        | Op::CallVariant { at, .. }
        | Op::CallLocal { at, .. }
        | Op::Apply { at, .. }
        | Op::Method { at, .. }
        | Op::MethodMut { at, .. }
        | Op::Field { at, .. }
        | Op::Index { at, .. }
        | Op::Try { at, .. }
        | Op::LetMatch { at, .. }
        | Op::NoMatch { at, .. }
        | Op::TypeCheck { at, .. }
        | Op::AssignVar { at, .. }
        | Op::AssignPath { at, .. }
        | Op::ExpectEq { at, .. }
        | Op::ExpectBool { at, .. }
        | Op::ForPrep { at, .. }
        | Op::RangePrep { at, .. } => Some(at),
        _ => None,
    }
}

/// Lines of C, each after a `#line` that puts it at `line` of the `.drc` file `name`
/// (`drics build -g`): every C line of an instruction is at the instruction's line.
fn at_line(c: &str, (name, line): &(String, usize)) -> String {
    let dir = format!("#line {line} {}\n", c_str(name));
    let mut out = String::with_capacity(c.len() * 2);
    for l in c.split_inclusive('\n') {
        if !l.starts_with("#line ") {
            out.push_str(&dir);
        }
        out.push_str(l);
    }
    out
}

/// A C string literal.
pub(super) fn c_str(s: &str) -> String {
    let mut o = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' => o.push_str("\\\""),
            b'\\' => o.push_str("\\\\"),
            b'\n' => o.push_str("\\n"),
            b'\r' => o.push_str("\\r"),
            b'\t' => o.push_str("\\t"),
            b'?' => o.push_str("\\?"),
            0x20..=0x7e => o.push(b as char),
            _ => {
                let _ = write!(o, "\\{b:03o}");
            }
        }
    }
    o.push('"');
    o
}

fn int_lit(n: i64) -> String {
    if n == i64::MIN {
        "INT64_MIN".into()
    } else {
        format!("INT64_C({n})")
    }
}

/// Where the destination goes in the statement of a `Code`.
const DST: &str = "\u{1}DST\u{1}";

/// A placeholder for the message, to split a rendered diagnostic around it.
const HOLE: &str = "\u{1}MESSAGE\u{1}";

/// What the whole program shares while its functions are emitted.
struct Cx<'d> {
    file: &'d SourceFile,
    prog: &'d Program,
    decls: &'d Decls,
    types: Types<'d>,
    /// The rendered diagnostics and the string literals, as C constants.
    consts: String,
    texts: HashMap<String, String>,
    lits: HashMap<String, String>,
    /// The type of each function literal, from the type checker.
    lambda_types: &'d HashMap<Span, crate::types::Type>,
    /// `drics build --release`: only the `requires` of public functions are checked.
    release: bool,
    /// `drics build -g`: `#line` directives for the C compiler's debug information.
    debug: bool,
    /// The C functions to emit, made as they are first called or used (0.9.7).
    units: Vec<Unit>,
    unit_ids: HashMap<String, usize>,
    /// The call sites, as `DSite` constants.
    sites: HashMap<Span, String>,
    /// The structs of the function literals: what each captures.
    lam_defs: String,
}

/// The C for an operation: an expression, or a statement that writes the destination.
struct Code {
    expr: String,
    /// A statement, with `DST` where the destination goes.
    stmt: Option<String>,
}

impl Code {
    fn expr(expr: String) -> Code {
        Code { expr, stmt: None }
    }

    fn stmt(s: String) -> Code {
        Code {
            expr: String::new(),
            stmt: Some(s),
        }
    }
}

/// The interpreter's own diagnostic from `r`, or `fallback` when it did not fail.
fn diag_of<T>(r: Result<T, Flow>, fallback: impl FnOnce() -> Diag) -> Diag {
    match r {
        Err(Flow::Fail(d)) => *d,
        _ => fallback(),
    }
}

impl<'d> Cx<'d> {
    /// The name of a C constant holding `text`.
    fn text(&mut self, text: String) -> String {
        if let Some(k) = self.texts.get(&text) {
            return k.clone();
        }
        let k = format!("T{}", self.texts.len());
        let _ = writeln!(self.consts, "static const char {k}[] = {};", c_str(&text));
        self.texts.insert(text, k.clone());
        k
    }

    /// A Str literal: an immortal object.
    fn lit(&mut self, s: &str) -> String {
        if let Some(k) = self.lits.get(s) {
            return k.clone();
        }
        let k = format!("K{}", self.lits.len());
        let _ = writeln!(
            self.consts,
            "static struct {{ int64_t rc, len; char b[{}]; }} {k} = {{DRC_IMMORTAL, {}, {}}};",
            s.len() + 1,
            s.len(),
            c_str(s)
        );
        let e = format!("((S)(void *)&{k})");
        self.lits.insert(s.to_string(), e.clone());
        e
    }

    /// The whole text `drics run` prints for `d`, as a C constant.
    fn rendered(&mut self, d: &Diag) -> String {
        let t = render_human(d, self.file) + "\n";
        self.text(t)
    }

    /// The text around `d`'s message, as two C constants.
    fn around(&mut self, d: &Diag) -> (String, String) {
        let mut d = d.clone();
        d.msg = HOLE.into();
        let t = render_human(&d, self.file) + "\n";
        let (pre, post) = t.split_once(HOLE).unwrap_or((&t, ""));
        let (pre, post) = (pre.to_string(), post.to_string());
        (self.text(pre), self.text(post))
    }

    /// The C signature and body of a unit.
    fn function(&mut self, it: &mut Interp<'_>, spec: Spec<'_>) -> Result<(String, String), Diag> {
        let Spec {
            c,
            home,
            discard,
            ptys,
            ncaps,
            ret,
            sub,
            mask,
            head,
            ensures,
            frame,
        } = spec;
        let mut uf = Uf::default();
        let info = nt::analyse(c, &mut uf, ptys.len(), discard)
            .map_err(|why| refuse(format!("this function ({why})"), home))?;
        for (k, t) in ptys.iter().enumerate() {
            let x = uf.of(t);
            uf.unify(info.params[k], x);
        }
        let mut f = Fn {
            cx: self,
            c,
            home,
            discard,
            uf,
            info,
            ret: ret.clone(),
            nparams: ptys.len(),
            ptys: ptys.clone(),
            read: HashMap::new(),
            write: HashMap::new(),
            vars: BTreeMap::new(),
            out: String::new(),
            tmp: 0,
            elided: HashSet::new(),
            walks: HashMap::new(),
            walk_methods: HashMap::new(),
            lit_reads: HashMap::new(),
            lit_consts: HashSet::new(),
            alias: HashMap::new(),
            sub_map: submap(&sub),
            sub,
            mask,
            nodes: HashMap::new(),
            prologue: String::new(),
            ensures,
            lambda: matches!(head, Head::Lambda(..)),
        };
        if let Some(name) = frame {
            let t = f.cx.text(name);
            let _ = writeln!(f.prologue, "    DRC_PUSH({t});");
        }
        f.solve()?;
        f.resolve();
        let rc = f.cx.types.c(&ret);
        let mut params = String::new();
        for (k, t) in ptys.iter().enumerate().skip(ncaps) {
            let v = f.var(k as Reg, t);
            let ct = f.cx.types.c(t);
            let _ = write!(params, ", {ct} {v}");
        }
        let sig = match &head {
            Head::Fn(name, takes_m) => {
                let m = if *takes_m { ", uint8_t m" } else { "" };
                if let Some(k) = mask {
                    let _ = writeln!(f.prologue, "    const uint8_t m = {k};");
                }
                format!("{rc} {name}(uint32_t d{m}{params})")
            }
            Head::Lambda(name, q, fixed) => {
                let _ = writeln!(f.prologue, "    (void)self_; (void)site;");
                if *fixed {
                    let _ = writeln!(
                        f.prologue,
                        "    if (UNLIKELY(self_->mask & ~m)) drc_fx_fail(site, \"this function value\", (unsigned)(self_->mask & ~m));\n    m = self_->mask;"
                    );
                }
                let _ = writeln!(
                    f.prologue,
                    "    if (UNLIKELY(d >= DRC_MAX_DEPTH)) drc_deep_fail(site, \"this function value\");\n    d = d + 1;\n    DRC_HOLE();"
                );
                if ncaps > 0 {
                    let _ = writeln!(f.prologue, "    {name}_t *c_ = ({name}_t *)(void *)self_;");
                    for (k, t) in ptys.iter().enumerate().take(ncaps) {
                        let v = f.var(k as Reg, t);
                        let ct = f.cx.types.c(t);
                        let _ = writeln!(f.prologue, "    {ct} {v} = c_->c{k};");
                    }
                }
                format!(
                    "{rc} {name}(uint32_t d, uint8_t m, const DSite *site, Q{q} *self_{params})"
                )
            }
        };
        f.body(it)?;
        Ok((sig, f.out))
    }
}

/// The type parameters of an instance of a generic function, and their types, by name.
type Sub = Vec<(String, Ty)>;

/// What a C function of the program is (0.9.7): see `Cx::units`.
#[derive(Clone)]
enum Work {
    /// A function of the program, or an instance of a generic one (`sub`).
    Fn { idx: usize, sub: Sub },
    /// The wrapper that calls the function `idx` as a function value: it makes the checks
    /// that a direct call makes at the call site, at the site its caller passes.
    Wrap { idx: usize, unit: usize },
    /// A function literal of the function type `qty`, which captures values of `caps`.
    Lambda {
        lambda: Arc<Lambda>,
        code: Arc<Chunk>,
        caps: Vec<Ty>,
        sub: Sub,
        qty: Ty,
    },
    /// The `k`th `requires` (or `ensures`) of an instance of the function `idx`: a function
    /// of its parameters (and `result`) to Bool.
    Contract {
        idx: usize,
        sub: Sub,
        ensures: bool,
        k: usize,
    },
}

/// A C function to emit.
struct Unit {
    work: Work,
    name: String,
    /// What it is, for the comment above it.
    what: String,
    ps: Vec<Ty>,
    ret: Ty,
    /// Whether it takes the running effects as `m`: a function with an effect variable in
    /// its `uses`.
    poly: bool,
}

/// The effects as the bits of a mask (`drc_fx_names` in `native_rt.h`): in sorted order.
const FX_BITS: [&str; 5] = ["Clock", "Env", "File", "Io", "Net"];

fn fx_mask<'s>(names: impl IntoIterator<Item = &'s str>) -> u8 {
    let mut m = 0;
    for n in names {
        if let Some(k) = FX_BITS.iter().position(|b| *b == n) {
            m |= 1 << k;
        }
    }
    m
}

/// The effects that `f` declares, as a mask, leaving out effect variables.
fn declared_mask(f: &FnDecl) -> u8 {
    fx_mask(
        f.uses
            .iter()
            .map(|(u, _)| u.as_str())
            .filter(|u| !crate::builtins::is_effect_var(u)),
    )
}

fn submap(sub: &Sub) -> HashMap<String, Ty> {
    sub.iter().cloned().collect()
}

/// A checker's type as a native type, with the type parameters in `sub`.
fn ty_of_checked(t: &crate::types::Type, sub: &HashMap<String, Ty>) -> Result<Ty, String> {
    use crate::types::Type as T;
    let b = |t: &T| ty_of_checked(t, sub).map(Box::new);
    Ok(match t {
        T::Int => Ty::Int,
        T::Float => Ty::Float,
        T::Bool => Ty::Bool,
        T::Str => Ty::Str,
        T::Unit | T::Unknown | T::Var(_) | T::Never => Ty::Unit,
        T::BigInt => Ty::Big,
        T::List(x) => Ty::List(b(x)?),
        T::Heap(x) => Ty::Heap(b(x)?),
        T::Map(k, v, h) => Ty::Map(b(k)?, b(v)?, *h),
        T::Option(x) => Ty::Opt(b(x)?),
        T::Result(o, e) => Ty::Res(b(o)?, b(e)?),
        T::Tuple(ts) => Ty::Tup(
            ts.iter()
                .map(|t| ty_of_checked(t, sub))
                .collect::<Result<_, _>>()?,
        ),
        T::Fn(ps, r, _) => Ty::Fn(
            ps.iter()
                .map(|t| ty_of_checked(t, sub))
                .collect::<Result<_, _>>()?,
            b(r)?,
        ),
        T::Record(n, args) if args.is_empty() => Ty::Rec(n.clone()),
        T::Enum(n, args) if args.is_empty() => Ty::Enum(n.clone()),
        T::Param(n) => match sub.get(n) {
            Some(t) => t.clone(),
            None => return Err(format!("the type parameter `{n}` here")),
        },
        other => return Err(format!("the type {other:?}")),
    })
}

impl<'d> Cx<'d> {
    /// The unit of the function `idx` (with the type parameters `sub`), made on first use.
    fn unit_fn(&mut self, idx: usize, sub: Sub, _at: Span) -> Result<usize, Diag> {
        let key = format!("f{idx}{sub:?}");
        if let Some(&u) = self.unit_ids.get(&key) {
            return Ok(u);
        }
        let f = &self.prog.fns[idx];
        let (ps, ret) = nt::signature_in(self.prog, self.decls, f, &submap(&sub))
            .map_err(|(w, at)| refuse(w, at))?;
        let n = self.units.len();
        let (name, what) = if sub.is_empty() {
            (format!("drc_f{idx}"), format!("fn {}", f.name))
        } else {
            let args: Vec<String> = sub.iter().map(|(p, t)| format!("{p} = {t}")).collect();
            (
                format!("drc_f{idx}_{n}"),
                format!("fn {}, with {}", f.name, args.join(", ")),
            )
        };
        let poly = f
            .uses
            .iter()
            .any(|(u, _)| crate::builtins::is_effect_var(u));
        self.units.push(Unit {
            work: Work::Fn { idx, sub },
            name,
            what,
            ps,
            ret,
            poly,
        });
        self.unit_ids.insert(key, n);
        Ok(n)
    }

    /// The wrapper that calls the function `idx` as a function value.
    fn unit_wrap(&mut self, idx: usize, at: Span) -> Result<usize, Diag> {
        let key = format!("w{idx}");
        if let Some(&u) = self.unit_ids.get(&key) {
            return Ok(u);
        }
        let unit = self.unit_fn(idx, vec![], at)?;
        let n = self.units.len();
        let (ps, ret) = (self.units[unit].ps.clone(), self.units[unit].ret.clone());
        self.units.push(Unit {
            work: Work::Wrap { idx, unit },
            name: format!("drc_w{idx}"),
            what: format!("fn {} as a value", self.prog.fns[idx].name),
            ps,
            ret,
            poly: false,
        });
        self.unit_ids.insert(key, n);
        Ok(n)
    }

    /// A contract of an instance of the function `idx`.
    fn unit_contract(&mut self, idx: usize, sub: &Sub, ensures: bool, k: usize) -> usize {
        let key = format!("c{idx}{sub:?}{ensures}{k}");
        if let Some(&u) = self.unit_ids.get(&key) {
            return u;
        }
        let f = self.unit_fn(idx, sub.clone(), Span::default());
        let n = self.units.len();
        let (mut ps, ret) = match f {
            Ok(u) => (self.units[u].ps.clone(), self.units[u].ret.clone()),
            Err(_) => (vec![], Ty::Unit),
        };
        if ensures {
            ps.push(ret);
        }
        let kind = if ensures { "ensures" } else { "requires" };
        self.units.push(Unit {
            work: Work::Contract {
                idx,
                sub: sub.clone(),
                ensures,
                k,
            },
            name: format!("drc_c{n}"),
            what: format!("{kind} {} of fn {}", k + 1, self.prog.fns[idx].name),
            ps,
            ret: Ty::Bool,
            poly: false,
        });
        self.unit_ids.insert(key, n);
        n
    }

    /// A function literal, compiled once for each type of what it captures.
    fn unit_lambda(
        &mut self,
        lambda: &Arc<Lambda>,
        code: &Arc<Chunk>,
        caps: Vec<Ty>,
        sub: &Sub,
        qty: Ty,
    ) -> usize {
        let key = format!("l{:?}{caps:?}{sub:?}", lambda.at);
        if let Some(&u) = self.unit_ids.get(&key) {
            return u;
        }
        let n = self.units.len();
        let (ps, ret) = match &qty {
            Ty::Fn(ps, r) => (ps.clone(), (**r).clone()),
            _ => (vec![], Ty::Unit),
        };
        let (line, col) = self.file.line_col(lambda.at);
        self.units.push(Unit {
            work: Work::Lambda {
                lambda: lambda.clone(),
                code: code.clone(),
                caps,
                sub: sub.clone(),
                qty,
            },
            name: format!("drc_l{n}"),
            what: format!("the function literal at {line}:{col}"),
            ps,
            ret,
            poly: false,
        });
        self.unit_ids.insert(key, n);
        n
    }

    /// A call site, for the failures that the callee of a function value reports there.
    fn site(&mut self, at: Span) -> String {
        if let Some(s) = self.sites.get(&at) {
            return s.clone();
        }
        let d = Diag::error("R000", HOLE, at);
        let t = render_human(&d, self.file);
        let loc = t.split_once(HOLE).map_or("", |(_, l)| l).to_string();
        let (line, _) = self.file.line_col(at);
        let pad = " ".repeat(line.to_string().len());
        let (l, p) = (self.text(loc), self.text(pad));
        let k = format!("S{}", self.sites.len());
        let _ = writeln!(self.consts, "static const DSite {k} = {{{l}, {p}}};");
        self.sites.insert(at, k.clone());
        k
    }

    /// The C signature and body of the unit `k`.
    fn emit_unit(&mut self, it: &mut Interp<'_>, k: usize) -> Result<(String, String), Diag> {
        let u = &self.units[k];
        let (name, ps, ret, poly) = (u.name.clone(), u.ps.clone(), u.ret.clone(), u.poly);
        match u.work.clone() {
            Work::Fn { idx, sub } => {
                let decl = &self.prog.fns[idx];
                let (code, _) = lower::lower_fn(it, decl);
                let code = code.map_err(|why| {
                    refuse(
                        format!("this function (it cannot be lowered: {why})"),
                        decl.at,
                    )
                })?;
                let mask = if poly {
                    None
                } else {
                    Some(declared_mask(decl))
                };
                let ensures = !decl.ensures.is_empty() && !self.release;
                self.function(
                    it,
                    Spec {
                        c: &code,
                        home: decl.at,
                        discard: decl.ret.is_none(),
                        ptys: ps,
                        ncaps: 0,
                        ret,
                        sub,
                        mask,
                        head: Head::Fn(name, poly),
                        ensures: ensures.then_some(idx),
                        frame: Some(decl.name.clone()),
                    },
                )
            }
            Work::Lambda {
                lambda,
                code,
                caps,
                sub,
                qty,
            } => {
                let mut ptys = caps.clone();
                ptys.extend(ps);
                let q = self.types.id(&qty);
                self.function(
                    it,
                    Spec {
                        c: &code,
                        home: lambda.at,
                        discard: false,
                        ptys,
                        ncaps: caps.len(),
                        ret,
                        sub,
                        mask: None,
                        head: Head::Lambda(name, q, !lambda.uses.is_empty()),
                        ensures: None,
                        frame: None,
                    },
                )
            }
            Work::Contract {
                idx,
                sub,
                ensures,
                k,
            } => {
                let f = &self.prog.fns[idx];
                let c = if ensures {
                    &f.ensures[k]
                } else {
                    &f.requires[k]
                };
                let mut params = f.params.clone();
                if ensures {
                    params.push(Param {
                        name: "result".into(),
                        ty: f.ret.clone().unwrap_or(TypeRef {
                            name: "Unit".into(),
                            args: vec![],
                            uses: vec![],
                            at: f.at,
                        }),
                        at: f.at,
                    });
                }
                let decl = FnDecl {
                    is_pub: false,
                    name: f.name.clone(),
                    type_params: f.type_params.clone(),
                    params,
                    ret: Some(TypeRef {
                        name: "Bool".into(),
                        args: vec![],
                        uses: vec![],
                        at: c.expr.at,
                    }),
                    uses: vec![],
                    requires: vec![],
                    ensures: vec![],
                    body: vec![Stmt::Expr(c.expr.clone())],
                    at: c.expr.at,
                    uses_at: c.expr.at,
                    intrinsic: false,
                };
                let (code, _) = lower::lower_fn(it, &decl);
                let code = code.map_err(|why| {
                    refuse(
                        format!("this contract (it cannot be lowered: {why})"),
                        c.expr.at,
                    )
                })?;
                self.function(
                    it,
                    Spec {
                        c: &code,
                        home: c.expr.at,
                        discard: false,
                        ptys: ps,
                        ncaps: 0,
                        ret,
                        sub,
                        mask: Some(0),
                        head: Head::Fn(name, false),
                        ensures: None,
                        frame: None,
                    },
                )
            }
            Work::Wrap { idx, unit } => self.wrapper(idx, unit, &name, &ps, &ret),
        }
    }

    /// The wrapper `name` that calls the unit `unit` (the function `idx`) as a function value.
    fn wrapper(
        &mut self,
        idx: usize,
        unit: usize,
        name: &str,
        ps: &[Ty],
        ret: &Ty,
    ) -> Result<(String, String), Diag> {
        let f = &self.prog.fns[idx];
        let qty = Ty::Fn(ps.to_vec(), Box::new(ret.clone()));
        let q = self.types.id(&qty);
        let rc = self.types.c(ret);
        let mut sig = format!("{rc} {name}(uint32_t d, uint8_t m, const DSite *site, Q{q} *self_");
        let mut args = vec![];
        for (k, t) in ps.iter().enumerate() {
            let ct = self.types.c(t);
            let _ = write!(sig, ", {ct} a{k}");
            args.push((format!("a{k}"), t.clone()));
        }
        sig.push(')');
        let mut b = String::from("    (void)self_;\n");
        let callee = self.units[unit].name.clone();
        let poly = self.units[unit].poly;
        let e = self
            .call_effects(f, &args, "m", &mut b)
            .map_err(|w| refuse(w, f.at))?;
        let checks = self.call_checks(idx, &vec![], &args, "site", &e, "m");
        b.push_str(&checks);
        let mut list = String::from("d + 1");
        if poly {
            list.push_str(", e_");
        }
        for (a, _) in &args {
            let _ = write!(list, ", {a}");
        }
        let rc = self.types.c(ret);
        let _ = writeln!(
            b,
            "    {rc} r_ = {callee}({list});\n    drc_sh[d + 1].fn = NULL;\n    return r_;"
        );
        Ok((sig, b))
    }

    /// The effects of a call of `f` with `args`, as a C expression: what `f` declares, and
    /// for an effect variable, what the function values passed in may use (the VM's
    /// `variable_effects`); `m` is the caller's. Statements it needs go to `out`.
    fn call_effects(
        &mut self,
        f: &FnDecl,
        args: &[(String, Ty)],
        m: &str,
        out: &mut String,
    ) -> Result<String, String> {
        let fixed = declared_mask(f);
        let vars: Vec<&str> = f
            .uses
            .iter()
            .map(|(u, _)| u.as_str())
            .filter(|u| crate::builtins::is_effect_var(u))
            .collect();
        if vars.is_empty() {
            return Ok(format!("{fixed}"));
        }
        let _ = writeln!(out, "    uint8_t e_ = {fixed};");
        for (p, (a, t)) in f.params.iter().zip(args) {
            if !vars.iter().any(|u| super::fn_type_vars_contain(&p.ty, u)) {
                continue;
            }
            match t {
                Ty::Fn(..) => {
                    let _ = writeln!(out, "    e_ |= {a}->inherit ? {m} : {a}->mask;");
                }
                Ty::List(x) if matches!(**x, Ty::Fn(..)) => {
                    let _ = writeln!(
                        out,
                        "    for (int64_t k_ = 0; k_ < {a}->len; k_++) e_ |= {a}->d[k_]->inherit ? {m} : {a}->d[k_]->mask;"
                    );
                }
                Ty::Opt(x) if matches!(**x, Ty::Fn(..)) => {
                    let _ = writeln!(
                        out,
                        "    if ({a}.some) e_ |= {a}.v->inherit ? {m} : {a}.v->mask;"
                    );
                }
                _ if !has_fn(t, self.decls, &mut vec![]) => {}
                _ => {
                    return Err(format!(
                        "a call of `{}`, whose effects come from the function values inside a {t}",
                        f.name
                    ));
                }
            }
        }
        Ok("e_".into())
    }

    /// The checks a call of the function `idx` makes before its body runs, in the VM's
    /// order: `requires` (R001), the effects `e` against the caller's `m` (R012), then the
    /// depth (R009); `site` is a C pointer to the call site.
    fn call_checks(
        &mut self,
        idx: usize,
        sub: &Sub,
        args: &[(String, Ty)],
        site: &str,
        e: &str,
        m: &str,
    ) -> String {
        let f = &self.prog.fns[idx];
        let mut b = String::new();
        let checked = !self.release || f.is_pub;
        if checked {
            for k in 0..f.requires.len() {
                let u = self.unit_contract(idx, sub, false, k);
                let cname = self.units[u].name.clone();
                let mut list = String::from("d");
                for (a, _) in args {
                    let _ = write!(list, ", {a}");
                }
                let msg = self.text(format!(
                    "contract broken: `{}` requires `{}`",
                    f.name, f.requires[k].text
                ));
                let (notes, nn) =
                    self.called_with(f, args, "the caller broke this precondition", None);
                let failed = self.contract_failed(f, "requires", &f.requires[k].text, args, None);
                let _ = writeln!(
                    b,
                    "    {{ DCx cx_; cx_.prev = drc_cx; if (!cx_.prev) drc_cx_fuel = DRC_CONTRACT_STEPS; drc_cx = &cx_; U ok_ = 0;\n      if (setjmp(cx_.jb) == 0) {{ ok_ = {cname}({list}); drc_cx = cx_.prev; }}\n      else {{ drc_cx = cx_.prev; drc_sh[d + 1].fn = NULL;{failed} drc_site_fail({site}, \"R001\", &m_, n_, nn_, fix_); }}\n      if (UNLIKELY(!ok_)) {{ DBuf m_ = {{0}}; drc_buf_c(&m_, {msg});{notes} drc_site_fail({site}, \"R001\", &m_, n_, {nn}, NULL); }} }}"
                );
            }
        }
        if e != "0" {
            let what = self.text(format!("`{}`", f.name));
            let _ = writeln!(
                b,
                "    if (UNLIKELY(({e}) & ~({m}))) drc_fx_fail({site}, {what}, (unsigned)(({e}) & ~({m})));"
            );
        }
        let what = self.text(format!("`{}`", f.name));
        let _ = writeln!(
            b,
            "    if (UNLIKELY(d >= DRC_MAX_DEPTH)) drc_deep_fail({site}, {what});\n    drc_step();\n    drc_sh[d].at = ({site})->loc;"
        );
        b
    }

    /// C that fills `m_`, `n_`, `nn_` and `fix_` for a contract of `f` that could not be
    /// checked (decision 4A): the interpreter's `contract_failed`, with what stopped it from
    /// `drc_cx_text` or `drc_cx_steps`; `result` is the returned value, for `ensures`.
    fn contract_failed(
        &mut self,
        f: &FnDecl,
        kind: &str,
        text: &str,
        args: &[(String, Ty)],
        result: Option<(&str, &Ty)>,
    ) -> String {
        let err = self.text(format!(
            "contract failed: `{}` {kind} `{text}`, but the contract itself stopped with an error",
            f.name
        ));
        let steps = self.text(format!(
            "contract failed: `{}` {kind} `{text}`, but the contract itself did not finish within {CONTRACT_STEPS} steps",
            f.name
        ));
        let steps_note = self.text(
            "a step is a call of a function of the program or a loop iteration, counted over everything the contract runs".to_string(),
        );
        let err_fix = self.text("a contract must give `true` or `false` for every argument: guard the part that can fail, as in `d != 0 and n / d > 1`".to_string());
        let steps_fix = self.text(
            "make sure the contract, and every function it calls, finishes quickly".to_string(),
        );
        let mut c = format!(
            " DBuf m_ = {{0}}; drc_buf_c(&m_, drc_cx_steps ? {steps} : {err}); DBuf n_[3] = {{{{0}}, {{0}}, {{0}}}}; int nn_ = 1; drc_cx_note(&n_[0], {steps_note}); const char *fix_ = drc_cx_steps ? {steps_fix} : {err_fix};"
        );
        if let Some((v, ty)) = result {
            let r = self.types.f("repr", ty);
            let _ = write!(
                c,
                " drc_buf_c(&n_[nn_], \"the function returned \"); {r}(&n_[nn_], {v}); nn_++;"
            );
        }
        if !args.is_empty() {
            let _ = write!(c, " drc_buf_c(&n_[nn_], \"called with \");");
            for (k, (p, (a, t))) in f.params.iter().zip(args).enumerate() {
                let sep = if k == 0 { "" } else { ", " };
                let l = self.text(format!("{sep}{} = ", p.name));
                let r = self.types.f("repr", t);
                let _ = write!(c, " drc_buf_c(&n_[nn_], {l}); {r}(&n_[nn_], {a});");
            }
            c.push_str(" nn_++;");
        }
        c
    }

    /// The notes of a broken contract, as C that fills `DBuf n_[2]`: `first`, then (with
    /// arguments) "called with a = 1, b = 2"; `first_value` is appended to `first`.
    fn called_with(
        &mut self,
        f: &FnDecl,
        args: &[(String, Ty)],
        first: &str,
        first_value: Option<(&str, &Ty)>,
    ) -> (String, usize) {
        let mut c = String::from(" DBuf n_[2] = {{0}, {0}};");
        let t = self.text(first.to_string());
        let _ = write!(c, " drc_buf_c(&n_[0], {t});");
        if let Some((v, ty)) = first_value {
            let r = self.types.f("repr", ty);
            let _ = write!(c, " {r}(&n_[0], {v});");
        }
        if args.is_empty() {
            return (c, 1);
        }
        let _ = write!(c, " drc_buf_c(&n_[1], \"called with \");");
        for (k, (p, (a, t))) in f.params.iter().zip(args).enumerate() {
            let sep = if k == 0 { "" } else { ", " };
            let l = self.text(format!("{sep}{} = ", p.name));
            let r = self.types.f("repr", t);
            let _ = write!(c, " drc_buf_c(&n_[1], {l}); {r}(&n_[1], {a});");
        }
        (c, 2)
    }
}

/// A key of the type of `t`, to ask the interpreter for the diagnostic of a missing key.
fn key_probe(t: &Ty) -> Option<Value> {
    Some(match t {
        Ty::Int => Value::Int(0),
        Ty::Str => Value::Str(crate::interp::Text::from(String::new())),
        Ty::Bool => Value::Bool(false),
        Ty::Big => Value::Big(Arc::new(crate::bigint::BigInt::from_i64(0))),
        _ => return None,
    })
}

/// Whether values of type `t` can be ordered as the VM orders them (`compare`): numbers,
/// strings, Bools and BigInts, and lists, tuples and records of them. The VM cannot order the
/// others (an Option, an enum, a map...), and `sort` of them fails there.
fn comparable(t: &Ty, d: &Decls, seen: &mut Vec<String>) -> bool {
    match t {
        Ty::Int | Ty::Float | Ty::Str | Ty::Bool | Ty::Big => true,
        Ty::List(x) => comparable(x, d, seen),
        Ty::Tup(ts) => ts.iter().all(|t| comparable(t, d, seen)),
        Ty::Rec(n) => {
            if seen.contains(n) {
                return true;
            }
            seen.push(n.clone());
            d.recs
                .get(n)
                .is_some_and(|fs| fs.iter().all(|(_, t)| comparable(t, d, seen)))
        }
        _ => false,
    }
}

/// Whether a value of type `t` may hold a function value.
fn has_fn(t: &Ty, d: &Decls, seen: &mut Vec<String>) -> bool {
    match t {
        Ty::Fn(..) => true,
        Ty::List(x) | Ty::Opt(x) | Ty::Heap(x) => has_fn(x, d, seen),
        Ty::Res(a, b) | Ty::Map(a, b, _) => has_fn(a, d, seen) || has_fn(b, d, seen),
        Ty::Tup(ts) => ts.iter().any(|t| has_fn(t, d, seen)),
        Ty::Rec(n) | Ty::Enum(n) => {
            if seen.contains(n) {
                return false;
            }
            seen.push(n.clone());
            let parts: Vec<Ty> = match d.recs.get(n) {
                Some(fs) => fs.iter().map(|(_, t)| t.clone()).collect(),
                None => d
                    .enums
                    .get(n)
                    .map(|vs| vs.iter().flat_map(|(_, f)| f.iter().cloned()).collect())
                    .unwrap_or_default(),
            };
            parts.iter().any(|t| has_fn(t, d, seen))
        }
        _ => false,
    }
}

/// How a unit's C function begins (`Spec::head`).
enum Head {
    /// `R name(uint32_t d[, uint8_t m], params)`: the flag says whether it takes `m`.
    Fn(String, bool),
    /// `R name(uint32_t d, uint8_t m, const DSite *site, QN *self_, params)`, a function
    /// literal of the function type `QN`; the flag says whether it declares its effects.
    Lambda(String, usize, bool),
}

/// What `Cx::function` compiles.
struct Spec<'a> {
    c: &'a Chunk,
    home: Span,
    /// `-> T` left out: a return gives Unit.
    discard: bool,
    /// The parameters' types; for a function literal, what it captures first.
    ptys: Vec<Ty>,
    ncaps: usize,
    ret: Ty,
    sub: Sub,
    /// The running effects, when they are known when it is built; else they are `m`.
    mask: Option<u8>,
    head: Head,
    /// The function whose `ensures` are checked before it returns.
    ensures: Option<usize>,
    /// The name of the function of the program this is, which then has a frame on the
    /// shadow call stack (0.9.25); None for a function literal, a wrapper or a contract,
    /// which have none on the VM either.
    frame: Option<String>,
}

/// One function being emitted.
struct Fn<'a, 'd> {
    cx: &'a mut Cx<'d>,
    c: &'a Chunk,
    /// Where the function is, for an instruction with no place of its own.
    home: Span,
    /// `-> T` left out: a return gives Unit.
    discard: bool,
    uf: Uf,
    info: nt::Info,
    ret: Ty,
    nparams: usize,
    ptys: Vec<Ty>,
    read: HashMap<(usize, Reg), Ty>,
    write: HashMap<(usize, Reg), Ty>,
    /// The C variables: one for each register and type it holds.
    vars: BTreeMap<(Reg, Ty), String>,
    out: String,
    tmp: usize,
    /// Copies left out, because the call that uses the copy borrows the variable itself.
    elided: HashSet<usize>,
    /// The `for` loops (by their `ForPrep`) that walk a string itself, with no list: over a
    /// Str, or over a `.chars()` or `.split(sep)` that only the loop uses (by the method's
    /// instruction, in `walk_methods`). The loop's state holds the string (and the
    /// separator) and a byte offset.
    walks: HashMap<usize, (Walk, Option<usize>)>,
    walk_methods: HashMap<usize, usize>,
    /// The reads that use a Str literal itself (`find_lits`), and the `Const` instructions
    /// left out for them.
    lit_reads: HashMap<(usize, Reg), String>,
    lit_consts: HashSet<usize>,
    /// For a call and an argument register: the variable passed instead.
    alias: HashMap<(usize, Reg), Reg>,
    /// The types of the type parameters, in an instance of a generic function.
    sub: Sub,
    sub_map: HashMap<String, Ty>,
    /// The running effects, when they are known when it is built; else they are `m`.
    mask: Option<u8>,
    /// The type variables made for an instruction, made once (a generic callee's type
    /// parameters, by name, and the types it instantiates).
    nodes: HashMap<usize, HashMap<String, usize>>,
    /// C that comes first in the body.
    prologue: String,
    /// A function literal: it takes a depth on the shadow call stack with no frame of its own
    /// (`DRC_HOLE`), and clears it as it returns. A function of the program's frame is
    /// cleared by its caller, after the call (`native_rt.h`, DRC_PUSH).
    lambda: bool,
    /// The function whose `ensures` are checked before it returns.
    ensures: Option<usize>,
}

/// How a `for` loop walks a string (`Fn::walks`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Walk {
    Chars,
    Split,
}

/// Why an instruction's types are not known yet, or are wrong.
enum Stuck {
    Wait,
    No(String),
}

impl<'d> Fn<'_, 'd> {
    fn at(&self, i: usize) -> Span {
        span_of(&self.c.ops[i]).unwrap_or(self.home)
    }

    fn rn(&self, i: usize, r: Reg) -> usize {
        self.info.read[&(i, r)]
    }

    fn wn(&self, i: usize, r: Reg) -> usize {
        self.info.write[&(i, r)]
    }

    fn fit(&mut self, a: usize, b: usize) -> Result<(), Stuck> {
        if self.uf.unify(a, b) {
            Ok(())
        } else {
            Err(Stuck::No(
                "values whose types the native backend could not follow".into(),
            ))
        }
    }

    fn fit_ty(&mut self, a: usize, t: &Ty) -> Result<(), Stuck> {
        let b = self.uf.of(t);
        self.fit(a, b)
    }

    fn shape(&mut self, x: usize) -> Result<Shape, Stuck> {
        self.uf.shape(x).ok_or(Stuck::Wait)
    }

    // ---------- types ----------

    /// Relates the types of every instruction's operands and results, until nothing changes.
    fn solve(&mut self) -> Result<(), Diag> {
        let mut pending: Vec<usize> = (0..self.c.ops.len())
            .filter(|&i| self.info.reached[i])
            .collect();
        loop {
            let before = (self.uf.joins, pending.len());
            let mut still = vec![];
            for &i in &pending {
                match self.constrain(i) {
                    Ok(()) => {}
                    Err(Stuck::Wait) => still.push(i),
                    Err(Stuck::No(what)) => return Err(refuse(what, self.at(i))),
                }
            }
            if still.is_empty() {
                return Ok(());
            }
            if (self.uf.joins, still.len()) == before {
                let i = still[0];
                return Err(refuse(
                    format!(
                        "this operation (`{}`: the native backend could not tell the type of its operand)",
                        op_name(&self.c.ops[i])
                    ),
                    self.at(i),
                ));
            }
            pending = still;
        }
    }

    fn constrain(&mut self, i: usize) -> Result<(), Stuck> {
        let c = self.c;
        let d = self.cx.decls;
        let op = &c.ops[i];
        match *op {
            Op::Unit { dst } => self.fit_ty(self.wn(i, dst), &Ty::Unit),
            Op::Int { dst, .. } => self.fit_ty(self.wn(i, dst), &Ty::Int),
            Op::Const { dst, k } => match nt::const_ty(&c.consts[k as usize], &mut self.uf, d) {
                Some(t) => self.fit(self.wn(i, dst), t),
                None => Err(Stuck::No(format!(
                    "a constant of type {}",
                    c.consts[k as usize].type_name()
                ))),
            },
            Op::Copy { dst, src } | Op::Move { dst, src } => {
                self.fit(self.wn(i, dst), self.rn(i, src))
            }
            Op::Clear { .. } | Op::Jump { .. } | Op::Spend => Ok(()),
            Op::Bin {
                op: o, dst, a, b, ..
            } => {
                self.fit(self.rn(i, a), self.rn(i, b))?;
                if comparison(o) {
                    self.fit_ty(self.wn(i, dst), &Ty::Bool)
                } else {
                    self.fit(self.wn(i, dst), self.rn(i, a))
                }
            }
            Op::BinK { op: o, dst, a, .. } => {
                self.fit_ty(self.rn(i, a), &Ty::Int)?;
                let t = if comparison(o) { Ty::Bool } else { Ty::Int };
                self.fit_ty(self.wn(i, dst), &t)
            }
            Op::Branch { cond, .. } => self.fit_ty(self.rn(i, cond), &Ty::Bool),
            Op::CmpBranch { a, b, .. } => self.fit(self.rn(i, a), self.rn(i, b)),
            Op::CmpBranchK { a, .. } => self.fit_ty(self.rn(i, a), &Ty::Int),
            Op::Logic { src, dst, .. } => {
                self.fit_ty(self.rn(i, src), &Ty::Bool)?;
                self.fit_ty(self.wn(i, dst), &Ty::Bool)
            }
            Op::LogicEnd { src, dst, .. } | Op::Not { src, dst, .. } => {
                self.fit_ty(self.rn(i, src), &Ty::Bool)?;
                self.fit_ty(self.wn(i, dst), &Ty::Bool)
            }
            Op::Neg { dst, src, .. } => self.fit(self.wn(i, dst), self.rn(i, src)),
            Op::Call {
                f, args, n, dst, ..
            } => {
                let prog = self.cx.prog;
                let decl = &prog.fns[f as usize];
                if decl.params.len() != n as usize {
                    return Err(Stuck::No("this call".into()));
                }
                // A generic callee: a type variable for each type parameter, made once.
                let tv = match self.nodes.get(&i) {
                    Some(tv) => tv.clone(),
                    None => {
                        let tv: HashMap<String, usize> = decl
                            .type_params
                            .iter()
                            .map(|p| (p.name.clone(), self.uf.fresh()))
                            .collect();
                        self.nodes.insert(i, tv.clone());
                        tv
                    }
                };
                for (k, p) in decl.params.iter().enumerate() {
                    let x = self.uf.of_ref(prog, d, &p.ty, &tv).map_err(Stuck::No)?;
                    self.fit(self.rn(i, args + k as u32), x)?;
                }
                let r = match &decl.ret {
                    Some(t) => self.uf.of_ref(prog, d, t, &tv).map_err(Stuck::No)?,
                    None => self.uf.of(&Ty::Unit),
                };
                self.fit(self.wn(i, dst), r)
            }
            Op::CallLocal {
                callee,
                args,
                n,
                dst,
                ..
            }
            | Op::Apply {
                callee,
                args,
                n,
                dst,
                ..
            } => match self.shape(self.rn(i, callee))? {
                Shape::Fn(ps, r) if ps.len() == n as usize => {
                    for (k, p) in ps.iter().enumerate() {
                        self.fit(self.rn(i, args + k as u32), *p)?;
                    }
                    self.fit(self.wn(i, dst), r)
                }
                _ => Err(Stuck::No("a call of a value of this type".into())),
            },
            Op::NamedFn { dst, name } => {
                let prog = self.cx.prog;
                let n = &c.names[name as usize];
                let Some(decl) = prog.fns.iter().find(|f| f.name == *n) else {
                    return Err(Stuck::No(format!("the function `{n}` used as a value")));
                };
                let (ps, ret) = nt::signature(prog, d, decl).map_err(|(w, _)| Stuck::No(w))?;
                self.fit_ty(self.wn(i, dst), &Ty::Fn(ps, Box::new(ret)))
            }
            Op::Closure { dst, l } => {
                let li = &c.lambdas[l as usize];
                let Some(t) = self.cx.lambda_types.get(&li.lambda.at) else {
                    return Err(Stuck::No("this function literal".into()));
                };
                let t = ty_of_checked(t, &self.sub_map).map_err(Stuck::No)?;
                self.fit_ty(self.wn(i, dst), &t)
            }
            Op::CallBuiltin {
                name, args, n, dst, ..
            } => {
                let w = self.wn(i, dst);
                match (c.names[name as usize].as_str(), n) {
                    ("print" | "eprint", 1) => self.fit_ty(w, &Ty::Unit),
                    ("min" | "max", 2) => {
                        self.fit(self.rn(i, args), self.rn(i, args + 1))?;
                        self.fit(w, self.rn(i, args))
                    }
                    ("range", 2) => {
                        self.fit_ty(self.rn(i, args), &Ty::Int)?;
                        self.fit_ty(self.rn(i, args + 1), &Ty::Int)?;
                        self.fit_ty(w, &Ty::List(Box::new(Ty::Int)))
                    }
                    ("from_code", 1) => {
                        self.fit_ty(self.rn(i, args), &Ty::Int)?;
                        self.fit_ty(w, &Ty::Str)
                    }
                    ("__r701", 1) => {
                        self.fit_ty(self.rn(i, args), &Ty::Str)?;
                        self.fit_ty(w, &Ty::Unit)
                    }
                    ("big", 1) => {
                        self.fit_ty(self.rn(i, args), &Ty::Int)?;
                        self.fit_ty(w, &Ty::Big)
                    }
                    ("Map" | crate::types::HASHMAP, 0) => {
                        let (k, v) = (self.uf.fresh(), self.uf.fresh());
                        let hashed = c.names[name as usize] == crate::types::HASHMAP;
                        let m = self.uf.map(k, v, hashed);
                        self.fit(w, m)
                    }
                    ("Heap", 0) => {
                        let x = self.uf.fresh();
                        let h = self.uf.heap(x);
                        self.fit(w, h)
                    }
                    ("args", 0) => self.fit_ty(w, &Ty::List(Box::new(Ty::Str))),
                    ("cwd", 0) => self.fit_ty(w, &Ty::Str),
                    ("read_line", 0) => self.fit_ty(w, &Ty::Opt(Box::new(Ty::Str))),
                    ("read_stdin", 0) => {
                        self.fit_ty(w, &Ty::Res(Box::new(Ty::Str), Box::new(Ty::Str)))
                    }
                    ("env_vars", 0) => {
                        self.fit_ty(w, &Ty::Map(Box::new(Ty::Str), Box::new(Ty::Str), false))
                    }
                    // `exit` gives no value (`Never`): its register takes the type it is used at.
                    ("exit", 1) => self.fit_ty(self.rn(i, args), &Ty::Int),
                    (other, _) => Err(Stuck::No(format!("the built-in function `{other}`"))),
                }
            }
            Op::CallVariant {
                v, args, n, dst, ..
            } => {
                let var = &c.variants[v as usize];
                let Some((en, _, fields)) = d.variant(&var.name) else {
                    return Err(Stuck::No(format!("the enum variant `{}`", var.name)));
                };
                if fields.len() != n as usize {
                    return Err(Stuck::No(format!("the enum variant `{}`", var.name)));
                }
                let (en, fields) = (en.to_string(), fields.to_vec());
                for (k, t) in fields.iter().enumerate() {
                    self.fit_ty(self.rn(i, args + k as u32), t)?;
                }
                self.fit_ty(self.wn(i, dst), &Ty::Enum(en))
            }
            Op::Wrap { kind, dst, src } => {
                let s = self.rn(i, src);
                let t = match kind {
                    0 => {
                        let e = self.uf.fresh();
                        self.uf.res(s, e)
                    }
                    1 => {
                        let o = self.uf.fresh();
                        self.uf.res(o, s)
                    }
                    _ => self.uf.opt(s),
                };
                self.fit(self.wn(i, dst), t)
            }
            Op::Method {
                name,
                recv,
                args,
                n,
                dst,
                ..
            } => {
                let name = c.names[name as usize].clone();
                let r = self.rn(i, recv);
                let shape = self.shape(r)?;
                let a: Vec<usize> = (0..n).map(|k| self.rn(i, args + k)).collect();
                let w = self.wn(i, dst);
                self.method_types(&name, shape, &a, w)
            }
            Op::MethodMut {
                name,
                path,
                args,
                n,
                dst,
                ..
            } => {
                let name = c.names[name as usize].clone();
                let slot = self.slot(i, path)?;
                let a: Vec<usize> = (0..n).map(|k| self.rn(i, args + k)).collect();
                let w = self.wn(i, dst);
                match (self.shape(slot)?, name.as_str(), a.len()) {
                    (Shape::Map(k, v, _), "insert", 2) => {
                        self.fit(a[0], k)?;
                        self.fit(a[1], v)?;
                        return self.fit_ty(w, &Ty::Unit);
                    }
                    (Shape::Map(k, v, _), "remove", 1) => {
                        self.fit(a[0], k)?;
                        let o = self.uf.opt(v);
                        return self.fit(w, o);
                    }
                    (Shape::Heap(x), "push", 1) => {
                        self.fit(a[0], x)?;
                        return self.fit_ty(w, &Ty::Unit);
                    }
                    (Shape::Heap(x), "pop", 0) => {
                        let o = self.uf.opt(x);
                        return self.fit(w, o);
                    }
                    (Shape::Map(..) | Shape::Heap(_), _, _) => {
                        return Err(Stuck::No(format!("the method `.{name}()` here")));
                    }
                    _ => {}
                }
                let e = self.uf.fresh();
                let l = self.uf.list(e);
                match (name.as_str(), a.len()) {
                    ("push", 1) => {
                        self.fit(slot, l)?;
                        self.fit(e, a[0])?;
                        self.fit_ty(w, &Ty::Unit)
                    }
                    ("pop", 0) => {
                        self.fit(slot, l)?;
                        let o = self.uf.opt(e);
                        self.fit(w, o)
                    }
                    ("insert", 2) => {
                        self.fit(slot, l)?;
                        self.fit_ty(a[0], &Ty::Int)?;
                        self.fit(e, a[1])?;
                        self.fit_ty(w, &Ty::Unit)
                    }
                    ("remove", 1) => {
                        self.fit(slot, l)?;
                        self.fit_ty(a[0], &Ty::Int)?;
                        self.fit(w, e)
                    }
                    _ => Err(Stuck::No(format!("the method `.{name}()` here"))),
                }
            }
            Op::Field { dst, src, name, .. } => {
                let s = self.rn(i, src);
                let t = self.field_node(s, &c.names[name as usize])?;
                self.fit(self.wn(i, dst), t)
            }
            Op::Index { dst, recv, idx, .. } => {
                let r = self.rn(i, recv);
                let shape = self.shape(r)?;
                if let Shape::Map(k, v, _) = shape {
                    self.fit(self.rn(i, idx), k)?;
                    return self.fit(self.wn(i, dst), v);
                }
                self.fit_ty(self.rn(i, idx), &Ty::Int)?;
                match shape {
                    Shape::List(e) => self.fit(self.wn(i, dst), e),
                    Shape::Str => self.fit_ty(self.wn(i, dst), &Ty::Str),
                    _ => Err(Stuck::No("indexing into a value of this type".into())),
                }
            }
            Op::Tuple { dst, args, n } => {
                let ks: Vec<usize> = (0..n).map(|k| self.rn(i, args + k)).collect();
                let t = self.uf.tup(ks);
                self.fit(self.wn(i, dst), t)
            }
            Op::List { dst, args, n } => {
                let e = self.uf.fresh();
                for k in 0..n {
                    self.fit(e, self.rn(i, args + k))?;
                }
                let l = self.uf.list(e);
                self.fit(self.wn(i, dst), l)
            }
            Op::Record { dst, rec, args } => {
                let r = &c.records[rec as usize];
                let Some(fs) = d.recs.get(&r.name) else {
                    return Err(Stuck::No(format!("the record type `{}`", r.name)));
                };
                let fs = fs.clone();
                for ((_, given), (_, t)) in r.fields.iter().zip(&fs) {
                    let Some(g) = given else {
                        return Err(Stuck::No("a record literal with a missing field".into()));
                    };
                    self.fit_ty(self.rn(i, args + g.0), t)?;
                }
                self.fit_ty(self.wn(i, dst), &Ty::Rec(r.name.clone()))
            }
            Op::Str { dst, .. } => self.fit_ty(self.wn(i, dst), &Ty::Str),
            Op::Try { dst, src, .. } => {
                let s = self.rn(i, src);
                match self.shape(s)? {
                    Shape::Res(o, e) => {
                        if let Ty::Res(_, re) = self.ret.clone() {
                            self.fit_ty(e, &re)?;
                        }
                        self.fit(self.wn(i, dst), o)
                    }
                    Shape::Opt(o) => self.fit(self.wn(i, dst), o),
                    _ => Err(Stuck::No("`?` on this value".into())),
                }
            }
            Op::Match {
                src, pat, binds, ..
            }
            | Op::LetMatch {
                src, pat, binds, ..
            } => {
                let s = self.rn(i, src);
                let mut bs = vec![];
                nt::pat_types(&c.pats[pat as usize], s, &mut self.uf, d, &mut bs)
                    .map_err(Stuck::No)?;
                for (k, b) in bs.into_iter().enumerate() {
                    self.fit(self.wn(i, binds + k as u32), b)?;
                }
                Ok(())
            }
            Op::NoMatch { .. } => Ok(()),
            Op::TypeCheck { src, ty, .. } => {
                let t = d
                    .ty_in(self.cx.prog, &c.types[ty as usize], &self.sub_map)
                    .map_err(|w| Stuck::No(format!("a variable of {w}")))?;
                self.fit_ty(self.rn(i, src), &t)
            }
            Op::AssignVar { dst, src, .. } => self.fit(self.wn(i, dst), self.rn(i, src)),
            Op::AssignPath { path, src, .. } => {
                let slot = self.slot(i, path)?;
                self.fit(slot, self.rn(i, src))
            }
            Op::Ret { src } => {
                if !self.discard {
                    let r = self.ret.clone();
                    self.fit_ty(self.rn(i, src), &r)
                } else {
                    Ok(())
                }
            }
            Op::ForPrep { src, state, .. } => {
                let s = self.rn(i, src);
                let st = self.wn(i, state);
                self.fit_ty(self.wn(i, state + 1), &Ty::Int)?;
                match self.shape(s)? {
                    Shape::List(_) => self.fit(st, s),
                    Shape::Str => self.fit_ty(st, &Ty::List(Box::new(Ty::Str))),
                    Shape::Map(k, _, _) => {
                        let l = self.uf.list(k);
                        self.fit(st, l)
                    }
                    _ => Err(Stuck::No("a `for` loop over a value of this type".into())),
                }
            }
            Op::ForNext { state, var, .. } => {
                let e = self.uf.fresh();
                let l = self.uf.list(e);
                self.fit(self.rn(i, state), l)?;
                self.fit_ty(self.rn(i, state + 1), &Ty::Int)?;
                self.fit_ty(self.wn(i, state + 1), &Ty::Int)?;
                self.fit(self.wn(i, var), e)
            }
            Op::RangePrep { a, b, state, .. } => {
                self.fit_ty(self.rn(i, a), &Ty::Int)?;
                self.fit_ty(self.rn(i, b), &Ty::Int)?;
                self.fit_ty(self.wn(i, state), &Ty::Int)?;
                self.fit_ty(self.wn(i, state + 1), &Ty::Int)
            }
            Op::RangeNext { state, var, .. } => {
                self.fit_ty(self.wn(i, state), &Ty::Int)?;
                self.fit_ty(self.wn(i, var), &Ty::Int)
            }
            ref other => Err(Stuck::No(format!("this construct (`{}`)", op_name(other)))),
        }
    }

    /// The type of the place a path names.
    fn slot(&mut self, i: usize, path: u32) -> Result<usize, Stuck> {
        let p = &self.c.paths[path as usize];
        let mut cur = self.rn(i, p.root);
        for s in &p.segs {
            cur = match s {
                PathSeg::Field(name) => self.field_node(cur, name)?,
                PathSeg::Index(r, _) => {
                    let shape = self.shape(cur)?;
                    if let Shape::Map(k, v, _) = shape {
                        self.fit(self.rn(i, *r), k)?;
                        cur = v;
                        continue;
                    }
                    self.fit_ty(self.rn(i, *r), &Ty::Int)?;
                    match shape {
                        Shape::List(e) => e,
                        _ => return Err(Stuck::No("an assignment to an item of this type".into())),
                    }
                }
            };
        }
        Ok(cur)
    }

    fn field_node(&mut self, x: usize, name: &str) -> Result<usize, Stuck> {
        match self.shape(x)? {
            Shape::Rec(r) => match self.cx.decls.field(&r, name) {
                Some((_, t)) => {
                    let t = t.clone();
                    Ok(self.uf.of(&t))
                }
                None => Err(Stuck::No(format!("the field `.{name}`"))),
            },
            Shape::Tup(ks) => match name.parse::<usize>().ok().and_then(|k| ks.get(k)) {
                Some(k) => Ok(*k),
                None => Err(Stuck::No(format!("the field `.{name}`"))),
            },
            _ => Err(Stuck::No(format!("the field `.{name}` of this value"))),
        }
    }

    fn method_types(
        &mut self,
        name: &str,
        recv: Shape,
        a: &[usize],
        w: usize,
    ) -> Result<(), Stuck> {
        let no = || Err(Stuck::No(format!("the method `.{name}()` on this type")));
        let int = Ty::Int;
        let s = Ty::Str;
        let b = Ty::Bool;
        if name == "to_str" && a.is_empty() {
            return self.fit_ty(w, &s);
        }
        match (recv, name, a.len()) {
            (Shape::Str, "len" | "code", 0) => self.fit_ty(w, &int),
            (Shape::Str, "is_empty" | "is_digit" | "is_alpha" | "is_space", 0) => {
                self.fit_ty(w, &b)
            }
            (Shape::Str, "upper" | "lower" | "trim" | "reverse", 0) => self.fit_ty(w, &s),
            (Shape::Str, "contains" | "starts_with" | "ends_with", 1) => {
                self.fit_ty(a[0], &s)?;
                self.fit_ty(w, &b)
            }
            (Shape::Str, "split", 1) => {
                self.fit_ty(a[0], &s)?;
                self.fit_ty(w, &Ty::List(Box::new(Ty::Str)))
            }
            (Shape::Str, "chars" | "words" | "lines", 0) => {
                self.fit_ty(w, &Ty::List(Box::new(Ty::Str)))
            }
            (Shape::Str, "replace", 2) => {
                self.fit_ty(a[0], &s)?;
                self.fit_ty(a[1], &s)?;
                self.fit_ty(w, &s)
            }
            (Shape::Str, "repeat" | "slice_from", 1) => {
                self.fit_ty(a[0], &int)?;
                self.fit_ty(w, &s)
            }
            (Shape::Str, "slice", 2) => {
                self.fit_ty(a[0], &int)?;
                self.fit_ty(a[1], &int)?;
                self.fit_ty(w, &s)
            }
            (Shape::Str, "index_of", 1) => {
                self.fit_ty(a[0], &s)?;
                self.fit_ty(w, &Ty::Opt(Box::new(Ty::Int)))
            }
            (Shape::Str, "parse_int", 0) => {
                self.fit_ty(w, &Ty::Res(Box::new(Ty::Int), Box::new(Ty::Str)))
            }
            (Shape::Str, "split_once", 1) => {
                self.fit_ty(a[0], &s)?;
                self.fit_ty(w, &Ty::Opt(Box::new(Ty::Tup(vec![Ty::Str, Ty::Str]))))
            }
            (Shape::Int, "to_float", 0) => self.fit_ty(w, &Ty::Float),
            (Shape::Int, "to_int" | "abs", 0) => self.fit_ty(w, &int),
            (Shape::Float, "to_float" | "abs", 0) => self.fit_ty(w, &Ty::Float),
            (Shape::Float, "to_int", 0) => self.fit_ty(w, &int),
            (Shape::List(_), "len", 0) => self.fit_ty(w, &int),
            (Shape::List(_), "is_empty", 0) => self.fit_ty(w, &b),
            (Shape::List(e), "contains", 1) => {
                self.fit(a[0], e)?;
                self.fit_ty(w, &b)
            }
            (Shape::List(e), "get", 1) => {
                self.fit_ty(a[0], &int)?;
                let o = self.uf.opt(e);
                self.fit(w, o)
            }
            (Shape::List(e), "first" | "last" | "min" | "max", 0) => {
                let o = self.uf.opt(e);
                self.fit(w, o)
            }
            (Shape::List(e), "reverse", 0) => {
                let l = self.uf.list(e);
                self.fit(w, l)
            }
            (Shape::List(_), "join", 1) => {
                self.fit_ty(a[0], &s)?;
                self.fit_ty(w, &s)
            }
            (Shape::List(e), "slice", 2) => {
                self.fit_ty(a[0], &int)?;
                self.fit_ty(a[1], &int)?;
                let l = self.uf.list(e);
                self.fit(w, l)
            }
            (Shape::List(e), "slice_from", 1) => {
                self.fit_ty(a[0], &int)?;
                let l = self.uf.list(e);
                self.fit(w, l)
            }
            (Shape::List(e), "index_of", 1) => {
                self.fit(a[0], e)?;
                self.fit_ty(w, &Ty::Opt(Box::new(Ty::Int)))
            }
            (Shape::List(e), "sum", 0) => match self.shape(e)? {
                Shape::Int => self.fit_ty(w, &int),
                Shape::Float => self.fit_ty(w, &Ty::Float),
                _ => no(),
            },
            (Shape::List(e), "map", 1) => {
                let r = self.uf.fresh();
                let f = self.uf.func(vec![e], r);
                self.fit(a[0], f)?;
                let l = self.uf.list(r);
                self.fit(w, l)
            }
            (Shape::List(e), "filter", 1) => {
                let bn = self.uf.of(&b);
                let f = self.uf.func(vec![e], bn);
                self.fit(a[0], f)?;
                let l = self.uf.list(e);
                self.fit(w, l)
            }
            (Shape::List(e), "any" | "all" | "find" | "count", 1) => {
                let bn = self.uf.of(&b);
                let f = self.uf.func(vec![e], bn);
                self.fit(a[0], f)?;
                match name {
                    "find" => {
                        let o = self.uf.opt(e);
                        self.fit(w, o)
                    }
                    "count" => self.fit_ty(w, &int),
                    _ => self.fit_ty(w, &b),
                }
            }
            (Shape::List(e), "fold", 2) => {
                let f = self.uf.func(vec![a[0], e], a[0]);
                self.fit(a[1], f)?;
                self.fit(w, a[0])
            }
            (Shape::List(e), "sort", 0) => {
                let l = self.uf.list(e);
                self.fit(w, l)
            }
            (Shape::List(e), "sort_by", 1) => {
                let k = self.uf.fresh();
                let f = self.uf.func(vec![e], k);
                self.fit(a[0], f)?;
                let l = self.uf.list(e);
                self.fit(w, l)
            }
            (Shape::Opt(e), "map", 1) => {
                let r = self.uf.fresh();
                let f = self.uf.func(vec![e], r);
                self.fit(a[0], f)?;
                let o = self.uf.opt(r);
                self.fit(w, o)
            }
            (Shape::Opt(e), "and_then", 1) => {
                let r = self.uf.fresh();
                let o = self.uf.opt(r);
                let f = self.uf.func(vec![e], o);
                self.fit(a[0], f)?;
                self.fit(w, o)
            }
            (Shape::Opt(e), "or_else", 1) => {
                let o = self.uf.opt(e);
                let f = self.uf.func(vec![], o);
                self.fit(a[0], f)?;
                self.fit(w, o)
            }
            (Shape::Res(o, x), "map", 1) => {
                let r = self.uf.fresh();
                let f = self.uf.func(vec![o], r);
                self.fit(a[0], f)?;
                let t = self.uf.res(r, x);
                self.fit(w, t)
            }
            (Shape::Res(o, x), "map_err", 1) => {
                let r = self.uf.fresh();
                let f = self.uf.func(vec![x], r);
                self.fit(a[0], f)?;
                let t = self.uf.res(o, r);
                self.fit(w, t)
            }
            (Shape::Res(o, x), "and_then", 1) => {
                let r = self.uf.fresh();
                let t = self.uf.res(r, x);
                let f = self.uf.func(vec![o], t);
                self.fit(a[0], f)?;
                self.fit(w, t)
            }
            (Shape::Map(..), "len", 0) | (Shape::Heap(_), "len", 0) => self.fit_ty(w, &int),
            (Shape::Map(..), "is_empty", 0) | (Shape::Heap(_), "is_empty", 0) => self.fit_ty(w, &b),
            (Shape::Map(k, _, _), "contains", 1) => {
                self.fit(a[0], k)?;
                self.fit_ty(w, &b)
            }
            (Shape::Map(k, v, _), "get", 1) => {
                self.fit(a[0], k)?;
                let o = self.uf.opt(v);
                self.fit(w, o)
            }
            (Shape::Map(k, v, _), "get_or", 2) => {
                self.fit(a[0], k)?;
                self.fit(a[1], v)?;
                self.fit(w, v)
            }
            (Shape::Map(k, _, _), "keys", 0) => {
                let l = self.uf.list(k);
                self.fit(w, l)
            }
            (Shape::Map(_, v, _), "values", 0) => {
                let l = self.uf.list(v);
                self.fit(w, l)
            }
            (Shape::Map(k, v, true), "to_map", 0) => {
                let m = self.uf.map(k, v, false);
                self.fit(w, m)
            }
            (Shape::Heap(x), "peek", 0) => {
                let o = self.uf.opt(x);
                self.fit(w, o)
            }
            (Shape::Str, "parse_big", 0) => {
                self.fit_ty(w, &Ty::Res(Box::new(Ty::Big), Box::new(Ty::Str)))
            }
            (Shape::Big, "to_int", 0) => self.fit_ty(w, &Ty::Opt(Box::new(int))),
            // 0.9.10
            (
                Shape::Float,
                "floor" | "ceil" | "round" | "sqrt" | "ln" | "exp" | "sin" | "cos",
                0,
            ) => self.fit_ty(w, &Ty::Float),
            (Shape::Float, "pow", 1) => {
                self.fit_ty(a[0], &Ty::Float)?;
                self.fit_ty(w, &Ty::Float)
            }
            (Shape::Float, "fixed", 1) => {
                self.fit_ty(a[0], &int)?;
                self.fit_ty(w, &s)
            }
            (Shape::Int, "pow", 1) => {
                self.fit_ty(a[0], &int)?;
                self.fit_ty(w, &int)
            }
            (Shape::Int, "clamp", 2) => {
                self.fit_ty(a[0], &int)?;
                self.fit_ty(a[1], &int)?;
                self.fit_ty(w, &int)
            }
            (Shape::Str, "trim_start" | "trim_end", 0) => self.fit_ty(w, &s),
            (Shape::Str, "strip_prefix" | "strip_suffix", 1) => {
                self.fit_ty(a[0], &s)?;
                self.fit_ty(w, &Ty::Opt(Box::new(Ty::Str)))
            }
            (Shape::Str, "pad_start" | "pad_end", 2) => {
                self.fit_ty(a[0], &int)?;
                self.fit_ty(a[1], &s)?;
                self.fit_ty(w, &s)
            }
            (Shape::Str, "parse_float", 0) => {
                self.fit_ty(w, &Ty::Res(Box::new(Ty::Float), Box::new(Ty::Str)))
            }
            (Shape::List(e), "take" | "drop", 1) => {
                self.fit_ty(a[0], &int)?;
                let l = self.uf.list(e);
                self.fit(w, l)
            }
            (Shape::List(e), "enumerate", 0) => {
                let n = self.uf.of(&int);
                let t = self.uf.tup(vec![n, e]);
                let l = self.uf.list(t);
                self.fit(w, l)
            }
            (Shape::List(e), "zip", 1) => {
                let f = self.uf.fresh();
                let lf = self.uf.list(f);
                self.fit(a[0], lf)?;
                let t = self.uf.tup(vec![e, f]);
                let l = self.uf.list(t);
                self.fit(w, l)
            }
            (Shape::List(e), "concat", 0) => match self.shape(e)? {
                Shape::List(x) => {
                    let l = self.uf.list(x);
                    self.fit(w, l)
                }
                _ => no(),
            },
            (Shape::Map(k, v, _), "entries", 0) => {
                let t = self.uf.tup(vec![k, v]);
                let l = self.uf.list(t);
                self.fit(w, l)
            }
            (Shape::Opt(e) | Shape::Res(e, _), "unwrap_or", 1) => {
                self.fit(a[0], e)?;
                self.fit(w, e)
            }
            (Shape::Opt(_), "is_some" | "is_none", 0) | (Shape::Res(..), "is_ok" | "is_err", 0) => {
                self.fit_ty(w, &b)
            }
            (Shape::Opt(e), "ok_or", 1) => {
                let r = self.uf.res(e, a[0]);
                self.fit(w, r)
            }
            (Shape::Res(e, _), "ok", 0) => {
                let o = self.uf.opt(e);
                self.fit(w, o)
            }
            (Shape::Res(e, _), "or_err", 1) => {
                let r = self.uf.res(e, a[0]);
                self.fit(w, r)
            }
            _ => no(),
        }
    }

    /// The types found, for each read and write.
    fn resolve(&mut self) {
        let reads: Vec<((usize, Reg), usize)> =
            self.info.read.iter().map(|(k, v)| (*k, *v)).collect();
        for (k, v) in reads {
            let t = self.uf.resolve(v);
            self.read.insert(k, t);
        }
        let writes: Vec<((usize, Reg), usize)> =
            self.info.write.iter().map(|(k, v)| (*k, *v)).collect();
        for (k, v) in writes {
            let t = self.uf.resolve(v);
            self.write.insert(k, t);
        }
    }

    // ---------- C ----------

    /// The `.drc` file and the line of a place, for `#line`.
    fn line_of(&self, at: Span) -> (String, usize) {
        let f = self.cx.file;
        (f.file_name(at).to_string(), f.line_col(at).0)
    }

    fn line(&mut self, s: impl AsRef<str>) {
        let s = s.as_ref();
        if s.trim().is_empty() {
            return;
        }
        self.out.push_str("    ");
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn fresh(&mut self) -> String {
        self.tmp += 1;
        format!("t{}", self.tmp)
    }

    /// The C variable of register `r` holding a value of type `t`.
    fn var(&mut self, r: Reg, t: &Ty) -> String {
        if let Some(v) = self.vars.get(&(r, t.clone())) {
            return v.clone();
        }
        let key = match t {
            Ty::Unit => "u".to_string(),
            Ty::Int => "i".into(),
            Ty::Float => "f".into(),
            Ty::Bool => "b".into(),
            Ty::Str => "s".into(),
            _ => format!("t{}", self.cx.types.id(t)),
        };
        let v = format!("r{r}{key}");
        self.vars.insert((r, t.clone()), v.clone());
        v
    }

    /// The variable and type of register `r` as instruction `i` reads it.
    fn rv(&mut self, i: usize, r: Reg) -> (String, Ty) {
        if let Some(l) = self.lit_reads.get(&(i, r)) {
            return (l.clone(), Ty::Str);
        }
        let t = self.read.get(&(i, r)).cloned().unwrap_or(Ty::Unit);
        (self.var(r, &t), t)
    }

    /// The variable and type of register `r` as instruction `i` writes it.
    fn wv(&mut self, i: usize, r: Reg) -> (String, Ty) {
        let t = self.write.get(&(i, r)).cloned().unwrap_or(Ty::Unit);
        (self.var(r, &t), t)
    }

    fn is_param(&self, r: Reg) -> bool {
        (r as usize) < self.nparams
    }

    /// Whether the value in `r` is not read after instruction `i`.
    fn dead_after(&self, i: usize, r: Reg) -> bool {
        !self.info.live_out[i]
            .get(r as usize)
            .copied()
            .unwrap_or(true)
    }

    /// `dst = expr`, dropping what `dst` held.
    fn set(&mut self, dst: &str, t: &Ty, expr: &str) {
        if self.cx.types.counted(t) {
            let ct = self.cx.types.c(t);
            let drop = self.cx.types.drop(t, dst);
            self.line(format!("{{ {ct} n_ = {expr}; {drop} {dst} = n_; }}"));
        } else {
            self.line(format!("{dst} = {expr};"));
        }
    }

    /// Takes the value out of `v`, leaving zero: a C expression for it, in a temporary.
    fn take(&mut self, v: &str, t: &Ty) -> String {
        if !self.cx.types.counted(t) {
            return v.to_string();
        }
        let ct = self.cx.types.c(t);
        let z = self.cx.types.zero(t);
        let tmp = self.fresh();
        self.line(format!("{ct} {tmp} = {v}; {v} = {z};"));
        tmp
    }

    /// Drops what `v` holds and leaves zero.
    fn release(&mut self, v: &str, t: &Ty) {
        if self.cx.types.counted(t) {
            let drop = self.cx.types.drop(t, v);
            let z = self.cx.types.zero(t);
            self.line(format!("{drop} {v} = {z};"));
        }
    }

    /// Finds the copies that a call can leave out by borrowing the variable itself: an
    /// argument made by `Copy` from a variable that nothing changes before the call, in
    /// straight-line code.
    fn find_borrows(&mut self, targets: &HashSet<usize>) {
        let c = self.c;
        for (i, op) in c.ops.iter().enumerate() {
            let Op::Call { args, n, .. } = *op else {
                continue;
            };
            if !self.info.reached[i] {
                continue;
            }
            for k in 0..n {
                let a = args + k;
                let mut j = i;
                let mut found = None;
                while j > 0 {
                    j -= 1;
                    if targets.contains(&(j + 1)) || !self.info.reached[j] {
                        break;
                    }
                    let o = &c.ops[j];
                    if nt::flow(o).1.is_some() || !nt::flow(o).0 {
                        break;
                    }
                    if nt::writes(o, c, nt::Edge::Fall).contains(&a) {
                        if let Op::Copy { dst, src } = *o
                            && dst == a
                        {
                            found = Some((j, src));
                        }
                        break;
                    }
                }
                let Some((j, x)) = found else { continue };
                let same = self.read.get(&(j, x)) == self.read.get(&(i, a));
                let untouched = (j + 1..i).all(|m| {
                    let o = &c.ops[m];
                    // A read of `x` in between may be its last, which moves it out.
                    !nt::writes(o, c, nt::Edge::Fall).contains(&x)
                        && !nt::kills(o, c).contains(&x)
                        && !nt::reads(o, c).contains(&x)
                        && !nt::reads(o, c).contains(&a)
                        && !mutates_root(o, c, x)
                });
                if same && untouched && self.dead_after(i, a) && x != a {
                    self.elided.insert(j);
                    self.alias.insert((i, a), x);
                }
            }
        }
    }

    /// The variables of the walk at `p`: the string, and the separator. Their registers are
    /// past the chunk's, so no instruction touches them; a write drops what they held, and
    /// the end of the function drops them.
    fn walk_vars(&mut self, p: usize) -> (String, String) {
        let r = (self.c.nregs as Reg).max(self.nparams as Reg) + 1 + 2 * p as Reg;
        (self.var(r, &Ty::Str), self.var(r + 1, &Ty::Str))
    }

    /// Finds the Str literals that need no variable: a `Const` whose every read has it as its
    /// only definition and only borrows it (a comparison, a `+` that keeps its operands, a
    /// method's receiver). Those reads use the literal, an immortal object, and the `Const`
    /// writes nothing, so the variable is never set and never dropped.
    fn find_lits(&mut self) {
        let c = self.c;
        let mut uses: HashMap<usize, Vec<(usize, Reg)>> = HashMap::new();
        let mut bad = HashSet::new();
        for (&(i, r), ds) in &self.info.reach {
            for d in ds.iter().flatten() {
                if !matches!(c.ops[*d], Op::Const { .. }) {
                    continue;
                }
                let borrows = match c.ops[i] {
                    Op::Bin { a, b, .. } | Op::CmpBranch { a, b, .. } => r == a || r == b,
                    Op::Method { recv, args, n, .. } => r == recv && !(args..args + n).contains(&r),
                    _ => false,
                };
                if borrows && ds.len() == 1 {
                    uses.entry(*d).or_default().push((i, r));
                } else {
                    bad.insert(*d);
                }
            }
        }
        for (j, reads) in uses {
            let Op::Const { k, .. } = c.ops[j] else {
                continue;
            };
            let Value::Str(text) = &c.consts[k as usize] else {
                continue;
            };
            if bad.contains(&j) || !self.info.reached[j] {
                continue;
            }
            let lit = self.cx.lit(text);
            self.lit_consts.insert(j);
            for read in reads {
                self.lit_reads.insert(read, lit.clone());
            }
        }
    }

    /// Finds the loops that can walk a string with no list (`walks`).
    fn find_walks(&mut self, targets: &HashSet<usize>) {
        let c = self.c;
        for p in 1..c.ops.len().saturating_sub(1) {
            let (Op::ForPrep { src, state, .. }, Op::ForNext { state: s2, .. }) =
                (&c.ops[p], &c.ops[p + 1])
            else {
                continue;
            };
            let (src, state) = (*src, *state);
            if !self.info.reached[p] || *s2 != state {
                continue;
            }
            let walk = if self.read.get(&(p, src)) == Some(&Ty::Str) {
                Some((Walk::Chars, None))
            } else if let Op::Method {
                name, recv, n, dst, ..
            } = c.ops[p - 1]
                && dst == src
                && recv != src
                && self.info.reached[p - 1]
                && !targets.contains(&p)
                && self.dead_after(p, src)
                && self.read.get(&(p - 1, recv)) == Some(&Ty::Str)
            {
                match (c.names[name as usize].as_str(), n) {
                    ("chars", 0) => Some((Walk::Chars, Some(p - 1))),
                    ("split", 1) => Some((Walk::Split, Some(p - 1))),
                    _ => None,
                }
            } else {
                None
            };
            if let Some((w, m)) = walk {
                self.walks.insert(p, (w, m));
                if let Some(m) = m {
                    self.walk_methods.insert(m, p);
                }
                self.walk_vars(p);
            }
        }
    }

    fn body(&mut self, it: &mut Interp<'_>) -> Result<(), Diag> {
        let c = self.c;
        // The targets of the jumps that are reached.
        let mut targets = HashSet::new();
        for (i, op) in c.ops.iter().enumerate() {
            if self.info.reached[i]
                && let (_, Some(j)) = nt::flow(op)
            {
                targets.insert(j as usize);
            }
        }
        self.find_borrows(&targets);
        self.find_walks(&targets);
        self.find_lits();
        // Every variable first, so that a `Clear` drops all that its registers may hold.
        let mut all: Vec<(Reg, Ty)> = self
            .read
            .iter()
            .chain(self.write.iter())
            .map(|((_, r), t)| (*r, t.clone()))
            .collect();
        all.sort();
        for (r, t) in all {
            self.var(r, &t);
        }
        let mut code = String::new();
        std::mem::swap(&mut code, &mut self.out);
        for (i, op) in c.ops.iter().enumerate() {
            if !self.info.reached[i] {
                continue;
            }
            let start = self.out.len();
            if targets.contains(&i) {
                let _ = writeln!(self.out, "L{i}:;");
            }
            self.op(it, i, op)?;
            if self.cx.debug {
                let chunk = self.out.split_off(start);
                // The instruction's own place, else that of the expression it was made from.
                let at = span_of(op)
                    .or_else(|| c.spans.get(i).copied())
                    .unwrap_or(self.home);
                let here = self.line_of(at);
                self.out.push_str(&at_line(&chunk, &here));
            }
        }
        let ops = std::mem::replace(&mut self.out, code);
        // The variables, then the code, then the end that every return goes through.
        let ret_c = self.cx.types.c(&self.ret);
        let ret_z = self.cx.types.zero(&self.ret);
        let vars: Vec<((Reg, Ty), String)> = self
            .vars
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let prologue = std::mem::take(&mut self.prologue);
        // In a debug build, every line of C made before and after the instructions is at the
        // function's own line.
        let head = self.out.len();
        if self.cx.debug {
            let (name, line) = self.line_of(self.home);
            let _ = writeln!(self.out, "#line {line} {}", c_str(&name));
        }
        self.out.push_str(&prologue);
        for ((r, t), v) in &vars {
            if self.is_param_var(*r, t) {
                continue;
            }
            let ct = self.cx.types.c(t);
            let z = self.cx.types.zero(t);
            self.line(format!("{ct} {v} = {z};"));
        }
        self.line(format!("{ret_c} ret_ = {ret_z};"));
        let home = self.line_of(self.home);
        if self.cx.debug {
            // The `#line` of the function stays first, for `emit_c_with` to move.
            let at = self.out[head..].find('\n').map_or(head, |k| head + k + 1);
            let rest = self.out.split_off(at);
            self.out.push_str(&at_line(&rest, &home));
        }
        self.out.push_str(&ops);
        let tail = self.out.len();
        self.out.push_str("done_:;\n");
        if let Some(idx) = self.ensures {
            self.check_ensures(idx);
        }
        for ((r, t), v) in &vars {
            if self.is_param_var(*r, t) {
                continue;
            }
            let d = self.cx.types.drop(t, v);
            self.line(d);
        }
        if self.lambda {
            self.line("DRC_POP();");
        }
        self.line("return ret_;");
        if self.cx.debug {
            let rest = self.out.split_off(tail);
            self.out.push_str(&at_line(&rest, &home));
        }
        Ok(())
    }

    /// The `ensures` of the function `idx`, checked on `ret_` before it returns (R002), at
    /// the caller's depth.
    fn check_ensures(&mut self, idx: usize) {
        let f = &self.cx.prog.fns[idx];
        let mut args = vec![];
        for k in 0..self.nparams {
            let t = self.ptys[k].clone();
            args.push((self.var(k as Reg, &t), t));
        }
        let ret = self.ret.clone();
        for k in 0..f.ensures.len() {
            let u = self.cx.unit_contract(idx, &self.sub, true, k);
            let cname = self.cx.units[u].name.clone();
            let mut list = String::from("d - 1");
            for (a, _) in &args {
                let _ = write!(list, ", {a}");
            }
            let c = &f.ensures[k];
            let site = self.cx.site(c.expr.at);
            let msg = self.cx.text(format!(
                "contract broken: `{}` ensures `{}`",
                f.name, c.text
            ));
            let (notes, nn) = self.cx.called_with(
                f,
                &args,
                "the function itself is wrong: it returned ",
                Some(("ret_", &ret)),
            );
            let failed =
                self.cx
                    .contract_failed(f, "ensures", &c.text, &args, Some(("ret_", &ret)));
            self.line(format!(
                "{{ DCx cx_; cx_.prev = drc_cx; if (!cx_.prev) drc_cx_fuel = DRC_CONTRACT_STEPS; drc_cx = &cx_; U ok_ = 0; DFrame sv_[2] = {{drc_sh[d - 1], drc_sh[d]}};\n      if (setjmp(cx_.jb) == 0) {{ ok_ = {cname}({list}, ret_); drc_cx = cx_.prev; drc_sh[d - 1] = sv_[0]; drc_sh[d] = sv_[1]; }}\n      else {{ drc_cx = cx_.prev; drc_sh[d - 1] = sv_[0]; drc_sh[d] = sv_[1]; drc_sh[d + 1].fn = NULL;{failed} drc_site_fail(&{site}, \"R002\", &m_, n_, nn_, fix_); }}\n      if (UNLIKELY(!ok_)) {{ DBuf m_ = {{0}}; drc_buf_c(&m_, {msg});{notes} drc_site_fail(&{site}, \"R002\", &m_, n_, {nn}, NULL); }} }}"
            ));
        }
    }

    /// R012 for a built-in function with an effect, where the running effects are only
    /// known when it runs: in a function literal, or a function with an effect variable.
    fn builtin_effect(&mut self, name: &str, at: Span) {
        let Some(eff) = crate::builtins::function(name).and_then(|b| b.effect) else {
            return;
        };
        let bit = fx_mask([eff]);
        if let Some(m) = self.mask
            && m & bit != 0
        {
            return;
        }
        let site = self.cx.site(at);
        let what = self.cx.text(format!("`{name}`"));
        self.line(format!(
            "if (UNLIKELY(!(m & {bit}))) drc_fx_fail(&{site}, {what}, {bit});"
        ));
    }

    /// A new record or tuple of type `t` from its fields' values: built in the memory of a
    /// dropped value of the same type when there is one (`reuse_token`).
    fn construct(
        &mut self,
        i: usize,
        t: &Ty,
        mut vals: Vec<String>,
        regs: &[Reg],
        dst: Reg,
    ) -> String {
        let id = self.cx.types.id(t);
        match self.reuse_token(i, t, regs, dst) {
            Some(tok) => {
                vals.insert(0, tok);
                format!("mkr{id}({})", vals.join(", "))
            }
            None => format!("mk{id}({})", vals.join(", ")),
        }
    }

    /// Perceus reuse (RFC 0010, Section 2.2): for a new boxed value of type `t` made by
    /// instruction `i`, a variable of the same type whose value is dropped anyway (the
    /// destination, or a register that is not read again), taken out as a C expression
    /// that gives its memory when nothing else holds it (`rtokN`), or null.
    fn reuse_token(&mut self, i: usize, t: &Ty, args: &[Reg], dst: Reg) -> Option<String> {
        if !self.cx.types.is_boxed(t) {
            return None;
        }
        let borrowed: HashSet<Reg> = self.alias.values().copied().collect();
        let mut best = None;
        for ((r, ty), v) in &self.vars {
            if ty != t || self.is_param(*r) || args.contains(r) || borrowed.contains(r) {
                continue;
            }
            if *r == dst {
                best = Some(v.clone());
                break;
            }
            if best.is_none() && self.dead_after(i, *r) {
                best = Some(v.clone());
            }
        }
        let v = best?;
        let id = self.cx.types.id(t);
        let tok = self.take(&v, t);
        Some(format!("rtok{id}({tok})"))
    }

    /// Whether `(r, t)` is a parameter, which the function borrows.
    fn is_param_var(&self, r: Reg, t: &Ty) -> bool {
        self.ptys.get(r as usize) == Some(t)
    }

    /// A failure whose message `drics_rt` makes (`drc_rt_msg`), around the diagnostic `d`.
    fn fail_msg(
        &mut self,
        d: &Diag,
        kind: u32,
        nums: [&str; 3],
        x: &str,
        s: Option<&str>,
    ) -> String {
        let (pre, post) = self.cx.around(d);
        let (p, n) = match s {
            Some(s) => (format!("{s}->b"), format!("(size_t){s}->len")),
            None => ("NULL".into(), "0".into()),
        };
        format!(
            "drc_fail_msg(drc_rt_msg({kind}, {}, {}, {}, {x}, {p}, {n}), {pre}, {post});",
            nums[0], nums[1], nums[2]
        )
    }

    fn op(&mut self, it: &mut Interp<'_>, i: usize, op: &Op) -> Result<(), Diag> {
        let c = self.c;
        let at = self.at(i);
        match *op {
            Op::Unit { dst } => {
                let (d, t) = self.wv(i, dst);
                self.set(&d, &t, "0");
            }
            Op::Int { dst, n } => {
                let (d, t) = self.wv(i, dst);
                self.set(&d, &t, &int_lit(n));
            }
            Op::Const { .. } if self.lit_consts.contains(&i) => {}
            Op::Const { dst, k } => {
                let (d, t) = self.wv(i, dst);
                let e = match &c.consts[k as usize] {
                    Value::Float(x) => format!("drc_fb(UINT64_C({}))", x.to_bits()),
                    Value::Bool(b) => u8::from(*b).to_string(),
                    Value::Unit => "0".into(),
                    Value::Int(n) => int_lit(*n),
                    Value::Str(s) => self.cx.lit(s),
                    Value::None => self.cx.types.zero(&t),
                    Value::Variant(tag, _) => {
                        let Some((_, k, _)) = self.cx.decls.variant(&tag.name) else {
                            return Err(refuse(format!("the enum variant `{}`", tag.name), at));
                        };
                        let n = self.cx.types.id(&t);
                        format!("mk{n}_{k}()")
                    }
                    other => {
                        return Err(refuse(
                            format!("a constant of type {}", other.type_name()),
                            at,
                        ));
                    }
                };
                self.set(&d, &t, &e);
            }
            Op::Copy { dst, src } | Op::Move { dst, src } => {
                if self.elided.contains(&i) {
                    return Ok(());
                }
                let (s, t) = self.rv(i, src);
                let (d, _) = self.wv(i, dst);
                let mv = matches!(op, Op::Move { .. })
                    || (!self.is_param(src) && self.dead_after(i, src));
                if mv {
                    let v = self.take(&s, &t);
                    self.set(&d, &t, &v);
                } else {
                    let e = self.cx.types.dup(&t, &s);
                    self.set(&d, &t, &e);
                }
            }
            Op::Clear { from, to } => {
                let vars: Vec<((Reg, Ty), String)> = self
                    .vars
                    .iter()
                    .filter(|((r, _), _)| *r >= from && *r < to)
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                for ((r, t), v) in vars {
                    if !self.is_param(r) {
                        self.release(&v, &t);
                    }
                }
            }
            Op::Bin {
                op: o,
                dst,
                a,
                b,
                at,
            } => {
                let (av, at_) = self.rv(i, a);
                let (bv, _) = self.rv(i, b);
                let (d, wt) = self.wv(i, dst);
                let consume = o == BinOp::Add
                    && at_ == Ty::Str
                    && a != b
                    && !self.lit_reads.contains_key(&(i, a))
                    && !self.is_param(a)
                    && (self.dead_after(i, a) || a == dst);
                let code = self.binary(o, (&av, &at_), (&bv, &at_), None, at, consume)?;
                self.assign(&d, &wt, code);
            }
            Op::BinK {
                op: o,
                dst,
                a,
                k,
                at,
            } => {
                let (av, at_) = self.rv(i, a);
                let (d, wt) = self.wv(i, dst);
                let code =
                    self.binary(o, (&av, &at_), (&int_lit(k), &Ty::Int), Some(k), at, false)?;
                self.assign(&d, &wt, code);
            }
            Op::Jump { to } => self.line(format!("goto L{to};")),
            Op::Branch { cond, when, to, .. } => {
                let (v, _) = self.rv(i, cond);
                let not = if when { "" } else { "!" };
                self.line(format!("if ({not}{v}) goto L{to};"));
            }
            Op::CmpBranch {
                op: o,
                a,
                b,
                when,
                to,
                at,
            } => {
                let (av, t) = self.rv(i, a);
                let (bv, _) = self.rv(i, b);
                let code = self.binary(o, (&av, &t), (&bv, &t), None, at, false)?;
                let not = if when { "" } else { "!" };
                self.line(format!("if ({not}({})) goto L{to};", code.expr));
            }
            Op::CmpBranchK {
                op: o,
                a,
                k,
                when,
                to,
                at,
            } => {
                let (av, t) = self.rv(i, a);
                let code =
                    self.binary(o, (&av, &t), (&int_lit(k), &Ty::Int), Some(k), at, false)?;
                let not = if when { "" } else { "!" };
                self.line(format!("if ({not}({})) goto L{to};", code.expr));
            }
            Op::Logic {
                src,
                dst,
                is_and,
                to,
                ..
            } => {
                let (s, _) = self.rv(i, src);
                let (d, _) = self.wv(i, dst);
                let not = if is_and { "!" } else { "" };
                self.line(format!("if ({not}{s}) {{ {d} = {s}; goto L{to}; }}"));
            }
            Op::LogicEnd { src, dst, .. } => {
                let (s, _) = self.rv(i, src);
                let (d, _) = self.wv(i, dst);
                self.line(format!("{d} = {s};"));
            }
            Op::Not { dst, src, .. } => {
                let (s, _) = self.rv(i, src);
                let (d, _) = self.wv(i, dst);
                self.line(format!("{d} = !{s};"));
            }
            Op::Neg { dst, src, at } => {
                let (s, t) = self.rv(i, src);
                let (d, _) = self.wv(i, dst);
                match t {
                    Ty::Int => {
                        let fail = self.cx.rendered(&Diag::error(
                            "R003",
                            "integer overflow in negation",
                            at,
                        ));
                        self.line(format!("if (UNLIKELY({s} == INT64_MIN)) drc_fail({fail});"));
                        self.line(format!("{d} = -{s};"));
                    }
                    Ty::Float => self.line(format!("{d} = -{s};")),
                    Ty::Big => {
                        let (dd, dt) = self.wv(i, dst);
                        self.set(&dd, &dt, &format!("drc_big_wrap(drc_rt_big_neg({s}->n))"));
                    }
                    t => return Err(refuse(format!("negating {t}"), at)),
                }
            }
            Op::Call {
                f,
                args,
                n,
                dst,
                at,
            } => {
                let callee = &self.cx.prog.fns[f as usize];
                let tv = self.nodes.get(&i).cloned().unwrap_or_default();
                let sub: Sub = callee
                    .type_params
                    .iter()
                    .map(|p| {
                        (
                            p.name.clone(),
                            tv.get(&p.name).map_or(Ty::Unit, |x| self.uf.resolve(*x)),
                        )
                    })
                    .collect();
                let unit = self.cx.unit_fn(f as usize, sub.clone(), at)?;
                let (uname, poly) = (self.cx.units[unit].name.clone(), self.cx.units[unit].poly);
                let mut argv = vec![];
                let mut temps = vec![];
                for k in 0..n {
                    let a = args + k;
                    let t = self.read.get(&(i, a)).cloned().unwrap_or(Ty::Unit);
                    let v = match self.alias.get(&(i, a)).copied() {
                        Some(x) => self.var(x, &t),
                        None => {
                            let (v, t) = self.rv(i, a);
                            temps.push((v.clone(), t));
                            v
                        }
                    };
                    argv.push((v, t));
                }
                let (d, wt) = self.wv(i, dst);
                let mut pre = String::new();
                let e = self
                    .cx
                    .call_effects(callee, &argv, "m", &mut pre)
                    .map_err(|w| refuse(w, at))?;
                let site = self.cx.site(at);
                let checks =
                    self.cx
                        .call_checks(f as usize, &sub, &argv, &format!("&{site}"), &e, "m");
                self.line("{");
                self.out.push_str(&pre);
                self.out.push_str(&checks);
                let mut list = String::from("d + 1");
                if poly {
                    let _ = write!(list, ", {e}");
                }
                for (v, _) in &argv {
                    let _ = write!(list, ", {v}");
                }
                let ct = self.cx.types.c(&wt);
                let tmp = self.fresh();
                self.line(format!("{ct} {tmp} = {uname}({list});"));
                // The callee's frame ends here, in the caller: a store after the call costs
                // less than one in the callee before it returns (`native_rt.h`, DRC_PUSH).
                self.line("drc_sh[d + 1].fn = NULL;");
                for (v, t) in temps {
                    self.release(&v, &t);
                }
                self.set(&d, &wt, &tmp);
                self.line("}");
            }
            Op::CallLocal {
                callee,
                args,
                n,
                dst,
                at,
                ..
            }
            | Op::Apply {
                callee,
                args,
                n,
                dst,
                at,
            } => {
                let (fv, ft) = self.rv(i, callee);
                let mut list = String::new();
                let mut temps = vec![];
                for k in 0..n {
                    let (v, t) = self.rv(i, args + k);
                    let _ = write!(list, ", {v}");
                    temps.push((v, t));
                }
                if matches!(op, Op::Apply { .. }) && !self.is_param(callee) {
                    temps.push((fv.clone(), ft.clone()));
                }
                let (d, wt) = self.wv(i, dst);
                let site = self.cx.site(at);
                let ct = self.cx.types.c(&wt);
                let tmp = self.fresh();
                self.line("{");
                self.line(format!(
                    "{ct} {tmp} = {fv}->code(d, m, &{site}, {fv}{list});"
                ));
                for (v, t) in temps {
                    self.release(&v, &t);
                }
                self.set(&d, &wt, &tmp);
                self.line("}");
            }
            Op::NamedFn { dst, name } => {
                let prog = self.cx.prog;
                let n = &c.names[name as usize];
                let Some(idx) = prog.fns.iter().position(|f| f.name == *n) else {
                    return Err(refuse(format!("the function `{n}` used as a value"), at));
                };
                let unit = self.cx.unit_wrap(idx, at)?;
                let wname = self.cx.units[unit].name.clone();
                let (dv, t) = self.wv(i, dst);
                let q = self.cx.types.id(&t);
                let fname = c_str(n);
                let mask = declared_mask(&prog.fns[idx]);
                self.line(format!(
                    "{{ Q{q} *w_ = (Q{q} *)drc_alloc(sizeof(Q{q})); w_->rc = 1; w_->code = {wname}; w_->free = qfree{q}; w_->name = {fname}; w_->mask = {mask}; w_->inherit = 0;"
                ));
                self.set(&dv, &t, "w_");
                self.line("}");
            }
            Op::Closure { dst, l } => {
                let li = &c.lambdas[l as usize];
                let Some(code) = li.code.clone() else {
                    return Err(refuse("this function literal (it cannot be lowered)", at));
                };
                let mut caps = vec![];
                for r in li.regs.clone() {
                    caps.push(self.rv(i, r));
                }
                let (dv, qt) = self.wv(i, dst);
                let tys: Vec<Ty> = caps.iter().map(|(_, t)| t.clone()).collect();
                let sub = self.sub.clone();
                let unit = self
                    .cx
                    .unit_lambda(&li.lambda, &code, tys.clone(), &sub, qt.clone());
                let name = self.cx.units[unit].name.clone();
                let q = self.cx.types.id(&qt);
                if !self.cx.lam_defs.contains(&format!("struct {name}_t ")) {
                    let mut fields = String::new();
                    let mut drops = String::new();
                    for (k, t) in tys.iter().enumerate() {
                        let ct = self.cx.types.c(t);
                        let _ = write!(fields, " {ct} c{k};");
                        let _ = write!(drops, " {}", self.cx.types.drop(t, &format!("c_->c{k}")));
                    }
                    let _ = writeln!(
                        self.cx.lam_defs,
                        "typedef struct {name}_t {{ Q{q} q;{fields} }} {name}_t;\nstatic void {name}_free(Q{q} *p) {{ {name}_t *c_ = ({name}_t *)(void *)p;{drops} drc_free(c_); }}"
                    );
                }
                let lam = &li.lambda;
                let inherit = u8::from(lam.uses.is_empty());
                let fixed = fx_mask(
                    lam.uses
                        .iter()
                        .map(|(u, _)| u.as_str())
                        .filter(|u| !crate::builtins::is_effect_var(u)),
                );
                let mask = if lam
                    .uses
                    .iter()
                    .any(|(u, _)| crate::builtins::is_effect_var(u))
                {
                    format!("{fixed} | m")
                } else {
                    format!("{fixed}")
                };
                self.line(format!(
                    "{{ {name}_t *c_ = ({name}_t *)drc_alloc(sizeof({name}_t)); c_->q.rc = 1; c_->q.code = {name}; c_->q.free = {name}_free; c_->q.name = NULL; c_->q.mask = (uint8_t)({mask}); c_->q.inherit = {inherit};"
                ));
                for (k, (v, t)) in caps.iter().enumerate() {
                    let e = self.cx.types.dup(t, v);
                    self.line(format!("c_->c{k} = {e};"));
                }
                self.set(&dv, &qt, "&c_->q");
                self.line("}");
            }
            Op::CallBuiltin { .. } => self.builtin(it, i, op)?,
            Op::CallVariant {
                v, args, n, dst, ..
            } => {
                let var = &c.variants[v as usize];
                let Some((_, k, _)) = self.cx.decls.variant(&var.name) else {
                    return Err(refuse(format!("the enum variant `{}`", var.name), at));
                };
                let mut vals = vec![];
                for j in 0..n {
                    let (a, t) = self.rv(i, args + j);
                    vals.push(self.take(&a, &t));
                }
                let (d, t) = self.wv(i, dst);
                let id = self.cx.types.id(&t);
                let regs: Vec<Reg> = (0..n).map(|j| args + j).collect();
                let e = match self.reuse_token(i, &t, &regs, dst) {
                    Some(tok) => {
                        vals.insert(0, tok);
                        format!("mkr{id}_{k}({})", vals.join(", "))
                    }
                    None => format!("mk{id}_{k}({})", vals.join(", ")),
                };
                self.set(&d, &t, &e);
            }
            Op::Wrap { kind, dst, src } => {
                let (s, st) = self.rv(i, src);
                let v = self.take(&s, &st);
                let (d, t) = self.wv(i, dst);
                let ct = self.cx.types.c(&t);
                let e = match kind {
                    0 => format!("(({ct}){{.ok = 1, .o = {v}}})"),
                    1 => format!("(({ct}){{.ok = 0, .e = {v}}})"),
                    _ => format!("(({ct}){{.some = 1, .v = {v}}})"),
                };
                self.set(&d, &t, &e);
            }
            Op::Method { .. } => self.method(it, i, op)?,
            Op::MethodMut { .. } => self.method_mut(i, op)?,
            Op::Field { dst, src, name, .. } => {
                let (s, st) = self.rv(i, src);
                let fname = &c.names[name as usize];
                let (d, t) = self.wv(i, dst);
                let k = match &st {
                    Ty::Rec(r) => self.cx.decls.field(r, fname).map(|(k, _)| k),
                    Ty::Tup(_) => fname.parse::<usize>().ok(),
                    _ => None,
                };
                let Some(k) = k else {
                    return Err(refuse(format!("the field `.{fname}`"), at));
                };
                let fx = self.cx.types.field(&st, &s, k);
                let e = self.cx.types.dup(&t, &fx);
                self.set(&d, &t, &e);
            }
            Op::Index {
                dst,
                recv,
                idx,
                idx_at,
                at,
            } => {
                let (r, rt) = self.rv(i, recv);
                let (ix, _) = self.rv(i, idx);
                let (d, t) = self.wv(i, dst);
                match &rt {
                    Ty::List(_) => {
                        let probe = Value::List(std::sync::Arc::new(vec![]));
                        let diag = diag_of(index_of(&probe, Value::Int(0), idx_at, at), || {
                            Diag::error("R005", HOLE, idx_at)
                        });
                        let fail =
                            self.fail_msg(&diag, 0, [&ix, &format!("{r}->len"), "0"], "0.0", None);
                        self.line(format!(
                            "if (UNLIKELY((uint64_t){ix} >= (uint64_t){r}->len)) {fail}"
                        ));
                        let e = self.cx.types.dup(&t, &format!("{r}->d[{ix}]"));
                        self.set(&d, &t, &e);
                    }
                    Ty::Str => {
                        let probe = Value::Str(crate::interp::Text::from(String::new()));
                        let diag = diag_of(index_of(&probe, Value::Int(0), idx_at, at), || {
                            Diag::error("R005", HOLE, idx_at)
                        });
                        let fail = self.fail_msg(
                            &diag,
                            1,
                            [&ix, &format!("drc_str_chars({r})"), "0"],
                            "0.0",
                            None,
                        );
                        self.line(format!(
                            "{{ size_t o_[2]; if (UNLIKELY(!drc_str_char_at({r}, {ix}, o_))) {fail}"
                        ));
                        self.set(
                            &d,
                            &t,
                            &format!("drc_str_piece({r}->b + o_[0], o_[1] - o_[0])"),
                        );
                        self.line("}");
                    }
                    Ty::Map(_, v, _) => {
                        let id = self.cx.types.id(&rt);
                        let vc = self.cx.types.c(v);
                        let Some(probe) = key_probe(&self.read[&(i, idx)].clone()) else {
                            return Err(refuse(format!("a map of type {rt}"), at));
                        };
                        let m = Value::Map(Arc::new(super::MapItems::default()));
                        let diag = diag_of(index_of(&m, probe, idx_at, at), || {
                            Diag::error("R013", HOLE, idx_at)
                        });
                        let (pre, post) = self.cx.around(&diag);
                        let kt = self.read[&(i, idx)].clone();
                        let kr = self.cx.types.f("repr", &kt);
                        let vd = self.cx.types.dup(&t, "*p_");
                        self.line(format!(
                            "{{ {vc} *p_ = mfind{id}({r}, {ix}); if (UNLIKELY(!p_)) {{ DBuf b_ = {{0}}; drc_buf_c(&b_, \"key \"); {kr}(&b_, {ix}); drc_buf_c(&b_, \" is not in the map\"); drc_fail_buf(&b_, {pre}, {post}); }}"
                        ));
                        self.set(&d, &t, &vd);
                        self.line("}");
                    }
                    _ => return Err(refuse("indexing into a value of this type", at)),
                }
            }
            Op::Tuple { dst, args, n } => {
                let mut vals = vec![];
                for j in 0..n {
                    let (a, t) = self.rv(i, args + j);
                    vals.push(self.take(&a, &t));
                }
                let (d, t) = self.wv(i, dst);
                let regs: Vec<Reg> = (0..n).map(|j| args + j).collect();
                let e = self.construct(i, &t, vals, &regs, dst);
                self.set(&d, &t, &e);
            }
            Op::List { dst, args, n } => {
                let (d, t) = self.wv(i, dst);
                let id = self.cx.types.id(&t);
                let tmp = self.fresh();
                self.line(format!("L{id} *{tmp} = lnew{id}({n});"));
                for j in 0..n {
                    let (a, at_) = self.rv(i, args + j);
                    let v = self.take(&a, &at_);
                    self.line(format!("{tmp}->d[{tmp}->len++] = {v};"));
                }
                self.set(&d, &t, &tmp);
            }
            Op::Record { dst, rec, args } => {
                let r = &c.records[rec as usize];
                let mut vals = vec![];
                let mut regs = vec![];
                for (_, given) in &r.fields {
                    let Some(g) = given else {
                        return Err(refuse("a record literal with a missing field", at));
                    };
                    let (a, t) = self.rv(i, args + g.0);
                    vals.push(self.take(&a, &t));
                    regs.push(args + g.0);
                }
                let (d, t) = self.wv(i, dst);
                let e = self.construct(i, &t, vals, &regs, dst);
                self.set(&d, &t, &e);
            }
            Op::Str { dst, s } => {
                self.line("{ DBuf b_ = {0};");
                for p in &c.strs[s as usize] {
                    match p {
                        Part::Lit(l) => {
                            self.line(format!("drc_buf_put(&b_, {}, {});", c_str(l), l.len()))
                        }
                        Part::Reg(r) => {
                            let (v, t) = self.rv(i, *r);
                            let show = self.cx.types.f("show", &t);
                            self.line(format!("{show}(&b_, {v});"));
                        }
                    }
                }
                let (d, t) = self.wv(i, dst);
                self.set(&d, &t, "drc_buf_str(&b_)");
                self.line("}");
            }
            Op::Try { dst, src, .. } => {
                let (s, st) = self.rv(i, src);
                let (d, t) = self.wv(i, dst);
                let rc = self.cx.types.c(&self.ret);
                match (&st, self.ret.clone()) {
                    (Ty::Res(_, e), Ty::Res(..)) => {
                        let ed = self.cx.types.dup(e, &format!("{s}.e"));
                        self.line(format!(
                            "if (!{s}.ok) {{ ret_ = (({rc}){{.ok = 0, .e = {ed}}}); goto done_; }}"
                        ));
                        let od = self.cx.types.dup(&t, &format!("{s}.o"));
                        self.set(&d, &t, &od);
                    }
                    (Ty::Opt(_), Ty::Opt(_)) => {
                        self.line(format!(
                            "if (!{s}.some) {{ ret_ = (({rc}){{0}}); goto done_; }}"
                        ));
                        let od = self.cx.types.dup(&t, &format!("{s}.v"));
                        self.set(&d, &t, &od);
                    }
                    _ => return Err(refuse("`?` here", at)),
                }
            }
            Op::Match {
                src,
                pat,
                binds,
                to,
            } => {
                let (s, st) = self.rv(i, src);
                let p = &c.pats[pat as usize];
                let test = self.pat_test(p, &st, &s).map_err(|w| refuse(w, at))?;
                self.line(format!("if (!({test})) goto L{to};"));
                self.bind(i, p, &st, &s, binds).map_err(|w| refuse(w, at))?;
            }
            Op::LetMatch {
                src,
                pat,
                binds,
                at,
            } => {
                let (s, st) = self.rv(i, src);
                let p = &c.pats[pat as usize];
                let test = self.pat_test(p, &st, &s).map_err(|w| refuse(w, at))?;
                let (pre, post) = self.cx.around(&Diag::error("R007", HOLE, at));
                let repr = self.cx.types.f("repr", &st);
                self.line(format!(
                    "if (UNLIKELY(!({test}))) {{ DBuf b_ = {{0}}; drc_buf_c(&b_, \"the pattern does not match \"); {repr}(&b_, {s}); drc_fail_buf(&b_, {pre}, {post}); }}"
                ));
                self.bind(i, p, &st, &s, binds).map_err(|w| refuse(w, at))?;
            }
            Op::NoMatch { src, at } => {
                let (s, st) = self.rv(i, src);
                let (pre, post) = self.cx.around(&Diag::error("R007", HOLE, at));
                let repr = self.cx.types.f("repr", &st);
                self.line(format!(
                    "{{ DBuf b_ = {{0}}; drc_buf_c(&b_, \"no `match` arm matched \"); {repr}(&b_, {s}); drc_fail_buf(&b_, {pre}, {post}); }}"
                ));
            }
            // A loop iteration is a step of a contract being checked (decision 4A).
            Op::Spend => self.line("drc_step();"),
            Op::TypeCheck { .. } => {}
            Op::AssignVar { dst, src, .. } => {
                let (s, t) = self.rv(i, src);
                let (d, _) = self.wv(i, dst);
                let v = self.take(&s, &t);
                self.set(&d, &t, &v);
            }
            Op::AssignPath { path, src, at } => {
                let (s, t) = self.rv(i, src);
                self.line("{");
                let v = self.take(&s, &t);
                let p = self.navigate(i, path, at, true)?;
                let drop = self.cx.types.drop(&t, &format!("*{p}"));
                self.line(format!("{drop} *{p} = {v};"));
                self.line("}");
            }
            Op::Ret { src } => {
                if self.discard {
                    // `-> T` left out: the value is thrown away, and Unit returned; the end
                    // drops it with every other variable.
                    self.line("ret_ = 0; goto done_;");
                } else {
                    let (s, t) = self.rv(i, src);
                    // `return x` of a parameter returns the variable itself (lowering's
                    // operand is not owned): the function borrows it, so the value
                    // returned is a copy, not the caller's reference.
                    let v = if self.is_param_var(src, &t) {
                        self.cx.types.dup(&t, &s)
                    } else {
                        self.take(&s, &t)
                    };
                    self.line(format!("ret_ = {v}; goto done_;"));
                }
            }
            Op::ForPrep { src, state, .. } if self.walks.contains_key(&i) => {
                if self.walks[&i].1.is_none() {
                    let (s, _) = self.rv(i, src);
                    let (w, _) = self.walk_vars(i);
                    self.set(&w, &Ty::Str, &format!("drc_str_dup({s})"));
                }
                let (cv, _) = self.wv(i, state + 1);
                self.line(format!("{cv} = 0;"));
            }
            Op::ForNext { state, var, to } if i > 0 && self.walks.contains_key(&(i - 1)) => {
                let (w, sep) = self.walk_vars(i - 1);
                let (cv, _) = self.rv(i, state + 1);
                let (vv, vt) = self.wv(i, var);
                self.line("{");
                if self.walks[&(i - 1)].0 == Walk::Chars {
                    self.line(format!(
                        "if ({cv} >= {w}->len) goto L{to}; int64_t k_ = drc_utf8_len((unsigned char){w}->b[{cv}]);"
                    ));
                    self.set(
                        &vv,
                        &vt,
                        &format!("drc_str_piece({w}->b + {cv}, (size_t)k_)"),
                    );
                    self.line(format!("{cv} += k_;"));
                } else {
                    self.line(format!(
                        "if ({cv} < 0) goto L{to}; const char *m_ = drc_find({w}->b + {cv}, {w}->len - {cv}, {sep}); int64_t e_ = m_ ? (int64_t)(m_ - {w}->b) : {w}->len;"
                    ));
                    self.set(
                        &vv,
                        &vt,
                        &format!("drc_str_piece({w}->b + {cv}, (size_t)(e_ - {cv}))"),
                    );
                    self.line(format!("{cv} = m_ ? e_ + {sep}->len : -1;"));
                }
                self.line("drc_step();");
                self.line("}");
            }
            Op::ForPrep { src, state, .. } => {
                let (s, st) = self.rv(i, src);
                let (sv, t) = self.wv(i, state);
                let (cv, _) = self.wv(i, state + 1);
                match st {
                    Ty::Str => {
                        let id = self.cx.types.id(&t);
                        self.set(
                            &sv,
                            &t,
                            &format!("(L{id} *)(void *)drc_str_pieces(1, {s}, NULL)"),
                        );
                    }
                    Ty::Map(..) => {
                        let id = self.cx.types.id(&st);
                        self.set(&sv, &t, &format!("mkeys{id}({s})"));
                    }
                    _ => {
                        let e = self.cx.types.dup(&t, &s);
                        self.set(&sv, &t, &e);
                    }
                }
                self.line(format!("{cv} = 0;"));
            }
            Op::ForNext { state, var, to } => {
                let (sv, _) = self.rv(i, state);
                let (cv, _) = self.rv(i, state + 1);
                let (vv, vt) = self.wv(i, var);
                self.line(format!("if ({cv} >= {sv}->len) goto L{to};"));
                let e = self.cx.types.dup(&vt, &format!("{sv}->d[{cv}]"));
                self.set(&vv, &vt, &e);
                self.line(format!("{cv} = {cv} + 1; drc_step();"));
            }
            Op::RangePrep { a, b, state, at } => {
                let (av, _) = self.rv(i, a);
                let (bv, _) = self.rv(i, b);
                let d = Diag::error("R010", HOLE, at);
                let (pre, post) = self.cx.around(&d);
                let mid = self
                    .cx
                    .text(format!(" is larger than the limit of {MAX_RANGE} items"));
                let s0 = self.var(state, &Ty::Int);
                let s1 = self.var(state + 1, &Ty::Int);
                self.line(format!(
                    "{{ I s_ = {av}, e_ = {bv}, n_; if (__builtin_sub_overflow(e_, s_, &n_)) n_ = s_ < 0 ? INT64_MAX : INT64_MIN; \
                     if (UNLIKELY(n_ > INT64_C({MAX_RANGE}))) drc_range(s_, e_, {pre}, {mid}, {post}); {s0} = s_; {s1} = e_; }}"
                ));
            }
            Op::RangeNext { state, var, to } => {
                let s0 = self.var(state, &Ty::Int);
                let s1 = self.var(state + 1, &Ty::Int);
                let v = self.var(var, &Ty::Int);
                self.line(format!(
                    "if ({s0} < {s1}) {{ {v} = {s0}; {s0} = {s0} + 1; drc_step(); }} else goto L{to};"
                ));
            }
            ref other => {
                return Err(refuse(format!("this construct (`{}`)", op_name(other)), at));
            }
        }
        Ok(())
    }

    /// `dst = code`, where `code` is an expression, or a statement that sets `dst` itself
    /// (an Int operation with its checks).
    fn assign(&mut self, dst: &str, t: &Ty, code: Code) {
        match code.stmt {
            Some(s) => self.line(s.replace(DST, dst)),
            None => self.set(dst, t, &code.expr),
        }
    }

    /// `a op b`: a C expression, or for the checked Int operations a statement. With
    /// `consume`, the left operand (a Str) is given up to `+`, which may grow it in place.
    fn binary(
        &mut self,
        op: BinOp,
        (a, ta): (&str, &Ty),
        (b, _tb): (&str, &Ty),
        k: Option<i64>,
        at: Span,
        consume: bool,
    ) -> Result<Code, Diag> {
        let cmp = match op {
            BinOp::Eq => Some("=="),
            BinOp::Ne => Some("!="),
            BinOp::Lt => Some("<"),
            BinOp::Le => Some("<="),
            BinOp::Gt => Some(">"),
            BinOp::Ge => Some(">="),
            _ => None,
        };
        let bad = || refuse(format!("`{}` on {ta}", op.symbol()), at);
        if let Some(c) = cmp {
            return Ok(Code::expr(match ta {
                Ty::Int | Ty::Float | Ty::Bool => format!("{a} {c} {b}"),
                Ty::Unit if op == BinOp::Eq => "1".into(),
                Ty::Unit if op == BinOp::Ne => "0".into(),
                Ty::Unit => {
                    // Unit is ordered, and always equal to itself.
                    if matches!(op, BinOp::Le | BinOp::Ge) {
                        "1".into()
                    } else {
                        "0".into()
                    }
                }
                _ if matches!(op, BinOp::Eq | BinOp::Ne) => {
                    let eq = self.cx.types.f("eq", ta);
                    let not = if op == BinOp::Ne { "!" } else { "" };
                    format!("{not}{eq}({a}, {b})")
                }
                _ if !comparable(ta, self.cx.decls, &mut vec![]) => return Err(bad()),
                _ => {
                    let f = self.cx.types.f("cmp", ta);
                    format!("{f}({a}, {b}) {c} 0")
                }
            }));
        }
        match ta {
            Ty::Int => {
                let (x, y) = match op {
                    BinOp::Add => (i64::MAX, 1),
                    BinOp::Sub => (i64::MIN, 1),
                    BinOp::Mul => (i64::MAX, 2),
                    BinOp::Div | BinOp::Rem => (i64::MIN, -1),
                    _ => return Err(bad()),
                };
                // The interpreter's own diagnostics for this operation, at this place.
                let ovf = diag_of(
                    binary_values(op, &Value::Int(x), &Value::Int(y), at),
                    || Diag::error("R003", HOLE, at),
                );
                let (pre, post) = self.cx.around(&ovf);
                let mac = match op {
                    BinOp::Add => "DRC_ADD",
                    BinOp::Sub => "DRC_SUB",
                    BinOp::Mul => "DRC_MUL",
                    BinOp::Div => "DRC_DIV",
                    _ => "DRC_REM",
                };
                if matches!(op, BinOp::Div | BinOp::Rem) {
                    let zero = diag_of(
                        binary_values(op, &Value::Int(1), &Value::Int(0), at),
                        || Diag::error("R004", "division by zero", at),
                    );
                    let zero = self.cx.rendered(&zero);
                    // A literal divisor other than 0 and -1 needs neither check.
                    if let Some(k) = k
                        && k != 0
                        && k != -1
                    {
                        let c = if op == BinOp::Div { "/" } else { "%" };
                        return Ok(Code::expr(format!("{a} {c} {b}")));
                    }
                    return Ok(Code::stmt(format!(
                        "{mac}({DST}, {a}, {b}, {zero}, {pre}, {post});"
                    )));
                }
                Ok(Code::stmt(format!(
                    "{mac}({DST}, {a}, {b}, {pre}, {post});"
                )))
            }
            Ty::Float => {
                let c = match op {
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    BinOp::Div | BinOp::Rem => "/",
                    _ => return Err(bad()),
                };
                if matches!(op, BinOp::Div | BinOp::Rem) {
                    let zero = diag_of(
                        binary_values(op, &Value::Float(1.0), &Value::Float(0.0), at),
                        || Diag::error("R004", "division by zero", at),
                    );
                    let zero = self.cx.rendered(&zero);
                    let rem = op == BinOp::Rem;
                    return Ok(Code::stmt(format!(
                        "{{ F x_ = {a}, y_ = {b}; if (UNLIKELY(y_ == 0.0)) drc_fail({zero}); {DST} = {value}; }}",
                        value = if rem { "fmod(x_, y_)" } else { "x_ / y_" }
                    )));
                }
                Ok(Code::expr(format!("{a} {c} {b}")))
            }
            Ty::Str if op == BinOp::Add => {
                if consume {
                    let z = "0";
                    let tmp = self.fresh();
                    self.line(format!("S {tmp} = {a}; {a} = {z};"));
                    Ok(Code::expr(format!("drc_str_cat_owned({tmp}, {b})")))
                } else {
                    Ok(Code::expr(format!("drc_str_cat({a}, {b})")))
                }
            }
            Ty::List(_) if op == BinOp::Add => {
                let n = self.cx.types.id(ta);
                Ok(Code::expr(format!("lcat{n}({a}, {b})")))
            }
            Ty::Big => {
                let k = match op {
                    BinOp::Add => 0,
                    BinOp::Sub => 1,
                    BinOp::Mul => 2,
                    BinOp::Div => 3,
                    BinOp::Rem => 4,
                    _ => return Err(bad()),
                };
                let tmp = self.fresh();
                self.line(format!("void *{tmp} = drc_rt_big_op({k}, {a}->n, {b}->n);"));
                if k >= 3 {
                    let zero = Value::Big(Arc::new(crate::bigint::BigInt::from_i64(0)));
                    let one = Value::Big(Arc::new(crate::bigint::BigInt::from_i64(1)));
                    let dg = diag_of(binary_values(op, &one, &zero, at), || {
                        Diag::error("R004", "division by zero", at)
                    });
                    let fail = self.cx.rendered(&dg);
                    self.line(format!("if (UNLIKELY(!{tmp})) drc_fail({fail});"));
                }
                Ok(Code::expr(format!("drc_big_wrap({tmp})")))
            }
            _ => Err(bad()),
        }
    }

    /// The C test of a pattern on the value `x` of type `t`.
    fn pat_test(&mut self, p: &Pat, t: &Ty, x: &str) -> Result<String, String> {
        Ok(match (p, t) {
            (Pat::Wild | Pat::Bind(_), _) => "1".into(),
            (Pat::Int(n), _) => format!("{x} == {}", int_lit(*n)),
            (Pat::Bool(b), _) => format!("{x} == {}", u8::from(*b)),
            (Pat::Str(s), _) => {
                let l = self.cx.lit(s);
                format!("drc_str_eq({x}, {l})")
            }
            (Pat::Ok(i), Ty::Res(o, _)) => {
                let o = (**o).clone();
                format!("{x}.ok && ({})", self.pat_test(i, &o, &format!("{x}.o"))?)
            }
            (Pat::Err(i), Ty::Res(_, e)) => {
                let e = (**e).clone();
                format!("!{x}.ok && ({})", self.pat_test(i, &e, &format!("{x}.e"))?)
            }
            (Pat::Some(i), Ty::Opt(o)) => {
                let o = (**o).clone();
                format!("{x}.some && ({})", self.pat_test(i, &o, &format!("{x}.v"))?)
            }
            (Pat::None, Ty::Opt(_)) => format!("!{x}.some"),
            (Pat::Variant(name, subs, _), Ty::Enum(_)) => {
                let (_, k, fields) = self
                    .cx
                    .decls
                    .variant(name)
                    .ok_or_else(|| format!("the enum variant `{name}`"))?;
                let fields = fields.to_vec();
                let tag = self.cx.types.tag(t, x);
                let mut s = format!("{tag} == {k}");
                for (j, (sp, ft)) in subs.iter().zip(&fields).enumerate() {
                    let fx = self.cx.types.payload(t, x, k, j);
                    let _ = write!(s, " && ({})", self.pat_test(sp, ft, &fx)?);
                }
                s
            }
            (Pat::Tuple(subs, _), Ty::Tup(ts)) => {
                let ts = ts.clone();
                let mut s = String::from("1");
                for (j, (sp, ft)) in subs.iter().zip(&ts).enumerate() {
                    let fx = self.cx.types.field(t, x, j);
                    let _ = write!(s, " && ({})", self.pat_test(sp, ft, &fx)?);
                }
                s
            }
            (Pat::Or(alts, _), _) => {
                let mut parts = vec![];
                for a in alts {
                    parts.push(format!("({})", self.pat_test(a, t, x)?));
                }
                parts.join(" || ")
            }
            _ => return Err("a pattern of another type".into()),
        })
    }

    /// The bindings of a pattern that matched `x`: copies into `binds..`.
    fn bind(&mut self, i: usize, p: &Pat, t: &Ty, x: &str, binds: Reg) -> Result<(), String> {
        let mut out = vec![];
        self.bind_paths(p, t, x, &mut out)?;
        for (k, (e, et)) in out.into_iter().enumerate() {
            let (v, _) = self.wv(i, binds + k as u32);
            let d = self.cx.types.dup(&et, &e);
            self.set(&v, &et, &d);
        }
        Ok(())
    }

    fn bind_paths(
        &mut self,
        p: &Pat,
        t: &Ty,
        x: &str,
        out: &mut Vec<(String, Ty)>,
    ) -> Result<(), String> {
        match (p, t) {
            (Pat::Bind(_), _) => out.push((x.to_string(), t.clone())),
            (Pat::Ok(i), Ty::Res(o, _)) => {
                self.bind_paths(i, &o.clone(), &format!("{x}.o"), out)?
            }
            (Pat::Err(i), Ty::Res(_, e)) => {
                self.bind_paths(i, &e.clone(), &format!("{x}.e"), out)?
            }
            (Pat::Some(i), Ty::Opt(o)) => self.bind_paths(i, &o.clone(), &format!("{x}.v"), out)?,
            (Pat::Variant(name, subs, _), Ty::Enum(_)) => {
                let (_, k, fields) = self
                    .cx
                    .decls
                    .variant(name)
                    .ok_or_else(|| format!("the enum variant `{name}`"))?;
                let fields = fields.to_vec();
                for (j, (sp, ft)) in subs.iter().zip(&fields).enumerate() {
                    let fx = self.cx.types.payload(t, x, k, j);
                    self.bind_paths(sp, ft, &fx, out)?;
                }
            }
            (Pat::Tuple(subs, _), Ty::Tup(ts)) => {
                let ts = ts.clone();
                for (j, (sp, ft)) in subs.iter().zip(&ts).enumerate() {
                    let fx = self.cx.types.field(t, x, j);
                    self.bind_paths(sp, ft, &fx, out)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Emits the steps down a path, each making its value unique first, and returns the C
    /// pointer to the place.
    fn navigate(&mut self, i: usize, path: u32, at: Span, create: bool) -> Result<String, Diag> {
        let p = &self.c.paths[path as usize];
        let (root, mut t) = self.rv(i, p.root);
        let mut cur = self.fresh();
        let ct = self.cx.types.c(&t);
        self.line(format!("{ct} *{cur} = &{root};"));
        for (si, s) in p.segs.iter().enumerate() {
            let next = self.fresh();
            match s {
                PathSeg::Index(r, iat) if matches!(t, Ty::Map(..)) => {
                    let (k, kt) = self.rv(i, *r);
                    let Ty::Map(_, v, _) = t.clone() else {
                        unreachable!()
                    };
                    let n = self.cx.types.id(&t);
                    let vc = self.cx.types.c(&v);
                    self.line(format!("muniq{n}({cur});"));
                    if create && si + 1 == p.segs.len() {
                        // `m[k] = v` adds a new key.
                        self.line(format!("{vc} *{next} = mslot{n}(*{cur}, {k});"));
                    } else {
                        let probe = key_probe(&kt)
                            .ok_or_else(|| refuse(format!("a map with keys of type {kt}"), at))?;
                        let mut root = Value::Map(Arc::new(super::MapItems::default()));
                        let diag = diag_of(
                            navigate(&mut root, vec![Seg::Index(probe, *iat)], at, false),
                            || Diag::error("R013", HOLE, *iat),
                        );
                        let (pre, post) = self.cx.around(&diag);
                        let kr = self.cx.types.f("repr", &kt);
                        self.line(format!(
                            "{vc} *{next} = mfind{n}(*{cur}, {k}); if (UNLIKELY(!{next})) {{ DBuf b_ = {{0}}; drc_buf_c(&b_, \"key \"); {kr}(&b_, {k}); drc_buf_c(&b_, \" is not in the map\"); drc_fail_buf(&b_, {pre}, {post}); }}"
                        ));
                    }
                    t = *v;
                }
                PathSeg::Field(name) => {
                    let k = match &t {
                        Ty::Rec(r) => self.cx.decls.field(r, name).map(|(k, _)| k),
                        Ty::Tup(_) => name.parse::<usize>().ok(),
                        _ => None,
                    };
                    let Some(k) = k else {
                        return Err(refuse(format!("the field `.{name}`"), at));
                    };
                    let ft = match &t {
                        Ty::Rec(_) | Ty::Tup(_) => self.cx.types.fields_of(&t)[k].1.clone(),
                        _ => unreachable!(),
                    };
                    let fc = self.cx.types.c(&ft);
                    if self.cx.types.is_boxed(&t) {
                        let n = self.cx.types.id(&t);
                        self.line(format!("uniq{n}({cur});"));
                    }
                    let fx = self.cx.types.field(&t, &format!("*{cur}"), k);
                    self.line(format!("{fc} *{next} = &{fx};"));
                    t = ft;
                }
                PathSeg::Index(r, iat) => {
                    let (ix, _) = self.rv(i, *r);
                    let Ty::List(e) = t.clone() else {
                        return Err(refuse("an assignment to an item of this type", at));
                    };
                    let n = self.cx.types.id(&t);
                    self.line(format!("luniq{n}({cur});"));
                    let probe = Value::List(std::sync::Arc::new(vec![]));
                    let mut root = probe;
                    let diag = diag_of(
                        navigate(&mut root, vec![Seg::Index(Value::Int(0), *iat)], at, false),
                        || Diag::error("R005", HOLE, *iat),
                    );
                    let fail =
                        self.fail_msg(&diag, 0, [&ix, &format!("(*{cur})->len"), "0"], "0.0", None);
                    self.line(format!(
                        "if (UNLIKELY((uint64_t){ix} >= (uint64_t)(*{cur})->len)) {fail}"
                    ));
                    let ec = self.cx.types.c(&e);
                    self.line(format!("{ec} *{next} = &(*{cur})->d[{ix}];"));
                    t = *e;
                }
            }
            cur = next;
        }
        Ok(cur)
    }

    fn method_mut(&mut self, i: usize, op: &Op) -> Result<(), Diag> {
        let Op::MethodMut {
            name,
            path,
            args,
            n,
            dst,
            at,
            ..
        } = *op
        else {
            return Ok(());
        };
        let name = self.c.names[name as usize].as_str();
        let mut vals = vec![];
        for k in 0..n {
            vals.push(self.rv(i, args + k));
        }
        let (d, dt) = self.wv(i, dst);
        self.line("{");
        let p = self.navigate(i, path, at, false)?;
        // The list's type: the slot's.
        let lt = {
            let pt = &self.c.paths[path as usize];
            let mut t = self.read[&(i, pt.root)].clone();
            for s in &pt.segs {
                t = match (s, t) {
                    (PathSeg::Field(f), t @ (Ty::Rec(_) | Ty::Tup(_))) => {
                        let fs = self.cx.types.fields_of(&t);
                        let k = match &t {
                            Ty::Rec(_) => fs.iter().position(|(n, _)| n == f).unwrap_or(0),
                            _ => f.parse::<usize>().unwrap_or(0),
                        };
                        fs[k].1.clone()
                    }
                    (PathSeg::Index(..), Ty::List(e)) => *e,
                    (PathSeg::Index(..), Ty::Map(_, v, _)) => *v,
                    _ => return Err(refuse("this change of a value", at)),
                };
            }
            t
        };
        let id = self.cx.types.id(&lt);
        if matches!(lt, Ty::Map(..) | Ty::Heap(_)) {
            match (&lt, name) {
                (Ty::Map(_, v, _), "insert") => {
                    let vc = self.cx.types.c(v);
                    let x = self.take(&vals[1].0, &vals[1].1);
                    let drop = self.cx.types.drop(v, "*s_");
                    self.line(format!(
                        "muniq{id}({p}); {{ {vc} *s_ = mslot{id}(*{p}, {}); {drop} *s_ = {x}; }}",
                        vals[0].0
                    ));
                    self.set(&d, &dt, "0");
                }
                (Ty::Map(..), "remove") => {
                    self.set(&d, &dt, &format!("mrem{id}({p}, {})", vals[0].0));
                }
                (Ty::Heap(_), "push") => {
                    let x = self.take(&vals[0].0, &vals[0].1);
                    self.line(format!("hpush{id}({p}, {x});"));
                    self.set(&d, &dt, "0");
                }
                (Ty::Heap(_), "pop") => {
                    self.set(&d, &dt, &format!("hpop{id}({p})"));
                }
                _ => return Err(refuse(format!("the method `.{name}()` here"), at)),
            }
            self.line("}");
            for (v, t) in vals {
                self.release(&v, &t);
            }
            return Ok(());
        }
        let Ty::List(e) = lt.clone() else {
            return Err(refuse(format!("the method `.{name}()` here"), at));
        };
        match name {
            "push" => {
                let v = self.take(&vals[0].0, &vals[0].1);
                self.line(format!("lpush{id}({p}, {v});"));
                self.set(&d, &dt, "0");
            }
            "pop" => {
                let oc = self.cx.types.c(&dt);
                self.line(format!("luniq{id}({p});"));
                self.set(
                    &d,
                    &dt,
                    &format!("((*{p})->len ? (({oc}){{.some = 1, .v = (*{p})->d[--(*{p})->len]}}) : (({oc}){{0}}))"),
                );
            }
            "insert" => {
                let (ix, _) = vals[0].clone();
                let probe = &mut Value::List(std::sync::Arc::new(vec![]));
                let diag = diag_of(
                    mutate(probe, "insert", vec![Value::Int(-1), Value::Unit], at),
                    || Diag::error("R005", HOLE, at),
                );
                let fail =
                    self.fail_msg(&diag, 4, [&ix, &format!("(*{p})->len"), "0"], "0.0", None);
                self.line(format!(
                    "if (UNLIKELY({ix} < 0 || {ix} > (*{p})->len)) {fail}"
                ));
                let v = self.take(&vals[1].0, &vals[1].1);
                let ec = self.cx.types.c(&e);
                self.line(format!(
                    "luniq{id}({p}); {{ L{id} *l_ = *{p}; if (l_->len == l_->cap) drc_list_grow((DList *)(void *)l_, l_->len + 1, sizeof({ec})); memmove(&l_->d[{ix} + 1], &l_->d[{ix}], (size_t)(l_->len - {ix}) * sizeof({ec})); l_->d[{ix}] = {v}; l_->len++; }}"
                ));
                self.set(&d, &dt, "0");
            }
            "remove" => {
                let (ix, _) = vals[0].clone();
                let probe = &mut Value::List(std::sync::Arc::new(vec![]));
                let diag = diag_of(mutate(probe, "remove", vec![Value::Int(-1)], at), || {
                    Diag::error("R005", HOLE, at)
                });
                let fail =
                    self.fail_msg(&diag, 0, [&ix, &format!("(*{p})->len"), "0"], "0.0", None);
                self.line(format!(
                    "if (UNLIKELY((uint64_t){ix} >= (uint64_t)(*{p})->len)) {fail}"
                ));
                let ec = self.cx.types.c(&e);
                let tmp = self.fresh();
                self.line(format!(
                    "luniq{id}({p}); {ec} {tmp}; {{ L{id} *l_ = *{p}; {tmp} = l_->d[{ix}]; memmove(&l_->d[{ix}], &l_->d[{ix} + 1], (size_t)(l_->len - {ix} - 1) * sizeof({ec})); l_->len--; }}"
                ));
                self.set(&d, &dt, &tmp);
            }
            _ => return Err(refuse(format!("the method `.{name}()` here"), at)),
        }
        self.line("}");
        for (v, t) in vals {
            self.release(&v, &t);
        }
        Ok(())
    }

    fn builtin(&mut self, it: &mut Interp<'_>, i: usize, op: &Op) -> Result<(), Diag> {
        let Op::CallBuiltin {
            name,
            args,
            n,
            dst,
            at,
        } = *op
        else {
            return Ok(());
        };
        let name = self.c.names[name as usize].as_str();
        let mut vals = vec![];
        for k in 0..n {
            vals.push(self.rv(i, args + k));
        }
        let (d, dt) = self.wv(i, dst);
        self.builtin_effect(name, at);
        match name {
            "print" | "eprint" => {
                let stream = if name == "print" { "stdout" } else { "stderr" };
                if stream == "stderr" {
                    self.line("fflush(stdout);");
                }
                let (v, t) = vals[0].clone();
                match t {
                    Ty::Int => self.line(format!("drc_print_i({v}, {stream});")),
                    Ty::Str => self.line(format!("drc_print_s({v}, {stream});")),
                    _ => {
                        let show = self.cx.types.f("show", &t);
                        self.line(format!(
                            "{{ DBuf b_ = {{0}}; {show}(&b_, {v}); drc_buf_print(&b_, {stream}); }}"
                        ));
                    }
                }
                self.set(&d, &dt, "0");
            }
            "min" | "max" => {
                let ((x, t), (y, _)) = (vals[0].clone(), vals[1].clone());
                let is_min = u8::from(name == "min");
                let first = match t {
                    Ty::Int | Ty::Float => format!("(({x} <= {y}) == {is_min})"),
                    _ => {
                        let cmp = self.cx.types.f("cmp", &t);
                        format!("(({cmp}({x}, {y}) <= 0) == {is_min})")
                    }
                };
                let tmp = self.fresh();
                let ct = self.cx.types.c(&t);
                let dx = self.cx.types.dup(&t, &x);
                let dy = self.cx.types.dup(&t, &y);
                self.line(format!("{ct} {tmp} = {first} ? {dx} : {dy};"));
                self.set(&d, &dt, &tmp);
            }
            "range" => {
                let ((a, _), (b, _)) = (vals[0].clone(), vals[1].clone());
                let diag = diag_of(
                    it.call_builtin("range", vec![Value::Int(0), Value::Int(i64::MAX)], at),
                    || Diag::error("R010", HOLE, at),
                );
                let (pre, post) = self.cx.around(&diag);
                let mid = self
                    .cx
                    .text(format!(" is larger than the limit of {MAX_RANGE} items"));
                let id = self.cx.types.id(&dt);
                let tmp = self.fresh();
                self.line(format!(
                    "L{id} *{tmp}; {{ I s_ = {a}, e_ = {b}, n_; if (__builtin_sub_overflow(e_, s_, &n_)) n_ = s_ < 0 ? INT64_MAX : INT64_MIN; \
                     if (UNLIKELY(n_ > INT64_C({MAX_RANGE}))) drc_range(s_, e_, {pre}, {mid}, {post}); \
                     {tmp} = lnew{id}(n_ > 0 ? n_ : 0); for (I k_ = s_; k_ < e_; k_++) {tmp}->d[{tmp}->len++] = k_; }}"
                ));
                self.set(&d, &dt, &tmp);
            }
            "from_code" => {
                let (a, _) = vals[0].clone();
                let diag = diag_of(
                    it.call_builtin("from_code", vec![Value::Int(-1)], at),
                    || Diag::error("R006", HOLE, at),
                );
                let fail = self.fail_msg(&diag, 7, [&a, "0", "0"], "0.0", None);
                let tmp = self.fresh();
                self.line(format!(
                    "RtBuf {tmp} = drc_rt_from_code({a}); if (UNLIKELY(!{tmp}.ptr)) {fail}"
                ));
                self.set(&d, &dt, &format!("drc_rt_take({tmp})"));
            }
            "Map" | "Heap" | crate::types::HASHMAP => {
                let id = self.cx.types.id(&dt);
                let f = if name == "Heap" { "hnew" } else { "mnew" };
                self.set(&d, &dt, &format!("{f}{id}()"));
            }
            "big" => {
                let (a, _) = vals[0].clone();
                self.set(&d, &dt, &format!("drc_big_wrap(drc_rt_big_of({a}))"));
            }
            // 0.9.10 (RFC 0011, 9.1): the prelude functions of a command-line program.
            "args" => {
                let id = self.cx.types.id(&dt);
                let tmp = self.fresh();
                self.line(format!(
                    "L{id} *{tmp} = lnew{id}(0); {{ RtBuf b_ = drc_rt_args(); size_t o_ = 0; while (o_ < b_.len) {{ size_t n_ = strlen((const char *)b_.ptr + o_); lpush{id}(&{tmp}, drc_str_of((const char *)b_.ptr + o_, n_)); o_ += n_ + 1; }} drc_rt_buf_free(b_); }}"
                ));
                self.set(&d, &dt, &tmp);
            }
            "cwd" => self.set(&d, &dt, "drc_rt_take(drc_rt_cwd())"),
            "read_line" => {
                let dc = self.cx.types.c(&dt);
                let tmp = self.fresh();
                self.line(format!(
                    "{dc} {tmp} = {{0}}; {{ bool g_ = 0; fflush(stdout); RtBuf b_ = drc_rt_read_line(&g_); if (g_) {{ {tmp}.some = 1; {tmp}.v = drc_rt_take(b_); }} else drc_rt_buf_free(b_); }}"
                ));
                self.set(&d, &dt, &tmp);
            }
            "read_stdin" => {
                let dc = self.cx.types.c(&dt);
                let tmp = self.fresh();
                self.line(format!(
                    "{dc} {tmp} = {{0}}; {{ bool k_ = 0; S s_ = drc_rt_take(drc_rt_read_stdin(&k_)); if (k_) {{ {tmp}.ok = 1; {tmp}.o = s_; }} else {tmp}.e = s_; }}"
                ));
                self.set(&d, &dt, &tmp);
            }
            "env_vars" => {
                let id = self.cx.types.id(&dt);
                let tmp = self.fresh();
                self.line(format!(
                    "M{id} *{tmp} = mnew{id}(); {{ RtBuf b_ = drc_rt_env_vars(); size_t o_ = 0; \
                     while (o_ < b_.len) {{ size_t kn_ = strlen((const char *)b_.ptr + o_); S k_ = drc_str_of((const char *)b_.ptr + o_, kn_); o_ += kn_ + 1; \
                     size_t vn_ = strlen((const char *)b_.ptr + o_); S v_ = drc_str_of((const char *)b_.ptr + o_, vn_); o_ += vn_ + 1; \
                     S *s_ = mslot{id}({tmp}, k_); if (*s_) drc_str_drop(*s_); *s_ = v_; drc_str_drop(k_); }} drc_rt_buf_free(b_); }}"
                ));
                self.set(&d, &dt, &tmp);
            }
            // std.json's R701 (RFC 0011, 4.3): the message is the program's own text.
            "__r701" => {
                let (a, _) = vals[0].clone();
                let dg = diag_of(
                    it.call_builtin("__r701", vec![Value::Str(HOLE.into())], at),
                    || Diag::error("R701", HOLE, at),
                );
                let fail = self.fail_msg(&dg, 18, ["0", "0", "0"], "0.0", Some(&a));
                self.line(fail);
                let z = self.cx.types.zero(&dt);
                self.set(&d, &dt, &z);
            }
            "exit" => {
                let (a, _) = vals[0].clone();
                let dg =
                    Diag::error("R006", HOLE, at).with_fix("use 0 for success and 1 for a failure");
                let fail = self.fail_msg(&dg, 13, [&a, "0", "0"], "0.0", None);
                self.line(format!("if (UNLIKELY({a} < 0 || {a} > 255)) {fail}"));
                self.line(format!("drc_exit({a});"));
                let z = self.cx.types.zero(&dt);
                self.set(&d, &dt, &z);
            }
            _ => return Err(refuse(format!("the built-in function `{name}`"), at)),
        }
        for (v, t) in vals {
            self.release(&v, &t);
        }
        Ok(())
    }

    fn method(&mut self, it: &mut Interp<'_>, i: usize, op: &Op) -> Result<(), Diag> {
        let Op::Method {
            name,
            recv,
            args,
            n,
            dst,
            at,
            ..
        } = *op
        else {
            return Ok(());
        };
        let name = self.c.names[name as usize].as_str();
        let (x, xt) = self.rv(i, recv);
        if let Some(&p) = self.walk_methods.get(&i) {
            // The loop at `p` walks the string itself: it keeps it (and the separator).
            let (w, sep) = self.walk_vars(p);
            if name == "split" {
                let (q, _) = self.rv(i, args);
                let dg = diag_of(
                    it.method(
                        &Value::Str(crate::interp::Text::from(String::new())),
                        name,
                        vec![Value::Str(crate::interp::Text::from(String::new()))],
                        at,
                    ),
                    || Diag::error("R006", HOLE, at),
                );
                let fail = self.cx.rendered(&dg);
                self.line(format!("if (UNLIKELY({q}->len == 0)) drc_fail({fail});"));
                self.set(&sep, &Ty::Str, &format!("drc_str_dup({q})"));
            }
            self.set(&w, &Ty::Str, &format!("drc_str_dup({x})"));
            for k in 0..n {
                let (v, t) = self.rv(i, args + k);
                self.release(&v, &t);
            }
            return Ok(());
        }
        let mut vals = vec![];
        for k in 0..n {
            vals.push(self.rv(i, args + k));
        }
        let (d, dt) = self.wv(i, dst);
        let a = |k: usize| vals[k].0.clone();
        let dc = self.cx.types.c(&dt);
        // The interpreter's diagnostic for this method on `probe`.
        let diag = |it: &mut Interp<'_>, probe: Value, args: Vec<Value>| -> Diag {
            diag_of(it.method(&probe, name, args, at), || {
                Diag::error("R006", HOLE, at)
            })
        };
        let e: String = match (&xt, name) {
            (_, "to_str") => match &xt {
                Ty::Str => self.cx.types.dup(&xt, &x),
                Ty::Int => format!("drc_int_str({x})"),
                _ => {
                    let show = self.cx.types.f("show", &xt);
                    let tmp = self.fresh();
                    self.line(format!("DBuf {tmp} = {{0}}; {show}(&{tmp}, {x});"));
                    format!("drc_buf_str(&{tmp})")
                }
            },
            (Ty::Str, "len") => format!("drc_str_chars({x})"),
            (Ty::Str, "is_empty") => format!("{x}->len == 0"),
            (Ty::Str, "upper" | "lower" | "reverse") => {
                let k = match name {
                    "upper" => 0,
                    "lower" => 1,
                    _ => 2,
                };
                format!("drc_rt_take(drc_rt_str_map({k}, {x}->b, (size_t){x}->len))")
            }
            (Ty::Str, "trim") => {
                let tmp = self.fresh();
                self.line(format!(
                    "size_t {tmp}[2]; drc_rt_str_trim({x}->b, (size_t){x}->len, {tmp});"
                ));
                format!("drc_str_piece({x}->b + {tmp}[0], {tmp}[1] - {tmp}[0])")
            }
            (Ty::Str, "contains") => format!("drc_str_find({x}, {})", a(0)),
            (Ty::Str, "starts_with") => format!(
                "({q}->len <= {x}->len && memcmp({x}->b, {q}->b, (size_t){q}->len) == 0)",
                q = a(0)
            ),
            (Ty::Str, "ends_with") => format!(
                "({q}->len <= {x}->len && memcmp({x}->b + ({x}->len - {q}->len), {q}->b, (size_t){q}->len) == 0)",
                q = a(0)
            ),
            (Ty::Str, "split" | "split_once") => {
                let dg = diag(
                    it,
                    Value::Str(crate::interp::Text::from(String::new())),
                    vec![Value::Str(crate::interp::Text::from(String::new()))],
                );
                let fail = self.cx.rendered(&dg);
                self.line(format!(
                    "if (UNLIKELY({}->len == 0)) drc_fail({fail});",
                    a(0)
                ));
                if name == "split" {
                    let id = self.cx.types.id(&dt);
                    format!("(L{id} *)(void *)drc_str_pieces(0, {x}, {})", a(0))
                } else {
                    let Ty::Opt(tt) = &dt else {
                        return Err(refuse("`.split_once()` here", at));
                    };
                    let tid = self.cx.types.id(tt);
                    let tmp = self.fresh();
                    let q = a(0);
                    self.line(format!(
                        "{dc} {tmp} = {{0}}; {{ const char *m_ = drc_memmem({x}->b, (size_t){x}->len, {q}->b, (size_t){q}->len); if (m_) {{ size_t o_ = (size_t)(m_ - {x}->b); {tmp}.some = 1; {tmp}.v = mk{tid}(drc_str_piece({x}->b, o_), drc_str_piece({x}->b + o_ + {q}->len, (size_t)({x}->len - (int64_t)o_ - {q}->len))); }} }}"
                    ));
                    tmp
                }
            }
            (Ty::Str, "chars" | "words" | "lines") => {
                let k = match name {
                    "chars" => 1,
                    "words" => 2,
                    _ => 3,
                };
                let id = self.cx.types.id(&dt);
                format!("(L{id} *)(void *)drc_str_pieces({k}, {x}, NULL)")
            }
            (Ty::Str, "replace") => {
                let dg = diag(
                    it,
                    Value::Str(crate::interp::Text::from(String::new())),
                    vec![
                        Value::Str(crate::interp::Text::from(String::new())),
                        Value::Str(crate::interp::Text::from(String::new())),
                    ],
                );
                let fail = self.cx.rendered(&dg);
                let (p, q) = (a(0), a(1));
                self.line(format!("if (UNLIKELY({p}->len == 0)) drc_fail({fail});"));
                format!(
                    "drc_rt_take(drc_rt_str_replace({x}->b, (size_t){x}->len, {p}->b, (size_t){p}->len, {q}->b, (size_t){q}->len))"
                )
            }
            (Ty::Str, "repeat") => {
                let dg = diag(it, Value::Str("a".into()), vec![Value::Int(-1)]);
                let k = a(0);
                let fail = self.fail_msg(&dg, 9, [&k, &MAX_RANGE.to_string(), "0"], "0.0", None);
                let tmp = self.fresh();
                self.line(format!(
                    "{{ I m_; if (UNLIKELY({k} < 0 || __builtin_mul_overflow({x}->len, {k}, &m_) || m_ > INT64_C({MAX_RANGE}))) {fail} }}"
                ));
                self.line(format!(
                    "S {tmp} = drc_str_new({x}->len * {k}); for (I j_ = 0; j_ < {k}; j_++) memcpy({tmp}->b + j_ * {x}->len, {x}->b, (size_t){x}->len);"
                ));
                tmp
            }
            (Ty::Str, "is_digit" | "is_alpha" | "is_space") => {
                let k = match name {
                    "is_digit" => 0,
                    "is_alpha" => 1,
                    _ => 2,
                };
                format!("drc_rt_str_is({k}, {x}->b, (size_t){x}->len)")
            }
            (Ty::Str, "code") => {
                let dg = diag(it, Value::Str("ab".into()), vec![]);
                let fail = self.fail_msg(&dg, 5, ["0", "0", "0"], "0.0", Some(&x));
                let tmp = self.fresh();
                self.line(format!(
                    "I {tmp} = drc_str_code({x}); if (UNLIKELY({tmp} < 0)) {fail}"
                ));
                tmp
            }
            (Ty::Str | Ty::List(_), "slice" | "slice_from") => {
                let len = self.fresh();
                let lenx = if xt == Ty::Str {
                    format!("drc_str_chars({x})")
                } else {
                    format!("{x}->len")
                };
                self.line(format!("I {len} = {lenx};"));
                let probe = if xt == Ty::Str {
                    Value::Str(crate::interp::Text::from(String::new()))
                } else {
                    Value::List(std::sync::Arc::new(vec![]))
                };
                let (from, to) = if name == "slice" {
                    let dg = diag(it, probe, vec![Value::Int(1), Value::Int(0)]);
                    let fail = self.fail_msg(&dg, 2, [&a(0), &a(1), &len], "0.0", None);
                    self.line(format!(
                        "if (UNLIKELY({f} < 0 || {t} < {f} || {t} > {len})) {fail}",
                        f = a(0),
                        t = a(1)
                    ));
                    (a(0), a(1))
                } else {
                    let dg = diag(it, probe, vec![Value::Int(-1)]);
                    let fail = self.fail_msg(&dg, 3, [&a(0), &len, "0"], "0.0", None);
                    self.line(format!(
                        "if (UNLIKELY({f} < 0 || {f} > {len})) {fail}",
                        f = a(0)
                    ));
                    (a(0), len.clone())
                };
                if xt == Ty::Str {
                    let tmp = self.fresh();
                    self.line(format!(
                        "size_t {tmp}[2]; drc_str_char_range({x}, {from}, {to}, {tmp});"
                    ));
                    format!("drc_str_piece({x}->b + {tmp}[0], {tmp}[1] - {tmp}[0])")
                } else {
                    let id = self.cx.types.id(&xt);
                    format!("lslice{id}({x}, {from}, {to})")
                }
            }
            (Ty::Str, "index_of") => {
                let tmp = self.fresh();
                let q = a(0);
                self.line(format!(
                    "I {tmp} = drc_rt_str_index_of({x}->b, (size_t){x}->len, {q}->b, (size_t){q}->len);"
                ));
                format!("({tmp} >= 0 ? (({dc}){{.some = 1, .v = {tmp}}}) : (({dc}){{0}}))")
            }
            (Ty::Str, "parse_int") => {
                let tmp = self.fresh();
                self.line(format!(
                    "{dc} {tmp} = {{0}}; if (drc_rt_str_parse_int({x}->b, (size_t){x}->len, &{tmp}.o)) {tmp}.ok = 1; else {tmp}.e = drc_rt_take(drc_rt_msg(6, 0, 0, 0, 0.0, {x}->b, (size_t){x}->len));"
                ));
                tmp
            }
            (Ty::Int, "to_float") => format!("(F){x}"),
            (Ty::Int, "to_int") | (Ty::Float, "to_float") => x.clone(),
            (Ty::Int, "abs") => {
                let dg = diag(it, Value::Int(i64::MIN), vec![]);
                let fail = self.cx.rendered(&dg);
                self.line(format!("if (UNLIKELY({x} == INT64_MIN)) drc_fail({fail});"));
                format!("({x} < 0 ? -{x} : {x})")
            }
            (Ty::Float, "abs") => format!("fabs({x})"),
            (Ty::Float, "to_int") => {
                let dg = diag(it, Value::Float(f64::INFINITY), vec![]);
                let fail = self.fail_msg(&dg, 8, ["0", "0", "0"], &x, None);
                self.line(format!("if (UNLIKELY(!drc_rt_float_fits_int({x}))) {fail}"));
                format!("(I)trunc({x})")
            }
            (Ty::List(_), "len") => format!("{x}->len"),
            (Ty::List(_), "is_empty") => format!("{x}->len == 0"),
            (Ty::List(e), "contains" | "index_of") => {
                let eq = self.cx.types.f("eq", e);
                let tmp = self.fresh();
                let q = a(0);
                self.line(format!(
                    "I {tmp} = -1; for (int64_t j_ = 0; j_ < {x}->len; j_++) if ({eq}({x}->d[j_], {q})) {{ {tmp} = j_; break; }}"
                ));
                if name == "contains" {
                    format!("{tmp} >= 0")
                } else {
                    format!("({tmp} >= 0 ? (({dc}){{.some = 1, .v = {tmp}}}) : (({dc}){{0}}))")
                }
            }
            (Ty::List(e), "get" | "first" | "last") => {
                let ix = match name {
                    "get" => a(0),
                    "first" => "0".into(),
                    _ => format!("({x}->len - 1)"),
                };
                let ed = self.cx.types.dup(e, &format!("{x}->d[{ix}]"));
                format!(
                    "((uint64_t)({ix}) < (uint64_t){x}->len ? (({dc}){{.some = 1, .v = {ed}}}) : (({dc}){{0}}))"
                )
            }
            (Ty::List(e), "reverse") => {
                let id = self.cx.types.id(&xt);
                let tmp = self.fresh();
                let ed = self.cx.types.dup(e, &format!("{x}->d[j_]"));
                self.line(format!(
                    "L{id} *{tmp} = lnew{id}({x}->len); for (int64_t j_ = {x}->len - 1; j_ >= 0; j_--) {tmp}->d[{tmp}->len++] = {ed};"
                ));
                tmp
            }
            (Ty::List(e), "join") => {
                let show = self.cx.types.f("show", e);
                let tmp = self.fresh();
                let q = a(0);
                self.line(format!(
                    "DBuf {tmp} = {{0}}; for (int64_t j_ = 0; j_ < {x}->len; j_++) {{ if (j_) drc_buf_s(&{tmp}, {q}); {show}(&{tmp}, {x}->d[j_]); }}"
                ));
                format!("drc_buf_str(&{tmp})")
            }
            (Ty::List(e), "sum") if **e == Ty::Int => {
                let dg = diag(
                    it,
                    Value::List(std::sync::Arc::new(vec![
                        Value::Int(i64::MAX),
                        Value::Int(1),
                    ])),
                    vec![],
                );
                let fail = self.cx.rendered(&dg);
                let tmp = self.fresh();
                self.line(format!(
                    "I {tmp} = 0; for (int64_t j_ = 0; j_ < {x}->len; j_++) if (UNLIKELY(__builtin_add_overflow({tmp}, {x}->d[j_], &{tmp}))) drc_fail({fail});"
                ));
                tmp
            }
            (Ty::List(e), "min" | "max") => {
                let cmp = self.cx.types.f("cmp", e);
                let tmp = self.fresh();
                let better = if name == "min" { "< 0" } else { "> 0" };
                self.line(format!(
                    "int64_t {tmp} = 0; for (int64_t j_ = 1; j_ < {x}->len; j_++) if ({cmp}({x}->d[j_], {x}->d[{tmp}]) {better}) {tmp} = j_;"
                ));
                let ed = self.cx.types.dup(e, &format!("{x}->d[{tmp}]"));
                format!("({x}->len ? (({dc}){{.some = 1, .v = {ed}}}) : (({dc}){{0}}))")
            }
            (Ty::Opt(e), "unwrap_or") => {
                let vd = self.cx.types.dup(e, &format!("{x}.v"));
                let ad = self.cx.types.dup(e, &a(0));
                format!("({x}.some ? {vd} : {ad})")
            }
            (Ty::Res(o, _), "unwrap_or") => {
                let vd = self.cx.types.dup(o, &format!("{x}.o"));
                let ad = self.cx.types.dup(o, &a(0));
                format!("({x}.ok ? {vd} : {ad})")
            }
            (Ty::Opt(_), "is_some") => format!("{x}.some"),
            (Ty::Opt(_), "is_none") => format!("!{x}.some"),
            (Ty::Res(..), "is_ok") => format!("{x}.ok"),
            (Ty::Res(..), "is_err") => format!("!{x}.ok"),
            (Ty::Opt(e), "ok_or") => {
                let Ty::Res(_, et) = &dt else {
                    return Err(refuse("`.ok_or()` here", at));
                };
                let vd = self.cx.types.dup(e, &format!("{x}.v"));
                let ad = self.cx.types.dup(et, &a(0));
                format!(
                    "({x}.some ? (({dc}){{.ok = 1, .o = {vd}}}) : (({dc}){{.ok = 0, .e = {ad}}}))"
                )
            }
            (Ty::Res(o, _), "ok") => {
                let vd = self.cx.types.dup(o, &format!("{x}.o"));
                format!("({x}.ok ? (({dc}){{.some = 1, .v = {vd}}}) : (({dc}){{0}}))")
            }
            (Ty::Res(o, _), "or_err") => {
                let Ty::Res(_, et) = &dt else {
                    return Err(refuse("`.or_err()` here", at));
                };
                let vd = self.cx.types.dup(o, &format!("{x}.o"));
                let ad = self.cx.types.dup(et, &a(0));
                format!(
                    "({x}.ok ? (({dc}){{.ok = 1, .o = {vd}}}) : (({dc}){{.ok = 0, .e = {ad}}}))"
                )
            }
            (Ty::List(e), "sum") if **e == Ty::Float => {
                let tmp = self.fresh();
                self.line(format!(
                    "F {tmp} = -0.0; for (int64_t j_ = 0; j_ < {x}->len; j_++) {tmp} += {x}->d[j_]; if ({x}->len == 0) {tmp} = 0.0;"
                ));
                tmp
            }
            (Ty::List(e), "map" | "filter" | "any" | "all" | "find" | "count" | "sort_by") => {
                let e = (**e).clone();
                let f = a(0);
                let site = self.cx.site(at);
                let call = format!("{f}->code(d, m, &{site}, {f}, {x}->d[j_])");
                let tmp = self.fresh();
                match name {
                    "map" => {
                        let id = self.cx.types.id(&dt);
                        self.line(format!(
                            "L{id} *{tmp} = lnew{id}({x}->len); for (int64_t j_ = 0; j_ < {x}->len; j_++) {{ {tmp}->d[j_] = {call}; {tmp}->len = j_ + 1; }}"
                        ));
                    }
                    "filter" => {
                        let id = self.cx.types.id(&dt);
                        let ed = self.cx.types.dup(&e, &format!("{x}->d[j_]"));
                        self.line(format!(
                            "L{id} *{tmp} = lnew{id}(0); for (int64_t j_ = 0; j_ < {x}->len; j_++) if ({call}) lpush{id}(&{tmp}, {ed});"
                        ));
                    }
                    "any" | "all" => {
                        let want = u8::from(name == "any");
                        self.line(format!(
                            "B {tmp} = !{want}; for (int64_t j_ = 0; j_ < {x}->len; j_++) if ((B){call} == {want}) {{ {tmp} = {want}; break; }}"
                        ));
                    }
                    "find" => {
                        let ed = self.cx.types.dup(&e, &format!("{x}->d[j_]"));
                        self.line(format!(
                            "{dc} {tmp} = {{0}}; for (int64_t j_ = 0; j_ < {x}->len; j_++) if ({call}) {{ {tmp}.some = 1; {tmp}.v = {ed}; break; }}"
                        ));
                    }
                    "count" => {
                        self.line(format!(
                            "I {tmp} = 0; for (int64_t j_ = 0; j_ < {x}->len; j_++) if ({call}) {tmp}++;"
                        ));
                    }
                    _ => {
                        // sort_by: the keys in order, then a stable sort of the places by key.
                        let Ty::Fn(_, k) = &vals[0].1 else {
                            return Err(refuse("`.sort_by()` here", at));
                        };
                        let kl = Ty::List(k.clone());
                        if !comparable(k, self.cx.decls, &mut vec![]) {
                            return Err(refuse(format!("sorting by a key of type {k}"), at));
                        }
                        let ki = self.cx.types.id(&kl);
                        let id = self.cx.types.id(&dt);
                        let kd = self.cx.types.drop(&kl, "k_");
                        let ed = self.cx.types.dup(&e, &format!("{x}->d[ix_[j_]]"));
                        self.line(format!(
                            "L{id} *{tmp}; {{ L{ki} *k_ = lnew{ki}({x}->len); for (int64_t j_ = 0; j_ < {x}->len; j_++) {{ k_->d[j_] = {call}; k_->len = j_ + 1; }} \
                             int64_t *ix_ = drc_isort_new({x}->len); drc_isort(ix_, {x}->len, icmp{ki}, k_); \
                             {tmp} = lnew{id}({x}->len); for (int64_t j_ = 0; j_ < {x}->len; j_++) {tmp}->d[{tmp}->len++] = {ed}; free(ix_); {kd} }}"
                        ));
                    }
                }
                tmp
            }
            (Ty::List(e), "fold") => {
                let f = a(1);
                let site = self.cx.site(at);
                let acc = self.take(&vals[0].0, &vals[0].1);
                let at_ = vals[0].1.clone();
                let ct = self.cx.types.c(&at_);
                let drop = self.cx.types.drop(&at_, &acc);
                let _ = e;
                self.line(format!(
                    "for (int64_t j_ = 0; j_ < {x}->len; j_++) {{ {ct} n_ = {f}->code(d, m, &{site}, {f}, {acc}, {x}->d[j_]); {drop} {acc} = n_; }}"
                ));
                acc
            }
            (Ty::List(e), "sort") => {
                if !comparable(e, self.cx.decls, &mut vec![]) {
                    return Err(refuse(format!("sorting a list of {e}"), at));
                }
                let id = self.cx.types.id(&xt);
                let tmp = self.fresh();
                self.line(format!(
                    "L{id} *{tmp} = lslice{id}({x}, 0, {x}->len); asort{id}({tmp}->d, {tmp}->len);"
                ));
                tmp
            }
            (Ty::Opt(_) | Ty::Res(..), "map" | "map_err" | "and_then" | "or_else") => {
                let f = a(0);
                let site = self.cx.site(at);
                let tmp = self.fresh();
                let call = |v: &str| {
                    if v.is_empty() {
                        format!("{f}->code(d, m, &{site}, {f})")
                    } else {
                        format!("{f}->code(d, m, &{site}, {f}, {v})")
                    }
                };
                let line = match (&xt, name) {
                    (Ty::Opt(_), "map") => format!(
                        "{dc} {tmp} = {{0}}; if ({x}.some) {{ {tmp}.some = 1; {tmp}.v = {}; }}",
                        call(&format!("{x}.v"))
                    ),
                    (Ty::Opt(_), "and_then") => format!(
                        "{dc} {tmp} = {{0}}; if ({x}.some) {tmp} = {};",
                        call(&format!("{x}.v"))
                    ),
                    (Ty::Opt(_), "or_else") => {
                        let xd = self.cx.types.dup(&xt, &x);
                        format!("{dc} {tmp} = {x}.some ? {xd} : {};", call(""))
                    }
                    (Ty::Res(_, er), "map" | "and_then") => {
                        let ed = self.cx.types.dup(er, &format!("{x}.e"));
                        let ok = if name == "map" {
                            format!("{tmp}.ok = 1; {tmp}.o = {};", call(&format!("{x}.o")))
                        } else {
                            format!("{tmp} = {};", call(&format!("{x}.o")))
                        };
                        format!(
                            "{dc} {tmp} = {{0}}; if ({x}.ok) {{ {ok} }} else {{ {tmp}.ok = 0; {tmp}.e = {ed}; }}"
                        )
                    }
                    (Ty::Res(o, _), "map_err") => {
                        let od = self.cx.types.dup(o, &format!("{x}.o"));
                        format!(
                            "{dc} {tmp} = {{0}}; if ({x}.ok) {{ {tmp}.ok = 1; {tmp}.o = {od}; }} else {{ {tmp}.ok = 0; {tmp}.e = {}; }}",
                            call(&format!("{x}.e"))
                        )
                    }
                    _ => return Err(refuse(format!("the method `.{name}()` on {xt}"), at)),
                };
                self.line(line);
                tmp
            }
            (Ty::Map(..) | Ty::Heap(_), "len") => format!("{x}->len"),
            (Ty::Map(..) | Ty::Heap(_), "is_empty") => format!("{x}->len == 0"),
            (Ty::Map(..), "contains") => {
                let id = self.cx.types.id(&xt);
                format!("(mfind{id}({x}, {}) != 0)", a(0))
            }
            (Ty::Map(_, v, _), "get" | "get_or") => {
                let id = self.cx.types.id(&xt);
                let tmp = self.fresh();
                let vc = self.cx.types.c(v);
                let vd = self.cx.types.dup(v, "*p_");
                if name == "get" {
                    self.line(format!(
                        "{dc} {tmp} = {{0}}; {{ {vc} *p_ = mfind{id}({x}, {}); if (p_) {{ {tmp}.some = 1; {tmp}.v = {vd}; }} }}",
                        a(0)
                    ));
                } else {
                    let ad = self.cx.types.dup(v, &a(1));
                    self.line(format!(
                        "{dc} {tmp}; {{ {vc} *p_ = mfind{id}({x}, {}); {tmp} = p_ ? {vd} : {ad}; }}",
                        a(0)
                    ));
                }
                tmp
            }
            (Ty::Map(..), "keys") => {
                let id = self.cx.types.id(&xt);
                format!("mkeys{id}({x})")
            }
            (Ty::Map(..), "values") => {
                let id = self.cx.types.id(&xt);
                format!("mvals{id}({x})")
            }
            // The entries of a `hashmap.HashMap`, in insertion order, into a new `Map`.
            (Ty::Map(_, v, true), "to_map") => {
                let rid = self.cx.types.id(&dt);
                let vc = self.cx.types.c(v);
                let vd = self.cx.types.dup(v, &format!("{x}->e[j_].v"));
                let tmp = self.fresh();
                self.line(format!(
                    "M{rid} *{tmp} = mnew{rid}(); for (int64_t j_ = 0; j_ < {x}->used; j_++) if ({x}->e[j_].h >= 0) {{ {vc} *s_ = mslot{rid}({tmp}, {x}->e[j_].k); *s_ = {vd}; }}"
                ));
                tmp
            }
            (Ty::Heap(_), "peek") => {
                let id = self.cx.types.id(&xt);
                format!("hpeek{id}({x})")
            }
            (Ty::Big, "to_int") => {
                let tmp = self.fresh();
                self.line(format!(
                    "{dc} {tmp} = {{0}}; if (drc_rt_big_to_int({x}->n, &{tmp}.v)) {tmp}.some = 1;"
                ));
                tmp
            }
            (Ty::Str, "parse_big") => {
                let tmp = self.fresh();
                self.line(format!(
                    "{dc} {tmp} = {{0}}; {{ void *p_ = drc_rt_big_parse({x}->b, (size_t){x}->len); if (p_) {{ {tmp}.ok = 1; {tmp}.o = drc_big_wrap(p_); }} else {tmp}.e = drc_rt_take(drc_rt_msg(6, 0, 0, 0, 0.0, {x}->b, (size_t){x}->len)); }}"
                ));
                tmp
            }
            // 0.9.10 (RFC 0011, 9.3): the pure methods, with the interpreter's messages.
            // floor, ceil, round and sqrt are exact in IEEE 754, so C's are the same as
            // Rust's even when the C compiler folds them; the others go through the run-time
            // library, which calls what the interpreter calls (`drc_rt_float_math`).
            (Ty::Float, "floor" | "ceil" | "round" | "sqrt") => format!("{name}({x})"),
            (Ty::Float, "exp") => format!("drc_rt_float_math(0, {x}, 0.0)"),
            (Ty::Float, "ln") => format!("drc_rt_float_math(1, {x}, 0.0)"),
            (Ty::Float, "sin") => format!("drc_rt_float_math(2, {x}, 0.0)"),
            (Ty::Float, "cos") => format!("drc_rt_float_math(3, {x}, 0.0)"),
            (Ty::Float, "pow") => format!("drc_rt_float_math(4, {x}, {})", a(0)),
            (Ty::Float, "fixed") => {
                let dg = diag(it, Value::Float(0.0), vec![Value::Int(-1)]);
                let k = a(0);
                let fail = self.fail_msg(&dg, 14, [&k, "0", "0"], "0.0", None);
                let max = crate::text::MAX_FIXED_DIGITS;
                self.line(format!("if (UNLIKELY({k} < 0 || {k} > {max})) {fail}"));
                format!("drc_rt_take(drc_rt_float_fixed({x}, {k}))")
            }
            (Ty::Int, "pow") => {
                let neg = diag(it, Value::Int(2), vec![Value::Int(-1)]);
                let over = diag(it, Value::Int(i64::MAX), vec![Value::Int(2)]);
                let e = a(0);
                let fneg = self.fail_msg(&neg, 10, [&e, "0", "0"], "0.0", None);
                let fover = self.fail_msg(&over, 11, [&x, &e, "0"], "0.0", None);
                let tmp = self.fresh();
                self.line(format!(
                    "I {tmp} = 0; if (UNLIKELY({e} < 0)) {fneg} if (UNLIKELY(!drc_rt_int_pow({x}, {e}, &{tmp}))) {fover}"
                ));
                tmp
            }
            (Ty::Int, "clamp") => {
                let dg = diag(it, Value::Int(0), vec![Value::Int(1), Value::Int(0)]);
                let (lo, hi) = (a(0), a(1));
                let fail = self.fail_msg(&dg, 12, [&lo, &hi, "0"], "0.0", None);
                self.line(format!("if (UNLIKELY({lo} > {hi})) {fail}"));
                format!("({x} < {lo} ? {lo} : {x} > {hi} ? {hi} : {x})")
            }
            (Ty::Str, "trim_start" | "trim_end") => {
                let tmp = self.fresh();
                let start = u8::from(name == "trim_start");
                self.line(format!(
                    "size_t {tmp}[2]; drc_rt_str_trim_side({x}->b, (size_t){x}->len, {start}, {tmp});"
                ));
                format!("drc_str_piece({x}->b + {tmp}[0], {tmp}[1] - {tmp}[0])")
            }
            (Ty::Str, "strip_prefix" | "strip_suffix") => {
                let q = a(0);
                let (test, from) = if name == "strip_prefix" {
                    (
                        format!("memcmp({x}->b, {q}->b, (size_t){q}->len) == 0"),
                        format!("{x}->b + {q}->len"),
                    )
                } else {
                    (
                        format!(
                            "memcmp({x}->b + ({x}->len - {q}->len), {q}->b, (size_t){q}->len) == 0"
                        ),
                        format!("{x}->b"),
                    )
                };
                format!(
                    "({q}->len <= {x}->len && {test} ? (({dc}){{.some = 1, .v = drc_str_piece({from}, (size_t)({x}->len - {q}->len))}}) : (({dc}){{0}}))"
                )
            }
            (Ty::Str, "pad_start" | "pad_end") => {
                let (k, ch) = (a(0), a(1));
                let one = diag(
                    it,
                    Value::Str("".into()),
                    vec![Value::Int(0), Value::Str("".into())],
                );
                let big = diag(
                    it,
                    Value::Str("".into()),
                    vec![Value::Int(MAX_RANGE + 1), Value::Str("a".into())],
                );
                let side = u8::from(name == "pad_end");
                let fone = self.fail_msg(&one, 15, [&side.to_string(), "0", "0"], "0.0", Some(&ch));
                let fbig = self.fail_msg(&big, 9, [&k, &MAX_RANGE.to_string(), "0"], "0.0", None);
                self.line(format!(
                    "if (UNLIKELY(drc_str_chars({ch}) != 1)) {fone} if (UNLIKELY({k} > INT64_C({MAX_RANGE}))) {fbig}"
                ));
                format!(
                    "drc_rt_take(drc_rt_str_pad({x}->b, (size_t){x}->len, {k}, {ch}->b, (size_t){ch}->len, {}))",
                    u8::from(name == "pad_start")
                )
            }
            (Ty::Str, "parse_float") => {
                let tmp = self.fresh();
                self.line(format!(
                    "{dc} {tmp} = {{0}}; if (drc_rt_str_parse_float({x}->b, (size_t){x}->len, &{tmp}.o)) {tmp}.ok = 1; else {tmp}.e = drc_rt_take(drc_rt_msg(16, 0, 0, 0, 0.0, {x}->b, (size_t){x}->len));"
                ));
                tmp
            }
            (Ty::List(_), "take" | "drop") => {
                let dg = diag(
                    it,
                    Value::List(std::sync::Arc::new(vec![])),
                    vec![Value::Int(-1)],
                );
                let k = a(0);
                let nm = self.cx.lit(name);
                let fail = self.fail_msg(&dg, 17, ["0", &k, "0"], "0.0", Some(&nm));
                self.line(format!("if (UNLIKELY({k} < 0)) {fail}"));
                let id = self.cx.types.id(&xt);
                let n = format!("({k} < {x}->len ? {k} : {x}->len)");
                if name == "take" {
                    format!("lslice{id}({x}, 0, {n})")
                } else {
                    format!("lslice{id}({x}, {n}, {x}->len)")
                }
            }
            (Ty::List(e), "enumerate" | "zip") => {
                let id = self.cx.types.id(&dt);
                let Ty::List(tt) = &dt else {
                    return Err(refuse(format!("`.{name}()` here"), at));
                };
                let tid = self.cx.types.id(tt);
                let ed = self.cx.types.dup(e, &format!("{x}->d[j_]"));
                let tmp = self.fresh();
                let (n, pair) = if name == "enumerate" {
                    (format!("{x}->len"), format!("mk{tid}(j_, {ed})"))
                } else {
                    let q = a(0);
                    let Ty::List(f) = &vals[0].1 else {
                        return Err(refuse("`.zip()` here", at));
                    };
                    let fd = self.cx.types.dup(f, &format!("{q}->d[j_]"));
                    (
                        format!("({x}->len < {q}->len ? {x}->len : {q}->len)"),
                        format!("mk{tid}({ed}, {fd})"),
                    )
                };
                self.line(format!(
                    "L{id} *{tmp} = lnew{id}({n}); for (int64_t j_ = 0; j_ < {n}; j_++) {tmp}->d[{tmp}->len++] = {pair};"
                ));
                tmp
            }
            (Ty::List(inner), "concat") => {
                let Ty::List(e) = &**inner else {
                    return Err(refuse("`.concat()` here", at));
                };
                let id = self.cx.types.id(&dt);
                let ed = self.cx.types.dup(e, "y_->d[k_]");
                let tmp = self.fresh();
                self.line(format!(
                    "int64_t {tmp}n = 0; for (int64_t j_ = 0; j_ < {x}->len; j_++) {tmp}n += {x}->d[j_]->len; \
                     L{id} *{tmp} = lnew{id}({tmp}n); for (int64_t j_ = 0; j_ < {x}->len; j_++) {{ L{id} *y_ = {x}->d[j_]; for (int64_t k_ = 0; k_ < y_->len; k_++) {tmp}->d[{tmp}->len++] = {ed}; }}"
                ));
                tmp
            }
            (Ty::Map(k, v, _), "entries") => {
                let id = self.cx.types.id(&xt);
                let lid = self.cx.types.id(&dt);
                let Ty::List(tt) = &dt else {
                    return Err(refuse("`.entries()` here", at));
                };
                let tid = self.cx.types.id(tt);
                let (lk, lv) = (Ty::List(k.clone()), Ty::List(v.clone()));
                let (kd, vd) = (
                    self.cx.types.dup(k, "ks_->d[j_]"),
                    self.cx.types.dup(v, "vs_->d[j_]"),
                );
                let (dk, dv) = (
                    self.cx.types.drop(&lk, "ks_"),
                    self.cx.types.drop(&lv, "vs_"),
                );
                let (lkid, lvid) = (self.cx.types.id(&lk), self.cx.types.id(&lv));
                let tmp = self.fresh();
                self.line(format!(
                    "L{lid} *{tmp}; {{ L{lkid} *ks_ = mkeys{id}({x}); L{lvid} *vs_ = mvals{id}({x}); {tmp} = lnew{lid}(ks_->len); for (int64_t j_ = 0; j_ < ks_->len; j_++) {tmp}->d[{tmp}->len++] = mk{tid}({kd}, {vd}); {dk} {dv} }}"
                ));
                tmp
            }
            _ => return Err(refuse(format!("the method `.{name}()` on {xt}"), at)),
        };
        self.set(&d, &dt, &e);
        for (v, t) in vals {
            self.release(&v, &t);
        }
        Ok(())
    }
}

/// Whether an instruction changes the value in register `r` in place.
fn mutates_root(op: &Op, c: &Chunk, r: Reg) -> bool {
    match *op {
        Op::MethodMut { path, .. } | Op::AssignPath { path, .. } => {
            c.paths[path as usize].root == r
        }
        _ => false,
    }
}

fn comparison(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
    )
}

fn op_name(op: &Op) -> &'static str {
    match op {
        Op::CallVariant { .. } => "an enum variant",
        Op::CallLocal { .. } | Op::Apply { .. } => "a call of a function value",
        Op::Wrap { .. } => "`Ok`, `Err` or `Some`",
        Op::Method { .. } | Op::MethodMut { .. } => "a method call",
        Op::Field { .. } => "a field",
        Op::Index { .. } => "indexing",
        Op::Tuple { .. } => "a tuple",
        Op::List { .. } => "a list",
        Op::Record { .. } => "a record",
        Op::Str { .. } => "a string",
        Op::NamedFn { .. } | Op::Closure { .. } => "a function value",
        Op::Try { .. } => "`?`",
        Op::Match { .. } | Op::LetMatch { .. } | Op::NoMatch { .. } => "a pattern",
        Op::AssignPath { .. } => "an assignment to a field or an item",
        Op::ExpectEq { .. } | Op::ExpectBool { .. } => "`expect`",
        Op::Fail { .. } => "a failure known before running",
        Op::ForPrep { .. } | Op::ForNext { .. } => "a `for` loop over a collection",
        _ => "an instruction",
    }
}
