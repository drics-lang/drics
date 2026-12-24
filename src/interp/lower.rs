//! Lowering for the bytecode VM (`vm.rs`): the checked syntax tree of one function, or of
//! one function literal, becomes a [`Chunk`], a flat list of register instructions.
//!
//! What is decided here, once, instead of at every step of a run:
//!
//! - every variable is a register (a slot of the call's frame), found by the same
//!   lexical scoping the tree-walker's name search gives at run time;
//! - every call is resolved to what the tree-walker would find: a variable holding a
//!   function value, a function of the program (by index), an enum variant, or a
//!   built-in function;
//! - the run-time checks keep their place: each instruction that can fail fails with
//!   the code, message and span the tree-walker gives, mostly by calling the same
//!   helper functions in `interp.rs`.
//!
//! Anything this file does not lower makes the whole function fall back to the
//! tree-walker (`Unsupported`), so a program always runs, on one engine or the other,
//! function by function.

use std::collections::HashSet;
use std::sync::Arc;

use crate::ast::*;
use crate::diag::Diag;

use super::{Interp, RecordShape, Value, VariantTag, hole_text, names_in_block};

/// A register: a slot of a call's frame.
pub type Reg = u32;

/// A jump target or an index into one of a chunk's tables.
type Ix = u32;

/// No type to check (for `AssignVar`).
pub const NO_TYPE: Ix = u32::MAX;

/// What an `if`, a `while` or an operand of `and` and `or` reports when its condition
/// is not a Bool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cond {
    If,
    While,
    Logic(BinOp),
}

/// The built-in methods with a fast path in the VM. Anything else, and any case a fast
/// path does not cover, goes to `Interp::method` or `mutate`, as on the tree-walker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fast {
    None,
    Len,
    ToStr,
    UnwrapOr,
    Code,
    Contains,
    Push,
    Pop,
    /// `.sum()` on a `List<Float>` (`Program::float_sums`): `0.0` for an empty list.
    FloatSum,
    /// A list method that calls a function for each item, run inside the VM.
    Each(Each),
}

/// The list methods that take a function and that the VM runs itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Each {
    Map,
    Filter,
    Fold,
    Any,
    All,
    Find,
    Count,
}

impl Each {
    pub fn name(self) -> &'static str {
        match self {
            Each::Map => "map",
            Each::Filter => "filter",
            Each::Fold => "fold",
            Each::Any => "any",
            Each::All => "all",
            Each::Find => "find",
            Each::Count => "count",
        }
    }
}

/// One instruction. `at` is the span of the node whose check can fail, as the tree-walker
/// reports it.
#[derive(Debug)]
pub enum Op {
    Unit {
        dst: Reg,
    },
    Int {
        dst: Reg,
        n: i64,
    },
    Const {
        dst: Reg,
        k: Ix,
    },
    /// Copies a value (a variable's, or a pinned index's) into another register.
    Copy {
        dst: Reg,
        src: Reg,
    },
    /// Moves a temporary's value, leaving Unit.
    Move {
        dst: Reg,
        src: Reg,
    },
    /// Moves a variable's value on its last use (`moves`, the VM's code only): `src` is
    /// left holding nothing (`keep` false), or, when an `AssignVar` may later check what
    /// kind of value it holds, an empty value of the same kind (`hollow`).
    Take {
        dst: Reg,
        src: Reg,
        keep: bool,
    },
    /// `Match` when `src` is not read again after a match: the bindings are its own
    /// values, not shared with it (`moves`, the VM's code only).
    MatchTake {
        src: Reg,
        pat: Ix,
        binds: Reg,
        to: Ix,
        keep: bool,
    },
    /// `LetMatch` when `src` is not read again (`moves`, the VM's code only).
    LetMatchTake {
        src: Reg,
        pat: Ix,
        binds: Reg,
        at: Span,
        keep: bool,
    },
    /// Forgets the values of registers `from..to`, as leaving a scope does.
    Clear {
        from: Reg,
        to: Reg,
    },
    Bin {
        op: BinOp,
        dst: Reg,
        a: Reg,
        b: Reg,
        at: Span,
    },
    /// `Bin` with an Int literal on the right.
    BinK {
        op: BinOp,
        dst: Reg,
        a: Reg,
        k: i64,
        at: Span,
    },
    Jump {
        to: Ix,
    },
    /// Jumps when the Bool in `cond` is `when`; R006 when it is not a Bool.
    Branch {
        cond: Reg,
        when: bool,
        to: Ix,
        kind: Cond,
        at: Span,
    },
    /// A comparison and a branch: jumps when `a op b` is `when`.
    CmpBranch {
        op: BinOp,
        a: Reg,
        b: Reg,
        when: bool,
        to: Ix,
        at: Span,
    },
    CmpBranchK {
        op: BinOp,
        a: Reg,
        k: i64,
        when: bool,
        to: Ix,
        at: Span,
    },
    /// The left operand of `and` (`is_and`) or `or`: R006 unless a Bool; when it decides
    /// the result, puts it in `dst` and jumps.
    Logic {
        src: Reg,
        dst: Reg,
        is_and: bool,
        to: Ix,
        at: Span,
    },
    /// The right operand of `and` or `or`: R006 unless a Bool, then the result.
    LogicEnd {
        src: Reg,
        dst: Reg,
        op: BinOp,
        at: Span,
    },
    Not {
        dst: Reg,
        src: Reg,
        at: Span,
    },
    Neg {
        dst: Reg,
        src: Reg,
        at: Span,
    },
    /// A function of the program, by index; the arguments are in `args..args + n`.
    Call {
        f: Ix,
        args: Reg,
        n: u32,
        dst: Reg,
        at: Span,
    },
    CallBuiltin {
        name: Ix,
        args: Reg,
        n: u32,
        dst: Reg,
        at: Span,
    },
    CallVariant {
        v: Ix,
        args: Reg,
        n: u32,
        dst: Reg,
        at: Span,
    },
    /// A call of a variable: it must hold a function value.
    CallLocal {
        name: Ix,
        callee: Reg,
        args: Reg,
        n: u32,
        dst: Reg,
        at: Span,
    },
    Apply {
        callee: Reg,
        args: Reg,
        n: u32,
        dst: Reg,
        at: Span,
    },
    /// `Ok(x)`, `Err(x)` and `Some(x)`, the built-in constructors: 0, 1 and 2.
    Wrap {
        kind: u8,
        dst: Reg,
        src: Reg,
    },
    Method {
        name: Ix,
        fast: Fast,
        recv: Reg,
        args: Reg,
        n: u32,
        dst: Reg,
        at: Span,
    },
    /// A method that changes its receiver, the place `path` names.
    MethodMut {
        name: Ix,
        fast: Fast,
        path: Ix,
        args: Reg,
        n: u32,
        dst: Reg,
        at: Span,
    },
    Field {
        dst: Reg,
        src: Reg,
        name: Ix,
        at: Span,
    },
    Index {
        dst: Reg,
        recv: Reg,
        idx: Reg,
        idx_at: Span,
        at: Span,
    },
    Tuple {
        dst: Reg,
        args: Reg,
        n: u32,
    },
    List {
        dst: Reg,
        args: Reg,
        n: u32,
    },
    Record {
        dst: Reg,
        rec: Ix,
        args: Reg,
    },
    Str {
        dst: Reg,
        s: Ix,
    },
    /// A function of the program as a value.
    NamedFn {
        dst: Reg,
        name: Ix,
    },
    Closure {
        dst: Reg,
        l: Ix,
    },
    /// `?`: the value inside an `Ok` or a `Some`, or else a return of the `Err` or `None`.
    Try {
        dst: Reg,
        src: Reg,
        at: Span,
    },
    /// Jumps to `to` unless the pattern matches; when it does, its bindings go to
    /// `binds..`, in the order the pattern names them.
    Match {
        src: Reg,
        pat: Ix,
        binds: Reg,
        to: Ix,
    },
    /// `let` with a pattern: R007 unless it matches.
    LetMatch {
        src: Reg,
        pat: Ix,
        binds: Reg,
        at: Span,
    },
    /// R007: no `match` arm matched.
    NoMatch {
        src: Reg,
        at: Span,
    },
    /// R006 unless the value of `let name: T` has type `T`.
    TypeCheck {
        src: Reg,
        ty: Ix,
        name: Ix,
        at: Span,
    },
    /// `name = value` for a mutable variable; `ty` is its declared type, or `NO_TYPE`.
    AssignVar {
        dst: Reg,
        src: Reg,
        ty: Ix,
        name: Ix,
        at: Span,
    },
    AssignPath {
        path: Ix,
        src: Reg,
        at: Span,
    },
    Ret {
        src: Reg,
    },
    ExpectEq {
        a: Reg,
        b: Reg,
        text: Ix,
        at: Span,
    },
    ExpectBool {
        src: Reg,
        text: Ix,
        at: Span,
    },
    /// A failure known before running, such as a hole (R018).
    Fail {
        d: Ix,
    },
    /// `--props`: one step of the budget.
    Spend,
    /// The start of `for x in xs`: the items to visit go to `state` and a counter to
    /// `state + 1`.
    ForPrep {
        src: Reg,
        state: Reg,
        at: Span,
    },
    /// The next item into `var`, and a step of the budget; or a jump to `to`.
    ForNext {
        state: Reg,
        var: Reg,
        to: Ix,
    },
    /// The start of `for i in range(a, b)` with the built-in `range`.
    RangePrep {
        a: Reg,
        b: Reg,
        state: Reg,
        at: Span,
    },
    RangeNext {
        state: Reg,
        var: Reg,
        to: Ix,
    },
}

/// A type that a value of one kind always has: checked by the value's tag first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Int,
    Float,
    Bool,
    Str,
    Other,
}

pub fn kind_of(t: &TypeRef) -> Kind {
    if !t.args.is_empty() {
        return Kind::Other;
    }
    match t.name.as_str() {
        "Int" => Kind::Int,
        "Float" => Kind::Float,
        "Bool" => Kind::Bool,
        "Str" => Kind::Str,
        _ => Kind::Other,
    }
}

/// True when `v` certainly has a type of kind `k`; false means "check it fully".
pub fn quick_match(v: &Value, k: Kind) -> bool {
    matches!(
        (k, v),
        (Kind::Int, Value::Int(_))
            | (Kind::Float, Value::Float(_))
            | (Kind::Bool, Value::Bool(_))
            | (Kind::Str, Value::Str(_))
    )
}

/// A field given in a record literal: its value's position among the arguments, the
/// field's type, that type's kind and the given value's span.
pub type GivenField = (u32, TypeRef, Kind, Span);

/// A record literal: for each declared field, in order, the given field; None when it is
/// missing.
#[derive(Debug)]
pub struct RecordLit {
    pub name: String,
    pub shape: Arc<RecordShape>,
    pub fields: Vec<(String, Option<GivenField>)>,
    /// Where the literal is, for R011.
    pub at: Span,
}

/// A call of an enum variant.
#[derive(Debug)]
pub struct VariantCall {
    pub name: String,
    pub tag: Arc<VariantTag>,
    pub fields: Vec<TypeRef>,
}

/// One step of a path, from a variable to a place.
#[derive(Debug)]
pub enum PathSeg {
    Field(String),
    Index(Reg, Span),
}

/// The place an assignment or a mutating method changes: a variable and the steps from it.
#[derive(Debug)]
pub struct Path {
    pub root: Reg,
    pub segs: Vec<PathSeg>,
}

/// A function literal: its syntax, the variables it captures (their names, and the
/// registers they are read from when the value is made), and its own code.
#[derive(Debug)]
pub struct LambdaInfo {
    pub lambda: Arc<Lambda>,
    pub names: Vec<String>,
    pub regs: Vec<Reg>,
    pub code: Option<Arc<Chunk>>,
}

/// A piece of an interpolated string.
#[derive(Debug)]
pub enum Part {
    Lit(String),
    Reg(Reg),
}

/// A function's code.
#[derive(Debug, Default)]
pub struct Chunk {
    pub ops: Vec<Op>,
    /// The frame's size.
    pub nregs: usize,
    /// How many captured values a literal's frame starts with.
    pub ncaptures: usize,
    pub consts: Vec<Value>,
    pub names: Vec<String>,
    pub types: Vec<TypeRef>,
    pub pats: Vec<Pat>,
    pub records: Vec<RecordLit>,
    pub variants: Vec<VariantCall>,
    pub paths: Vec<Path>,
    pub lambdas: Vec<LambdaInfo>,
    pub strs: Vec<Vec<Part>>,
    pub fails: Vec<Diag>,
    /// The typed IR (RFC 0010, stage 1): for each instruction, the static type of the
    /// value it writes to its destination register (`RegTy::None` when it writes none).
    /// The VM does not read it; the native backend (`native.rs`) does.
    pub tys: Vec<RegTy>,
    /// The static types of the parameters' registers, `0..n` (after the captures).
    pub param_tys: Vec<RegTy>,
    /// For each instruction, the start of the innermost expression it was made from (0.9.23):
    /// the `.drc` line of `drics build -g`'s `#line` for instructions with no span of their
    /// own. The VM does not read it.
    pub spans: Vec<Span>,
}

/// The static type of a register's value, as far as the typed IR tracks it: the
/// scalars exactly, everything else as `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegTy {
    /// No value written (or an instruction with no destination).
    None,
    Unit,
    Int,
    Float,
    Bool,
    /// Any other type: Str, lists, records, function values and the rest.
    Other,
}

impl RegTy {
    /// The type a declared type names; `-> T` left out is Unit.
    pub fn of(t: Option<&TypeRef>) -> RegTy {
        let Some(t) = t else {
            return RegTy::Unit;
        };
        if !t.args.is_empty() {
            return RegTy::Other;
        }
        match t.name.as_str() {
            "Int" => RegTy::Int,
            "Float" => RegTy::Float,
            "Bool" => RegTy::Bool,
            "Unit" => RegTy::Unit,
            _ => RegTy::Other,
        }
    }

    fn of_value(v: &Value) -> RegTy {
        match v {
            Value::Unit => RegTy::Unit,
            Value::Int(_) => RegTy::Int,
            Value::Float(_) => RegTy::Float,
            Value::Bool(_) => RegTy::Bool,
            _ => RegTy::Other,
        }
    }
}

/// Why a function is left to the tree-walker.
pub type Unsupported = String;
type Res<T> = Result<T, Unsupported>;

/// Where an expression's value is: a register, and whether the instruction that uses it
/// may move it out (a temporary) or must copy it (a variable, or a pinned index).
#[derive(Debug, Clone, Copy)]
struct Opnd {
    reg: Reg,
    owned: bool,
}

struct Local {
    name: String,
    reg: Reg,
    mutable: bool,
    /// The declared type of a `let mut`.
    ty: Option<TypeRef>,
}

struct LoopCtx {
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

struct Lower<'a, 'p> {
    it: &'a Interp<'p>,
    c: Chunk,
    locals: Vec<Local>,
    /// The first free register.
    top: Reg,
    /// The highest register used since `peak` was last reset, plus one.
    peak: Reg,
    loops: Vec<LoopCtx>,
    /// In `xs[i] += v` and `xs[i].push(v)`, the registers that hold the index values,
    /// computed once, by the span of each index expression (the tree-walker's `pinned`).
    pinned: Vec<((Span, Span), Reg)>,
    /// The functions without code, with why, for `DRICS_VM_REPORT`.
    report: Vec<String>,
    /// The start of the expression being lowered, for `Chunk::spans`.
    at: Span,
}

/// Moves on the last use (DOGFOOD.md, F2), for the VM's code only: a `Copy` of a value
/// that is not read again before it is written or forgotten becomes a move, and so does
/// a match on such a value, so that a variable that is dead after the copy gives up its
/// reference and copy-on-write does not copy (`let mut t = xs; t.push(x); xs = t`).
/// Nothing observable changes: the value left behind is never read, only, for a variable
/// that `AssignVar` writes, checked for its kind (`Op::Take`'s `keep`). The function
/// literals' code gets the same, when it is not yet shared. The native backend lowers
/// on its own and makes its own moves (`native.rs`, `dead_after`).
pub fn moves(c: &mut Chunk) {
    use super::native_ty::{Edge, flow, kills, reads, writes};
    for li in &mut c.lambdas {
        if let Some(code) = li.code.as_mut().and_then(Arc::get_mut) {
            moves(code);
        }
    }
    let n = c.ops.len();
    let mut nregs = c.nregs.max(c.param_tys.len() + c.ncaptures);
    let mut sets: Vec<[Vec<Reg>; 4]> = Vec::with_capacity(n);
    for op in &c.ops {
        let x = [
            reads(op, c),
            kills(op, c),
            writes(op, c, Edge::Fall),
            writes(op, c, Edge::Jump),
        ];
        for r in x.iter().flatten() {
            nregs = nregs.max(*r as usize + 1);
        }
        sets.push(x);
    }
    let words = nregs.div_ceil(64).max(1);
    let bit = |set: &[u64], r: Reg| set[r as usize / 64] >> (r % 64) & 1 == 1;
    let mut live_in = vec![0u64; (n + 1) * words];
    let mut changed = true;
    while changed {
        changed = false;
        for i in (0..n).rev() {
            let (next, jump) = flow(&c.ops[i]);
            let mut inn = vec![0u64; words];
            for (to, w) in [
                (next.then_some(i + 1), &sets[i][2]),
                (jump.map(|j| j as usize), &sets[i][3]),
            ] {
                let Some(to) = to else { continue };
                let to = to.min(n);
                let mut succ = live_in[to * words..(to + 1) * words].to_vec();
                for &r in w {
                    succ[r as usize / 64] &= !(1u64 << (r % 64));
                }
                for (a, b) in inn.iter_mut().zip(&succ) {
                    *a |= b;
                }
            }
            for &r in &sets[i][1] {
                inn[r as usize / 64] &= !(1u64 << (r % 64));
            }
            for &r in &sets[i][0] {
                inn[r as usize / 64] |= 1u64 << (r % 64);
            }
            if live_in[i * words..(i + 1) * words] != inn[..] {
                live_in[i * words..(i + 1) * words].copy_from_slice(&inn);
                changed = true;
            }
        }
    }
    // The registers whose kind an `AssignVar` checks.
    let assigned: HashSet<Reg> = c
        .ops
        .iter()
        .filter_map(|op| match *op {
            Op::AssignVar { dst, .. } => Some(dst),
            _ => None,
        })
        .collect();
    // Whether `r` is dead when control falls from `i` to the next instruction.
    let dead_next = |i: usize, r: Reg| !bit(&live_in[(i + 1) * words..(i + 2) * words], r);
    for i in 0..n {
        let keep = |r: Reg| assigned.contains(&r);
        c.ops[i] = match c.ops[i] {
            Op::Copy { dst, src } if src != dst && dead_next(i, src) => {
                if keep(src) {
                    Op::Take {
                        dst,
                        src,
                        keep: true,
                    }
                } else {
                    Op::Move { dst, src }
                }
            }
            Op::Match {
                src,
                pat,
                binds,
                to,
            } if dead_next(i, src) => Op::MatchTake {
                src,
                pat,
                binds,
                to,
                keep: keep(src),
            },
            Op::LetMatch {
                src,
                pat,
                binds,
                at,
            } if dead_next(i, src) => Op::LetMatchTake {
                src,
                pat,
                binds,
                at,
                keep: keep(src),
            },
            _ => continue,
        };
    }
}

/// Lowers a function of the program. Its parameters are registers `0..n`.
pub fn lower_fn(it: &Interp<'_>, f: &FnDecl) -> (Res<Chunk>, Vec<String>) {
    let mut l = Lower::new(it);
    l.at = f.at;
    l.c.param_tys = f.params.iter().map(|p| RegTy::of(Some(&p.ty))).collect();
    let r = (|| {
        for p in &f.params {
            let reg = l.temp();
            l.define(&p.name, reg, false, None);
        }
        let out = l.temp();
        l.block(&f.body, Some(out), false)?;
        l.emit(Op::Ret { src: out });
        Ok(())
    })();
    let report = std::mem::take(&mut l.report);
    (r.map(|()| l.finish()), report)
}

/// Lowers a function literal whose captured variables are `captures`, in that order:
/// its frame starts with them, then its parameters.
fn lower_lambda(it: &Interp<'_>, lam: &Lambda, captures: &[String]) -> (Res<Chunk>, Vec<String>) {
    let mut l = Lower::new(it);
    l.at = lam.at;
    l.c.param_tys = captures
        .iter()
        .map(|_| RegTy::Other)
        .chain(lam.params.iter().map(|p| match &p.ty {
            Some(t) => RegTy::of(Some(t)),
            None => RegTy::Other,
        }))
        .collect();
    let r = (|| {
        for n in captures {
            let reg = l.temp();
            l.define(n, reg, false, None);
        }
        for p in &lam.params {
            let reg = l.temp();
            l.define(&p.name, reg, false, None);
        }
        let out = l.temp();
        l.block(&lam.body, Some(out), false)?;
        l.emit(Op::Ret { src: out });
        Ok(())
    })();
    let report = std::mem::take(&mut l.report);
    (
        r.map(|()| {
            let mut c = l.finish();
            c.ncaptures = captures.len();
            c
        }),
        report,
    )
}

/// Whether evaluating `e` may assign to a variable of the running call: only an
/// assignment or a mutating method can (a called function gets copies, and a function
/// literal captures copies). An operand read in place from a variable is copied first
/// when a later operand may change the variable.
fn mutates(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Unit
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Var(_)
        | ExprKind::Hole(_)
        | ExprKind::Lambda(_) => false,
        ExprKind::Str(pieces) => pieces.iter().any(|p| match p {
            StrPiece::Lit(_) => false,
            StrPiece::Expr(x) => mutates(x),
        }),
        ExprKind::Tuple(items) | ExprKind::List(items) => items.iter().any(mutates),
        ExprKind::StructLit { fields, .. } => fields.iter().any(|(_, v, _)| mutates(v)),
        ExprKind::Call { args, .. } => args.iter().any(mutates),
        ExprKind::Apply { callee, args } => mutates(callee) || args.iter().any(mutates),
        ExprKind::Method {
            recv, name, args, ..
        } => {
            crate::builtins::MUTATING_METHODS.contains(&name.as_str())
                || mutates(recv)
                || args.iter().any(mutates)
        }
        ExprKind::Field { recv, .. } | ExprKind::Unary { expr: recv, .. } | ExprKind::Try(recv) => {
            mutates(recv)
        }
        ExprKind::Index { recv, index } => mutates(recv) || mutates(index),
        ExprKind::Binary { left, right, .. } => mutates(left) || mutates(right),
        ExprKind::If { cond, then, els } => {
            mutates(cond) || block_mutates(then) || els.as_ref().is_some_and(block_mutates)
        }
        ExprKind::Match { scrut, arms } => mutates(scrut) || arms.iter().any(|a| mutates(&a.body)),
        ExprKind::Block(b) => block_mutates(b),
    }
}

fn block_mutates(b: &Block) -> bool {
    b.iter().any(|s| match s {
        Stmt::Assign { .. } => true,
        Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => mutates(value),
        Stmt::Return { value, .. } => value.as_ref().is_some_and(mutates),
        Stmt::While { cond, body } => mutates(cond) || block_mutates(body),
        Stmt::For { iter, body, .. } => mutates(iter) || block_mutates(body),
        Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => mutates(expr),
        Stmt::Break { .. } | Stmt::Continue { .. } => false,
    })
}

/// The names a pattern binds, in the order `match_pat` binds them. None when an
/// alternative of `p | q` binds a name, which the checker rejects.
fn pat_binds<'e>(p: &'e Pat, out: &mut Vec<&'e str>) -> bool {
    match p {
        Pat::Wild | Pat::Int(_) | Pat::Str(_) | Pat::Bool(_) | Pat::None => true,
        Pat::Bind(n) => {
            out.push(n);
            true
        }
        Pat::Ok(i) | Pat::Err(i) | Pat::Some(i) => pat_binds(i, out),
        Pat::Variant(_, subs, _) | Pat::Tuple(subs, _) => subs.iter().all(|s| pat_binds(s, out)),
        Pat::Or(alts, _) => {
            let mut inner = vec![];
            alts.iter().all(|a| pat_binds(a, &mut inner)) && inner.is_empty()
        }
    }
}

/// An operator whose result, when it has one, is a value of the left operand's kind.
fn arithmetic(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
    )
}

fn comparison(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
    )
}

/// A declared type that a value of the right kind always has: then a value of the
/// variable's own kind needs no check against it.
fn scalar_type(t: &TypeRef) -> bool {
    t.args.is_empty() && matches!(t.name.as_str(), "Int" | "Float" | "Bool" | "Str" | "BigInt")
}

impl<'a, 'p> Lower<'a, 'p> {
    fn new(it: &'a Interp<'p>) -> Self {
        Lower {
            it,
            c: Chunk::default(),
            locals: vec![],
            top: 0,
            peak: 0,
            loops: vec![],
            pinned: vec![],
            report: vec![],
            at: 0,
        }
    }

    fn finish(mut self) -> Chunk {
        self.c.nregs = self.peak as usize;
        self.c.tys = self.types();
        self.c
    }

    /// The typed IR: the static type of what each instruction writes, in the order the
    /// instructions are laid out. Lowering is structured (a variable is written before
    /// the code that reads it, and keeps its type while in scope), so the last write in
    /// that order is the one that reaches a read; `native.rs` checks this again over
    /// the jumps before it trusts the types.
    fn types(&self) -> Vec<RegTy> {
        let c = &self.c;
        let mut cur = vec![RegTy::None; c.nregs.max(c.param_tys.len())];
        for (i, t) in c.param_tys.iter().enumerate() {
            cur[i] = *t;
        }
        let get = |cur: &[RegTy], r: Reg| cur.get(r as usize).copied().unwrap_or(RegTy::None);
        let arith = |op: BinOp, a: RegTy, b: RegTy| -> RegTy {
            if comparison(op) {
                RegTy::Bool
            } else if arithmetic(op) && a == b && matches!(a, RegTy::Int | RegTy::Float) {
                a
            } else {
                RegTy::Other
            }
        };
        let mut out = Vec::with_capacity(c.ops.len());
        for op in &c.ops {
            let (dst, t) = match *op {
                Op::Unit { dst } => (Some(dst), RegTy::Unit),
                Op::Int { dst, .. } => (Some(dst), RegTy::Int),
                Op::Const { dst, k } => (Some(dst), RegTy::of_value(&c.consts[k as usize])),
                Op::Copy { dst, src } | Op::Move { dst, src } | Op::Take { dst, src, .. } => {
                    (Some(dst), get(&cur, src))
                }
                Op::Bin { op, dst, a, b, .. } => (Some(dst), arith(op, get(&cur, a), get(&cur, b))),
                Op::BinK { op, dst, a, .. } => (Some(dst), arith(op, get(&cur, a), RegTy::Int)),
                Op::Logic { dst, .. } | Op::LogicEnd { dst, .. } | Op::Not { dst, .. } => {
                    (Some(dst), RegTy::Bool)
                }
                Op::Neg { dst, src, .. } => (Some(dst), get(&cur, src)),
                Op::Call { f, dst, .. } => (
                    Some(dst),
                    self.it
                        .vm
                        .decl(f as usize)
                        .map_or(RegTy::Other, |d| RegTy::of(d.ret.as_ref())),
                ),
                Op::CallBuiltin { name, dst, .. } => (
                    Some(dst),
                    match c.names[name as usize].as_str() {
                        "print" | "eprint" => RegTy::Unit,
                        _ => RegTy::Other,
                    },
                ),
                Op::AssignVar { dst, src, .. } => (Some(dst), get(&cur, src)),
                Op::RangePrep { state, .. } => {
                    if let Some(s) = cur.get_mut(state as usize + 1) {
                        *s = RegTy::Int;
                    }
                    (Some(state), RegTy::Int)
                }
                Op::RangeNext { state, var, .. } => {
                    if let Some(s) = cur.get_mut(state as usize) {
                        *s = RegTy::Int;
                    }
                    (Some(var), RegTy::Int)
                }
                Op::Clear { from, to } => {
                    for r in from..to {
                        if let Some(s) = cur.get_mut(r as usize) {
                            *s = RegTy::None;
                        }
                    }
                    (None, RegTy::None)
                }
                Op::CallVariant { dst, .. }
                | Op::CallLocal { dst, .. }
                | Op::Apply { dst, .. }
                | Op::Wrap { dst, .. }
                | Op::Method { dst, .. }
                | Op::MethodMut { dst, .. }
                | Op::Field { dst, .. }
                | Op::Index { dst, .. }
                | Op::Tuple { dst, .. }
                | Op::List { dst, .. }
                | Op::Record { dst, .. }
                | Op::Str { dst, .. }
                | Op::NamedFn { dst, .. }
                | Op::Closure { dst, .. }
                | Op::Try { dst, .. } => (Some(dst), RegTy::Other),
                Op::Jump { .. }
                | Op::Branch { .. }
                | Op::CmpBranch { .. }
                | Op::CmpBranchK { .. }
                | Op::Ret { .. }
                | Op::Match { .. }
                | Op::LetMatch { .. }
                | Op::MatchTake { .. }
                | Op::LetMatchTake { .. }
                | Op::NoMatch { .. }
                | Op::TypeCheck { .. }
                | Op::AssignPath { .. }
                | Op::ExpectEq { .. }
                | Op::ExpectBool { .. }
                | Op::Fail { .. }
                | Op::Spend
                | Op::ForPrep { .. }
                | Op::ForNext { .. } => (None, RegTy::None),
            };
            if let Some(d) = dst
                && let Some(s) = cur.get_mut(d as usize)
            {
                *s = t;
            }
            out.push(t);
        }
        out
    }

    fn emit(&mut self, op: Op) -> usize {
        self.c.ops.push(op);
        self.c.spans.push(self.at);
        self.c.ops.len() - 1
    }

    fn here(&self) -> Ix {
        self.c.ops.len() as Ix
    }

    /// Points the jump at `site` to `to`.
    fn patch(&mut self, site: usize, to: Ix) {
        match &mut self.c.ops[site] {
            Op::Jump { to: t }
            | Op::Branch { to: t, .. }
            | Op::CmpBranch { to: t, .. }
            | Op::CmpBranchK { to: t, .. }
            | Op::Logic { to: t, .. }
            | Op::Match { to: t, .. }
            | Op::MatchTake { to: t, .. }
            | Op::ForNext { to: t, .. }
            | Op::RangeNext { to: t, .. } => *t = to,
            _ => unreachable!("not a jump"),
        }
    }

    fn patch_here(&mut self, sites: Vec<usize>) {
        let to = self.here();
        for s in sites {
            self.patch(s, to);
        }
    }

    fn temp(&mut self) -> Reg {
        let r = self.top;
        self.top += 1;
        self.peak = self.peak.max(self.top);
        r
    }

    /// `n` registers in a row.
    fn temps(&mut self, n: usize) -> Reg {
        let r = self.top;
        self.top += n as Reg;
        self.peak = self.peak.max(self.top);
        r
    }

    fn define(&mut self, name: &str, reg: Reg, mutable: bool, ty: Option<TypeRef>) {
        self.locals.push(Local {
            name: name.to_string(),
            reg,
            mutable,
            ty,
        });
    }

    fn lookup(&self, name: &str) -> Option<&Local> {
        self.locals.iter().rev().find(|l| l.name == name)
    }

    fn name(&mut self, s: &str) -> Ix {
        if let Some(i) = self.c.names.iter().position(|n| n == s) {
            return i as Ix;
        }
        self.c.names.push(s.to_string());
        (self.c.names.len() - 1) as Ix
    }

    fn konst(&mut self, v: Value) -> Ix {
        self.c.consts.push(v);
        (self.c.consts.len() - 1) as Ix
    }

    fn fail_op(&mut self, d: Diag) {
        self.c.fails.push(d);
        let d = (self.c.fails.len() - 1) as Ix;
        self.emit(Op::Fail { d });
    }

    /// Puts the operand's value in `dst`, as an owned value.
    fn put(&mut self, o: Opnd, dst: Reg) -> Opnd {
        if o.reg != dst {
            if o.owned {
                self.emit(Op::Move { dst, src: o.reg });
            } else {
                self.emit(Op::Copy { dst, src: o.reg });
            }
        }
        Opnd {
            reg: dst,
            owned: true,
        }
    }

    fn dest(&mut self, dst: Option<Reg>) -> Reg {
        match dst {
            Some(d) => d,
            None => self.temp(),
        }
    }

    fn owned(reg: Reg) -> Opnd {
        Opnd { reg, owned: true }
    }

    /// An operand read in place, copied first when what is evaluated after it, before
    /// it is used, may change the variable it is read from.
    fn keep(&mut self, o: Opnd, later_mutates: bool) -> Opnd {
        if !o.owned && later_mutates {
            let t = self.temp();
            self.put(o, t)
        } else {
            o
        }
    }

    // ---------- blocks and statements ----------

    /// A block, with its value in `dst` when given. `clear` forgets its registers at its
    /// end (not needed for a function's body, whose frame ends with it).
    fn block(&mut self, b: &Block, dst: Option<Reg>, clear: bool) -> Res<()> {
        let scope = self.locals.len();
        let mark = self.top;
        let saved_peak = self.peak;
        self.peak = mark;
        for (i, s) in b.iter().enumerate() {
            let last = i + 1 == b.len();
            match s {
                Stmt::Expr(e) if last && dst.is_some() => {
                    self.expr(e, dst)?;
                }
                _ => self.stmt(s)?,
            }
        }
        if let Some(d) = dst
            && !matches!(b.last(), Some(Stmt::Expr(_)))
        {
            self.emit(Op::Unit { dst: d });
        }
        let high = self.peak;
        if clear && self.locals.len() > scope && high > mark {
            self.emit(Op::Clear {
                from: mark,
                to: high,
            });
        }
        self.peak = saved_peak.max(high);
        self.locals.truncate(scope);
        self.top = mark;
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> Res<()> {
        let mark = self.top;
        match s {
            Stmt::Expr(e) | Stmt::Discard(e) => {
                self.effect(e)?;
                self.top = mark;
            }
            Stmt::Break { .. } => {
                let site = self.emit(Op::Jump { to: 0 });
                match self.loops.last_mut() {
                    Some(l) => l.breaks.push(site),
                    None => return Err("`break` outside a loop".into()),
                }
            }
            Stmt::Continue { .. } => {
                let site = self.emit(Op::Jump { to: 0 });
                match self.loops.last_mut() {
                    Some(l) => l.continues.push(site),
                    None => return Err("`continue` outside a loop".into()),
                }
            }
            Stmt::Let {
                name,
                mutable,
                ty,
                value,
                at,
                ..
            } => {
                let r = self.temp();
                self.expr(value, Some(r))?;
                if let Some(t) = ty {
                    let ty = self.ty(t);
                    let name = self.name(name);
                    self.emit(Op::TypeCheck {
                        src: r,
                        ty,
                        name,
                        at: *at,
                    });
                }
                // Only a `let mut` can be assigned again, so only it keeps its type.
                let ty = if *mutable { ty.clone() } else { None };
                self.define(name, r, *mutable, ty);
                self.top = r + 1;
            }
            Stmt::LetPat { pat, value, at } => {
                let v = self.expr(value, None)?;
                let mut names = vec![];
                if !pat_binds(pat, &mut names) {
                    return Err("an alternative of `|` binds a name".into());
                }
                let binds = self.temps(names.len());
                let pat = self.pat(pat);
                self.emit(Op::LetMatch {
                    src: v.reg,
                    pat,
                    binds,
                    at: *at,
                });
                for (i, n) in names.iter().enumerate() {
                    self.define(n, binds + i as Reg, false, None);
                }
                // The scrutinee's temporaries are dead, but the bindings live on: keep
                // the registers up to the last binding.
                self.top = self.top.max(binds + names.len() as Reg);
            }
            Stmt::Assign { target, value, at } => {
                let saved = self.pinned.len();
                self.assign(target, value, *at)?;
                self.pinned.truncate(saved);
                self.top = mark;
            }
            Stmt::Return { value, .. } => {
                let src = match value {
                    Some(e) => self.expr(e, None)?.reg,
                    None => {
                        let t = self.temp();
                        self.emit(Op::Unit { dst: t });
                        t
                    }
                };
                self.emit(Op::Ret { src });
                self.top = mark;
            }
            Stmt::While { cond, body } => {
                let head = self.here();
                let exit = self.test(cond, Cond::While, cond.at, false)?;
                self.emit(Op::Spend);
                self.top = mark;
                self.loop_body(body, head, mark)?;
                self.patch_here(exit);
                self.end_loop(mark);
            }
            Stmt::For {
                var,
                iter,
                body,
                at,
                ..
            } => {
                self.for_loop(var, iter, body, *at)?;
                self.top = mark;
            }
            Stmt::Expect { expr, text, at } => {
                let text = self.name(text);
                if let ExprKind::Binary {
                    op: BinOp::Eq,
                    left,
                    right,
                } = &expr.kind
                {
                    let l = self.expr(left, None)?;
                    let l = self.keep(l, mutates(right));
                    let r = self.expr(right, None)?;
                    self.emit(Op::ExpectEq {
                        a: l.reg,
                        b: r.reg,
                        text,
                        at: *at,
                    });
                } else {
                    let v = self.expr(expr, None)?;
                    self.emit(Op::ExpectBool {
                        src: v.reg,
                        text,
                        at: *at,
                    });
                }
                self.top = mark;
            }
        }
        Ok(())
    }

    /// A loop's body, run after the loop's test: then back to `head`. A `continue`
    /// goes to the end of the body.
    fn loop_body(&mut self, body: &Block, head: Ix, mark: Reg) -> Res<()> {
        self.loops.push(LoopCtx {
            breaks: vec![],
            continues: vec![],
        });
        let saved_peak = self.peak;
        self.peak = mark;
        self.block(body, None, true)?;
        let high = self.peak;
        self.peak = saved_peak.max(high);
        let ctx = self
            .loops
            .last_mut()
            .map(|l| std::mem::take(&mut l.continues));
        self.patch_here(ctx.unwrap_or_default());
        self.emit(Op::Jump { to: head });
        let l = self.loops.pop().map(|l| l.breaks).unwrap_or_default();
        self.patch_here(l);
        Ok(())
    }

    /// After a loop: forget what its registers held (the items it visited, the last
    /// values of its variables), as the tree-walker forgets them with its scopes.
    fn end_loop(&mut self, mark: Reg) {
        if self.peak > mark {
            self.emit(Op::Clear {
                from: mark,
                to: self.peak,
            });
        }
    }

    fn for_loop(&mut self, var: &str, iter: &Expr, body: &Block, at: Span) -> Res<()> {
        let mark = self.top;
        let saved_peak = self.peak;
        self.peak = mark;
        // `for i in range(a, b)` counts without making the list, when `range` is the
        // built-in: no variable, function or variant of that name.
        let state;
        let next;
        if let ExprKind::Call { name, args } = &iter.kind
            && name == "range"
            && args.len() == 2
            && self.lookup(name).is_none()
            && !self.it.fns.contains_key("range")
            && !self.it.variants.contains_key("range")
        {
            let a = self.expr(&args[0], None)?;
            let a = self.keep(a, mutates(&args[1]));
            let b = self.expr(&args[1], None)?;
            state = self.temps(2);
            self.emit(Op::RangePrep {
                a: a.reg,
                b: b.reg,
                state,
                at: iter.at,
            });
            next = true;
        } else {
            let v = self.expr(iter, None)?;
            state = self.temps(2);
            self.emit(Op::ForPrep {
                src: v.reg,
                state,
                at,
            });
            next = false;
        }
        let v = self.temp();
        let head = self.here();
        let exit = if next {
            self.emit(Op::RangeNext {
                state,
                var: v,
                to: 0,
            })
        } else {
            self.emit(Op::ForNext {
                state,
                var: v,
                to: 0,
            })
        };
        let scope = self.locals.len();
        self.define(var, v, false, None);
        let body_mark = self.top;
        self.loop_body(body, head, body_mark)?;
        self.locals.truncate(scope);
        self.patch_here(vec![exit]);
        self.end_loop(mark);
        self.peak = saved_peak.max(self.peak);
        Ok(())
    }

    /// Code that jumps when `e`, a condition, is `when`; returns the jumps to patch.
    fn test(&mut self, e: &Expr, kind: Cond, at: Span, when: bool) -> Res<Vec<usize>> {
        if self.pinned_reg(e).is_none()
            && let ExprKind::Binary { op, left, right } = &e.kind
        {
            let op = *op;
            if comparison(op) {
                let l = self.expr(left, None)?;
                let l = self.keep(l, mutates(right));
                if let ExprKind::Int(k) = right.kind
                    && self.pinned_reg(right).is_none()
                {
                    let site = self.emit(Op::CmpBranchK {
                        op,
                        a: l.reg,
                        k,
                        when,
                        to: 0,
                        at: e.at,
                    });
                    return Ok(vec![site]);
                }
                let r = self.expr(right, None)?;
                let site = self.emit(Op::CmpBranch {
                    op,
                    a: l.reg,
                    b: r.reg,
                    when,
                    to: 0,
                    at: e.at,
                });
                return Ok(vec![site]);
            }
            if op == BinOp::And || op == BinOp::Or {
                let logic = Cond::Logic(op);
                // `a and b` is false when `a` is false, `a or b` true when `a` is true.
                let short = op == BinOp::Or;
                if when == short {
                    let mut sites = self.test(left, logic, left.at, short)?;
                    sites.extend(self.test(right, logic, right.at, short)?);
                    return Ok(sites);
                }
                let skip = self.test(left, logic, left.at, short)?;
                let sites = self.test(right, logic, right.at, when)?;
                self.patch_here(skip);
                return Ok(sites);
            }
        }
        let v = self.expr(e, None)?;
        let site = self.emit(Op::Branch {
            cond: v.reg,
            when,
            to: 0,
            kind,
            at,
        });
        Ok(vec![site])
    }

    /// An expression whose value is not used.
    fn effect(&mut self, e: &Expr) -> Res<()> {
        let outer = std::mem::replace(&mut self.at, e.at);
        let r = self.effect_at(e);
        self.at = outer;
        r
    }

    fn effect_at(&mut self, e: &Expr) -> Res<()> {
        if self.pinned_reg(e).is_some() {
            return Ok(());
        }
        match &e.kind {
            ExprKind::If { cond, then, els } => self.if_expr(cond, then, els.as_ref(), None, false),
            ExprKind::Block(b) => self.block(b, None, true),
            ExprKind::Match { scrut, arms } => self.match_expr(scrut, arms, None, false, e.at),
            _ => self.expr(e, None).map(|_| ()),
        }
    }

    fn if_expr(
        &mut self,
        cond: &Expr,
        then: &Block,
        els: Option<&Block>,
        dst: Option<Reg>,
        want: bool,
    ) -> Res<()> {
        let d = if want { Some(self.dest(dst)) } else { None };
        let mark = self.top;
        let skip = self.test(cond, Cond::If, cond.at, false)?;
        self.top = mark;
        self.block(then, d, true)?;
        let end = self.emit(Op::Jump { to: 0 });
        self.patch_here(skip);
        match (els, d) {
            (Some(b), _) => self.block(b, d, true)?,
            (None, Some(d)) => {
                self.emit(Op::Unit { dst: d });
            }
            (None, None) => {}
        }
        self.patch_here(vec![end]);
        Ok(())
    }

    fn match_expr(
        &mut self,
        scrut: &Expr,
        arms: &[Arm],
        dst: Option<Reg>,
        want: bool,
        at: Span,
    ) -> Res<()> {
        let d = if want { Some(self.dest(dst)) } else { None };
        let s = self.expr(scrut, None)?;
        let mut ends = vec![];
        for arm in arms {
            let mut names = vec![];
            if !pat_binds(&arm.pat, &mut names) {
                return Err("an alternative of `|` binds a name".into());
            }
            let mark = self.top;
            let saved_peak = self.peak;
            self.peak = mark;
            let binds = self.temps(names.len());
            let pat = self.pat(&arm.pat);
            let next = self.emit(Op::Match {
                src: s.reg,
                pat,
                binds,
                to: 0,
            });
            let scope = self.locals.len();
            for (i, n) in names.iter().enumerate() {
                self.define(n, binds + i as Reg, false, None);
            }
            match d {
                Some(d) => {
                    self.expr(&arm.body, Some(d))?;
                }
                None => self.effect(&arm.body)?,
            }
            self.locals.truncate(scope);
            let high = self.peak;
            if !names.is_empty() && high > mark {
                self.emit(Op::Clear {
                    from: mark,
                    to: high,
                });
            }
            self.peak = saved_peak.max(high);
            self.top = mark;
            ends.push(self.emit(Op::Jump { to: 0 }));
            self.patch_here(vec![next]);
        }
        self.emit(Op::NoMatch { src: s.reg, at });
        self.patch_here(ends);
        Ok(())
    }

    // ---------- assignment ----------

    /// The pinned register of an index expression, in `xs[i] += v`.
    fn pinned_reg(&self, e: &Expr) -> Option<Reg> {
        if self.pinned.is_empty() {
            return None;
        }
        self.pinned
            .iter()
            .rev()
            .find(|(k, _)| *k == (e.at, e.end))
            .map(|(_, r)| *r)
    }

    /// Evaluates, once and left to right, the indexes in the place `target` names, and
    /// pins them (the tree-walker's `pinned`).
    fn pin_indexes(&mut self, target: &Expr) -> Res<()> {
        let mut indexes = vec![];
        let mut cur = target;
        while let ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } = &cur.kind {
            if let ExprKind::Index { index, .. } = &cur.kind {
                indexes.push(&**index);
            }
            cur = recv;
        }
        for ix in indexes.into_iter().rev() {
            let r = self.temp();
            self.expr(ix, Some(r))?;
            self.pinned.push(((ix.at, ix.end), r));
        }
        Ok(())
    }

    fn assign(&mut self, target: &Expr, value: &Expr, at: Span) -> Res<()> {
        // `t op= v` was read as `t = t op v`: evaluate the indexes in `t` once.
        let compound = matches!(&value.kind, ExprKind::Binary { left, .. }
            if left.at == target.at && left.end == target.end);
        if compound {
            self.pin_indexes(target)?;
        }
        if let ExprKind::Var(name) = &target.kind {
            let Some(local) = self.lookup(name) else {
                self.expr(value, None)?;
                self.fail_op(Diag::error(
                    "R006",
                    format!("unknown variable `{name}`"),
                    at,
                ));
                return Ok(());
            };
            let (reg, mutable, ty) = (local.reg, local.mutable, local.ty.clone());
            if !mutable {
                self.expr(value, None)?;
                self.fail_op(
                    Diag::error("R006", format!("`{name}` is not mutable"), at)
                        .with_fix("declare it with `let mut`"),
                );
                return Ok(());
            }
            // `x = x op y`, and `x op= y`: the result, when there is one, has the kind of
            // `x`, so it can go straight to `x`.
            if let ExprKind::Binary { op, left, right } = &value.kind
                && arithmetic(*op)
                && matches!(&left.kind, ExprKind::Var(n) if n == name)
                && self.pinned_reg(left).is_none()
                && self.pinned_reg(value).is_none()
                && ty.as_ref().is_none_or(scalar_type)
            {
                let l = self.expr(left, None)?;
                let l = self.keep(l, mutates(right));
                if let ExprKind::Int(k) = right.kind
                    && self.pinned_reg(right).is_none()
                {
                    self.emit(Op::BinK {
                        op: *op,
                        dst: reg,
                        a: l.reg,
                        k,
                        at: value.at,
                    });
                } else {
                    let r = self.expr(right, None)?;
                    self.emit(Op::Bin {
                        op: *op,
                        dst: reg,
                        a: l.reg,
                        b: r.reg,
                        at: value.at,
                    });
                }
                return Ok(());
            }
            let v = self.temp();
            self.expr(value, Some(v))?;
            let ty = match &ty {
                Some(t) => self.ty(t),
                None => NO_TYPE,
            };
            let name = self.name(name);
            self.emit(Op::AssignVar {
                dst: reg,
                src: v,
                ty,
                name,
                at,
            });
            return Ok(());
        }
        let v = self.temp();
        self.expr(value, Some(v))?;
        if let Some(path) = self.path(target, at)? {
            self.emit(Op::AssignPath { path, src: v, at });
        }
        Ok(())
    }

    /// The place `target` names, its indexes evaluated left to right: a path, or None
    /// when its failure (R006) has been emitted instead.
    fn path(&mut self, target: &Expr, at: Span) -> Res<Option<Ix>> {
        let mut chain: Vec<&Expr> = vec![];
        let mut cur = target;
        let root = loop {
            match &cur.kind {
                ExprKind::Var(n) => break n.as_str(),
                ExprKind::Field { recv, .. } | ExprKind::Index { recv, .. } => {
                    chain.push(cur);
                    cur = recv;
                }
                _ => {
                    self.fail_op(Diag::error("R006", "cannot change this expression", at));
                    return Ok(None);
                }
            }
        };
        chain.reverse();
        let mut segs = vec![];
        let mut idx_opnds: Vec<(usize, Opnd)> = vec![];
        for (i, p) in chain.iter().enumerate() {
            match &p.kind {
                ExprKind::Field { name, .. } => segs.push(PathSeg::Field(name.clone())),
                ExprKind::Index { index, .. } => {
                    let later = chain[i + 1..].iter().any(|q| match &q.kind {
                        ExprKind::Index { index, .. } => mutates(index),
                        _ => false,
                    });
                    let o = self.expr(index, None)?;
                    let o = self.keep(o, later);
                    idx_opnds.push((segs.len(), o));
                    segs.push(PathSeg::Index(o.reg, index.at));
                }
                _ => unreachable!(),
            }
        }
        let Some(local) = self.lookup(root) else {
            self.fail_op(Diag::error(
                "R006",
                format!("unknown variable `{root}`"),
                at,
            ));
            return Ok(None);
        };
        if !local.mutable {
            let d = Diag::error("R006", format!("`{root}` is not mutable"), at)
                .with_fix("declare it with `let mut`");
            self.fail_op(d);
            return Ok(None);
        }
        let root = local.reg;
        self.c.paths.push(Path { root, segs });
        Ok(Some((self.c.paths.len() - 1) as Ix))
    }

    // ---------- expressions ----------

    fn ty(&mut self, t: &TypeRef) -> Ix {
        self.c.types.push(t.clone());
        (self.c.types.len() - 1) as Ix
    }

    fn pat(&mut self, p: &Pat) -> Ix {
        self.c.pats.push(p.clone());
        (self.c.pats.len() - 1) as Ix
    }

    /// Evaluates `es` into `n` registers in a row, as owned values, left to right.
    fn args(&mut self, es: &[Expr]) -> Res<Reg> {
        let base = self.temps(es.len());
        for (i, a) in es.iter().enumerate() {
            self.expr(a, Some(base + i as Reg))?;
        }
        Ok(base)
    }

    /// Evaluates `e`. With `dst`, its value ends up there, owned.
    fn expr(&mut self, e: &Expr, dst: Option<Reg>) -> Res<Opnd> {
        let outer = std::mem::replace(&mut self.at, e.at);
        let r = self.expr_at(e, dst);
        self.at = outer;
        r
    }

    fn expr_at(&mut self, e: &Expr, dst: Option<Reg>) -> Res<Opnd> {
        if let Some(r) = self.pinned_reg(e) {
            let o = Opnd {
                reg: r,
                owned: false,
            };
            return Ok(match dst {
                Some(d) => self.put(o, d),
                None => o,
            });
        }
        let o = match &e.kind {
            ExprKind::Unit => {
                let d = self.dest(dst);
                self.emit(Op::Unit { dst: d });
                Self::owned(d)
            }
            ExprKind::Hole(name) => {
                self.fail_op(
                    Diag::error(
                        "R018",
                        format!(
                            "the hole `{}` has no value: fill it before running",
                            hole_text(name)
                        ),
                        e.at,
                    )
                    .with_fix("fill the hole: `drics check` says what fits there"),
                );
                Self::owned(self.dest(dst))
            }
            ExprKind::Int(n) => {
                let d = self.dest(dst);
                self.emit(Op::Int { dst: d, n: *n });
                Self::owned(d)
            }
            ExprKind::Float(x) => self.constant(Value::Float(*x), dst),
            ExprKind::Bool(b) => self.constant(Value::Bool(*b), dst),
            ExprKind::Str(pieces) => {
                if pieces.iter().all(|p| matches!(p, StrPiece::Lit(_))) {
                    let mut s = String::new();
                    for p in pieces {
                        if let StrPiece::Lit(l) = p {
                            s.push_str(l);
                        }
                    }
                    return Ok(self.constant(Value::Str(crate::interp::Text::from(s)), dst));
                }
                let mut parts = vec![];
                for (i, p) in pieces.iter().enumerate() {
                    match p {
                        StrPiece::Lit(l) => parts.push(Part::Lit(l.clone())),
                        StrPiece::Expr(x) => {
                            let later = pieces[i + 1..].iter().any(|q| match q {
                                StrPiece::Expr(y) => mutates(y),
                                StrPiece::Lit(_) => false,
                            });
                            let o = self.expr(x, None)?;
                            let o = self.keep(o, later);
                            parts.push(Part::Reg(o.reg));
                        }
                    }
                }
                self.c.strs.push(parts);
                let s = (self.c.strs.len() - 1) as Ix;
                let d = self.dest(dst);
                self.emit(Op::Str { dst: d, s });
                Self::owned(d)
            }
            ExprKind::Var(name) => {
                if let Some(l) = self.lookup(name) {
                    let o = Opnd {
                        reg: l.reg,
                        owned: false,
                    };
                    return Ok(match dst {
                        Some(d) => self.put(o, d),
                        None => o,
                    });
                }
                if name == "None" {
                    return Ok(self.constant(Value::None, dst));
                }
                if self.it.fns.contains_key(name.as_str()) {
                    let n = self.name(name);
                    let d = self.dest(dst);
                    self.emit(Op::NamedFn { dst: d, name: n });
                    return Ok(Self::owned(d));
                }
                if let Some((en, v)) = self.it.variants.get(name.as_str())
                    && v.fields.is_empty()
                {
                    let tag = self.it.variant_tag(en, name);
                    return Ok(self.constant(Value::Variant(tag, Arc::new([])), dst));
                }
                self.fail_op(Diag::error(
                    "R006",
                    format!("unknown variable `{name}`"),
                    e.at,
                ));
                Self::owned(self.dest(dst))
            }
            ExprKind::Tuple(items) => {
                let args = self.args(items)?;
                let d = self.dest(dst);
                self.emit(Op::Tuple {
                    dst: d,
                    args,
                    n: items.len() as u32,
                });
                Self::owned(d)
            }
            ExprKind::List(items) => {
                let args = self.args(items)?;
                let d = self.dest(dst);
                self.emit(Op::List {
                    dst: d,
                    args,
                    n: items.len() as u32,
                });
                Self::owned(d)
            }
            ExprKind::StructLit { name, fields } => self.record(name, fields, dst, e.at)?,
            ExprKind::Call { name, args } => self.call(name, args, dst, e.at)?,
            ExprKind::Apply { callee, args } => {
                let f = self.temp();
                self.expr(callee, Some(f))?;
                let base = self.args(args)?;
                let d = self.dest(dst);
                self.emit(Op::Apply {
                    callee: f,
                    args: base,
                    n: args.len() as u32,
                    dst: d,
                    at: e.at,
                });
                Self::owned(d)
            }
            ExprKind::Lambda(l) => self.lambda(l, dst)?,
            ExprKind::Method {
                recv, name, args, ..
            } => self.method(recv, name, args, dst, (e.at, e.end))?,
            ExprKind::Field { recv, name, .. } => {
                let r = self.expr(recv, None)?;
                let n = self.name(name);
                let d = self.dest(dst);
                self.emit(Op::Field {
                    dst: d,
                    src: r.reg,
                    name: n,
                    at: e.at,
                });
                Self::owned(d)
            }
            ExprKind::Index { recv, index } => {
                let r = self.expr(recv, None)?;
                let r = self.keep(r, mutates(index));
                let i = self.expr(index, None)?;
                let d = self.dest(dst);
                self.emit(Op::Index {
                    dst: d,
                    recv: r.reg,
                    idx: i.reg,
                    idx_at: index.at,
                    at: e.at,
                });
                Self::owned(d)
            }
            ExprKind::Unary { op, expr } => {
                let v = self.expr(expr, None)?;
                let d = self.dest(dst);
                match op {
                    UnOp::Neg => self.emit(Op::Neg {
                        dst: d,
                        src: v.reg,
                        at: e.at,
                    }),
                    UnOp::Not => self.emit(Op::Not {
                        dst: d,
                        src: v.reg,
                        at: e.at,
                    }),
                };
                Self::owned(d)
            }
            ExprKind::Binary { op, left, right } => {
                let op = *op;
                if op == BinOp::And || op == BinOp::Or {
                    let d = self.dest(dst);
                    let l = self.expr(left, None)?;
                    let site = self.emit(Op::Logic {
                        src: l.reg,
                        dst: d,
                        is_and: op == BinOp::And,
                        to: 0,
                        at: left.at,
                    });
                    let r = self.expr(right, None)?;
                    self.emit(Op::LogicEnd {
                        src: r.reg,
                        dst: d,
                        op,
                        at: right.at,
                    });
                    self.patch_here(vec![site]);
                    return Ok(Self::owned(d));
                }
                let l = self.expr(left, None)?;
                let l = self.keep(l, mutates(right));
                if let ExprKind::Int(k) = right.kind
                    && self.pinned_reg(right).is_none()
                {
                    let d = self.dest(dst);
                    self.emit(Op::BinK {
                        op,
                        dst: d,
                        a: l.reg,
                        k,
                        at: e.at,
                    });
                    return Ok(Self::owned(d));
                }
                let r = self.expr(right, None)?;
                let d = self.dest(dst);
                self.emit(Op::Bin {
                    op,
                    dst: d,
                    a: l.reg,
                    b: r.reg,
                    at: e.at,
                });
                Self::owned(d)
            }
            ExprKind::Try(inner) => {
                let v = self.expr(inner, None)?;
                let d = self.dest(dst);
                self.emit(Op::Try {
                    dst: d,
                    src: v.reg,
                    at: e.at,
                });
                Self::owned(d)
            }
            ExprKind::If { cond, then, els } => {
                let d = self.dest(dst);
                self.if_expr(cond, then, els.as_ref(), Some(d), true)?;
                Self::owned(d)
            }
            ExprKind::Match { scrut, arms } => {
                let d = self.dest(dst);
                self.match_expr(scrut, arms, Some(d), true, e.at)?;
                Self::owned(d)
            }
            ExprKind::Block(b) => {
                let d = self.dest(dst);
                self.block(b, Some(d), true)?;
                Self::owned(d)
            }
        };
        Ok(match dst {
            Some(d) => self.put(o, d),
            None => o,
        })
    }

    fn constant(&mut self, v: Value, dst: Option<Reg>) -> Opnd {
        let k = self.konst(v);
        let d = self.dest(dst);
        self.emit(Op::Const { dst: d, k });
        Self::owned(d)
    }

    fn record(
        &mut self,
        name: &str,
        fields: &[(String, Expr, Span)],
        dst: Option<Reg>,
        at: Span,
    ) -> Res<Opnd> {
        let Some(decl) = self.it.types.get(name).copied() else {
            self.fail_op(Diag::error("R006", format!("unknown type `{name}`"), at));
            return Ok(Self::owned(self.dest(dst)));
        };
        // The fields as given, in order; of a field given twice, the last counts.
        let base = self.temps(fields.len());
        for (i, (_, fe, _)) in fields.iter().enumerate() {
            self.expr(fe, Some(base + i as Reg))?;
        }
        let mut out = vec![];
        for (fname, fty) in &decl.fields {
            let found = fields
                .iter()
                .enumerate()
                .rev()
                .find(|(_, (n, _, _))| n == fname)
                .map(|(i, (_, fe, _))| (i as u32, fty.clone(), kind_of(fty), fe.at));
            out.push((fname.clone(), found));
        }
        let shape = match self.it.shapes.get(name) {
            Some(shape) => shape.clone(),
            None => Arc::new(RecordShape {
                name: name.to_string(),
                fields: decl.fields.iter().map(|(f, _)| f.clone()).collect(),
            }),
        };
        self.c.records.push(RecordLit {
            name: name.to_string(),
            shape,
            fields: out,
            at,
        });
        let rec = (self.c.records.len() - 1) as Ix;
        let d = self.dest(dst);
        self.emit(Op::Record {
            dst: d,
            rec,
            args: base,
        });
        Ok(Self::owned(d))
    }

    /// A call of `name`: a variable holding a function value, a function of the program,
    /// an enum variant, or else a built-in function, as `call_named` finds it.
    fn call(&mut self, name: &str, args: &[Expr], dst: Option<Reg>, at: Span) -> Res<Opnd> {
        let base = self.args(args)?;
        let n = args.len() as u32;
        let d = self.dest(dst);
        if let Some(l) = self.lookup(name) {
            let callee = l.reg;
            let name = self.name(name);
            self.emit(Op::CallLocal {
                name,
                callee,
                args: base,
                n,
                dst: d,
                at,
            });
        } else if let Some(f) = self
            .it
            .fns
            .get(name)
            .copied()
            .filter(|_| !crate::builtins::binds_to_intrinsic(name))
        {
            let f = self.it.vm.index(f).ok_or("a function without an index")? as Ix;
            self.emit(Op::Call {
                f,
                args: base,
                n,
                dst: d,
                at,
            });
        } else if let Some((en, v)) = self.it.variants.get(name).copied() {
            self.c.variants.push(VariantCall {
                name: name.to_string(),
                tag: self.it.variant_tag(en, name),
                fields: v.fields.clone(),
            });
            let v = (self.c.variants.len() - 1) as Ix;
            self.emit(Op::CallVariant {
                v,
                args: base,
                n,
                dst: d,
                at,
            });
        } else if n == 1 && matches!(name, "Ok" | "Err" | "Some") {
            let kind = match name {
                "Ok" => 0,
                "Err" => 1,
                _ => 2,
            };
            self.emit(Op::Wrap {
                kind,
                dst: d,
                src: base,
            });
        } else {
            let name = self.name(name);
            self.emit(Op::CallBuiltin {
                name,
                args: base,
                n,
                dst: d,
                at,
            });
        }
        Ok(Self::owned(d))
    }

    fn method(
        &mut self,
        recv: &Expr,
        name: &str,
        args: &[Expr],
        dst: Option<Reg>,
        (at, end): (Span, Span),
    ) -> Res<Opnd> {
        let n = args.len() as u32;
        if crate::builtins::MUTATING_METHODS.contains(&name) {
            // Left to right: the indexes in the receiver, as in `xs[i()]`, come before
            // the arguments, and are evaluated once (erratum E8).
            let saved = self.pinned.len();
            self.pin_indexes(recv)?;
            let base = self.args(args)?;
            let d = self.dest(dst);
            let fast = match (name, n) {
                ("push", 1) => Fast::Push,
                ("pop", 0) => Fast::Pop,
                _ => Fast::None,
            };
            if let Some(path) = self.path(recv, at)? {
                let name = self.name(name);
                self.emit(Op::MethodMut {
                    name,
                    fast,
                    path,
                    args: base,
                    n,
                    dst: d,
                    at,
                });
            }
            self.pinned.truncate(saved);
            return Ok(Self::owned(d));
        }
        let r = self.expr(recv, None)?;
        let r = self.keep(r, args.iter().any(mutates));
        let base = self.args(args)?;
        let fast = match (name, n) {
            ("len", 0) => Fast::Len,
            ("to_str", 0) => Fast::ToStr,
            ("unwrap_or", 1) => Fast::UnwrapOr,
            ("code", 0) => Fast::Code,
            ("contains", 1) => Fast::Contains,
            ("map", 1) => Fast::Each(Each::Map),
            ("filter", 1) => Fast::Each(Each::Filter),
            ("fold", 2) => Fast::Each(Each::Fold),
            ("any", 1) => Fast::Each(Each::Any),
            ("all", 1) => Fast::Each(Each::All),
            ("find", 1) => Fast::Each(Each::Find),
            ("count", 1) => Fast::Each(Each::Count),
            ("sum", 0) | ("sum_by", 1) if self.it.float_sums.contains(&(at, end)) => Fast::FloatSum,
            _ => Fast::None,
        };
        let name = self.name(name);
        let d = self.dest(dst);
        self.emit(Op::Method {
            name,
            fast,
            recv: r.reg,
            args: base,
            n,
            dst: d,
            at,
        });
        Ok(Self::owned(d))
    }

    fn lambda(&mut self, l: &Arc<Lambda>, dst: Option<Reg>) -> Res<Opnd> {
        // A literal captures, by value, the variables its body mentions that are in
        // scope where it is made (`make_closure`).
        let mut mentioned = HashSet::new();
        names_in_block(&l.body, &mut mentioned);
        let mut names: Vec<String> = mentioned
            .into_iter()
            .filter(|n| self.lookup(n).is_some())
            .collect();
        names.sort();
        let regs: Vec<Reg> = names
            .iter()
            .filter_map(|n| self.lookup(n).map(|v| v.reg))
            .collect();
        let (code, report) = lower_lambda(self.it, l, &names);
        self.report.extend(report);
        let code = match code {
            Ok(c) => Some(Arc::new(c)),
            Err(why) => {
                self.report
                    .push(format!("a function literal at byte {}: {why}", l.at));
                None
            }
        };
        self.c.lambdas.push(LambdaInfo {
            lambda: l.clone(),
            names,
            regs,
            code,
        });
        let li = (self.c.lambdas.len() - 1) as Ix;
        let d = self.dest(dst);
        self.emit(Op::Closure { dst: d, l: li });
        Ok(Self::owned(d))
    }
}
