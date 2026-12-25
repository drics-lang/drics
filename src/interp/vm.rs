//! The bytecode VM: runs the code `lower.rs` makes, one frame of registers per call.
//!
//! It is a register machine (Lua 5's design, see bench/perf/RESULTS.md for the choice):
//! an instruction names the registers it reads and the one it writes, so a variable is
//! read in place, without being pushed and popped. Frames are vectors taken from a pool,
//! so a call allocates nothing once the pool is warm. A call of a function of the program
//! goes through the same checks as on the tree-walker, in the same order, with the same
//! helpers: argument types (R006), effects (R012), depth (R009), the `--props` budget
//! (R501), `requires` (R001), the return type (R006) and `ensures` (R002). Contracts
//! themselves are evaluated by the tree-walker.
//!
//! Every instruction that can fail calls the tree-walker's helper for its operation
//! (`binary_values`, `index_of`, `field_of`, `Interp::method`, `mutate`, `navigate`,
//! `call_builtin`), or copies its message; the fast paths only cover cases
//! that cannot fail, or compute exactly what the helper would.

use std::sync::{Arc, OnceLock};

use crate::ast::*;
use crate::diag::Diag;

use super::lower::{
    self, Chunk, Cond, Each, Fast, Kind, NO_TYPE, Op, Part, PathSeg, kind_of, quick_match,
};
use super::{
    Effects, Flow, Func, FuncKind, FxMap, Interp, MAX_RANGE, R, Seg, Value, bad_arg,
    bad_lambda_return, bad_param, binary_values, fail, field_of, has_func, index_of, key_check,
    map_key_check, mutate, navigate, same_kind, vacate,
};

/// Which engine runs the bodies of functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// The tree-walker, `interp.rs`: the reference semantics.
    Tree,
    /// The bytecode VM; a function it cannot lower runs on the tree-walker.
    Vm,
}

impl Engine {
    /// `DRICS_ENGINE=tree` or `DRICS_ENGINE=vm`; the VM when it is not set.
    pub fn from_env() -> Engine {
        match std::env::var("DRICS_ENGINE").as_deref() {
            Ok("tree") => Engine::Tree,
            _ => Engine::Vm,
        }
    }
}

struct VmFn<'p> {
    decl: &'p FnDecl,
    /// The effects of a function whose `uses` has no effect variable.
    fixed: Option<Effects>,
    params: Vec<Kind>,
    ret: Kind,
    /// Lowered on the first call; None when it runs on the tree-walker.
    code: OnceLock<Option<Chunk>>,
}

/// The code of every function of the program, shared: a run of the VM holds it while it
/// runs, so that a call finds the callee's code without counting references.
pub(super) struct Codes<'p> {
    fns: Vec<VmFn<'p>>,
}

/// The VM's part of an interpreter.
pub(super) struct VmState<'p> {
    codes: Arc<Codes<'p>>,
    /// Each function's index, by its declaration's address.
    by_addr: FxMap<usize, usize>,
    /// Emptied frames of finished calls, to be reused.
    pool: Vec<Vec<Vec<Value>>>,
    /// `DRICS_VM_REPORT`: say which functions run on the tree-walker, and why.
    report: bool,
}

impl<'p> VmState<'p> {
    pub(super) fn new(prog: &'p Program, fixed: &FxMap<usize, Effects>) -> Self {
        let mut by_addr = FxMap::default();
        let fns = prog
            .fns
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let addr = std::ptr::from_ref(f) as usize;
                by_addr.insert(addr, i);
                VmFn {
                    decl: f,
                    fixed: fixed.get(&addr).cloned(),
                    params: f.params.iter().map(|p| kind_of(&p.ty)).collect(),
                    ret: f.ret.as_ref().map_or(Kind::Other, kind_of),
                    code: OnceLock::new(),
                }
            })
            .collect();
        VmState {
            codes: Arc::new(Codes { fns }),
            by_addr,
            pool: (0..POOL_SIZES).map(|_| vec![]).collect(),
            report: std::env::var_os("DRICS_VM_REPORT").is_some(),
        }
    }

    /// The index of a function of the program.
    pub(super) fn index(&self, f: &FnDecl) -> Option<usize> {
        self.by_addr.get(&(std::ptr::from_ref(f) as usize)).copied()
    }

    /// The function of the program with index `idx`.
    pub(super) fn decl(&self, idx: usize) -> Option<&'p FnDecl> {
        self.codes.fns.get(idx).map(|f| f.decl)
    }
}

/// An Int operation the VM does itself; None when `binary_values` must (an overflow, a
/// division by zero, or an operator it does not cover), which then reports the error.
#[inline(always)]
fn int_bin(op: BinOp, x: i64, y: i64) -> Option<Value> {
    Some(match op {
        BinOp::Add => Value::Int(x.checked_add(y)?),
        BinOp::Sub => Value::Int(x.checked_sub(y)?),
        BinOp::Mul => Value::Int(x.checked_mul(y)?),
        BinOp::Div if y != 0 => Value::Int(x.checked_div(y)?),
        BinOp::Rem if y != 0 => Value::Int(x.checked_rem(y)?),
        BinOp::Eq => Value::Bool(x == y),
        BinOp::Ne => Value::Bool(x != y),
        BinOp::Lt => Value::Bool(x < y),
        BinOp::Le => Value::Bool(x <= y),
        BinOp::Gt => Value::Bool(x > y),
        BinOp::Ge => Value::Bool(x >= y),
        _ => return None,
    })
}

/// A Float operation, as `binary_values` computes it.
#[inline(always)]
fn float_bin(op: BinOp, x: f64, y: f64) -> Option<Value> {
    Some(match op {
        BinOp::Add => Value::Float(x + y),
        BinOp::Sub => Value::Float(x - y),
        BinOp::Mul => Value::Float(x * y),
        BinOp::Div if y != 0.0 => Value::Float(x / y),
        BinOp::Eq => Value::Bool(x == y),
        BinOp::Ne => Value::Bool(x != y),
        BinOp::Lt => Value::Bool(x < y),
        BinOp::Le => Value::Bool(x <= y),
        BinOp::Gt => Value::Bool(x > y),
        BinOp::Ge => Value::Bool(x >= y),
        _ => return None,
    })
}

#[inline(always)]
fn int_cmp(op: BinOp, x: i64, y: i64) -> Option<bool> {
    Some(match op {
        BinOp::Eq => x == y,
        BinOp::Ne => x != y,
        BinOp::Lt => x < y,
        BinOp::Le => x <= y,
        BinOp::Gt => x > y,
        BinOp::Ge => x >= y,
        _ => return None,
    })
}

/// `op` on two values, with the fast paths first.
#[inline(always)]
fn bin(op: BinOp, l: &Value, r: &Value, at: Span) -> R<Value> {
    match (l, r) {
        (Value::Int(x), Value::Int(y)) => {
            if let Some(v) = int_bin(op, *x, *y) {
                return Ok(v);
            }
        }
        (Value::Float(x), Value::Float(y)) => {
            if let Some(v) = float_bin(op, *x, *y) {
                return Ok(v);
            }
        }
        _ => {}
    }
    binary_values(op, l, r, at)
}

/// A comparison, which gives a Bool when it gives anything.
#[inline(always)]
fn cmp(op: BinOp, l: &Value, r: &Value, at: Span) -> R<bool> {
    if let (Value::Int(x), Value::Int(y)) = (l, r)
        && let Some(b) = int_cmp(op, *x, *y)
    {
        return Ok(b);
    }
    match binary_values(op, l, r, at)? {
        Value::Bool(b) => Ok(b),
        other => fail(
            "R006",
            format!(
                "an `if` condition must be a Bool, not {}",
                other.type_name()
            ),
            at,
        ),
    }
}

fn cond_fail(kind: Cond, v: &Value, at: Span) -> Flow {
    let msg = match kind {
        Cond::If => format!("an `if` condition must be a Bool, not {}", v.type_name()),
        Cond::While => format!("a `while` condition must be a Bool, not {}", v.type_name()),
        Cond::Logic(op) => format!("`{}` needs Bool values, not {}", op.symbol(), v.type_name()),
    };
    Flow::Fail(Box::new(Diag::error("R006", msg, at)))
}

/// Takes `n` values out of the registers from `at`.
/// Frames of up to this many registers are kept for reuse, this many of each size.
const POOL_SIZES: usize = 64;
const POOLED: usize = 64;

/// Sets a register to Unit. A scalar owns nothing, so it is forgotten rather than
/// dropped, which saves a call per register on every return.
#[inline(always)]
fn release(r: &mut Value) {
    match r {
        Value::Unit => {}
        Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::None => {
            std::mem::forget(std::mem::take(r));
        }
        _ => *r = Value::Unit,
    }
}

/// Writes `v` into a register, dropping the old value only when it owns something. With
/// `--profile`'s memory statistics on, an object is alive from the first write of it.
#[inline(always)]
fn set(r: &mut Value, v: Value) {
    if super::rcstats::on() {
        super::rcstats::written(&v);
    }
    release(r);
    std::mem::forget(std::mem::replace(r, v));
}

/// Moves the values out of `args`.
fn take_all(args: &mut [Value]) -> Vec<Value> {
    args.iter_mut().map(std::mem::take).collect()
}

fn take_args(regs: &mut [Value], at: u32, n: u32) -> Vec<Value> {
    let a = at as usize;
    regs[a..a + n as usize]
        .iter_mut()
        .map(std::mem::take)
        .collect()
}

impl<'p> Interp<'p> {
    /// The code of the function `idx`, lowered on first use; None when it runs on the
    /// tree-walker.
    fn code_of<'c>(&self, codes: &'c Codes<'p>, idx: usize) -> Option<&'c Chunk> {
        let f = &codes.fns[idx];
        f.code
            .get_or_init(|| {
                let (mut res, report) = lower::lower_fn(self, f.decl);
                if let Ok(c) = &mut res {
                    lower::moves(c);
                }
                if self.vm.report {
                    for r in &report {
                        eprintln!("vm: in `{}`, {r} runs on the tree-walker", f.decl.name);
                    }
                    match &res {
                        Ok(c) => eprintln!(
                            "vm: `{}` lowered: {} instructions, {} registers",
                            f.decl.name,
                            c.ops.len(),
                            c.nregs
                        ),
                        Err(why) => {
                            eprintln!("vm: `{}` runs on the tree-walker: {why}", f.decl.name)
                        }
                    }
                }
                res.ok()
            })
            .as_ref()
    }

    /// Calls the function `idx` of the program with `args`, which it takes: the way in
    /// from the tree-walker.
    pub(super) fn call_indexed(&mut self, idx: usize, args: &mut [Value], at: Span) -> R<Value> {
        let codes = self.vm.codes.clone();
        self.call_in(&codes, idx, args, at)
    }

    /// `call_indexed`, inside the VM.
    fn call_in(&mut self, codes: &Codes<'p>, idx: usize, args: &mut [Value], at: Span) -> R<Value> {
        let decl = codes.fns[idx].decl;
        match self.code_of(codes, idx) {
            // A call with the wrong number of arguments (only in an unchecked program)
            // leaves parameters undefined, which only the tree-walker can report.
            Some(code) if args.len() == decl.params.len() => {
                self.call_vm(codes, idx, code, args, at)
            }
            _ => {
                let args = args.iter_mut().map(std::mem::take).collect();
                self.call_user_tree(decl, args, at)
            }
        }
    }

    /// A frame of `n` registers, all Unit, from the pool of frames of that size.
    #[inline(always)]
    fn frame(&mut self, n: usize) -> Vec<Value> {
        match self.vm.pool.get_mut(n).and_then(|p| p.pop()) {
            Some(regs) => regs,
            None => vec![Value::Unit; n],
        }
    }

    /// Empties a finished call's frame, dropping what its registers hold, and keeps it
    /// for the next call that needs as many.
    #[inline(always)]
    fn drop_frame(&mut self, mut regs: Vec<Value>) {
        for r in regs.iter_mut() {
            release(r);
        }
        if let Some(p) = self.vm.pool.get_mut(regs.len())
            && p.len() < POOLED
        {
            p.push(regs);
        }
    }

    /// `call_user_tree`, with the body run on the VM: the same checks in the same order.
    fn call_vm(
        &mut self,
        codes: &Codes<'p>,
        idx: usize,
        code: &Chunk,
        args: &mut [Value],
        at: Span,
    ) -> R<Value> {
        let info = &codes.fns[idx];
        let f = info.decl;
        for (i, p) in f.params.iter().enumerate() {
            let v = &args[i];
            if !quick_match(v, info.params[i]) && !self.matches_type(v, &p.ty) {
                return Err(bad_arg(f, p, v, at));
            }
        }
        let variable;
        let effects = match &info.fixed {
            Some(fx) => fx,
            None => {
                variable = self.variable_effects(f, args);
                &variable
            }
        };
        let contracts = !f.requires.is_empty() || !f.ensures.is_empty();
        let kept: Vec<Value> = if contracts { args.to_vec() } else { vec![] };
        if !f.requires.is_empty() {
            let mut env = super::Env::new();
            for (p, v) in f.params.iter().zip(kept.iter()) {
                env.define(&p.name, super::Var::new(v.clone(), false, None));
            }
            self.check_requires(f, &mut env, &kept, at)?;
        }
        self.enter(effects, || format!("`{}`", f.name), at)?;
        self.spend()?;
        self.stack.push((f.name.as_str(), at));
        let mut regs = self.frame(code.nregs);
        for (slot, a) in regs.iter_mut().zip(args.iter_mut()) {
            *slot = std::mem::take(a);
        }
        if let Some(p) = self.profile.as_deref_mut() {
            p.enter(&f.name);
        }
        // Pinned indexes belong to the caller's statement, not to this call.
        let mut result = if self.pinned.is_empty() {
            self.run(codes, code, &mut regs)
        } else {
            let pinned = std::mem::take(&mut self.pinned);
            let r = self.run(codes, code, &mut regs);
            self.pinned = pinned;
            r
        };
        if let Some(p) = self.profile.as_deref_mut() {
            p.leave();
        }
        self.keep_stack_of(&mut result, None);
        self.stack.pop();
        self.leave();
        self.drop_frame(regs);
        let value = result?;
        // A value whose tag shows it has the return type needs no full check.
        if !contracts && f.ret.is_some() && quick_match(&value, info.ret) {
            return Ok(value);
        }
        let mut r = self.finish_call(f, &kept, value);
        self.keep_stack_of(&mut r, Some((f.name.as_str(), at)));
        r
    }

    /// Calls a function value from the VM: `call_value`, without leaving the VM when the
    /// function has code.
    fn call_func(&mut self, codes: &Codes<'p>, f: &Func, args: &mut [Value], at: Span) -> R<Value> {
        match &*f.0 {
            FuncKind::Named(name) => {
                let decl = self.fns[name.as_str()];
                if decl.params.len() != args.len() {
                    return fail(
                        "R006",
                        format!(
                            "`{name}` takes {} argument(s), but {} were given",
                            decl.params.len(),
                            args.len()
                        ),
                        at,
                    );
                }
                match self.vm.index(decl) {
                    Some(idx) => self.call_in(codes, idx, args, at),
                    None => self.call_user(decl, take_all(args), at),
                }
            }
            FuncKind::Closure {
                lambda,
                captured,
                effects,
                code: Some(code),
            } => {
                if lambda.params.len() != args.len() {
                    return fail(
                        "R006",
                        format!(
                            "this function takes {} argument(s), but {} were given",
                            lambda.params.len(),
                            args.len()
                        ),
                        at,
                    );
                }
                // Without `uses`, a literal may use what its caller may.
                let effects = if lambda.uses.is_empty() {
                    None
                } else {
                    Some(effects)
                };
                self.call_closure_vm(codes, (lambda, captured, code), effects, args, at)
            }
            FuncKind::Closure { .. } => self.call_value(f, take_all(args), at),
        }
    }

    /// The closure part of `call_value`, with the body run on the VM. `effects` None
    /// means the caller's.
    pub(super) fn call_closure_vm(
        &mut self,
        codes: &Codes<'p>,
        (lambda, captured, code): (&Arc<Lambda>, &[(String, Value)], &Chunk),
        effects: Option<&Effects>,
        args: &mut [Value],
        at: Span,
    ) -> R<Value> {
        let mut regs = self.frame(code.nregs.max(captured.len() + args.len()));
        for (slot, (_, v)) in regs.iter_mut().zip(captured) {
            set(slot, v.clone());
        }
        let n = captured.len();
        for (i, (p, v)) in lambda.params.iter().zip(args.iter_mut()).enumerate() {
            if let Some(t) = &p.ty
                && !self.matches_type(v, t)
            {
                let e = bad_param(p, t, v, at);
                self.drop_frame(regs);
                return Err(e);
            }
            set(&mut regs[n + i], std::mem::take(v));
        }
        match effects {
            Some(fx) => self.enter(fx, || "this function value".to_string(), at)?,
            None => self.enter_same(|| "this function value".to_string(), at)?,
        }
        let result = if self.pinned.is_empty() {
            self.run(codes, code, &mut regs)
        } else {
            let pinned = std::mem::take(&mut self.pinned);
            let r = self.run(codes, code, &mut regs);
            self.pinned = pinned;
            r
        };
        self.leave();
        self.drop_frame(regs);
        let value = result?;
        if let Some(t) = &lambda.ret
            && !self.matches_type(&value, t)
        {
            return Err(bad_lambda_return(lambda, t, &value));
        }
        Ok(value)
    }

    /// `.map()`, `.filter()`, `.fold()`, `.any()`, `.all()`, `.find()` and `.count()` of a
    /// list, as `method` runs them, with each call made from the VM. `init` is the fold's
    /// starting value.
    fn each(
        &mut self,
        codes: &Codes<'p>,
        each: Each,
        items: &[Value],
        f: &Func,
        init: Value,
        at: Span,
    ) -> R<Value> {
        let test = |me: &mut Self, v: &Value| -> R<bool> {
            match me.call_func(codes, f, &mut [v.clone()], at)? {
                Value::Bool(b) => Ok(b),
                other => fail(
                    "R006",
                    format!(
                        "the function given to `.{}()` must return a Bool, not {}",
                        each.name(),
                        other.type_name()
                    ),
                    at,
                ),
            }
        };
        Ok(match each {
            Each::Map => {
                let mut out = Vec::with_capacity(items.len());
                for v in items {
                    out.push(self.call_func(codes, f, &mut [v.clone()], at)?);
                }
                Value::List(out.into())
            }
            Each::Filter => {
                let mut out = vec![];
                for v in items {
                    if test(self, v)? {
                        out.push(v.clone());
                    }
                }
                Value::List(out.into())
            }
            Each::Fold => {
                let mut acc = init;
                for v in items {
                    acc = self.call_func(codes, f, &mut [acc, v.clone()], at)?;
                }
                acc
            }
            Each::Any | Each::All => {
                let want = each == Each::Any;
                for v in items {
                    if test(self, v)? == want {
                        return Ok(Value::Bool(want));
                    }
                }
                Value::Bool(!want)
            }
            Each::Find => {
                for v in items {
                    if test(self, v)? {
                        return Ok(Value::Some(Box::new(v.clone())));
                    }
                }
                Value::None
            }
            Each::Count => {
                let mut n = 0;
                for v in items {
                    if test(self, v)? {
                        n += 1;
                    }
                }
                Value::Int(n)
            }
        })
    }

    /// The shared code, for a way into the VM from the tree-walker.
    pub(super) fn codes(&self) -> Arc<Codes<'p>> {
        self.vm.codes.clone()
    }

    /// Runs a chunk in the frame `regs`. Returns the value of the body, or of a
    /// `return` or a `?` that returned.
    fn run(&mut self, codes: &Codes<'p>, c: &Chunk, regs: &mut [Value]) -> R<Value> {
        let ops = c.ops.as_slice();
        let mut pc = 0usize;
        macro_rules! reg {
            ($r:expr) => {
                regs[$r as usize]
            };
        }
        // A write that drops the register's old value only when it owns something.
        macro_rules! put {
            ($r:expr, $v:expr) => {{
                let v = $v;
                set(&mut regs[$r as usize], v)
            }};
        }
        loop {
            let op = &ops[pc];
            pc += 1;
            match *op {
                Op::Unit { dst } => put!(dst, Value::Unit),
                Op::Int { dst, n } => put!(dst, Value::Int(n)),
                Op::Const { dst, k } => put!(dst, c.consts[k as usize].clone()),
                Op::Copy { dst, src } => {
                    let v = reg!(src).clone();
                    put!(dst, v);
                }
                Op::Move { dst, src } => {
                    let v = std::mem::take(&mut reg!(src));
                    put!(dst, v);
                }
                Op::Take { dst, src, keep } => {
                    let v = vacate(&mut reg!(src), keep);
                    put!(dst, v);
                }
                Op::MatchTake {
                    src,
                    pat,
                    binds,
                    to,
                    keep,
                } => {
                    let p = &c.pats[pat as usize];
                    if pat_test(p, &reg!(src)) {
                        let mut v = vacate(&mut reg!(src), keep);
                        // The bindings hold the only references left.
                        pat_bind_owned(p, &mut v, regs, binds as usize);
                    } else {
                        pc = to as usize;
                    }
                }
                Op::LetMatchTake {
                    src,
                    pat,
                    binds,
                    at,
                    keep,
                } => {
                    let p = &c.pats[pat as usize];
                    if !pat_test(p, &reg!(src)) {
                        return fail(
                            "R007",
                            format!("the pattern does not match {}", reg!(src).repr()),
                            at,
                        );
                    }
                    let mut v = vacate(&mut reg!(src), keep);
                    pat_bind_owned(p, &mut v, regs, binds as usize);
                }
                Op::Clear { from, to } => {
                    for r in &mut regs[from as usize..to as usize] {
                        *r = Value::Unit;
                    }
                }
                Op::Bin { op, dst, a, b, at } => {
                    if let (Value::Int(x), Value::Int(y)) = (&reg!(a), &reg!(b))
                        && let Some(v) = int_bin(op, *x, *y)
                    {
                        put!(dst, v);
                        continue;
                    }
                    // `s += t` (and `s = s + t`): append to `s` in place, which copies it
                    // only when another value shares it.
                    if op == BinOp::Add
                        && dst == a
                        && let Value::Str(t) = &reg!(b)
                        && matches!(reg!(a), Value::Str(_))
                    {
                        let t = t.clone();
                        if let Value::Str(s) = &mut reg!(a) {
                            s.push_str(&t);
                        }
                        continue;
                    }
                    let v = bin(op, &reg!(a), &reg!(b), at)?;
                    put!(dst, v);
                }
                Op::BinK { op, dst, a, k, at } => {
                    let v = match &reg!(a) {
                        Value::Int(x) => match int_bin(op, *x, k) {
                            Some(v) => v,
                            None => binary_values(op, &reg!(a), &Value::Int(k), at)?,
                        },
                        l => binary_values(op, l, &Value::Int(k), at)?,
                    };
                    put!(dst, v);
                }
                Op::Jump { to } => pc = to as usize,
                Op::Branch {
                    cond,
                    when,
                    to,
                    kind,
                    at,
                } => match &reg!(cond) {
                    Value::Bool(b) => {
                        if *b == when {
                            pc = to as usize;
                        }
                    }
                    other => return Err(cond_fail(kind, other, at)),
                },
                Op::CmpBranch {
                    op,
                    a,
                    b,
                    when,
                    to,
                    at,
                } => {
                    if cmp(op, &reg!(a), &reg!(b), at)? == when {
                        pc = to as usize;
                    }
                }
                Op::CmpBranchK {
                    op,
                    a,
                    k,
                    when,
                    to,
                    at,
                } => {
                    let b = match &reg!(a) {
                        Value::Int(x) => match int_cmp(op, *x, k) {
                            Some(b) => b,
                            None => cmp(op, &reg!(a), &Value::Int(k), at)?,
                        },
                        l => cmp(op, l, &Value::Int(k), at)?,
                    };
                    if b == when {
                        pc = to as usize;
                    }
                }
                Op::Logic {
                    src,
                    dst,
                    is_and,
                    to,
                    at,
                } => match &reg!(src) {
                    Value::Bool(lb) => {
                        let lb = *lb;
                        if lb != is_and {
                            put!(dst, Value::Bool(lb));
                            pc = to as usize;
                        }
                    }
                    other => {
                        let op = if is_and { BinOp::And } else { BinOp::Or };
                        return Err(cond_fail(Cond::Logic(op), other, at));
                    }
                },
                Op::LogicEnd { src, dst, op, at } => match &reg!(src) {
                    Value::Bool(rb) => {
                        let b = *rb;
                        put!(dst, Value::Bool(b))
                    }
                    other => return Err(cond_fail(Cond::Logic(op), other, at)),
                },
                Op::Not { dst, src, at } => {
                    let v = match &reg!(src) {
                        Value::Bool(b) => Value::Bool(!b),
                        v => {
                            return fail(
                                "R006",
                                format!("`not` needs a Bool, not {}", v.type_name()),
                                at,
                            );
                        }
                    };
                    put!(dst, v);
                }
                Op::Neg { dst, src, at } => {
                    let v = match &reg!(src) {
                        Value::Int(n) => match n.checked_neg() {
                            Some(r) => Value::Int(r),
                            None => return fail("R003", "integer overflow in negation", at),
                        },
                        Value::Float(x) => Value::Float(-x),
                        Value::Big(n) => Value::Big(Arc::new(n.neg())),
                        v => {
                            return fail("R006", format!("cannot negate {}", v.type_name()), at);
                        }
                    };
                    put!(dst, v);
                }
                Op::Call {
                    f,
                    args,
                    n,
                    dst,
                    at,
                } => {
                    let a = args as usize;
                    let v = self.call_in(codes, f as usize, &mut regs[a..a + n as usize], at)?;
                    put!(dst, v);
                }
                Op::CallBuiltin {
                    name,
                    args,
                    n,
                    dst,
                    at,
                } => {
                    let vals = take_args(regs, args, n);
                    let v = self.call_builtin(&c.names[name as usize], vals, at)?;
                    put!(dst, v);
                }
                Op::CallVariant {
                    v,
                    args,
                    n,
                    dst,
                    at,
                } => {
                    let var = &c.variants[v as usize];
                    // Built in place: one allocation, not a vector and then a copy of it.
                    let vals: Arc<[Value]> = regs[args as usize..(args + n) as usize]
                        .iter_mut()
                        .map(std::mem::take)
                        .collect();
                    for (t, val) in var.fields.iter().zip(vals.iter()) {
                        if !self.matches_type(val, t) {
                            return fail(
                                "R006",
                                format!(
                                    "`{}` holds {t}, but got {} ({})",
                                    var.name,
                                    val.type_name(),
                                    val.repr()
                                ),
                                at,
                            );
                        }
                    }
                    put!(dst, Value::Variant(var.tag.clone(), vals));
                }
                Op::CallLocal {
                    name,
                    callee,
                    args,
                    n,
                    dst,
                    at,
                } => {
                    if !matches!(&reg!(callee), Value::Func(_)) {
                        return fail(
                            "R006",
                            format!(
                                "`{}` is {}, not a function",
                                c.names[name as usize],
                                reg!(callee).type_name()
                            ),
                            at,
                        );
                    }
                    let vals = take_args(regs, args, n);
                    let Value::Func(f) = &reg!(callee) else {
                        unreachable!("checked above")
                    };
                    let mut vals = vals;
                    let v = self.call_func(codes, f, &mut vals, at)?;
                    put!(dst, v);
                }
                Op::Apply {
                    callee,
                    args,
                    n,
                    dst,
                    at,
                } => {
                    let fv = std::mem::take(&mut reg!(callee));
                    let f = match &fv {
                        Value::Func(f) => f,
                        other => {
                            return fail(
                                "R006",
                                format!("{} is not a function", other.type_name()),
                                at,
                            );
                        }
                    };
                    let mut vals = take_args(regs, args, n);
                    let v = self.call_func(codes, f, &mut vals, at)?;
                    put!(dst, v);
                }
                Op::Wrap { kind, dst, src } => {
                    let v = Box::new(std::mem::take(&mut reg!(src)));
                    put!(
                        dst,
                        match kind {
                            0 => Value::Ok(v),
                            1 => Value::Err(v),
                            _ => Value::Some(v),
                        }
                    );
                }
                Op::Method {
                    name,
                    fast,
                    recv,
                    args,
                    n,
                    dst,
                    at,
                } => {
                    let mut take_arg = false;
                    let quick = match (fast, &reg!(recv)) {
                        (Fast::Len, Value::List(l)) => Some(Value::Int(l.len() as i64)),
                        (Fast::Len, Value::Str(s)) => Some(Value::Int(s.char_len() as i64)),
                        (Fast::Len, Value::Map(m)) => Some(Value::Int(m.len() as i64)),
                        (Fast::Len, Value::HMap(m)) => Some(Value::Int(m.len() as i64)),
                        (Fast::ToStr, v) => Some(Value::Str(crate::interp::Text::from(v.show()))),
                        (Fast::UnwrapOr, Value::Ok(v) | Value::Some(v)) => Some((**v).clone()),
                        (Fast::UnwrapOr, Value::Err(_) | Value::None) => {
                            take_arg = true;
                            None
                        }
                        (Fast::Code, Value::Str(s)) => {
                            let mut cs = s.chars();
                            match (cs.next(), cs.next()) {
                                (Some(ch), None) => Some(Value::Int(ch as i64)),
                                _ => None,
                            }
                        }
                        (Fast::Contains, Value::Map(m)) => {
                            map_key_check(m, &reg!(args), at)?;
                            Some(Value::Bool(m.get(&reg!(args)).is_some()))
                        }
                        (Fast::Contains, Value::HMap(m)) => {
                            key_check(m.first_key(), &reg!(args), at)?;
                            Some(Value::Bool(m.get(&reg!(args)).is_some()))
                        }
                        (Fast::Contains, Value::List(l)) => {
                            Some(Value::Bool(l.contains(&reg!(args))))
                        }
                        _ => None,
                    };
                    let v = match quick {
                        Some(v) => v,
                        None if take_arg => std::mem::take(&mut reg!(args)),
                        None if matches!(fast, Fast::Each(_)) => {
                            let Fast::Each(each) = fast else {
                                unreachable!()
                            };
                            let fi = args + u32::from(each == Each::Fold);
                            match (&reg!(recv), &reg!(fi)) {
                                (Value::List(items), Value::Func(f)) => {
                                    let (items, f) = (items.clone(), f.clone());
                                    let init = std::mem::take(&mut reg!(args));
                                    self.each(codes, each, &items, &f, init, at)?
                                }
                                _ => {
                                    let vals = take_args(regs, args, n);
                                    self.method(&reg!(recv), &c.names[name as usize], vals, at)?
                                }
                            }
                        }
                        None if fast == Fast::FloatSum => {
                            let vals = take_args(regs, args, n);
                            super::float_sum(self.method(
                                &reg!(recv),
                                &c.names[name as usize],
                                vals,
                                at,
                            )?)
                        }
                        None => {
                            let vals = take_args(regs, args, n);
                            self.method(&reg!(recv), &c.names[name as usize], vals, at)?
                        }
                    };
                    put!(dst, v);
                }
                Op::MethodMut {
                    name,
                    fast,
                    path,
                    args,
                    n,
                    dst,
                    at,
                } => {
                    let p = &c.paths[path as usize];
                    if p.segs.is_empty() {
                        match fast {
                            Fast::Push => {
                                if let Value::List(_) = &reg!(p.root) {
                                    let v = std::mem::take(&mut reg!(args));
                                    if let Value::List(items) = &mut reg!(p.root) {
                                        super::rcstats::make_mut(items, super::rcstats::K_LIST)
                                            .push(v);
                                    }
                                    put!(dst, Value::Unit);
                                    continue;
                                }
                            }
                            Fast::Pop => {
                                if let Value::List(items) = &mut reg!(p.root) {
                                    let v = match super::rcstats::make_mut(
                                        items,
                                        super::rcstats::K_LIST,
                                    )
                                    .pop()
                                    {
                                        Some(v) => Value::Some(Box::new(v)),
                                        None => Value::None,
                                    };
                                    put!(dst, v);
                                    continue;
                                }
                            }
                            _ => {}
                        }
                    }
                    let vals = take_args(regs, args, n);
                    let segs = path_segs(&p.segs, regs);
                    let v = {
                        let (slot, _) = navigate(&mut reg!(p.root), segs, at, false)?;
                        mutate(slot, &c.names[name as usize], vals, at)?
                    };
                    put!(dst, v);
                }
                Op::Field { dst, src, name, at } => {
                    let v = match &reg!(src) {
                        Value::Struct(shape, vals) => {
                            let name = &c.names[name as usize];
                            match shape.fields.iter().position(|f| f == name) {
                                Some(i) => vals[i].clone(),
                                None => field_of(&reg!(src), name, at)?,
                            }
                        }
                        other => field_of(other, &c.names[name as usize], at)?,
                    };
                    put!(dst, v);
                }
                Op::Index {
                    dst,
                    recv,
                    idx,
                    idx_at,
                    at,
                } => {
                    let v = match (&reg!(recv), &reg!(idx)) {
                        (Value::List(items), Value::Int(i))
                            if *i >= 0 && (*i as usize) < items.len() =>
                        {
                            items[*i as usize].clone()
                        }
                        (r, i) => index_of(r, i.clone(), idx_at, at)?,
                    };
                    put!(dst, v);
                }
                Op::Tuple { dst, args, n } => {
                    let vals = take_args(regs, args, n);
                    put!(dst, Value::Tuple(vals));
                }
                Op::List { dst, args, n } => {
                    let vals = take_args(regs, args, n);
                    put!(dst, Value::List(Arc::new(vals)));
                }
                Op::Record { dst, rec, args } => {
                    let r = &c.records[rec as usize];
                    let mut out = Vec::with_capacity(r.fields.len());
                    for (fname, given) in &r.fields {
                        let Some((i, fty, kind, fat)) = given else {
                            return fail(
                                "R011",
                                format!("missing field `{fname}` in `{}`", r.name),
                                r.at,
                            );
                        };
                        let v = std::mem::take(&mut reg!(args + i));
                        if !quick_match(&v, *kind) && !self.matches_type(&v, fty) {
                            return fail(
                                "R006",
                                format!(
                                    "field `{}.{fname}` is {fty}, but got {} ({})",
                                    r.name,
                                    v.type_name(),
                                    v.repr()
                                ),
                                *fat,
                            );
                        }
                        out.push(v);
                    }
                    put!(dst, Value::Struct(r.shape.clone(), out.into()));
                }
                Op::Str { dst, s } => {
                    let mut out = String::new();
                    for p in &c.strs[s as usize] {
                        match p {
                            Part::Lit(l) => out.push_str(l),
                            Part::Reg(r) => match &reg!(*r) {
                                Value::Str(x) => out.push_str(x),
                                Value::Int(n) => {
                                    use std::fmt::Write;
                                    let _ = write!(out, "{n}");
                                }
                                v => out.push_str(&v.show()),
                            },
                        }
                    }
                    put!(dst, Value::Str(crate::interp::Text::from(out)));
                }
                Op::NamedFn { dst, name } => {
                    let n = c.names[name as usize].clone();
                    put!(dst, Value::Func(Func(Arc::new(FuncKind::Named(n)))));
                }
                Op::Closure { dst, l } => {
                    let li = &c.lambdas[l as usize];
                    let captured = li
                        .names
                        .iter()
                        .zip(&li.regs)
                        .map(|(n, r)| (n.clone(), reg!(*r).clone()))
                        .collect();
                    let effects = self.closure_effects(&li.lambda);
                    put!(
                        dst,
                        Value::Func(Func(Arc::new(FuncKind::Closure {
                            lambda: li.lambda.clone(),
                            captured,
                            effects,
                            code: li.code.clone(),
                        })))
                    );
                }
                Op::Try { dst, src, at } => {
                    let v = match &reg!(src) {
                        Value::Ok(v) | Value::Some(v) => (**v).clone(),
                        Value::Err(e) => return Ok(Value::Err(e.clone())),
                        Value::None => return Ok(Value::None),
                        other => {
                            return fail(
                                "R006",
                                format!("`?` works on Result or Option, not {}", other.type_name()),
                                at,
                            );
                        }
                    };
                    put!(dst, v);
                }
                Op::Match {
                    src,
                    pat,
                    binds,
                    to,
                } => {
                    let p = &c.pats[pat as usize];
                    if pat_test(p, &reg!(src)) {
                        // Lent out while the bindings are copied (they are other registers).
                        let v = std::mem::take(&mut reg!(src));
                        pat_bind(p, &v, regs, binds as usize);
                        reg!(src) = v;
                    } else {
                        pc = to as usize;
                    }
                }
                Op::LetMatch {
                    src,
                    pat,
                    binds,
                    at,
                } => {
                    let p = &c.pats[pat as usize];
                    if !pat_test(p, &reg!(src)) {
                        return fail(
                            "R007",
                            format!("the pattern does not match {}", reg!(src).repr()),
                            at,
                        );
                    }
                    let v = std::mem::take(&mut reg!(src));
                    pat_bind(p, &v, regs, binds as usize);
                    reg!(src) = v;
                }
                Op::NoMatch { src, at } => {
                    return fail(
                        "R007",
                        format!("no `match` arm matched {}", reg!(src).repr()),
                        at,
                    );
                }
                Op::TypeCheck { src, ty, name, at } => {
                    let t = &c.types[ty as usize];
                    let v = &reg!(src);
                    if !self.matches_type(v, t) {
                        return fail(
                            "R006",
                            format!(
                                "`{}` is declared as {t}, but its value is {} ({})",
                                c.names[name as usize],
                                v.type_name(),
                                v.repr()
                            ),
                            at,
                        );
                    }
                }
                Op::AssignVar {
                    dst,
                    src,
                    ty,
                    name,
                    at,
                } => {
                    let v = std::mem::take(&mut reg!(src));
                    if ty != NO_TYPE {
                        let t = &c.types[ty as usize];
                        if !self.matches_type(&v, t) {
                            return fail(
                                "R006",
                                format!(
                                    "`{}` is declared as {t}, so it cannot hold {} ({})",
                                    c.names[name as usize],
                                    v.type_name(),
                                    v.repr()
                                ),
                                at,
                            );
                        }
                    }
                    let slot = &mut reg!(dst);
                    if !same_kind(slot, &v) {
                        return Err(cannot_assign(slot, &v, at));
                    }
                    *slot = v;
                }
                Op::AssignPath { path, src, at } => {
                    let v = std::mem::take(&mut reg!(src));
                    let p = &c.paths[path as usize];
                    let segs = path_segs(&p.segs, regs);
                    let (slot, fresh) = navigate(&mut reg!(p.root), segs, at, true)?;
                    if !fresh && !same_kind(slot, &v) {
                        return Err(cannot_assign(slot, &v, at));
                    }
                    *slot = v;
                }
                Op::Ret { src } => return Ok(std::mem::take(&mut reg!(src))),
                Op::ExpectEq { a, b, text, at } => {
                    let (l, r) = (&reg!(a), &reg!(b));
                    if has_func(l) || has_func(r) {
                        return fail("R006", "functions cannot be compared", at);
                    }
                    if l != r {
                        return Err(Flow::Fail(Box::new(
                            Diag::error(
                                "R008",
                                format!("expect failed: {}", c.names[text as usize]),
                                at,
                            )
                            .with_note(format!("left:  {}", l.repr()))
                            .with_note(format!("right: {}", r.repr())),
                        )));
                    }
                }
                Op::ExpectBool { src, text, at } => match &reg!(src) {
                    Value::Bool(true) => {}
                    Value::Bool(false) => {
                        return fail(
                            "R008",
                            format!("expect failed: {}", c.names[text as usize]),
                            at,
                        );
                    }
                    other => {
                        return fail(
                            "R006",
                            format!("`expect` needs a Bool, not {}", other.type_name()),
                            at,
                        );
                    }
                },
                Op::Fail { d } => return Err(Flow::Fail(Box::new(c.fails[d as usize].clone()))),
                Op::Spend => self.spend()?,
                Op::ForPrep { src, state, at } => {
                    let items = match &reg!(src) {
                        // The list is not copied: each item is, as it is reached. (A copy
                        // of the value, not of its `Arc`, so `--profile` counts the retain.)
                        Value::List(_) => reg!(src).clone(),
                        Value::Str(s) => Value::List(Arc::new(
                            s.chars()
                                .map(|c| Value::Str(crate::interp::Text::from(c.to_string())))
                                .collect(),
                        )),
                        Value::Map(m) => {
                            Value::List(Arc::new(m.iter().map(|(k, _)| k.clone()).collect()))
                        }
                        Value::HMap(m) => {
                            Value::List(Arc::new(m.iter().map(|(k, _)| k.clone()).collect()))
                        }
                        Value::Set(items) => Value::List(Arc::new(items.to_vec())),
                        other => {
                            return fail(
                                "R006",
                                format!(
                                    "`for` can loop over a List, a Str, a Map or a Set, not {}",
                                    other.type_name()
                                ),
                                at,
                            );
                        }
                    };
                    put!(state, items);
                    reg!(state + 1) = Value::Int(0);
                }
                Op::ForNext { state, var, to } => {
                    let Value::Int(i) = reg!(state + 1) else {
                        unreachable!("a loop counter")
                    };
                    let item = match &reg!(state) {
                        Value::List(items) => items.get(i as usize).cloned(),
                        _ => None,
                    };
                    match item {
                        Some(v) => {
                            reg!(state + 1) = Value::Int(i + 1);
                            put!(var, v);
                            self.spend()?;
                        }
                        None => pc = to as usize,
                    }
                }
                Op::RangePrep { a, b, state, at } => {
                    let (start, end) = match (&reg!(a), &reg!(b)) {
                        (Value::Int(s), Value::Int(e)) => (*s, *e),
                        _ => return fail("R006", "`range` needs two Ints", at),
                    };
                    if end.saturating_sub(start) > MAX_RANGE {
                        return fail(
                            "R010",
                            format!(
                                "range({start}, {end}) is larger than the limit of {MAX_RANGE} items"
                            ),
                            at,
                        );
                    }
                    put!(state, Value::Int(start));
                    reg!(state + 1) = Value::Int(end);
                }
                Op::RangeNext { state, var, to } => {
                    let (Value::Int(cur), Value::Int(end)) = (&reg!(state), &reg!(state + 1))
                    else {
                        unreachable!("a range's bounds")
                    };
                    let (cur, end) = (*cur, *end);
                    if cur < end {
                        put!(state, Value::Int(cur + 1));
                        put!(var, Value::Int(cur));
                        self.spend()?;
                    } else {
                        pc = to as usize;
                    }
                }
            }
        }
    }
}

/// The steps of a path, with the index values copied out of the registers.
fn path_segs<'c>(segs: &'c [PathSeg], regs: &[Value]) -> Vec<Seg<'c>> {
    segs.iter()
        .map(|s| match s {
            PathSeg::Field(n) => Seg::Field(n),
            PathSeg::Index(r, at) => Seg::Index(regs[*r as usize].clone(), *at),
        })
        .collect()
}

fn cannot_assign(slot: &Value, v: &Value, at: Span) -> Flow {
    Flow::Fail(Box::new(Diag::error(
        "R006",
        format!(
            "cannot assign {} to a place that holds {}",
            v.type_name(),
            slot.type_name()
        ),
        at,
    )))
}

/// Whether `v` matches `p`: `match_pat` of the tree-walker without the bindings, so a `match`
/// arm that fails copies nothing and allocates nothing (0.9.26; binary_trees spent most of its
/// time there). A `|` pattern binds no names (E029), so its alternatives only test.
fn pat_test(p: &Pat, v: &Value) -> bool {
    match (p, v) {
        (Pat::Wild, _) | (Pat::Bind(_), _) => true,
        (Pat::Tuple(subs, _), Value::Tuple(vals)) => {
            subs.len() == vals.len() && subs.iter().zip(vals).all(|(p, v)| pat_test(p, v))
        }
        (Pat::Int(a), Value::Int(b)) => a == b,
        (Pat::Str(a), Value::Str(b)) => a.as_str() == b.as_str(),
        (Pat::Bool(a), Value::Bool(b)) => a == b,
        (Pat::Ok(i), Value::Ok(x))
        | (Pat::Err(i), Value::Err(x))
        | (Pat::Some(i), Value::Some(x)) => pat_test(i, x),
        (Pat::None, Value::None) => true,
        (Pat::Or(alts, _), v) => alts.iter().any(|a| pat_test(a, v)),
        (Pat::Variant(n, subs, _), Value::Variant(tag, vals)) => {
            *n == tag.name
                && subs.len() == vals.len()
                && subs.iter().zip(vals.iter()).all(|(p, v)| pat_test(p, v))
        }
        _ => false,
    }
}

/// The bindings of `p`, which `v` matches (`pat_test`), into the registers from `at` on, in the
/// order `match_pat` lists them. Returns the next free register.
fn pat_bind(p: &Pat, v: &Value, regs: &mut [Value], at: usize) -> usize {
    match (p, v) {
        (Pat::Bind(_), v) => {
            regs[at] = v.clone();
            at + 1
        }
        (Pat::Tuple(subs, _), Value::Tuple(vals)) => subs
            .iter()
            .zip(vals)
            .fold(at, |at, (p, v)| pat_bind(p, v, regs, at)),
        (Pat::Ok(i), Value::Ok(x))
        | (Pat::Err(i), Value::Err(x))
        | (Pat::Some(i), Value::Some(x)) => pat_bind(i, x, regs, at),
        (Pat::Variant(_, subs, _), Value::Variant(_, vals)) => subs
            .iter()
            .zip(vals.iter())
            .fold(at, |at, (p, v)| pat_bind(p, v, regs, at)),
        _ => at,
    }
}

/// `pat_bind` of a value that is not read again: the parts of a variant, tuple, option or
/// result that nothing else shares are moved into the bindings rather than counted once more
/// and then released with the whole (0.9.26). What is left of `v` is dropped by the caller.
fn pat_bind_owned(p: &Pat, v: &mut Value, regs: &mut [Value], at: usize) -> usize {
    match (p, v) {
        (Pat::Bind(_), v) => {
            regs[at] = std::mem::take(v);
            at + 1
        }
        (Pat::Variant(_, subs, _), Value::Variant(_, vals)) => match Arc::get_mut(vals) {
            Some(own) => subs
                .iter()
                .zip(own.iter_mut())
                .fold(at, |at, (p, v)| pat_bind_owned(p, v, regs, at)),
            None => subs
                .iter()
                .zip(vals.iter())
                .fold(at, |at, (p, v)| pat_bind(p, v, regs, at)),
        },
        (Pat::Tuple(subs, _), Value::Tuple(vals)) => subs
            .iter()
            .zip(vals.iter_mut())
            .fold(at, |at, (p, v)| pat_bind_owned(p, v, regs, at)),
        (Pat::Ok(i), Value::Ok(x))
        | (Pat::Err(i), Value::Err(x))
        | (Pat::Some(i), Value::Some(x)) => pat_bind_owned(i, x, regs, at),
        _ => at,
    }
}
