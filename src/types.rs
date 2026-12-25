//! Static types (RFC 0001): every expression gets a type before the program runs.
//!
//! Signatures, record fields and enum payloads are written out; the types inside a
//! function body are inferred. Inference is bidirectional and local to one function:
//! the expected type flows down from signatures, annotations and parameters, and the
//! actual type flows up from expressions. Unification (with an occurs check) is used
//! only for the type variables of one generic call, unannotated locals, function
//! literal parameters and the elements of `[]` and `Map()`. There is no
//! let-generalization: a local function literal has one type.
//!
//! Function types carry their effects. Effects are sets, so the effect part of a
//! function type is a node in a union-find of effect sets: unifying two function
//! types joins their sets (a sound "may use" approximation). A set fixed by a written
//! type in argument position, or in the type of a parameter a value is given to, is
//! pinned: it may never grow (E033, CORE_CALCULUS 3A, proofs/FINDINGS.md F-07), and a
//! parameter's own sets take only smaller ones (covariance, Amendment B, B6). The resolved effects
//! of every function-typed expression are handed to `checker.rs` as [`Facts`], so the
//! effect checker knows every function value's effects (RFC 0001: W003 is retired).
//!
//! Where the prototype cannot know a type, it falls back to `Unknown`, which fits
//! everywhere: a missed error is better than a false one.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::ast::*;
use crate::builtins;
use crate::diag::{Diag, Edit, closest, closest_unique, json_str};

/// The name of `hashmap.HashMap` in the merged program (RFC 0013 stage 2).
pub const HASHMAP: &str = "std.hashmap.HashMap";

/// A static type.
#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Int,
    Float,
    Bool,
    Str,
    Unit,
    /// An arbitrary-precision integer.
    BigInt,
    List(Box<Type>),
    /// A min-heap of `Ord` items.
    Heap(Box<Type>),
    /// A set of `Key` items, ordered like the keys of a Map (RFC 0011, 9.3).
    Set(Box<Type>),
    /// An immutable byte string (RFC 0011, 9.3).
    Bytes,
    /// A map: `Map<K, V>` (sorted, a B-tree) when the flag is false, `hashmap.HashMap<K, V>`
    /// (RFC 0013 stage 2: a hash table in insertion order, from `std.hashmap`) when it is true.
    /// Both have the same methods and indexing; they are different types.
    Map(Box<Type>, Box<Type>, bool),
    Option(Box<Type>),
    Result(Box<Type>, Box<Type>),
    Tuple(Vec<Type>),
    /// Parameter types, return type and effects.
    Fn(Vec<Type>, Box<Type>, Fx),
    /// A record, with its type arguments.
    Record(String, Vec<Type>),
    /// An enum, with its type arguments.
    Enum(String, Vec<Type>),
    /// A type parameter of the function being checked, such as `T`: it stands for
    /// any type that has its bounds, so it only equals itself.
    Param(String),
    /// An inference variable.
    Var(usize),
    /// The prototype could not tell: fits everywhere, reports nothing.
    Unknown,
    /// An expression that never produces a value: `return`, `break`, `continue`.
    Never,
}

/// The effects of a function type: a node in the union-find of effect sets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fx(usize);

/// The built-in bounds of a type parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bound {
    Eq,
    Ord,
    Key,
    /// Values with a JSON form, for `json.decode` and the rest (RFC 0011, 4.1).
    Data,
}

impl Bound {
    pub fn parse(name: &str) -> Option<Bound> {
        match name {
            "Eq" => Some(Bound::Eq),
            "Ord" => Some(Bound::Ord),
            "Key" => Some(Bound::Key),
            "Data" => Some(Bound::Data),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Bound::Eq => "Eq",
            Bound::Ord => "Ord",
            Bound::Key => "Key",
            Bound::Data => "Data",
        }
    }

    /// `Key` types are `Ord` and `Data`, `Ord` types are `Eq`, and `Data` types are `Eq`.
    fn implies(self, other: Bound) -> bool {
        matches!(
            (self, other),
            (Bound::Key, _)
                | (Bound::Ord, Bound::Ord | Bound::Eq)
                | (Bound::Eq, Bound::Eq)
                | (Bound::Data, Bound::Data | Bound::Eq)
        )
    }
}

/// What the type checker learned that the effect checker needs: the effects of
/// function values, keyed by the address of the expression in the syntax tree.
#[derive(Debug, Default)]
pub struct Facts {
    /// For an expression whose value is a function: the effects calling it may have.
    /// An expression whose value is known not to be a function maps to no effects.
    pub fx: HashMap<usize, Vec<String>>,
    /// For a call `f(x)` of a local variable `f`: the effects of `f`.
    pub callee: HashMap<usize, Vec<String>>,
    /// The `.sum()` calls on a `List<Float>`, by the span of the call (`Program::float_sums`).
    pub float_sums: HashSet<(Span, Span)>,
    /// The type of each function literal, by where it starts: `drics build` compiles each
    /// literal to a C function of these parameter and result types (RFC 0010, 0.9.7).
    pub lambdas: HashMap<Span, Type>,
    /// The type arguments of every use of a function with a `Data` type parameter, by the
    /// span of the call (or `(at, 0)` for the function used as a value), in the order of
    /// its type parameters. They may name the type parameters of the function the call is
    /// in. `derive.rs` writes one copy of the function for each (RFC 0011, 4.1).
    pub data: HashMap<(Span, Span), Vec<Type>>,
    /// For `x.f(...)` where `f` is no method (E015): the standard modules with a public
    /// function `f` whose first parameter has `x`'s type, by the span of the call, as
    /// (module, whether the program imports it). The checker's E015 says "call `M.f(x, ...)`"
    /// (bench/cost/ANALYSIS.md, L5; 0.9.15).
    pub std_calls: HashMap<Span, Vec<(String, bool)>>,
}

/// The public functions of each standard module, parsed once: (module, name, the type of the
/// first parameter as `Infer::show` writes it, with the module's own types qualified, as in
/// `std.regex.Regex`, and the number of parameters).
fn std_functions() -> &'static [(&'static str, String, String, usize)] {
    static FNS: std::sync::OnceLock<Vec<(&'static str, String, String, usize)>> =
        std::sync::OnceLock::new();
    FNS.get_or_init(|| {
        let mut out = vec![];
        for (m, src) in crate::modules::STD_MODULES {
            let Ok(p) = crate::parser::parse_std_at(src, 0, src.len()) else {
                continue;
            };
            let locals: Vec<&str> = p
                .types
                .iter()
                .map(|t| t.name.as_str())
                .chain(p.enums.iter().map(|e| e.name.as_str()))
                .collect();
            fn shown(t: &TypeRef, m: &str, locals: &[&str]) -> String {
                if t.is_fn() {
                    return t.to_string();
                }
                let name = if locals.contains(&t.name.as_str()) {
                    format!("std.{m}.{}", t.name)
                } else {
                    t.name.clone()
                };
                if t.args.is_empty() {
                    return name;
                }
                let args: Vec<String> = t.args.iter().map(|a| shown(a, m, locals)).collect();
                if name == "Tuple" {
                    return format!("({})", args.join(", "));
                }
                format!("{name}<{}>", args.join(", "))
            }
            for f in p
                .fns
                .iter()
                .filter(|f| f.is_pub && f.type_params.is_empty())
            {
                if let Some(first) = f.params.first() {
                    out.push((
                        *m,
                        f.name.clone(),
                        shown(&first.ty, m, &locals),
                        f.params.len(),
                    ));
                }
            }
        }
        out
    })
}

pub struct Typed {
    pub diags: Vec<Diag>,
    pub facts: Facts,
}

/// Whether `f` has a type parameter bounded by `Data`, so that it is written once for each
/// type it is used at (`derive.rs`, RFC 0011, 4.1).
pub fn is_data_generic(f: &FnDecl) -> bool {
    f.type_params
        .iter()
        .any(|p| p.bounds.iter().any(|(b, _)| b == "Data"))
}

/// The address of an expression, which identifies it across the passes.
pub fn key(e: &Expr) -> usize {
    e as *const Expr as usize
}

/// Type-checks the whole program.
pub fn check(prog: &Program) -> Typed {
    let mut t = Infer::new(prog);
    for d in &prog.types {
        t.type_decl(d);
    }
    for en in &prog.enums {
        t.enum_decl(en);
    }
    for f in &prog.fns {
        t.function(f);
    }
    for test in &prog.tests {
        t.test(test);
    }
    Typed {
        diags: t.diags,
        facts: t.facts,
    }
}

// ---------- the checker's state ----------

/// Where an inference variable came from, for E102 and W006.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Empty {
    No,
    /// The element type of `[]`.
    List,
    /// The key or value type of `Map()`.
    Map,
    /// The item type of `Heap()`.
    Heap,
    /// The item type of `Set()`.
    Set,
}

#[derive(Debug, Clone)]
struct VarSlot {
    val: Option<Type>,
    /// Bounds this variable must satisfy, from a generic call or `Map()`: the bound,
    /// where it came from, and what needs it, for the message.
    bounds: Vec<(Bound, Span, String)>,
    /// The element type of `[]` or a key or value type of `Map()`: E102 if never known.
    empty: Empty,
}

#[derive(Debug, Clone)]
enum FxNode {
    Link(usize),
    Root {
        labels: BTreeSet<String>,
        /// Effect sets this one contains, such as those of the function values a
        /// function literal calls.
        includes: Vec<usize>,
    },
}

/// A built-in method's parameter types, result type, and what it needs of types.
type MethodSig = (Vec<Type>, Type, Vec<(Type, Need)>);

/// What an operator or method needs of a type that may not be known yet.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Need {
    Bound(Bound),
    /// `sort` and `sort_by` keys: `Ord` types, and tuples of them.
    Sortable,
    /// `.sum()`: Int or Float.
    Num,
    /// `-`, `*`, `/`, `%` and unary `-`: Int, Float or BigInt.
    Arith,
    /// `+`: Int, Float, BigInt, Str or List.
    Add,
}

/// Where `return` and `?` send their value.
#[derive(Debug, Clone)]
enum Ret {
    /// A function, with its return type if it has one.
    Fn(Option<Type>),
    /// A function literal, with its return type (often still being inferred).
    Lambda(Type),
    /// A function literal whose value is thrown away (it is expected to return Unit).
    LooseLambda,
    Test,
    Contract,
}

#[derive(Clone)]
enum Want {
    /// The value is used, and nothing is known about its type.
    Infer,
    /// The value must have this type.
    Check(Type),
    /// The value is thrown away, as for a statement.
    Discard,
}

/// How the type parameters and effect variables of a signature are read: in the
/// function's own body (`T` is a `Param`, `e` is the effect label `e`) or at a
/// call (fresh inference variables for each).
#[derive(Default)]
struct Inst {
    types: HashMap<String, Type>,
    effects: HashMap<String, Fx>,
}

/// The scrutinee of a `match` whose arms mix up Option and Result patterns, with its
/// inner types (`option_result_mixup`).
enum Mixed {
    Result(Type, Type),
    Option(Type),
}

/// The context for an E101 message, to give the most specific fix.
#[derive(Clone, Copy, PartialEq)]
enum Ctx {
    Plain,
    Operand(BinOp),
}

/// A call of a `Data`-generic function: its key (span), its name, and its type arguments by
/// parameter name, resolved when the function is finished.
type DataUse = ((Span, Span), String, Vec<(String, Type)>);

struct Infer<'p> {
    fns: HashMap<&'p str, &'p FnDecl>,
    records: HashMap<&'p str, &'p TypeDecl>,
    enums: HashMap<&'p str, &'p EnumDecl>,
    variants: HashMap<&'p str, (&'p EnumDecl, &'p Variant)>,
    diags: Vec<Diag>,
    facts: Facts,

    // The state for the function being checked.
    vars: Vec<VarSlot>,
    fxs: Vec<FxNode>,
    scopes: Vec<HashMap<String, Type>>,
    /// The type parameters in scope and their bounds.
    tparams: HashMap<String, Vec<Bound>>,
    rets: Vec<Ret>,
    /// The effect sets being collected, one for each function literal being checked.
    acc: Vec<Fx>,
    needs: Vec<(Type, Need, Span, String)>,
    /// `let` bindings of `[]` and `Map()`, with their element type variables.
    lets: Vec<(String, Vec<usize>, Span)>,
    /// Function-typed expressions whose effects go into `facts.fx` (or `facts.callee`).
    pending: Vec<(usize, Type, bool)>,
    /// `result` in an `ensures` clause.
    result: Option<Type>,
    local_diags: Vec<Diag>,
    /// The spans of the expressions being checked, innermost last.
    within: Vec<(Span, Span)>,
    /// The typed holes of the declaration being checked (E031).
    holes: Vec<HoleSite>,
    /// The effects that code may use where it is being checked, innermost last: the
    /// declaration's `uses`, none in a contract, or a function literal's own `uses`.
    allowed: Vec<Vec<String>>,
    /// The function being checked, and its parameters' names.
    current: Option<&'p FnDecl>,
    /// The `.sum()` calls of the declaration, by span, with their lists' item types: those
    /// that are `Float` go to `facts.float_sums` when the declaration ends.
    sums: Vec<((Span, Span), Type)>,
    /// The function literals of the declaration, with their types (`facts.lambdas`).
    lambda_types: Vec<(Span, Type)>,
    /// Effect sets that must never grow (E033, decision 3A): the function types in
    /// argument position of a written type, and in the parameters a value is given to.
    pins: Vec<Pin>,
    /// The pinned sets in a parameter's own type, by their node, and the effect sets given
    /// to them: such a set takes only a set it contains (covariance, Amendment B, B6), so
    /// it is never merged with one, and each meeting is checked when the declaration ends.
    slots: HashMap<usize, usize>,
    flows: Vec<Flow>,
    /// The effect sets of function types written with labels and effect variables, as
    /// `Fn(..) uses Io, e` in a parameter: (the set, its labels, its variables). Whatever
    /// reaches the set beyond its labels is the variables' (F-19); `settle_rows` puts it
    /// there before the pinned sets are checked.
    rows: Vec<(Fx, Vec<String>, Vec<Fx>)>,
    /// The type variables of the last signature `fn_sig` instantiated.
    last_inst: HashMap<String, Type>,
    /// The uses of functions with a `Data` type parameter in the declaration being checked:
    /// where, the function's name, and its type arguments (`facts.data`).
    data_uses: Vec<DataUse>,
}

/// A function type whose effects are fixed by what is written: one in a parameter
/// type, at any depth (CORE_CALCULUS 2.2, 3A), or one inside the type of a
/// parameter, field or result a value is given to. Unification may join it with
/// another set only if that adds no effect.
#[derive(Debug, Clone)]
struct Pin {
    fx: Fx,
    /// The effects it allows.
    set: Vec<String>,
    /// What it is, for the message, as in "the type `Fn(Int) -> Int` of parameter `h`
    /// of `apply`".
    what: String,
    /// Where it was read, and where an effect first reached it, if that was seen.
    at: (Span, Span),
    grew: Option<(Span, Span)>,
    /// In argument position (must match exactly), not only in a value given to a
    /// parameter, field or result (may be more effectful than what it holds).
    exact: bool,
    /// Exact because it is inside a type argument of a record or enum (invariant, F-17):
    /// the record or enum type as written, for the note.
    targ: Option<String>,
}

/// An effect set given to a pinned set of a parameter's own type (`Infer::slots`): the set,
/// the pin, and the expression being checked when they met.
type Flow = (Fx, usize, Option<(Span, Span)>);

/// How `read_type` pins the effect sets of the function types it reads (E033).
#[derive(Clone)]
struct PinCtx {
    what: String,
    /// The top function type is left to the effect checker (E025), which reports a
    /// function value given where a written function type is expected.
    skip_top: bool,
    exact: bool,
    /// Inside a type argument of this record or enum type (`Pin::targ`).
    targ: Option<String>,
}

/// How many records and enums inside one another `Infer::satisfies` expands before it
/// answers no, and how many it expands in all: a bound of a recursive type whose type
/// arguments grow is never decided otherwise (the Lean checker's `bndFuel`).
const BOUND_DEPTH: usize = 64;
const BOUND_STEPS: usize = 20_000;
/// The largest type argument list (in type constructors) it expands: one whose arguments
/// double at each level, as `E<(A, A)>` inside `E<A>`, grows past it within a few levels.
const BOUND_SIZE: usize = 2_000;

/// The number of type constructors in `t`, counted up to a little past `limit`.
fn type_size(t: &Type, limit: usize) -> usize {
    fn go(t: &Type, n: &mut usize, limit: usize) {
        *n += 1;
        if *n > limit {
            return;
        }
        match t {
            Type::List(a) | Type::Option(a) | Type::Heap(a) | Type::Set(a) => go(a, n, limit),
            Type::Map(a, b, _) | Type::Result(a, b) => {
                go(a, n, limit);
                go(b, n, limit);
            }
            Type::Tuple(ts) | Type::Record(_, ts) | Type::Enum(_, ts) => {
                for t in ts {
                    go(t, n, limit);
                }
            }
            Type::Fn(ps, r, _) => {
                for t in ps {
                    go(t, n, limit);
                }
                go(r, n, limit);
            }
            _ => {}
        }
    }
    let mut n = 0;
    go(t, &mut n, limit);
    n
}

/// The state of one bound check (`Infer::satisfies`): the records and enums being decided,
/// innermost last (assumed to have the bound), those decided for good, the lowest assumption
/// used since `low` was last reset, how many expansions were made, and whether the depth or
/// the step limit was reached.
#[derive(Default)]
struct Search {
    assumed: Vec<(Type, Need)>,
    proved: Vec<(Type, Need)>,
    refuted: Vec<(Type, Need)>,
    low: usize,
    steps: usize,
    undecided: bool,
}

/// A typed hole, as seen where it was checked; reported when the declaration ends,
/// once inference knows as much as it will.
struct HoleSite {
    name: String,
    at: Span,
    end: Span,
    ty: Type,
    /// False where the value is thrown away, as for a statement.
    used: bool,
    /// The local names in scope, innermost first, each once.
    scope: Vec<(String, Type)>,
    effects: Vec<String>,
}

impl<'p> Infer<'p> {
    fn new(prog: &'p Program) -> Self {
        let mut variants = HashMap::new();
        for en in &prog.enums {
            for v in &en.variants {
                variants.entry(v.name.as_str()).or_insert((en, v));
            }
        }
        let mut records = HashMap::new();
        for t in &prog.types {
            records.entry(t.name.as_str()).or_insert(t);
        }
        let mut enums = HashMap::new();
        for en in &prog.enums {
            enums.entry(en.name.as_str()).or_insert(en);
        }
        let mut fns = HashMap::new();
        for f in &prog.fns {
            fns.entry(f.name.as_str()).or_insert(f);
        }
        Infer {
            fns,
            records,
            enums,
            variants,
            diags: vec![],
            facts: Facts::default(),
            vars: vec![],
            fxs: vec![],
            scopes: vec![],
            tparams: HashMap::new(),
            rets: vec![],
            acc: vec![],
            needs: vec![],
            lets: vec![],
            pending: vec![],
            result: None,
            local_diags: vec![],
            within: vec![],
            holes: vec![],
            allowed: vec![],
            current: None,
            sums: vec![],
            lambda_types: vec![],
            pins: vec![],
            slots: HashMap::new(),
            flows: vec![],
            rows: vec![],
            last_inst: HashMap::new(),
            data_uses: vec![],
        }
    }

    fn start(&mut self, tparams: &[TypeParam]) {
        self.vars.clear();
        self.fxs.clear();
        self.scopes = vec![HashMap::new()];
        self.rets.clear();
        self.acc.clear();
        self.needs.clear();
        self.lets.clear();
        self.pending.clear();
        self.result = None;
        self.local_diags.clear();
        self.holes.clear();
        self.allowed.clear();
        self.current = None;
        self.sums.clear();
        self.lambda_types.clear();
        self.pins.clear();
        self.slots.clear();
        self.flows.clear();
        self.data_uses.clear();
        self.tparams = tparams
            .iter()
            .map(|p| {
                let bounds = p
                    .bounds
                    .iter()
                    .filter_map(|(b, _)| Bound::parse(b))
                    .collect();
                (p.name.clone(), bounds)
            })
            .collect();
    }

    /// The `Inst` for reading types in the declaration that has these type parameters.
    fn own(&self) -> Inst {
        Inst {
            types: self
                .tparams
                .keys()
                .map(|n| (n.clone(), Type::Param(n.clone())))
                .collect(),
            effects: HashMap::new(),
        }
    }

    /// Records a type error. Its span is the innermost expression being checked that
    /// contains the place the error points to, so `lib::check` can tell whether it is about the
    /// same code as an error the checker already reported.
    fn error(&mut self, mut d: Diag) {
        if d.span().is_none()
            && let Some(span) = self
                .within
                .iter()
                .rev()
                .find(|(at, end)| *at <= d.at && d.at < *end)
        {
            d.set_span(span.0, span.1);
        }
        self.local_diags.push(d);
    }

    // ---------- inference variables and effect sets ----------

    fn fresh(&mut self) -> Type {
        self.vars.push(VarSlot {
            val: None,
            bounds: vec![],
            empty: Empty::No,
        });
        Type::Var(self.vars.len() - 1)
    }

    fn fresh_empty(&mut self, origin: Empty) -> Type {
        let t = self.fresh();
        if let Type::Var(v) = t {
            self.vars[v].empty = origin;
        }
        t
    }

    fn fresh_bounded(&mut self, bounds: &[Bound], at: Span, what: &str) -> Type {
        let t = self.fresh();
        if let Type::Var(v) = t {
            self.vars[v].bounds = bounds.iter().map(|b| (*b, at, what.to_string())).collect();
        }
        t
    }

    fn new_fx(&mut self, labels: impl IntoIterator<Item = String>) -> Fx {
        self.fxs.push(FxNode::Root {
            labels: labels.into_iter().collect(),
            includes: vec![],
        });
        Fx(self.fxs.len() - 1)
    }

    fn find(&self, mut i: usize) -> usize {
        while let FxNode::Link(j) = self.fxs[i] {
            i = j;
        }
        i
    }

    fn merge_fx(&mut self, a: Fx, b: Fx) {
        let (ra, rb) = (self.find(a.0), self.find(b.0));
        if ra == rb {
            return;
        }
        let here = self.within.last().copied();
        match (self.slots.get(&ra).copied(), self.slots.get(&rb).copied()) {
            (Some(p), None) => return self.flows.push((Fx(rb), p, here)),
            (None, Some(p)) => return self.flows.push((Fx(ra), p, here)),
            _ => {}
        }
        let FxNode::Root { labels, includes } =
            std::mem::replace(&mut self.fxs[rb], FxNode::Link(ra))
        else {
            unreachable!()
        };
        if let FxNode::Root {
            labels: la,
            includes: ia,
        } = &mut self.fxs[ra]
        {
            la.extend(labels);
            ia.extend(includes);
        }
        self.note_growth(ra);
    }

    /// Records where an effect first reached a pinned set (E033) merged into `root`.
    fn note_growth(&mut self, root: usize) {
        let Some(&here) = self.within.last() else {
            return;
        };
        let mut now: Option<Vec<String>> = None;
        for i in 0..self.pins.len() {
            if self.pins[i].grew.is_some() || self.find(self.pins[i].fx.0) != root {
                continue;
            }
            let fx = now.get_or_insert_with(|| self.effects(Fx(root))).clone();
            if fx.iter().any(|e| !self.pins[i].set.contains(e)) {
                self.pins[i].grew = Some(here);
            }
        }
    }

    /// Gives each effect that reached a set written `uses L, e` beyond its labels `L` to
    /// its variables, until nothing changes (F-19): `Io, e` that meets `Random` means
    /// `e` has `Random`, so a pinned set joined with `e` sees it grow. With several
    /// variables each gets it, which can only reject more.
    fn settle_rows(&mut self) {
        let rows = std::mem::take(&mut self.rows);
        loop {
            let mut changed = false;
            for (fx, labels, vars) in &rows {
                let mut known: BTreeSet<String> = labels.iter().cloned().collect();
                for v in vars {
                    known.extend(self.effects(*v));
                }
                let extra: Vec<String> = self
                    .effects(*fx)
                    .into_iter()
                    .filter(|e| !known.contains(e))
                    .collect();
                if extra.is_empty() {
                    continue;
                }
                for v in vars {
                    let r = self.find(v.0);
                    if let FxNode::Root { labels, .. } = &mut self.fxs[r] {
                        for e in &extra {
                            changed |= labels.insert(e.clone());
                        }
                    }
                    self.note_growth(r);
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Reports every pinned effect set that grew (E033, decision 3A, F-07).
    fn report_pins(&mut self) {
        self.settle_rows();
        let pins = std::mem::take(&mut self.pins);
        let flows = std::mem::take(&mut self.flows);
        self.slots.clear();
        let mut seen = HashSet::new();
        let mut found = vec![];
        for p in &pins {
            found.push((p.fx, p, p.grew.unwrap_or(p.at)));
        }
        for (v, i, at) in flows {
            found.push((v, &pins[i], at.unwrap_or(pins[i].at)));
        }
        for (fx, p, at) in found {
            let extra: Vec<String> = self
                .effects(fx)
                .into_iter()
                .filter(|e| !p.set.contains(e))
                .collect();
            if extra.is_empty() {
                continue;
            }
            if !seen.insert((at, p.what.clone())) {
                continue;
            }
            let quoted: Vec<String> = extra.iter().map(|e| format!("`{e}`")).collect();
            let (effs, it) = if extra.len() == 1 {
                (format!("effect {}", quoted[0]), "it")
            } else {
                (format!("effects {}", quoted.join(", ")), "them")
            };
            let d = Diag::error(
                "E033",
                format!(
                    "{} does not allow {effs}, but here it meets a function type that uses {it}",
                    p.what
                ),
                at.0,
            );
            let mut d = if let Some(rt) = &p.targ {
                d.with_note(format!(
                    "the type arguments of a record or enum must match exactly, effects included: a value of type `{rt}` cannot be used as one whose type argument has other effects, because the record or enum may hold a function that takes one of them as its argument"
                ))
                .with_fix(
                    "write the same `uses` in both type arguments, or build the value where it is used, so its type arguments are inferred there",
                )
            } else if p.exact {
                d.with_note(format!(
                    "a function type inside a parameter's type must match exactly, effects included: otherwise code checked without {effs} could be handed a function that uses {it}"
                ))
                .with_fix(
                    "write the same `uses` on both function types, or keep these functions apart: one list, map, branch, field or variable holds values of one type",
                )
            } else {
                d.with_note(
                    "a function held in a value given here may use only the effects this type allows: a pure function may go where effects are allowed, never the other way",
                )
                .with_fix(format!(
                    "add `uses {}` to the function type there, or give it only functions without {effs}",
                    extra.join(", ")
                ))
            };
            d.set_span(at.0, at.1);
            self.local_diags.push(d);
        }
    }

    fn add_label(&mut self, label: &str) {
        if let Some(&Fx(a)) = self.acc.last() {
            let r = self.find(a);
            if let FxNode::Root { labels, .. } = &mut self.fxs[r] {
                labels.insert(label.to_string());
            }
        }
    }

    fn include_fx(&mut self, fx: Fx) {
        if let Some(&Fx(a)) = self.acc.last() {
            let r = self.find(a);
            if let FxNode::Root { includes, .. } = &mut self.fxs[r] {
                includes.push(fx.0);
            }
        }
    }

    /// The effects in a set: its labels and those of every set it includes. A set
    /// that nothing ever reached is empty: no function value with effects flows there.
    fn effects(&self, fx: Fx) -> Vec<String> {
        let mut out = BTreeSet::new();
        let mut seen = HashSet::new();
        let mut todo = vec![fx.0];
        while let Some(i) = todo.pop() {
            if i >= self.fxs.len() {
                continue;
            }
            let r = self.find(i);
            if !seen.insert(r) {
                continue;
            }
            if let FxNode::Root { labels, includes } = &self.fxs[r] {
                out.extend(labels.iter().cloned());
                todo.extend(includes.iter().copied());
            }
        }
        out.into_iter().collect()
    }

    /// Follows bound variables at the top of a type.
    fn shallow(&self, t: &Type) -> Type {
        let mut t = t.clone();
        while let Type::Var(v) = t {
            match &self.vars[v].val {
                Some(x) => t = x.clone(),
                None => break,
            }
        }
        t
    }

    /// Follows bound variables everywhere in a type.
    fn resolve(&self, t: &Type) -> Type {
        match self.shallow(t) {
            Type::List(a) => Type::List(Box::new(self.resolve(&a))),
            Type::Option(a) => Type::Option(Box::new(self.resolve(&a))),
            Type::Heap(a) => Type::Heap(Box::new(self.resolve(&a))),
            Type::Set(a) => Type::Set(Box::new(self.resolve(&a))),
            Type::Map(a, b, h) => {
                Type::Map(Box::new(self.resolve(&a)), Box::new(self.resolve(&b)), h)
            }
            Type::Result(a, b) => {
                Type::Result(Box::new(self.resolve(&a)), Box::new(self.resolve(&b)))
            }
            Type::Tuple(ts) => Type::Tuple(ts.iter().map(|t| self.resolve(t)).collect()),
            Type::Fn(ps, r, fx) => Type::Fn(
                ps.iter().map(|t| self.resolve(t)).collect(),
                Box::new(self.resolve(&r)),
                fx,
            ),
            Type::Record(n, a) => Type::Record(n, a.iter().map(|t| self.resolve(t)).collect()),
            Type::Enum(n, a) => Type::Enum(n, a.iter().map(|t| self.resolve(t)).collect()),
            other => other,
        }
    }

    /// The effects of every function type in `t`, including those held in containers.
    fn effects_inside(&mut self, t: &Type, out: &mut Vec<String>) {
        match t {
            Type::Fn(_, _, fx) => out.extend(self.effects(*fx)),
            Type::List(a) | Type::Option(a) | Type::Heap(a) | Type::Set(a) => {
                self.effects_inside(a, out)
            }
            Type::Map(a, b, _) | Type::Result(a, b) => {
                self.effects_inside(a, out);
                self.effects_inside(b, out);
            }
            Type::Tuple(ts) | Type::Record(_, ts) | Type::Enum(_, ts) => {
                for t in ts {
                    self.effects_inside(t, out);
                }
            }
            _ => {}
        }
    }

    /// True if a value of type `t` may hold a function inside a container, or may
    /// once its inference variables are known.
    fn may_hold_fn(&self, t: &Type) -> bool {
        match self.shallow(t) {
            Type::Fn(..) | Type::Var(_) => true,
            Type::List(a) | Type::Option(a) | Type::Heap(a) | Type::Set(a) => self.may_hold_fn(&a),
            Type::Map(a, b, _) | Type::Result(a, b) => self.may_hold_fn(&a) || self.may_hold_fn(&b),
            Type::Tuple(ts) | Type::Record(_, ts) | Type::Enum(_, ts) => {
                ts.iter().any(|t| self.may_hold_fn(t))
            }
            _ => false,
        }
    }

    fn occurs(&self, v: usize, t: &Type) -> bool {
        match self.shallow(t) {
            Type::Var(w) => v == w,
            Type::List(a) | Type::Option(a) | Type::Heap(a) | Type::Set(a) => self.occurs(v, &a),
            Type::Map(a, b, _) | Type::Result(a, b) => self.occurs(v, &a) || self.occurs(v, &b),
            Type::Tuple(ts) | Type::Record(_, ts) | Type::Enum(_, ts) => {
                ts.iter().any(|t| self.occurs(v, t))
            }
            Type::Fn(ps, r, _) => ps.iter().any(|t| self.occurs(v, t)) || self.occurs(v, &r),
            _ => false,
        }
    }

    /// Makes two types equal, binding inference variables. False if they cannot be.
    fn unify(&mut self, a: &Type, b: &Type) -> bool {
        let (a, b) = (self.shallow(a), self.shallow(b));
        use Type::*;
        match (&a, &b) {
            (Unknown, Var(v)) | (Var(v), Unknown) => {
                self.vars[*v].val = Some(Unknown);
                true
            }
            (Unknown, _) | (_, Unknown) | (Never, _) | (_, Never) => true,
            (Var(x), Var(y)) if x == y => true,
            (Var(x), t) | (t, Var(x)) => {
                if self.occurs(*x, t) {
                    return false;
                }
                self.vars[*x].val = Some(t.clone());
                true
            }
            (Int, Int) | (Float, Float) | (Bool, Bool) | (Str, Str) | (Unit, Unit) => true,
            (BigInt, BigInt) | (Bytes, Bytes) => true,
            (List(x), List(y)) | (Option(x), Option(y)) | (Heap(x), Heap(y)) | (Set(x), Set(y)) => {
                self.unify(x, y)
            }
            (Map(k1, v1, h1), Map(k2, v2, h2)) if h1 == h2 => {
                let k = self.unify(k1, k2);
                self.unify(v1, v2) && k
            }
            (Result(k1, v1), Result(k2, v2)) => {
                let k = self.unify(k1, k2);
                self.unify(v1, v2) && k
            }
            (Tuple(xs), Tuple(ys)) => {
                xs.len() == ys.len() && {
                    let mut ok = true;
                    for (x, y) in xs.iter().zip(ys) {
                        ok &= self.unify(x, y);
                    }
                    ok
                }
            }
            (Fn(p1, r1, f1), Fn(p2, r2, f2)) => {
                if p1.len() != p2.len() {
                    return false;
                }
                let mut ok = true;
                for (x, y) in p1.iter().zip(p2) {
                    ok &= self.unify(x, y);
                }
                ok &= self.unify(r1, r2);
                self.merge_fx(*f1, *f2);
                ok
            }
            (Record(n1, a1), Record(n2, a2)) | (Enum(n1, a1), Enum(n2, a2)) => {
                n1 == n2 && a1.len() == a2.len() && {
                    let mut ok = true;
                    for (x, y) in a1.iter().zip(a2) {
                        ok &= self.unify(x, y);
                    }
                    ok
                }
            }
            (Param(x), Param(y)) => x == y,
            _ => false,
        }
    }

    /// Whether two types could be made equal, without binding anything.
    fn probe(&mut self, a: &Type, b: &Type) -> bool {
        let (vars, fxs, pins) = (self.vars.clone(), self.fxs.clone(), self.pins.len());
        let grew: Vec<_> = self.pins.iter().map(|p| p.grew).collect();
        let flows = self.flows.len();
        let ok = self.unify(a, b);
        self.vars = vars;
        self.fxs = fxs;
        self.pins.truncate(pins);
        self.flows.truncate(flows);
        self.slots.retain(|_, p| *p < pins);
        for (p, g) in self.pins.iter_mut().zip(grew) {
            p.grew = g;
        }
        ok
    }

    fn show(&self, t: &Type) -> String {
        match self.shallow(t) {
            Type::Int => "Int".into(),
            Type::Float => "Float".into(),
            Type::Bool => "Bool".into(),
            Type::Str => "Str".into(),
            Type::Unit => "Unit".into(),
            Type::BigInt => "BigInt".into(),
            Type::List(a) => format!("List<{}>", self.show(&a)),
            Type::Heap(a) => format!("Heap<{}>", self.show(&a)),
            Type::Set(a) => format!("Set<{}>", self.show(&a)),
            Type::Bytes => "Bytes".into(),
            Type::Option(a) => format!("Option<{}>", self.show(&a)),
            Type::Map(a, b, h) => format!(
                "{}<{}, {}>",
                if h { "hashmap.HashMap" } else { "Map" },
                self.show(&a),
                self.show(&b)
            ),
            Type::Result(a, b) => format!("Result<{}, {}>", self.show(&a), self.show(&b)),
            Type::Tuple(ts) => {
                let parts: Vec<String> = ts.iter().map(|t| self.show(t)).collect();
                format!("({})", parts.join(", "))
            }
            Type::Fn(ps, r, fx) => {
                let parts: Vec<String> = ps.iter().map(|t| self.show(t)).collect();
                let mut s = format!("Fn({}) -> {}", parts.join(", "), self.show(&r));
                let fx = self.effects(fx);
                if !fx.is_empty() {
                    s += &format!(" uses {}", fx.join(", "));
                }
                s
            }
            Type::Record(n, a) | Type::Enum(n, a) if a.is_empty() => n,
            Type::Record(n, a) | Type::Enum(n, a) => {
                let parts: Vec<String> = a.iter().map(|t| self.show(t)).collect();
                format!("{n}<{}>", parts.join(", "))
            }
            Type::Param(n) => n,
            Type::Var(_) | Type::Unknown => "_".into(),
            Type::Never => "Never".into(),
        }
    }

    // ---------- reading written types ----------

    /// Reads a type as written. `report` is set for a declaration being checked (not
    /// a signature read again at a call), so that its mistakes are reported once.
    fn read_type(&mut self, t: &TypeRef, inst: &Inst, report: bool) -> Type {
        self.read_type_pinned(t, inst, report, None)
    }

    /// Reads a type as written, pinning the effect sets of its function types that
    /// are in argument position, and, with `pin`, all of them (E033).
    fn read_type_pinned(
        &mut self,
        t: &TypeRef,
        inst: &Inst,
        report: bool,
        pin: Option<&PinCtx>,
    ) -> Type {
        if t.is_fn() {
            let (ret, params) = t.args.split_last().unwrap();
            let inner = pin.map(|p| PinCtx {
                skip_top: false,
                ..p.clone()
            });
            let ps = params
                .iter()
                .map(|p| {
                    let ctx = match &inner {
                        Some(c) => PinCtx {
                            exact: true,
                            targ: None,
                            ..c.clone()
                        },
                        None => PinCtx {
                            what: format!("the parameter type `{p}` in `{t}`"),
                            skip_top: false,
                            exact: true,
                            targ: None,
                        },
                    };
                    self.read_type_pinned(p, inst, report, Some(&ctx))
                })
                .collect();
            let r = self.read_type_pinned(ret, inst, report, inner.as_ref());
            let labels: Vec<String> = t
                .uses
                .iter()
                .filter(|u| !inst.effects.contains_key(*u))
                .cloned()
                .collect();
            let vars: Vec<Fx> = t
                .uses
                .iter()
                .filter_map(|u| inst.effects.get(u))
                .copied()
                .collect();
            let flexible = !vars.is_empty();
            // An effect variable of a generic call stands for the effects of the functions
            // passed in. In argument position the function type has exactly those effects,
            // so it is the variable's own set; in a parameter it is part of them; in the
            // result it has them all.
            let fx = match (labels.is_empty(), vars.as_slice(), pin) {
                (true, [v], Some(p)) if p.exact => *v,
                (true, [_, ..], Some(_)) => {
                    let fx = self.new_fx(vec![]);
                    for v in &vars {
                        self.include_into(*v, fx);
                    }
                    fx
                }
                _ => {
                    let fx = self.new_fx(labels.clone());
                    for v in &vars {
                        self.include_into(fx, *v);
                    }
                    if pin.is_some() && !labels.is_empty() && !vars.is_empty() {
                        self.rows.push((fx, labels.clone(), vars.clone()));
                    }
                    fx
                }
            };
            // An effect variable of a generic call takes whatever is passed in, so
            // only sets fixed by what is written are pinned.
            if let Some(p) = pin
                && !p.skip_top
                && !flexible
            {
                let at = self.within.last().copied().unwrap_or((t.at, t.at + 1));
                let mut set = labels;
                set.sort();
                if !p.exact {
                    self.slots.insert(fx.0, self.pins.len());
                }
                self.pins.push(Pin {
                    fx,
                    set,
                    what: p.what.clone(),
                    at,
                    grew: None,
                    exact: p.exact,
                    targ: p.targ.clone(),
                });
            }
            return Type::Fn(ps, Box::new(r), fx);
        }
        let inner = pin.map(|p| PinCtx {
            skip_top: false,
            ..p.clone()
        });
        // The type arguments of a record or enum are invariant (F-17; the Lean model's
        // `FTy.sub` relates `R<τ̄>` only to itself): every function type in them is pinned
        // exactly, as in argument position, wherever the record or enum type is written.
        let user = !t.args.is_empty()
            && !matches!(
                t.name.as_str(),
                "List" | "Heap" | "Set" | "Option" | "Result" | "Map" | "Tuple"
            )
            && !self.hashmap_type(&t.name)
            && (self.records.contains_key(t.name.as_str())
                || self.enums.contains_key(t.name.as_str()));
        let inner = if user {
            Some(match inner {
                Some(c) => PinCtx {
                    exact: true,
                    targ: c.targ.clone().or_else(|| Some(t.to_string())),
                    ..c
                },
                None => PinCtx {
                    what: String::new(),
                    skip_top: false,
                    exact: true,
                    targ: Some(t.to_string()),
                },
            })
        } else {
            inner
        };
        let named = user && pin.is_none();
        let mut args: Vec<Type> = t
            .args
            .iter()
            .map(|a| match &inner {
                Some(c) if named => {
                    let ctx = PinCtx {
                        what: format!("the type argument `{a}` of `{t}`"),
                        ..c.clone()
                    };
                    self.read_type_pinned(a, inst, report, Some(&ctx))
                }
                _ => self.read_type_pinned(a, inst, report, inner.as_ref()),
            })
            .collect();
        let n = args.len();
        let arg = |args: &mut Vec<Type>, i: usize| {
            Box::new(std::mem::replace(&mut args[i], Type::Unknown))
        };
        let hashed = self.hashmap_type(&t.name);
        match (t.name.as_str(), n) {
            ("Int", 0) => Type::Int,
            ("Float", 0) => Type::Float,
            ("Bool", 0) => Type::Bool,
            ("Str", 0) => Type::Str,
            ("Unit", 0) => Type::Unit,
            ("BigInt", 0) => Type::BigInt,
            ("List", 1) => Type::List(arg(&mut args, 0)),
            ("Heap", 1) => {
                let item = arg(&mut args, 0);
                if report {
                    self.need(&item, Need::Bound(Bound::Ord), t.args[0].at, "heap items");
                }
                Type::Heap(item)
            }
            ("Set", 1) => {
                let item = arg(&mut args, 0);
                if report {
                    self.need(&item, Need::Bound(Bound::Key), t.args[0].at, "set items");
                }
                Type::Set(item)
            }
            ("Bytes", 0) => Type::Bytes,
            ("Option", 1) => Type::Option(arg(&mut args, 0)),
            ("Result", 2) => Type::Result(arg(&mut args, 0), arg(&mut args, 1)),
            (name, 2) if name == "Map" || hashed => {
                let k = arg(&mut args, 0);
                if report
                    && let Type::Param(p) = &*k
                    && !self.has_bound(p, Bound::Key)
                {
                    let p = p.clone();
                    self.error(Self::bound_error(
                        &p,
                        "map keys",
                        Bound::Key,
                        t.args[0].at,
                        Some(&p),
                    ));
                }
                Type::Map(k, arg(&mut args, 1), hashed)
            }
            ("Tuple", _) => Type::Tuple(args),
            (name, 0) if inst.types.contains_key(name) => inst.types[name].clone(),
            (name, n) => {
                let tparams = match (self.records.get(name), self.enums.get(name)) {
                    (Some(d), _) if d.type_params.len() == n => &d.type_params,
                    (_, Some(d)) if d.type_params.len() == n => &d.type_params,
                    _ => return Type::Unknown,
                };
                // The bounds of a record's or enum's type parameters hold where the
                // type is written, as in `Box<List<Int>>` for `type Box<T: Ord>`
                // (review erratum E36).
                if report {
                    for (p, (a, written)) in tparams.iter().zip(args.iter().zip(&t.args)) {
                        for b in p.bounds.iter().filter_map(|(b, _)| Bound::parse(b)) {
                            let what = format!("`{}: {}` in `{name}`", p.name, b.name());
                            self.need(a, Need::Bound(b), written.at, what);
                        }
                    }
                }
                if self.records.contains_key(name) {
                    Type::Record(name.to_string(), args)
                } else {
                    Type::Enum(name.to_string(), args)
                }
            }
        }
    }

    fn include_into(&mut self, into: Fx, fx: Fx) {
        let r = self.find(into.0);
        if let FxNode::Root { includes, .. } = &mut self.fxs[r] {
            includes.push(fx.0);
        }
    }

    fn has_bound(&self, param: &str, b: Bound) -> bool {
        self.tparams
            .get(param)
            .is_some_and(|bs| bs.iter().any(|x| x.implies(b)))
    }

    /// Whether `t`, resolved, still has an inference variable in it.
    fn has_var(&self, t: &Type) -> bool {
        match t {
            Type::Var(_) => true,
            Type::List(a) | Type::Heap(a) | Type::Set(a) | Type::Option(a) => self.has_var(a),
            Type::Map(a, b, _) | Type::Result(a, b) => self.has_var(a) || self.has_var(b),
            Type::Tuple(ts) | Type::Record(_, ts) | Type::Enum(_, ts) => {
                ts.iter().any(|t| self.has_var(t))
            }
            Type::Fn(ps, r, _) => ps.iter().any(|t| self.has_var(t)) || self.has_var(r),
            _ => false,
        }
    }

    /// Fresh type and effect variables for one use of a generic signature.
    fn instantiate(
        &mut self,
        tparams: &[TypeParam],
        fx_vars: &[String],
        at: Span,
        owner: &str,
    ) -> Inst {
        let mut inst = Inst::default();
        for p in tparams {
            let bounds: Vec<Bound> = p
                .bounds
                .iter()
                .filter_map(|(b, _)| Bound::parse(b))
                .collect();
            let what = if bounds.is_empty() {
                String::new()
            } else {
                let names: Vec<&str> = bounds.iter().map(|b| b.name()).collect();
                format!("`{}: {}` in `{owner}`", p.name, names.join(" + "))
            };
            let v = self.fresh_bounded(&bounds, at, &what);
            inst.types.insert(p.name.clone(), v);
        }
        for e in fx_vars {
            let fx = self.new_fx(vec![]);
            inst.effects.insert(e.clone(), fx);
        }
        inst
    }

    /// The effect variables a signature introduces.
    fn fx_vars(f: &FnDecl) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        fn walk(t: &TypeRef, out: &mut Vec<String>) {
            for u in &t.uses {
                if builtins::is_effect_var(u) && !out.contains(u) {
                    out.push(u.clone());
                }
            }
            for a in &t.args {
                walk(a, out);
            }
        }
        for p in &f.params {
            walk(&p.ty, &mut out);
        }
        if let Some(r) = &f.ret {
            walk(r, &mut out);
        }
        for (u, _) in &f.uses {
            if builtins::is_effect_var(u) && !out.contains(u) {
                out.push(u.clone());
            }
        }
        out
    }

    /// The type of a named function used as a value or called, instantiated.
    /// `value` is set where the function is used as a value rather than called: its
    /// parameter types are then in argument position, so a function type there is
    /// pinned too (E033); at a call, the effect checker reports one (E025).
    fn fn_sig(&mut self, f: &'p FnDecl, at: Span, value: bool) -> (Vec<Type>, Type, Fx) {
        let inst = self.instantiate(&f.type_params, &Self::fx_vars(f), at, &f.name);
        self.last_inst = inst.types.clone();
        let ps = f
            .params
            .iter()
            .map(|p| {
                let ctx = PinCtx {
                    what: format!(
                        "the type `{}` of parameter `{}` of `{}`",
                        p.ty, p.name, f.name
                    ),
                    skip_top: !value,
                    exact: value,
                    targ: None,
                };
                self.read_type_pinned(&p.ty, &inst, false, Some(&ctx))
            })
            .collect();
        let ret = match &f.ret {
            Some(r) => self.read_type(r, &inst, false),
            None => Type::Unit,
        };
        let labels: Vec<String> = f
            .uses
            .iter()
            .map(|(u, _)| u.clone())
            .filter(|u| !builtins::is_effect_var(u))
            .collect();
        let fx = self.new_fx(labels);
        for (u, _) in &f.uses {
            if let Some(v) = inst.effects.get(u) {
                self.include_into(fx, *v);
            }
        }
        (ps, ret, fx)
    }

    /// Remembers a use of `f` if it has a `Data` type parameter, with the type variables
    /// `fn_sig` just made for it (`facts.data`).
    fn note_data_use(&mut self, f: &FnDecl, key: (Span, Span)) {
        if !is_data_generic(f) {
            return;
        }
        let args = f
            .type_params
            .iter()
            .map(|p| {
                let t = self
                    .last_inst
                    .get(&p.name)
                    .cloned()
                    .unwrap_or(Type::Unknown);
                (p.name.clone(), t)
            })
            .collect();
        self.data_uses.push((key, f.name.clone(), args));
    }

    /// Fresh type arguments for a generic record or enum.
    fn type_args(&mut self, tparams: &[TypeParam], at: Span, owner: &str) -> Vec<Type> {
        let inst = self.instantiate(tparams, &[], at, owner);
        tparams
            .iter()
            .map(|p| inst.types[&p.name].clone())
            .collect()
    }

    fn inst_for(tparams: &[TypeParam], args: &[Type]) -> Inst {
        Inst {
            types: tparams
                .iter()
                .zip(args)
                .map(|(p, a)| (p.name.clone(), a.clone()))
                .collect(),
            effects: HashMap::new(),
        }
    }

    // ---------- declarations ----------

    fn type_decl(&mut self, d: &'p TypeDecl) {
        self.start(&d.type_params);
        let own = self.own();
        for (_, ty) in &d.fields {
            self.read_type(ty, &own, true);
        }
        self.finish();
    }

    fn enum_decl(&mut self, en: &'p EnumDecl) {
        self.start(&en.type_params);
        let own = self.own();
        for v in &en.variants {
            for ty in &v.fields {
                self.read_type(ty, &own, true);
            }
        }
        self.finish();
    }

    fn function(&mut self, f: &'p FnDecl) {
        self.start(&f.type_params);
        self.current = Some(f);
        self.allowed
            .push(f.uses.iter().map(|(u, _)| u.clone()).collect());
        let own = self.own();
        for p in &f.params {
            let t = self.read_type(&p.ty, &own, true);
            self.declare(&p.name, t);
        }
        // The result is a value given to the caller: the function types it holds may be
        // pure where effects are allowed, never the other way (E033, B6).
        let ret = f.ret.as_ref().map(|r| {
            let ctx = PinCtx {
                what: format!("the return type `{r}` of `{}`", f.name),
                skip_top: true,
                exact: false,
                targ: None,
            };
            self.read_type_pinned(r, &own, true, Some(&ctx))
        });
        let dummy = self.new_fx(vec![]);
        self.acc.push(dummy);
        self.rets.push(Ret::Contract);
        self.allowed.push(vec![]);
        for c in &f.requires {
            self.expr(&c.expr, Want::Check(Type::Bool));
        }
        self.result = ret.clone();
        for c in &f.ensures {
            self.expr(&c.expr, Want::Check(Type::Bool));
        }
        self.result = None;
        self.allowed.pop();
        self.rets.pop();
        self.rets.push(Ret::Fn(ret.clone()));
        let want = match ret {
            Some(t) => Want::Check(t),
            None => Want::Discard,
        };
        if !f.intrinsic {
            self.block(&f.body, want, f.at);
        }
        self.finish();
    }

    fn test(&mut self, t: &'p TestDecl) {
        self.start(&[]);
        self.allowed
            .push(t.uses.iter().map(|(u, _)| u.clone()).collect());
        let dummy = self.new_fx(vec![]);
        self.acc.push(dummy);
        self.rets.push(Ret::Test);
        self.block(&t.body, Want::Discard, t.at);
        self.finish();
    }

    /// Ends a declaration: checks what had to wait until every type was known.
    fn finish(&mut self) {
        self.report_pins();
        self.report_holes();
        let needs = std::mem::take(&mut self.needs);
        for (t, need, at, what) in needs {
            self.check_need(&t, need, at, &what);
        }
        for v in 0..self.vars.len() {
            let bounds = self.vars[v].bounds.clone();
            for (b, at, what) in bounds {
                self.check_need(&Type::Var(v), Need::Bound(b), at, &what);
            }
        }
        let lets = std::mem::take(&mut self.lets);
        for (name, vars, at) in lets {
            let open: Vec<usize> = vars
                .iter()
                .copied()
                .filter(|v| matches!(self.shallow(&Type::Var(*v)), Type::Var(_)))
                .collect();
            if open.is_empty() {
                continue;
            }
            if open.iter().any(|v| self.vars[*v].empty == Empty::Set) {
                self.error(
                    Diag::error("E102", format!("cannot infer the type of `{name}`"), at)
                        .with_note("nothing in this function says what it holds")
                        .with_fix(format!("add a type: `let {name}: Set<Str> = Set()`")),
                );
            } else if open.iter().any(|v| self.vars[*v].empty == Empty::Heap) {
                self.error(
                    Diag::error("E102", format!("cannot infer the type of `{name}`"), at)
                        .with_note("nothing in this function says what it holds")
                        .with_fix(format!("add a type: `let {name}: Heap<Int> = Heap()`")),
                );
            } else if open.iter().any(|v| self.vars[*v].empty == Empty::Map) {
                self.error(
                    Diag::error("E102", format!("cannot infer the type of `{name}`"), at)
                        .with_note("nothing in this function says what its keys and values are")
                        .with_fix(format!("add a type: `let {name}: Map<Str, Int> = Map()`")),
                );
            } else {
                // RFC 0001, open question 3 (first option): `[]` with no other use is
                // `List<Unit>`, with a warning.
                for v in open {
                    self.vars[v].val = Some(Type::Unit);
                }
                self.error(
                    Diag::warning(
                        "W006",
                        format!("nothing says what `{name}` holds, so it is a `List<Unit>`"),
                        at,
                    )
                    .with_fix(format!("add a type: `let {name}: List<Int> = []`")),
                );
            }
        }
        // `.sum()` of an empty `List<Float>` is `0.0`, which only the static type tells.
        let sums = std::mem::take(&mut self.sums);
        for (span, t) in sums {
            if self.resolve(&t) == Type::Float {
                self.facts.float_sums.insert(span);
            }
        }
        let uses = std::mem::take(&mut self.data_uses);
        for (key, fname, args) in uses {
            let mut ts = vec![];
            for (p, t) in args {
                let t = self.resolve(&t);
                if self.has_var(&t) {
                    let short = crate::interp::short(&fname);
                    self.error(
                        Diag::error(
                            "E102",
                            format!("cannot infer the type `{p}` of `{fname}`"),
                            key.0,
                        )
                        .with_note(format!(
                            "`{short}` gives a value of any `Data` type, and nothing here says which"
                        ))
                        .with_fix(match short {
                            "decode" if fname.ends_with("csv.decode") => {
                                format!("add a type: `let rows: List<Row> = {fname}(text)?`")
                            }
                            "from_value" => {
                                format!("add a type: `let order: Order = {fname}(v)?`")
                            }
                            _ => format!("add a type: `let order: Order = {fname}(text)?`"),
                        }),
                    );
                }
                ts.push(t);
            }
            self.facts.data.insert(key, ts);
        }
        let lambdas = std::mem::take(&mut self.lambda_types);
        for (at, t) in lambdas {
            let t = self.resolve(&t);
            self.facts.lambdas.insert(at, t);
        }
        let pending = std::mem::take(&mut self.pending);
        for (k, t, callee) in pending {
            let t = self.resolve(&t);
            if matches!(t, Type::Unknown | Type::Var(_) | Type::Never) {
                continue;
            }
            // A function, or a container of functions (a Map, Option, Result, tuple,
            // List, record or enum): calling what it holds may have these effects
            // (review errata E27, E37).
            let mut fx = vec![];
            self.effects_inside(&t, &mut fx);
            fx.sort();
            fx.dedup();
            if callee {
                self.facts.callee.insert(k, fx);
            } else {
                self.facts.fx.insert(k, fx);
            }
        }
        let mut ds = std::mem::take(&mut self.local_diags);
        ds.sort_by_key(|d| d.at);
        // The same mistake seen from two places, such as a missing `Key` bound in the
        // signature and again at `Map()`, is reported once.
        let mut seen = HashSet::new();
        ds.retain(|d| d.code != "E105" || seen.insert(d.msg.clone()));
        self.diags.extend(ds);
    }

    fn check_need(&mut self, t: &Type, need: Need, at: Span, what: &str) {
        let t = self.resolve(t);
        let mut st = Search::default();
        if self.satisfies(&t, need, &mut st) {
            return;
        }
        let shown = self.show(&t);
        let param = match &t {
            Type::Param(p) => Some(p.clone()),
            _ => None,
        };
        let d = match need {
            Need::Bound(Bound::Eq) if matches!(t, Type::Enum(..)) => {
                Self::bound_error(&shown, what, Bound::Eq, at, None).with_fix(format!(
                    "a variant of `{shown}` holds a function: tell the variants apart with `match` or `if let` instead"
                ))
            }
            Need::Bound(Bound::Data) => {
                let d = Self::bound_error(&shown, what, Bound::Data, at, param.as_deref());
                match self.data_culprit(&t, &mut Search::default()) {
                    Some((path, ty)) if !path.is_empty() => d.with_note(format!(
                        "`{path}` has type `{ty}`, which has no JSON form"
                    )),
                    Some((_, ty)) if ty != shown => {
                        d.with_note(format!("it holds a `{ty}`, which has no JSON form"))
                    }
                    _ => d,
                }
            }
            Need::Bound(b) => Self::bound_error(&shown, what, b, at, param.as_deref()),
            Need::Sortable => Self::bound_error(&shown, what, Bound::Ord, at, param.as_deref()),
            Need::Num | Need::Arith | Need::Add => {
                let expected = match need {
                    Need::Num => "`Int` or `Float`",
                    Need::Arith => "`Int`, `Float` or `BigInt`",
                    _ => "`Int`, `Float`, `BigInt`, `Str`, `List` or `Bytes`",
                };
                let mut d =
                    Diag::error("E101", format!("expected {expected}, found `{shown}`"), at)
                        .with_note(format!("{what} works only on {expected}"));
                if param.is_some() {
                    d = d.with_note("a type parameter has only what its bounds give: `==` with `Eq`, `<` with `Ord`");
                }
                d
            }
        };
        let d = if st.undecided
            && let Need::Bound(b) = need
        {
            Diag::error(
                "E105",
                format!("`{shown}` does not support {what}: it is not `{}`", b.name()),
                at,
            )
            .with_note(format!(
                "deciding it meets ever larger type arguments of a recursive type: the checker expands at most {BOUND_DEPTH} records and enums inside one another ({BOUND_STEPS} in all, with at most {BOUND_SIZE} types in their arguments), and answers no past that"
            ))
            .with_fix("where the type refers to itself, give it the same type arguments, such as `R<A>` inside `R<A>`")
        } else {
            d
        };
        self.error(d);
    }

    fn bound_error(shown: &str, what: &str, b: Bound, at: Span, param: Option<&str>) -> Diag {
        let mut d = Diag::error(
            "E105",
            format!(
                "`{shown}` does not support {what}: it is not `{}`",
                b.name()
            ),
            at,
        );
        d = match (param, b) {
            (Some(p), _) => d.with_fix(format!("add the bound: `<{p}: {}>`", b.name())),
            (None, Bound::Eq) => {
                d.with_note("functions, values that hold functions, and opaque values such as `regex.Regex` cannot be compared")
            }
            (None, Bound::Ord) => d.with_note(
                "the `Ord` types are Int, Float, Str, Bool and BigInt, and lists, tuples and records of them; to sort by part of a value, use `.sort_by(fn(x) { ... })`",
            ),
            (None, Bound::Key) => d.with_note("map keys must be Int, Str, Bool or BigInt"),
            (None, Bound::Data) => d.with_note(
                "the `Data` types are Int, Float, Bool, Str, Unit, Bytes and BigInt, and lists, sets, options, tuples, maps with Str or Int keys, records and enums of them",
            ),
        };
        d
    }

    /// Whether `t` has what `need` asks for. A bound of a record or enum is decided on its
    /// instantiated type, coinductively (Eq-Rec, F-05, F-17): `R<τ̄>` met again while it is
    /// being decided holds, as the Lean model's `Check.chk` does with its assumption list. A
    /// recursive type whose arguments grow (`type R<A> { r: Option<R<List<A>>> }`) never meets
    /// itself again; past `BOUND_DEPTH` nested records and enums the answer is no
    /// (`Search::undecided`), which is safe.
    fn satisfies(&self, t: &Type, need: Need, st: &mut Search) -> bool {
        use Type::*;
        let t = self.shallow(t);
        if matches!(t, Var(_) | Unknown | Never) {
            return true;
        }
        if let Param(p) = &t {
            return match need {
                Need::Bound(b) => self.has_bound(p, b),
                Need::Sortable => self.has_bound(p, Bound::Ord),
                Need::Num | Need::Arith | Need::Add => false,
            };
        }
        // An opaque type of the standard library (`regex.Regex`) has no bound at all.
        if let Record(n, _) = &t
            && builtins::opaque(n).is_some()
        {
            return false;
        }
        let all = |ts: &[Type], st: &mut Search| ts.iter().all(|x| self.satisfies(x, need, st));
        match need {
            Need::Num => matches!(t, Int | Float),
            Need::Arith => matches!(t, Int | Float | BigInt),
            Need::Add => matches!(t, Int | Float | BigInt | Str | List(_) | Bytes),
            Need::Bound(Bound::Key) => matches!(t, Int | Str | Bool | BigInt),
            Need::Bound(Bound::Data) => self.data_culprit(&t, st).is_none(),
            // `Ord` (and sorting): Int, Float, Str, Bool and BigInt, and, compared element
            // by element or field by field, lists, tuples and records of them (RFC 0001,
            // open question 2: records get a derived order, in the order the fields are
            // declared; 0.9.1: lists are ordered lexicographically, a prefix first).
            Need::Bound(Bound::Ord) | Need::Sortable => match &t {
                Int | Float | Str | Bool | BigInt | Bytes => true,
                List(a) => self.satisfies(a, need, st),
                Tuple(ts) => all(ts, st),
                Record(..) => self.named_bound(&t, need, st),
                _ => false,
            },
            Need::Bound(Bound::Eq) => match &t {
                Fn(..) => false,
                List(a) | Option(a) | Heap(a) | Set(a) => self.satisfies(a, need, st),
                Map(a, b, _) | Result(a, b) => {
                    self.satisfies(a, need, st) && self.satisfies(b, need, st)
                }
                Tuple(ts) => all(ts, st),
                // An enum is `Eq` only when every field of every variant is (Eq-Enum,
                // decision 2A, proofs/FINDINGS.md F-05): one variant that holds a
                // function is enough to make `==` on the enum an error (E105).
                Record(..) | Enum(..) => self.named_bound(&t, need, st),
                _ => true,
            },
        }
    }

    /// `satisfies` for a record or enum type `t` (instantiated): every field of the record,
    /// or every field of every variant of the enum, has what `need` asks for, with `t`
    /// assumed while they are decided.
    fn named_bound(&self, t: &Type, need: Need, st: &mut Search) -> bool {
        let key = (self.bound_key(t), need);
        if st.proved.contains(&key) {
            return true;
        }
        if st.refuted.contains(&key) {
            return false;
        }
        if let Some(i) = st.assumed.iter().position(|k| *k == key) {
            st.low = st.low.min(i);
            return true;
        }
        if st.assumed.len() >= BOUND_DEPTH
            || st.steps >= BOUND_STEPS
            || type_size(&key.0, BOUND_SIZE) > BOUND_SIZE
        {
            st.undecided = true;
            return false;
        }
        st.steps += 1;
        let fields: Vec<Type> = match t {
            Type::Record(n, args) => match self.records.get(n.as_str()) {
                Some(d) => {
                    let inst = Self::inst_for(&d.type_params, args);
                    d.fields
                        .iter()
                        .map(|(_, ft)| self.plain_type(ft, &inst))
                        .collect()
                }
                None => return true,
            },
            Type::Enum(n, args) => match self.enums.get(n.as_str()) {
                Some(d) => {
                    let inst = Self::inst_for(&d.type_params, args);
                    d.variants
                        .iter()
                        .flat_map(|v| v.fields.iter().map(|ft| self.plain_type(ft, &inst)))
                        .collect()
                }
                None => return true,
            },
            _ => return true,
        };
        let me = st.assumed.len();
        st.assumed.push(key.clone());
        let (low, undecided) = (std::mem::replace(&mut st.low, usize::MAX), st.undecided);
        st.undecided = false;
        let ok = fields.iter().all(|f| self.satisfies(f, need, st));
        st.assumed.pop();
        // A yes that used no assumption made outside this call holds on its own; a no that
        // did not run out of depth is final.
        if ok && st.low >= me {
            st.proved.push(key);
        } else if !ok && !st.undecided {
            st.refuted.push(key);
        }
        st.low = low.min(if st.low >= me { usize::MAX } else { st.low });
        st.undecided |= undecided;
        ok
    }

    /// `t` resolved, with every function type made the same: what bounds look at.
    fn bound_key(&self, t: &Type) -> Type {
        use Type::*;
        match self.shallow(t) {
            Fn(..) => Fn(vec![], Box::new(Unit), Fx(usize::MAX)),
            List(a) => List(Box::new(self.bound_key(&a))),
            Option(a) => Option(Box::new(self.bound_key(&a))),
            Heap(a) => Heap(Box::new(self.bound_key(&a))),
            Set(a) => Set(Box::new(self.bound_key(&a))),
            Map(a, b, h) => Map(
                Box::new(self.bound_key(&a)),
                Box::new(self.bound_key(&b)),
                h,
            ),
            Result(a, b) => Result(Box::new(self.bound_key(&a)), Box::new(self.bound_key(&b))),
            Tuple(ts) => Tuple(ts.iter().map(|t| self.bound_key(t)).collect()),
            Record(n, a) => Record(n, a.iter().map(|t| self.bound_key(t)).collect()),
            Enum(n, a) => Enum(n, a.iter().map(|t| self.bound_key(t)).collect()),
            other => other,
        }
    }

    /// Why `t` is not `Data` (RFC 0011, 4.1): the first part of it that has no JSON form,
    /// as a path and its type, such as ("`Order.callback`", "`Fn() -> Unit`"); None if it is
    /// `Data`. `Data` holds for Int, Float, Bool, Str, Unit, Bytes and BigInt, and for
    /// `List`, `Set`, `Option`, tuples, `Map` with Str or Int keys, records and enums whose
    /// parts are all `Data`; not for functions, `Heap` or `Result`. Records and enums are
    /// decided on their instantiated types, coinductively, as in `named_bound`.
    fn data_culprit(&self, t: &Type, st: &mut Search) -> std::option::Option<(String, String)> {
        use Type::*;
        let t = self.shallow(t);
        let bad = |t: &Type| Some((String::new(), self.show(t)));
        // The innermost field or variant that holds the culprit names it.
        let under = |path: String, r: std::option::Option<(String, String)>| {
            r.map(|(p, ty)| (if p.is_empty() { path } else { p }, ty))
        };
        match &t {
            Var(_) | Unknown | Never => None,
            Int | Float | Bool | Str | Unit | Bytes | BigInt => None,
            Param(p) if self.has_bound(p, Bound::Data) => None,
            Param(_) => bad(&t),
            List(a) | Set(a) | Option(a) => self.data_culprit(a, st),
            Map(_, _, true) => bad(&t),
            Map(k, v, false) => match self.shallow(k) {
                Int | Str | Var(_) | Unknown | Never => self.data_culprit(v, st),
                _ => bad(&t),
            },
            Tuple(ts) => ts.iter().find_map(|x| self.data_culprit(x, st)),
            Fn(..) | Heap(_) | Result(..) => bad(&t),
            Record(n, _) if builtins::opaque(n).is_some() => bad(&t),
            Record(..) | Enum(..) => {
                let key = (self.bound_key(&t), Need::Bound(Bound::Data));
                if st.proved.contains(&key) {
                    return None;
                }
                if let Some(i) = st.assumed.iter().position(|k| *k == key) {
                    st.low = st.low.min(i);
                    return None;
                }
                if st.assumed.len() >= BOUND_DEPTH
                    || st.steps >= BOUND_STEPS
                    || type_size(&key.0, BOUND_SIZE) > BOUND_SIZE
                {
                    st.undecided = true;
                    return bad(&t);
                }
                st.steps += 1;
                // (field or variant name, written type, its type here)
                let parts: Vec<(String, String, Type)> = match &t {
                    Record(n, args) => {
                        let d = self.records.get(n.as_str())?;
                        let inst = Self::inst_for(&d.type_params, args);
                        d.fields
                            .iter()
                            .map(|(f, w)| {
                                (format!("{n}.{f}"), w.to_string(), self.plain_type(w, &inst))
                            })
                            .collect()
                    }
                    Enum(n, args) => {
                        let d = self.enums.get(n.as_str())?;
                        let inst = Self::inst_for(&d.type_params, args);
                        d.variants
                            .iter()
                            .flat_map(|v| {
                                v.fields.iter().map(|w| {
                                    (
                                        format!("{n}.{}", v.name),
                                        w.to_string(),
                                        self.plain_type(w, &inst),
                                    )
                                })
                            })
                            .collect()
                    }
                    _ => return None,
                };
                let me = st.assumed.len();
                st.assumed.push(key.clone());
                let low = std::mem::replace(&mut st.low, usize::MAX);
                let r = parts.into_iter().find_map(|(path, written, ft)| {
                    let r = if matches!(ft, Fn(..)) {
                        Some((String::new(), written))
                    } else {
                        self.data_culprit(&ft, st)
                    };
                    under(path, r)
                });
                st.assumed.pop();
                if r.is_none() && st.low >= me {
                    st.proved.push(key);
                }
                st.low = low.min(if st.low >= me { usize::MAX } else { st.low });
                r
            }
        }
    }

    /// Reads a written type only to ask about its bounds: its function types have no
    /// effect set, so the result must never be unified or shown.
    fn plain_type(&self, t: &TypeRef, inst: &Inst) -> Type {
        if t.is_fn() {
            return Type::Fn(vec![], Box::new(Type::Unit), Fx(usize::MAX));
        }
        let mut args: Vec<Type> = t.args.iter().map(|a| self.plain_type(a, inst)).collect();
        let n = args.len();
        let mut take = |i: usize| Box::new(std::mem::replace(&mut args[i], Type::Unknown));
        match (t.name.as_str(), n) {
            ("Int", 0) => Type::Int,
            ("Float", 0) => Type::Float,
            ("Bool", 0) => Type::Bool,
            ("Str", 0) => Type::Str,
            ("Unit", 0) => Type::Unit,
            ("BigInt", 0) => Type::BigInt,
            ("List", 1) => Type::List(take(0)),
            ("Heap", 1) => Type::Heap(take(0)),
            ("Set", 1) => Type::Set(take(0)),
            ("Bytes", 0) => Type::Bytes,
            ("Option", 1) => Type::Option(take(0)),
            ("Result", 2) => Type::Result(take(0), take(1)),
            ("Map", 2) => Type::Map(take(0), take(1), false),
            (name, 2) if self.hashmap_type(name) => Type::Map(take(0), take(1), true),
            ("Tuple", _) => Type::Tuple(args),
            (name, 0) if inst.types.contains_key(name) => inst.types[name].clone(),
            (name, n) => match (self.records.get(name), self.enums.get(name)) {
                (Some(d), _) if d.type_params.len() == n => Type::Record(name.to_string(), args),
                (_, Some(d)) if d.type_params.len() == n => Type::Enum(name.to_string(), args),
                _ => Type::Unknown,
            },
        }
    }

    fn need(&mut self, t: &Type, need: Need, at: Span, what: impl Into<String>) {
        self.needs.push((t.clone(), need, at, what.into()));
    }

    // ---------- scopes ----------

    fn declare(&mut self, name: &str, t: Type) {
        self.scopes.last_mut().unwrap().insert(name.to_string(), t);
    }

    fn local(&self, name: &str) -> Option<Type> {
        self.scopes.iter().rev().find_map(|s| s.get(name)).cloned()
    }

    // ---------- E101 ----------

    /// Requires `found` to fit `expected`, reporting E101 at `at` if it does not.
    fn coerce(&mut self, expected: &Type, found: &Type, at: Span, ctx: Ctx) -> bool {
        if self.unify(expected, found) {
            return true;
        }
        let (e, f) = (self.show(expected), self.show(found));
        let mut d = Diag::error("E101", format!("expected `{e}`, found `{f}`"), at);
        if let Some(fix) = self.hint(expected, found, ctx) {
            d = d.with_fix(fix);
        }
        self.error(d);
        false
    }

    /// Attaches an edit to the error just reported.
    fn add_edit(&mut self, edit: Option<(&'static str, Edit)>) {
        if let (Some((id, edit)), Some(d)) = (edit, self.local_diags.last_mut()) {
            *d = d.clone().with_edit(id, vec![edit]);
        }
    }

    fn hint(&mut self, expected: &Type, found: &Type, ctx: Ctx) -> Option<String> {
        use Type::*;
        let (e, f) = (self.shallow(expected), self.shallow(found));
        if let Ctx::Operand(op) = ctx {
            return Some(match (&e, &f) {
                (Int, Float) | (Float, Int) => {
                    "convert the Int with `.to_float()` (or the Float with `.to_int()`): Drics has no implicit conversions".into()
                }
                (Int, BigInt) | (BigInt, Int) => {
                    "convert the Int with `big(n)`: Drics has no implicit conversions".into()
                }
                (Str, _) | (_, Str) if op == BinOp::Add => {
                    "build text with interpolation, as in \"total: ${n}\", or convert with `.to_str()`".into()
                }
                _ => "use values of the same type on both sides".into(),
            });
        }
        Some(match (&e, &f) {
            (Float, Int) => "convert it with `.to_float()`".into(),
            (Int, Float) => "convert it with `.to_int()`, which rounds toward zero".into(),
            (BigInt, Int) => "convert it with `big(n)`".into(),
            (Int, BigInt) => {
                "convert it with `.to_int()`, which returns an `Option<Int>` (`None` if it does not fit)".into()
            }
            (Str, Int | Float | Bool) => {
                "convert it with `.to_str()`, or write it in a string as \"${x}\"".into()
            }
            (Int, Str) => "parse it with `.parse_int()`, which returns a `Result<Int, Str>`".into(),
            (Result(..), Option(_)) => {
                "this is an `Option`, but a `Result` is needed: write `Ok(x)` for `Some(x)`, or convert it with `.ok_or(error)`".into()
            }
            (Option(_), Result(..)) => {
                "this is a `Result`, but an `Option` is needed: write `Some(x)` for `Ok(x)`, or convert it with `.ok()`".into()
            }
            (Option(inner), _) if self.probe(inner, &f) => "wrap it: `Some(x)`".into(),
            (Result(inner, _), _) if self.probe(inner, &f) => "wrap it: `Ok(x)`".into(),
            (_, Option(inner)) if self.probe(&e, inner) => {
                "this is an `Option`: handle `None` with `match` or `if let`, or use `.unwrap_or(default)`".into()
            }
            (_, Result(inner, _)) if self.probe(&e, inner) => {
                "this is a `Result`: pass the error on with `?`, or handle `Ok` and `Err` with `match`".into()
            }
            (List(inner), _) if self.probe(inner, &f) => "put it in a list: `[x]`".into(),
            (Fn(p1, _, _), Fn(p2, _, _)) if p1.len() != p2.len() => format!(
                "the function must take {} parameter(s), not {}",
                p1.len(),
                p2.len()
            ),
            _ => return None,
        })
    }

    // ---------- statements ----------

    fn block(&mut self, b: &'p Block, want: Want, at: Span) -> Type {
        self.scopes.push(HashMap::new());
        let mut diverges = false;
        let mut ty = None;
        for (i, s) in b.iter().enumerate() {
            let last = i + 1 == b.len();
            match s {
                Stmt::Expr(e) if last => ty = Some(self.expr(e, want.clone())),
                _ => diverges |= self.stmt(s),
            }
        }
        self.scopes.pop();
        if let Some(t) = ty {
            return if diverges { Type::Never } else { t };
        }
        if diverges {
            return Type::Never;
        }
        if let Want::Check(t) = &want {
            let at = b.last().and_then(stmt_at).unwrap_or(at);
            if !self.unify(t, &Type::Unit) {
                let shown = self.show(t);
                self.error(
                    Diag::error("E101", format!("expected `{shown}`, found `Unit`"), at)
                        .with_note("a block's value is its last line, and this line is a statement, so the value is `()`")
                        .with_fix(format!("end the block with a value of type `{shown}`")),
                );
            }
            return t.clone();
        }
        Type::Unit
    }

    /// Checks a statement. True if it never finishes normally (`return`, `break`...).
    fn stmt(&mut self, s: &'p Stmt) -> bool {
        match s {
            Stmt::LetPat { pat, value, at } => {
                let t = self.expr(value, Want::Infer);
                self.pattern(pat, &t, *at);
                t == Type::Never
            }
            Stmt::Let {
                name,
                ty,
                value,
                at,
                ..
            } => {
                let t = match ty {
                    Some(tr) => {
                        let own = self.own();
                        let t = self.read_type(tr, &own, true);
                        // A written function type is the variable's own: the value gets a
                        // set of its own, which the effect checker holds to the written
                        // `uses` (E025), so that what the variable later meets, such as the
                        // other branch of an `if`, does not flow back into the value (F-17).
                        let given = match &t {
                            Type::Fn(ps, r, _) => {
                                let fx = self.new_fx(vec![]);
                                Type::Fn(ps.clone(), r.clone(), fx)
                            }
                            _ => t.clone(),
                        };
                        self.expr(value, Want::Check(given));
                        t
                    }
                    None => {
                        let t = self.expr(value, Want::Infer);
                        let empty = self.empty_vars(&t);
                        if !empty.is_empty() {
                            self.lets.push((name.clone(), empty, *at));
                        }
                        t
                    }
                };
                let never = t == Type::Never;
                self.declare(name, t);
                never
            }
            Stmt::Assign { target, value, .. } => {
                let t = self.lvalue(target);
                self.expr(value, Want::Check(t));
                false
            }
            Stmt::Return { value, at } => {
                match (self.rets.last().cloned(), value) {
                    (Some(Ret::Fn(Some(t)) | Ret::Lambda(t)), Some(v)) => {
                        self.expr(v, Want::Check(t));
                    }
                    (Some(Ret::Fn(Some(t)) | Ret::Lambda(t)), None) => {
                        self.coerce(&t, &Type::Unit, *at, Ctx::Plain);
                    }
                    (_, Some(v)) => {
                        self.expr(v, Want::Infer);
                    }
                    _ => {}
                }
                true
            }
            Stmt::While { cond, body } => {
                self.expr(cond, Want::Check(Type::Bool));
                self.block(body, Want::Discard, cond.at);
                matches!(cond.kind, ExprKind::Bool(true)) && !has_break(body)
            }
            Stmt::For {
                var, iter, body, ..
            } => {
                let it = self.expr(iter, Want::Infer);
                let elem = match self.shallow(&it) {
                    Type::List(t) => *t,
                    Type::Str => Type::Str,
                    Type::Map(k, _, _) => *k,
                    Type::Set(t) => *t,
                    Type::Var(_) | Type::Unknown | Type::Never => Type::Unknown,
                    other => {
                        let shown = self.show(&other);
                        self.error(Diag::error(
                            "E101",
                            format!("expected `List`, `Str`, `Map` or `Set`, found `{shown}`"),
                            iter.at,
                        ).with_note("`for` loops over the elements of a List, the characters of a Str, the keys of a Map or the items of a Set"));
                        Type::Unknown
                    }
                };
                self.scopes.push(HashMap::new());
                self.declare(var, elem);
                self.block(body, Want::Discard, iter.at);
                self.scopes.pop();
                false
            }
            Stmt::Expect { expr, .. } => {
                self.expr(expr, Want::Check(Type::Bool));
                false
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => true,
            Stmt::Expr(e) | Stmt::Discard(e) => self.expr(e, Want::Discard) == Type::Never,
        }
    }

    /// The unresolved element variables of `[]` and `Map()` in a type.
    fn empty_vars(&self, t: &Type) -> Vec<usize> {
        let mut out = vec![];
        let mut todo = vec![t.clone()];
        while let Some(t) = todo.pop() {
            match self.shallow(&t) {
                Type::Var(v) if self.vars[v].empty != Empty::No => out.push(v),
                Type::List(a) | Type::Option(a) | Type::Heap(a) | Type::Set(a) => todo.push(*a),
                Type::Map(a, b, _) | Type::Result(a, b) => {
                    todo.push(*a);
                    todo.push(*b);
                }
                Type::Tuple(ts) | Type::Record(_, ts) | Type::Enum(_, ts) => todo.extend(ts),
                _ => {}
            }
        }
        out
    }

    /// The type of the place an assignment changes.
    fn lvalue(&mut self, target: &'p Expr) -> Type {
        match &target.kind {
            ExprKind::Var(n) => self.local(n).unwrap_or(Type::Unknown),
            ExprKind::Field {
                recv,
                name,
                name_at,
            } => {
                let rt = self.lvalue(recv);
                self.field(&rt, name, target.at, *name_at)
            }
            ExprKind::Index { recv, index } => {
                let rt = self.lvalue(recv);
                match self.shallow(&rt) {
                    Type::List(t) => {
                        self.expr(index, Want::Check(Type::Int));
                        *t
                    }
                    Type::Map(k, v, _) => {
                        self.expr(index, Want::Check(*k));
                        *v
                    }
                    Type::Var(_) | Type::Unknown | Type::Never => {
                        self.expr(index, Want::Infer);
                        Type::Unknown
                    }
                    other => {
                        self.expr(index, Want::Infer);
                        let shown = self.show(&other);
                        self.error(
                            Diag::error(
                                "E101",
                                format!("expected `List` or `Map`, found `{shown}`"),
                                target.at,
                            )
                            .with_note("only the elements of a List and the values of a Map can be assigned"),
                        );
                        Type::Unknown
                    }
                }
            }
            _ => Type::Unknown,
        }
    }

    // ---------- patterns ----------

    /// A `match` on a Result whose arms use Option patterns (`Some`, `None`), or on an
    /// Option whose arms use Result patterns (`Ok`, `Err`): one E101 that says which
    /// type the value really is, with the right patterns or the conversion, instead of
    /// an E101 for each arm. Gives the inner types the patterns of the other kind
    /// bind to, so the arms can still be checked, or None if there is no such mix-up.
    /// When every arm is of the wrong kind, `_` or a name, and the rewrite is certain,
    /// the fix is an edit that rewrites the patterns.
    fn option_result_mixup(&mut self, scrut: &Expr, st: &Type, arms: &[Arm]) -> Option<Mixed> {
        let is_opt = |p: &Pat| matches!(p, Pat::Some(_) | Pat::None);
        let is_res = |p: &Pat| matches!(p, Pat::Ok(_) | Pat::Err(_));
        let st = self.shallow(st);
        let (kinds, wrong): (Mixed, &dyn Fn(&Pat) -> bool) = match &st {
            Type::Result(a, b) => (Mixed::Result((**a).clone(), (**b).clone()), &is_opt),
            Type::Option(a) => (Mixed::Option((**a).clone()), &is_res),
            _ => return None,
        };
        let first = arms.iter().find(|a| wrong(&a.pat))?;
        let shown = self.show(&st);
        let source = match &scrut.kind {
            ExprKind::Method { name, .. } => Some(format!("`.{name}()`")),
            ExprKind::Call { name, .. } => Some(format!("`{name}`")),
            _ => None,
        };
        let (msg, fix) = match kinds {
            Mixed::Result(..) => (
                format!(
                    "this value is a `{shown}`, not an `Option`, so it is never `Some` or `None`"
                ),
                "match it with `Ok(x) =>` and `Err(e) =>`, or turn it into an Option first with `.ok()`",
            ),
            Mixed::Option(_) => (
                format!("this value is an `{shown}`, not a `Result`, so it is never `Ok` or `Err`"),
                "match it with `Some(x) =>` and `None =>`, or turn it into a Result first with `.ok_or(error)`",
            ),
        };
        let mut d = Diag::error("E101", msg, first.pat_at).with_fix(fix);
        if let Some(src) = source {
            d = d.with_note(format!("{src} returns `{shown}`"));
        }
        // The rewrite, when it is certain: every arm is of the wrong kind, `_` or a
        // name, at most one arm of each wrong pattern, and an `Err` arm binds nothing
        // (`Err(e)` cannot become `None`, which has no `e`).
        let mut edits = vec![];
        let mut seen = (0, 0);
        let mut certain = true;
        for a in arms {
            match &a.pat {
                Pat::Wild | Pat::Bind(_) => {}
                Pat::Some(_) if matches!(kinds, Mixed::Result(..)) => {
                    seen.0 += 1;
                    edits.push(Edit::replace(a.pat_at, a.pat_at + "Some".len(), "Ok"));
                }
                Pat::None if matches!(kinds, Mixed::Result(..)) => {
                    seen.1 += 1;
                    edits.push(Edit::replace(a.pat_at, a.pat_end, "Err(_)"));
                }
                Pat::Ok(_) if matches!(kinds, Mixed::Option(_)) => {
                    seen.0 += 1;
                    edits.push(Edit::replace(a.pat_at, a.pat_at + "Ok".len(), "Some"));
                }
                Pat::Err(inner) if matches!(kinds, Mixed::Option(_)) => {
                    seen.1 += 1;
                    if !matches!(**inner, Pat::Wild) {
                        certain = false;
                    }
                    edits.push(Edit::replace(a.pat_at, a.pat_end, "None"));
                }
                _ => certain = false,
            }
        }
        if certain && seen.0 <= 1 && seen.1 <= 1 && !edits.is_empty() {
            let id = match kinds {
                Mixed::Result(..) => "result-patterns",
                Mixed::Option(_) => "option-patterns",
            };
            d = d.with_edit(id, edits);
        }
        self.error(d);
        Some(kinds)
    }

    /// An arm's pattern in a `match` that `option_result_mixup` reported: a pattern of
    /// the wrong kind binds what the right one would, and reports nothing more.
    fn mixed_pattern(&mut self, p: &Pat, kinds: &Mixed, at: Span) {
        match (p, kinds) {
            (Pat::Some(inner), Mixed::Result(a, _)) => self.pattern(inner, a, at),
            (Pat::None, Mixed::Result(..)) => {}
            (Pat::Ok(inner), Mixed::Option(a)) => self.pattern(inner, a, at),
            (Pat::Err(inner), Mixed::Option(_)) => self.pattern(inner, &Type::Unknown, at),
            (_, Mixed::Result(a, b)) => {
                let t = Type::Result(Box::new(a.clone()), Box::new(b.clone()));
                self.pattern(p, &t, at)
            }
            (_, Mixed::Option(a)) => self.pattern(p, &Type::Option(Box::new(a.clone())), at),
        }
    }

    fn pattern(&mut self, p: &Pat, t: &Type, at: Span) {
        match p {
            Pat::Wild => {}
            Pat::Bind(n) => self.declare(n, t.clone()),
            Pat::Int(_) => {
                self.coerce(t, &Type::Int, at, Ctx::Plain);
            }
            Pat::Str(_) => {
                self.coerce(t, &Type::Str, at, Ctx::Plain);
            }
            Pat::Bool(_) => {
                self.coerce(t, &Type::Bool, at, Ctx::Plain);
            }
            Pat::Ok(inner) | Pat::Err(inner) => {
                let (a, b) = match self.shallow(t) {
                    Type::Result(a, b) => (*a, *b),
                    _ => {
                        let (a, b) = (self.fresh(), self.fresh());
                        let r = Type::Result(Box::new(a.clone()), Box::new(b.clone()));
                        if !self.coerce(t, &r, at, Ctx::Plain) {
                            (Type::Unknown, Type::Unknown)
                        } else {
                            (a, b)
                        }
                    }
                };
                let sub = if matches!(p, Pat::Ok(_)) { a } else { b };
                self.pattern(inner, &sub, at);
            }
            Pat::Some(_) | Pat::None => {
                let a = match self.shallow(t) {
                    Type::Option(a) => *a,
                    _ => {
                        let a = self.fresh();
                        if self.coerce(t, &Type::Option(Box::new(a.clone())), at, Ctx::Plain) {
                            a
                        } else {
                            Type::Unknown
                        }
                    }
                };
                if let Pat::Some(inner) = p {
                    self.pattern(inner, &a, at);
                }
            }
            Pat::Variant(name, subs, vat) => {
                let Some((en, v)) = self.variants.get(name.as_str()).copied() else {
                    for s in subs {
                        self.pattern(s, &Type::Unknown, *vat);
                    }
                    return;
                };
                let args = match self.shallow(t) {
                    Type::Enum(n, args) if n == en.name => args,
                    _ => {
                        let args = self.type_args(&en.type_params, *vat, &en.name);
                        let et = Type::Enum(en.name.clone(), args.clone());
                        if !self.coerce(t, &et, *vat, Ctx::Plain) {
                            for s in subs {
                                self.pattern(s, &Type::Unknown, *vat);
                            }
                            return;
                        }
                        args
                    }
                };
                let inst = Self::inst_for(&en.type_params, &args);
                for (i, s) in subs.iter().enumerate() {
                    let ft = match v.fields.get(i) {
                        Some(f) => self.read_type(f, &inst, false),
                        None => Type::Unknown,
                    };
                    self.pattern(s, &ft, *vat);
                }
            }
            Pat::Or(alts, _) => {
                for a in alts {
                    self.pattern(a, t, at);
                }
            }
            Pat::Tuple(subs, tat) => {
                let ts = match self.shallow(t) {
                    Type::Tuple(ts) if ts.len() == subs.len() => ts,
                    Type::Unknown | Type::Never => vec![Type::Unknown; subs.len()],
                    _ => {
                        let ts: Vec<Type> = subs.iter().map(|_| self.fresh()).collect();
                        if !self.coerce(t, &Type::Tuple(ts.clone()), *tat, Ctx::Plain) {
                            vec![Type::Unknown; subs.len()]
                        } else {
                            ts
                        }
                    }
                };
                for (s, st) in subs.iter().zip(ts) {
                    self.pattern(s, &st, *tat);
                }
            }
        }
    }

    // ---------- expressions ----------

    fn expr(&mut self, e: &'p Expr, want: Want) -> Type {
        self.within.push((e.at, e.end));
        let t = self.expr_inner(e, want);
        self.within.pop();
        t
    }

    fn expr_inner(&mut self, e: &'p Expr, want: Want) -> Type {
        let t = match &e.kind {
            ExprKind::If {
                cond,
                then,
                els: Some(els),
            } => {
                self.expr(cond, Want::Check(Type::Bool));
                match want {
                    Want::Discard => {
                        let a = self.block(then, Want::Discard, e.at);
                        let b = self.block(els, Want::Discard, e.at);
                        if a == Type::Never && b == Type::Never {
                            Type::Never
                        } else {
                            Type::Unit
                        }
                    }
                    Want::Check(t) => {
                        let a = self.block(then, Want::Check(t.clone()), e.at);
                        let b = self.block(els, Want::Check(t.clone()), e.at);
                        if a == Type::Never && b == Type::Never {
                            Type::Never
                        } else {
                            t
                        }
                    }
                    Want::Infer => {
                        let a = self.block(then, Want::Infer, e.at);
                        if a == Type::Never {
                            self.block(els, Want::Infer, e.at)
                        } else {
                            self.block(els, Want::Check(a.clone()), e.at);
                            a
                        }
                    }
                }
            }
            ExprKind::If {
                cond,
                then,
                els: None,
            } => {
                self.expr(cond, Want::Check(Type::Bool));
                self.block(then, Want::Discard, e.at);
                if let Want::Check(t) = &want
                    && !self.unify(t, &Type::Unit)
                {
                    let shown = self.show(t);
                    self.error(
                        Diag::error("E101", format!("expected `{shown}`, found `Unit`"), e.at)
                            .with_note(
                                "an `if` without `else` has no value when its condition is false",
                            )
                            .with_fix("add an `else` branch that gives a value"),
                    );
                }
                Type::Unit
            }
            ExprKind::Match { scrut, arms } => {
                let st = self.expr(scrut, Want::Infer);
                let mut result: Option<Type> = match &want {
                    Want::Check(t) => Some(t.clone()),
                    _ => None,
                };
                let mut all_never = !arms.is_empty();
                let mixup = self.option_result_mixup(scrut, &st, arms);
                for arm in arms {
                    self.scopes.push(HashMap::new());
                    match &mixup {
                        Some(kinds) => self.mixed_pattern(&arm.pat, kinds, arm.at),
                        None => self.pattern(&arm.pat, &st, arm.at),
                    }
                    let w = match (&want, &result) {
                        (Want::Discard, _) => Want::Discard,
                        (_, Some(t)) => Want::Check(t.clone()),
                        (_, None) => Want::Infer,
                    };
                    let t = self.expr(&arm.body, w);
                    if t != Type::Never {
                        all_never = false;
                        if result.is_none() && !matches!(want, Want::Discard) {
                            result = Some(t);
                        }
                    }
                    self.scopes.pop();
                }
                if all_never {
                    Type::Never
                } else if matches!(want, Want::Discard) {
                    Type::Unit
                } else {
                    result.unwrap_or(Type::Never)
                }
            }
            ExprKind::Block(b) => self.block(b, want, e.at),
            ExprKind::Hole(name) => self.hole(e, name, &want),
            _ => {
                let hint = match &want {
                    Want::Check(t) => Some(t.clone()),
                    _ => None,
                };
                let t = self.synth(e, hint.as_ref());
                if let Some(h) = hint
                    && !self.coerce(&h, &t, e.at, Ctx::Plain)
                    && self.shallow(&h) == Type::Float
                    && self.shallow(&t) == Type::Int
                {
                    self.add_edit(to_float(e, true));
                }
                t
            }
        };
        if matches!(self.shallow(&t), Type::Fn(..) | Type::Var(_))
            || is_value_of_fn(e)
            || self.may_hold_fn(&t)
        {
            self.pending.push((key(e), t.clone(), false));
        }
        t
    }

    fn synth(&mut self, e: &'p Expr, hint: Option<&Type>) -> Type {
        let hint = hint.map(|h| self.shallow(h));
        match &e.kind {
            ExprKind::Hole(name) => {
                let want = match &hint {
                    Some(h) => Want::Check(h.clone()),
                    None => Want::Infer,
                };
                self.hole(e, name, &want)
            }
            ExprKind::Unit => Type::Unit,
            ExprKind::Int(_) => Type::Int,
            ExprKind::Float(_) => Type::Float,
            ExprKind::Bool(_) => Type::Bool,
            ExprKind::Str(pieces) => {
                for p in pieces {
                    if let StrPiece::Expr(x) = p {
                        self.expr(x, Want::Infer);
                    }
                }
                Type::Str
            }
            ExprKind::Tuple(items) => {
                let hints = match &hint {
                    Some(Type::Tuple(ts)) if ts.len() == items.len() => Some(ts.clone()),
                    _ => None,
                };
                let mut ts = vec![];
                for (i, item) in items.iter().enumerate() {
                    let w = match &hints {
                        Some(h) => Want::Check(h[i].clone()),
                        None => Want::Infer,
                    };
                    ts.push(self.expr(item, w));
                }
                // Each element was checked against its expected type already.
                Type::Tuple(hints.unwrap_or(ts))
            }
            ExprKind::Var(name) => self.var(name, e.at),
            ExprKind::List(items) => {
                let elem = match &hint {
                    Some(Type::List(t)) => (**t).clone(),
                    _ if items.is_empty() => self.fresh_empty(Empty::List),
                    _ => self.fresh(),
                };
                for i in items {
                    self.expr(i, Want::Check(elem.clone()));
                }
                Type::List(Box::new(elem))
            }
            ExprKind::StructLit { name, fields } => {
                let Some(d) = self.records.get(name.as_str()).copied() else {
                    for (_, v, _) in fields {
                        self.expr(v, Want::Infer);
                    }
                    return Type::Unknown;
                };
                let args = match &hint {
                    Some(Type::Record(n, a)) if n == name && a.len() == d.type_params.len() => {
                        a.clone()
                    }
                    _ => self.type_args(&d.type_params, e.at, name),
                };
                let inst = Self::inst_for(&d.type_params, &args);
                for (fname, value, _) in fields {
                    match d.fields.iter().find(|(n, _)| n == fname) {
                        Some((_, ft)) => {
                            let ctx = PinCtx {
                                what: format!("the type `{ft}` of field `{fname}` of `{name}`"),
                                skip_top: true,
                                exact: false,
                                targ: None,
                            };
                            let ft = self.read_type_pinned(ft, &inst, false, Some(&ctx));
                            self.expr(value, Want::Check(ft));
                        }
                        None => {
                            self.expr(value, Want::Infer);
                        }
                    }
                }
                Type::Record(name.clone(), args)
            }
            ExprKind::Call { name, args } => self.call(e, name, args, hint.as_ref()),
            ExprKind::Apply { callee, args } => {
                let ct = self.expr(callee, Want::Infer);
                self.apply(&ct, args, e.at, None)
            }
            ExprKind::Method {
                recv,
                name,
                args,
                name_at,
            } => self.method(recv, name, args, e.at, *name_at),
            ExprKind::Field {
                recv,
                name,
                name_at,
            } => {
                let rt = self.expr(recv, Want::Infer);
                self.field(&rt, name, e.at, *name_at)
            }
            ExprKind::Index { recv, index } => {
                let rt = self.expr(recv, Want::Infer);
                match self.shallow(&rt) {
                    Type::List(t) => {
                        self.expr(index, Want::Check(Type::Int));
                        *t
                    }
                    Type::Str => {
                        self.expr(index, Want::Check(Type::Int));
                        Type::Str
                    }
                    Type::Map(k, v, _) => {
                        self.expr(index, Want::Check(*k));
                        *v
                    }
                    Type::Var(_) | Type::Unknown | Type::Never => {
                        self.expr(index, Want::Infer);
                        Type::Unknown
                    }
                    other => {
                        self.expr(index, Want::Infer);
                        let shown = self.show(&other);
                        self.error(
                            Diag::error(
                                "E101",
                                format!("expected `List`, `Str` or `Map`, found `{shown}`"),
                                e.at,
                            )
                            .with_note(
                                "`x[i]` indexes a List or a Str by position, or a Map by key",
                            ),
                        );
                        Type::Unknown
                    }
                }
            }
            ExprKind::Unary { op, expr } => match op {
                UnOp::Not => {
                    self.expr(expr, Want::Check(Type::Bool));
                    Type::Bool
                }
                UnOp::Neg => {
                    let t = self.expr(expr, Want::Infer);
                    self.need(&t, Need::Arith, e.at, "`-`");
                    t
                }
            },
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, e.at),
            ExprKind::Try(inner) => self.try_(inner, e.at, hint.as_ref()),
            ExprKind::Lambda(l) => self.lambda(l, hint.as_ref()),
            ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Block(_) => {
                self.expr(e, Want::Infer)
            }
        }
    }

    fn var(&mut self, name: &str, at: Span) -> Type {
        if let Some(t) = self.local(name) {
            return t;
        }
        if name == "None" {
            let a = self.fresh();
            return Type::Option(Box::new(a));
        }
        if name == "result" {
            return self.result.clone().unwrap_or(Type::Unknown);
        }
        if let Some(f) = self.fns.get(name).copied() {
            let (ps, r, fx) = self.fn_sig(f, at, true);
            self.note_data_use(f, (at, 0));
            return Type::Fn(ps, Box::new(r), fx);
        }
        if let Some((en, v)) = self.variants.get(name).copied()
            && v.fields.is_empty()
        {
            let args = self.type_args(&en.type_params, at, &en.name);
            return Type::Enum(en.name.clone(), args);
        }
        Type::Unknown
    }

    /// Checks arguments against parameter types: values first, then function
    /// literals, so that a literal's parameters get the types the values fixed.
    fn args(&mut self, args: &'p [Expr], params: &[Type]) {
        for pass in [false, true] {
            for (i, a) in args.iter().enumerate() {
                if matches!(a.kind, ExprKind::Lambda(_)) != pass {
                    continue;
                }
                match params.get(i) {
                    Some(p) => self.expr(a, Want::Check(p.clone())),
                    None => self.expr(a, Want::Infer),
                };
            }
        }
    }

    fn call(&mut self, e: &'p Expr, name: &str, args: &'p [Expr], hint: Option<&Type>) -> Type {
        if let Some(t) = self.local(name) {
            return self.apply(&t, args, e.at, Some(key(e)));
        }
        if let Some((en, v)) = self.variants.get(name).copied() {
            let targs = match hint {
                Some(Type::Enum(n, a)) if *n == en.name && a.len() == en.type_params.len() => {
                    a.clone()
                }
                _ => self.type_args(&en.type_params, e.at, &en.name),
            };
            let inst = Self::inst_for(&en.type_params, &targs);
            let ps: Vec<Type> = v
                .fields
                .iter()
                .map(|f| {
                    let ctx = PinCtx {
                        what: format!("the type `{f}` in variant `{name}`"),
                        skip_top: true,
                        exact: false,
                        targ: None,
                    };
                    self.read_type_pinned(f, &inst, false, Some(&ctx))
                })
                .collect();
            self.args(args, &ps);
            return Type::Enum(en.name.clone(), targs);
        }
        if self.hashmap_type(name) {
            return self.new_map(args, hint, e.at, true);
        }
        // A user function shadows a built-in function of the same name.
        let in_std = self.current.is_some_and(|f| f.name.starts_with("std."));
        if let Some(b) = builtins::function(name).filter(|_| {
            (!self.fns.contains_key(name) || builtins::binds_to_intrinsic(name))
                && (in_std || !builtins::is_intrinsic(name))
        }) {
            if let Some(eff) = b.effect {
                self.add_label(eff);
            }
            return self.builtin(name, args, hint, e.at);
        }
        if let Some(f) = self.fns.get(name).copied() {
            let (ps, r, fx) = self.fn_sig(f, e.at, false);
            self.note_data_use(f, (e.at, e.end));
            self.args(args, &ps);
            self.include_fx(fx);
            return r;
        }
        self.args(args, &[]);
        Type::Unknown
    }

    /// Calls a function value of type `ct`.
    fn apply(&mut self, ct: &Type, args: &'p [Expr], at: Span, call_key: Option<usize>) -> Type {
        let ct = self.shallow(ct);
        let (ps, r, fx) = match ct {
            Type::Fn(ps, r, fx) => (ps, *r, fx),
            Type::Var(_) => {
                let ps: Vec<Type> = args.iter().map(|_| self.fresh()).collect();
                let r = self.fresh();
                let fx = self.new_fx(vec![]);
                let f = Type::Fn(ps.clone(), Box::new(r.clone()), fx);
                self.unify(&ct, &f);
                (ps, r, fx)
            }
            Type::Unknown | Type::Never => {
                self.args(args, &[]);
                return Type::Unknown;
            }
            other => {
                self.args(args, &[]);
                let shown = self.show(&other);
                self.error(
                    Diag::error("E103", format!("`{shown}` is not a function"), at)
                        .with_note("only function values can be called"),
                );
                if let Some(k) = call_key {
                    self.facts.callee.insert(k, vec![]);
                }
                return Type::Unknown;
            }
        };
        self.args(args, &ps);
        self.include_fx(fx);
        if let Some(k) = call_key {
            let f = Type::Fn(ps, Box::new(r.clone()), fx);
            self.pending.push((k, f, true));
        }
        r
    }

    /// Whether the type name `name` is `hashmap.HashMap` (RFC 0013 stage 2): the record that
    /// `std.hashmap` declares, so only a program that imports it can name the type. A program
    /// of one file cannot declare a name with a dot in it.
    fn hashmap_type(&self, name: &str) -> bool {
        name == HASHMAP && self.records.contains_key(HASHMAP)
    }

    /// `Map()`, or `hashmap.HashMap()` when `hashed`: an empty map, whose key and value types
    /// come from the hint or from later uses.
    fn new_map(&mut self, args: &'p [Expr], hint: Option<&Type>, at: Span, hashed: bool) -> Type {
        use Type::*;
        self.args(args, &[]);
        match hint {
            Some(Map(k, v, h)) if *h == hashed => Map(k.clone(), v.clone(), hashed),
            _ => {
                let k = self.fresh_empty(Empty::Map);
                if let Var(v) = k {
                    self.vars[v].bounds = vec![(Bound::Key, at, "map keys".into())];
                }
                let v = self.fresh_empty(Empty::Map);
                Map(Box::new(k), Box::new(v), hashed)
            }
        }
    }

    fn builtin(&mut self, name: &str, args: &'p [Expr], hint: Option<&Type>, at: Span) -> Type {
        use Type::*;
        let b = Box::new;
        // `Result<(Int, List<(Str, Str)>, Bytes), Str>`: what `__http_send` gives.
        let http_result = || {
            Result(
                b(Tuple(vec![Int, List(b(Tuple(vec![Str, Str]))), Bytes])),
                b(Str),
            )
        };
        match name {
            "print" | "eprint" => {
                self.args(args, &[]);
                Unit
            }
            "read_file" => {
                self.args(args, &[Str]);
                Result(b(Str), b(Str))
            }
            "write_file" => {
                self.args(args, &[Str, Str]);
                Result(b(Unit), b(Str))
            }
            "now_ms" => {
                self.args(args, &[]);
                Int
            }
            "env_var" => {
                self.args(args, &[Str]);
                Option(b(Str))
            }
            "args" => {
                self.args(args, &[]);
                List(b(Str))
            }
            "env_vars" => {
                self.args(args, &[]);
                Map(b(Str), b(Str), false)
            }
            "cwd" => {
                self.args(args, &[]);
                Str
            }
            "read_line" => {
                self.args(args, &[]);
                Option(b(Str))
            }
            "read_stdin" => {
                self.args(args, &[]);
                Result(b(Str), b(Str))
            }
            // `exit` never returns, so it fits where any value is expected.
            "exit" => {
                self.args(args, &[Int]);
                Never
            }
            "Bytes.from_list" => {
                self.args(args, &[List(b(Int))]);
                Bytes
            }
            "Set" => {
                self.args(args, &[]);
                match hint {
                    Some(Set(t)) => Set(t.clone()),
                    _ => {
                        let t = self.fresh_empty(Empty::Set);
                        if let Var(v) = t {
                            self.vars[v].bounds = vec![(Bound::Key, at, "set items".into())];
                        }
                        Set(b(t))
                    }
                }
            }
            "range" => {
                self.args(args, &[Int, Int]);
                List(b(Int))
            }
            "from_code" => {
                self.args(args, &[Int]);
                Str
            }
            "__r701" => {
                self.args(args, &[Str]);
                Unit
            }
            // The intrinsics of `std.regex` (RFC 0011, 5; 0.9.13).
            "__regex_new" => {
                self.args(args, &[Str]);
                Result(b(Record("std.regex.Regex".into(), vec![])), b(Str))
            }
            "__regex_escape" => {
                self.args(args, &[Str]);
                Str
            }
            "__regex_is_match" => {
                self.args(args, &[Record("std.regex.Regex".into(), vec![]), Str]);
                Bool
            }
            "__regex_find" => {
                self.args(args, &[Record("std.regex.Regex".into(), vec![]), Str]);
                Option(b(Tuple(vec![
                    Str,
                    Int,
                    Int,
                    List(b(Option(b(Str)))),
                    List(b(Tuple(vec![Str, Str]))),
                ])))
            }
            "__regex_find_all" => {
                self.args(args, &[Record("std.regex.Regex".into(), vec![]), Str]);
                List(b(Tuple(vec![
                    Str,
                    Int,
                    Int,
                    List(b(Option(b(Str)))),
                    List(b(Tuple(vec![Str, Str]))),
                ])))
            }
            "__regex_replace_all" => {
                self.args(args, &[Record("std.regex.Regex".into(), vec![]), Str, Str]);
                Str
            }
            "__regex_split" => {
                self.args(args, &[Record("std.regex.Regex".into(), vec![]), Str]);
                List(b(Str))
            }
            // The fast path of `std.json` (0.9.13).
            "__json_parse" => {
                self.args(args, &[Str]);
                Result(b(Enum("std.json.Value".into(), vec![])), b(Str))
            }
            "__json_write" => {
                self.args(args, &[Enum("std.json.Value".into(), vec![]), Int]);
                Option(b(Str))
            }
            // The intrinsics of `std.time` (RFC 0011, 6; 0.9.14).
            "__time_now" | "__time_monotonic" => {
                self.args(args, &[]);
                Int
            }
            "__time_sleep" => {
                self.args(args, &[Int]);
                Unit
            }
            "__time_local_zone" => {
                self.args(args, &[]);
                Str
            }
            "__time_days" => {
                self.args(args, &[Int, Int, Int]);
                Int
            }
            "__time_civil" => {
                self.args(args, &[Int]);
                Tuple(vec![Int, Int, Int])
            }
            "__time_check" => {
                self.args(args, &[Int, Int, Int, Int, Int, Int, Int]);
                Result(b(Unit), b(Str))
            }
            "__time_split" => {
                self.args(args, &[Int, Str]);
                Result(b(Tuple(vec![Int, Int, Int, Int, Int, Int, Int])), b(Str))
            }
            "__time_join" => {
                self.args(args, &[Int, Int, Int, Int, Int, Int, Int, Str]);
                Result(b(Int), b(Str))
            }
            "__time_format_rfc3339" => {
                self.args(args, &[Int]);
                Str
            }
            "__time_parse_rfc3339" => {
                self.args(args, &[Str]);
                Result(b(Int), b(Str))
            }
            // The intrinsics of `std.random` (RFC 0011, 9.5; 0.9.14).
            "__random_int" => {
                self.args(args, &[Int, Int]);
                Int
            }
            "__random_float" => {
                self.args(args, &[]);
                Float
            }
            "__random_bytes" => {
                self.args(args, &[Int]);
                Bytes
            }
            "__random_shuffle" => {
                self.args(args, &[Int]);
                List(b(Int))
            }
            "__random_pick" => {
                self.args(args, &[Int]);
                Int
            }
            "__random_uuid" => {
                self.args(args, &[]);
                Str
            }
            "__random_token" => {
                self.args(args, &[Int]);
                Str
            }
            "__random_seeded" => {
                self.args(args, &[Int]);
                Record("std.random.Rng".into(), vec![])
            }
            "__random_next_int" => {
                self.args(args, &[Record("std.random.Rng".into(), vec![]), Int, Int]);
                Tuple(vec![Int, Record("std.random.Rng".into(), vec![])])
            }
            "__random_next_float" => {
                self.args(args, &[Record("std.random.Rng".into(), vec![])]);
                Tuple(vec![Float, Record("std.random.Rng".into(), vec![])])
            }
            // The intrinsics of `std.hash` and `std.crypto` (RFC 0011, 9.5; 0.9.16).
            "__hash_sha256" | "__hash_sha512" | "__hash_legacy_sha1" => {
                self.args(args, &[Bytes]);
                Bytes
            }
            "__crypto_hmac_sha256" => {
                self.args(args, &[Bytes, Bytes]);
                Bytes
            }
            "__crypto_equal" => {
                self.args(args, &[Bytes, Bytes]);
                Bool
            }
            "__crypto_password_hash" => {
                self.args(args, &[Str]);
                Str
            }
            "__crypto_password_verify" => {
                self.args(args, &[Str, Str]);
                Bool
            }
            // The intrinsics of `std.url` and `std.http` (RFC 0011, 7.1 and 7.2; 0.9.19).
            "__url_parse" => {
                self.args(args, &[Str]);
                Result(
                    b(Tuple(vec![
                        Str,
                        Str,
                        Option(b(Int)),
                        Str,
                        Option(b(Str)),
                        Option(b(Str)),
                    ])),
                    b(Str),
                )
            }
            "__http_send" => {
                self.args(
                    args,
                    &[Str, Str, List(b(Tuple(vec![Str, Str]))), Bytes, Int],
                );
                http_result()
            }
            "__http_send_all" => {
                self.args(
                    args,
                    &[List(b(Tuple(vec![
                        Str,
                        Str,
                        List(b(Tuple(vec![Str, Str]))),
                        Bytes,
                        Int,
                    ])))],
                );
                List(b(http_result()))
            }
            // The server of `std.http` and the intrinsics of `std.tcp` (RFC 0011, 7.3 and 7.4;
            // 0.9.21).
            "__http_listen" => {
                let mut ps = vec![Str];
                ps.extend(std::iter::repeat_n(Int, 10));
                self.args(args, &ps);
                Result(b(Record("std.http.Server".into(), vec![])), b(Str))
            }
            "__http_next" => {
                self.args(args, &[Record("std.http.Server".into(), vec![])]);
                Result(
                    b(Option(b(Tuple(vec![
                        Int,
                        Str,
                        Str,
                        List(b(Tuple(vec![Str, Str]))),
                        Bytes,
                    ])))),
                    b(Str),
                )
            }
            "__http_reply" => {
                self.args(
                    args,
                    &[
                        Record("std.http.Server".into(), vec![]),
                        Int,
                        Int,
                        List(b(Tuple(vec![Str, Str]))),
                        Bytes,
                    ],
                );
                Result(b(Unit), b(Str))
            }
            "__tcp_connect" => {
                self.args(args, &[Str, Int, Bool, Int]);
                Result(b(Record("std.tcp.Conn".into(), vec![])), b(Str))
            }
            "__tcp_read" => {
                self.args(args, &[Record("std.tcp.Conn".into(), vec![]), Int, Int]);
                Result(b(Bytes), b(Str))
            }
            "__tcp_write" => {
                self.args(args, &[Record("std.tcp.Conn".into(), vec![]), Bytes, Int]);
                Result(b(Unit), b(Str))
            }
            "__tcp_close" => {
                self.args(args, &[Record("std.tcp.Conn".into(), vec![])]);
                Unit
            }
            "__tcp_listen" => {
                self.args(args, &[Str]);
                Result(b(Record("std.tcp.Listener".into(), vec![])), b(Str))
            }
            "__tcp_accept" => {
                self.args(args, &[Record("std.tcp.Listener".into(), vec![]), Int]);
                Result(b(Record("std.tcp.Conn".into(), vec![])), b(Str))
            }
            "__tcp_local_addr" => {
                self.args(args, &[Record("std.tcp.Listener".into(), vec![])]);
                Str
            }
            // The intrinsic of `std.proc` (RFC 0011, 8; 0.9.20).
            "__proc_run" => {
                self.args(
                    args,
                    &[
                        Str,
                        List(b(Str)),
                        List(b(Tuple(vec![Str, Str]))),
                        Bool,
                        Option(b(Str)),
                        Bytes,
                        Int,
                        Int,
                        List(b(Str)),
                    ],
                );
                Result(
                    b(Tuple(vec![Int, Option(b(Int)), Str, Str, Bool, Bool])),
                    b(Str),
                )
            }
            // The intrinsics of `std.fs` (RFC 0011, Appendix A).
            "__fs_read_bytes" => {
                self.args(args, &[Str]);
                Result(b(Bytes), b(Str))
            }
            "__fs_write_bytes" => {
                self.args(args, &[Str, Bytes]);
                Result(b(Unit), b(Str))
            }
            "__fs_append" | "__fs_rename" | "__fs_copy" => {
                self.args(args, &[Str, Str]);
                Result(b(Unit), b(Str))
            }
            "__fs_list" => {
                self.args(args, &[Str]);
                Result(b(List(b(Str))), b(Str))
            }
            "__fs_walk" => {
                self.args(args, &[Str]);
                Result(b(List(b(Result(b(Str), b(Str))))), b(Str))
            }
            "__fs_stat" => {
                self.args(args, &[Str]);
                Result(
                    b(Option(b(Tuple(vec![Bool, Bool, Bool, Int, Int])))),
                    b(Str),
                )
            }
            "__fs_exists" => {
                self.args(args, &[Str]);
                Bool
            }
            "__fs_make_dir" | "__fs_remove" | "__fs_remove_tree" => {
                self.args(args, &[Str]);
                Result(b(Unit), b(Str))
            }
            "__fs_temp_dir" => {
                self.args(args, &[]);
                Result(b(Str), b(Str))
            }
            "big" => {
                self.args(args, &[Int]);
                BigInt
            }
            "Heap" => {
                self.args(args, &[]);
                match hint {
                    Some(Heap(t)) => Heap(t.clone()),
                    _ => {
                        let t = self.fresh_empty(Empty::Heap);
                        if let Var(v) = t {
                            self.vars[v].bounds = vec![(Bound::Ord, at, "heap items".into())];
                        }
                        Heap(b(t))
                    }
                }
            }
            "min" | "max" => {
                let t = match args.first() {
                    Some(a) => self.expr(a, Want::Infer),
                    None => Unknown,
                };
                let t = if matches!(self.shallow(&t), Never) {
                    Unknown
                } else {
                    t
                };
                for a in args.iter().skip(1) {
                    self.expr(a, Want::Check(t.clone()));
                }
                self.need(&t, Need::Bound(Bound::Ord), at, format!("`{name}`"));
                t
            }
            "Ok" | "Err" | "Some" => {
                let (x, y) = match (name, hint) {
                    ("Some", Some(Option(x))) => ((**x).clone(), Unit),
                    ("Ok" | "Err", Some(Result(x, y))) => ((**x).clone(), (**y).clone()),
                    _ => (self.fresh(), self.fresh()),
                };
                let p = if name == "Err" { y.clone() } else { x.clone() };
                self.args(args, &[p]);
                match name {
                    "Some" => Option(b(x)),
                    _ => Result(b(x), b(y)),
                }
            }
            "Map" => self.new_map(args, hint, at, false),
            _ => {
                self.args(args, &[]);
                Unknown
            }
        }
    }

    fn binary(&mut self, op: BinOp, left: &'p Expr, right: &'p Expr, at: Span) -> Type {
        if matches!(op, BinOp::And | BinOp::Or) {
            self.expr(left, Want::Check(Type::Bool));
            self.expr(right, Want::Check(Type::Bool));
            return Type::Bool;
        }
        let lt = self.expr(left, Want::Infer);
        let t = if matches!(self.shallow(&lt), Type::Unknown | Type::Never) {
            self.expr(right, Want::Infer)
        } else {
            let rt = self.expr(right, Want::Infer);
            if !self.coerce(&lt, &rt, right.at, Ctx::Operand(op)) {
                // `x * 2` with a Float `x`: only an Int literal is certain to mean
                // a Float; for another Int, which side to convert is a choice.
                match (self.shallow(&lt), self.shallow(&rt)) {
                    (Type::Float, Type::Int) => self.add_edit(to_float(right, false)),
                    (Type::Int, Type::Float) => self.add_edit(to_float(left, false)),
                    _ => {}
                }
                // Reported once: the value of a mistaken operation is not known.
                return match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => Type::Unknown,
                    _ => Type::Bool,
                };
            }
            lt
        };
        let what = format!("`{}`", op.symbol());
        match op {
            BinOp::Eq | BinOp::Ne => {
                self.need(&t, Need::Bound(Bound::Eq), at, what);
                Type::Bool
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                self.need(&t, Need::Bound(Bound::Ord), at, what);
                Type::Bool
            }
            BinOp::Add => {
                self.need(&t, Need::Add, at, what);
                t
            }
            _ => {
                self.need(&t, Need::Arith, at, what);
                t
            }
        }
    }

    /// `inner?`. The type the context expects (`hint`) fixes an open `Ok` or `Some` type at
    /// once, so `let o: Order = json.decode(t)?` takes `T = Order` (RFC 0011, 4.1).
    fn try_(&mut self, inner: &'p Expr, at: Span, hint: Option<&Type>) -> Type {
        let t = self.expr(inner, Want::Infer);
        let (ok, err) = match self.shallow(&t) {
            Type::Result(a, b) => (*a, Some(*b)),
            Type::Option(a) => (*a, None),
            Type::Var(_) | Type::Unknown | Type::Never => return Type::Unknown,
            other => {
                let shown = self.show(&other);
                self.error(
                    Diag::error(
                        "E101",
                        format!("expected `Result` or `Option`, found `{shown}`"),
                        at,
                    )
                    .with_note("`?` takes the value out of an `Ok` or `Some`, and returns an `Err` or `None` early"),
                );
                return Type::Unknown;
            }
        };
        if let Some(h) = hint
            && matches!(self.shallow(&ok), Type::Var(_))
            && !matches!(self.shallow(h), Type::Var(_) | Type::Unknown | Type::Never)
        {
            self.unify(&ok, h);
        }
        let ret = match self.rets.last() {
            Some(Ret::Fn(Some(t)) | Ret::Lambda(t)) => t.clone(),
            _ => return ok,
        };
        let shown_t = self.show(&t);
        match (self.shallow(&ret), err) {
            (Type::Result(_, re), Some(e)) => {
                if !self.unify(&re, &e) {
                    let (want, found) = (self.show(&re), self.show(&e));
                    self.error(
                        Diag::error("E101", format!("expected `{want}`, found `{found}`"), at)
                            .with_note(format!("`?` returns the `Err` of this `{shown_t}` unchanged, so its error type must be `{want}`, the error type of the function"))
                            .with_fix(format!("convert the error to `{want}` first, as in `.map_err(fn(e) {{ ... }})?`")),
                    );
                }
            }
            (Type::Result(_, re), None) => {
                let want = self.show(&re);
                self.error(
                    Diag::error(
                        "E101",
                        format!("expected `Result<_, {want}>`, found `{shown_t}`"),
                        at,
                    )
                    .with_note(
                        "`?` on an Option returns `None`, but this function returns a Result",
                    )
                    .with_fix("turn the Option into a Result first: `.ok_or(error)?`"),
                );
            }
            (Type::Option(_), Some(_)) => {
                self.error(
                    Diag::error(
                        "E101",
                        format!("expected `Option<_>`, found `{shown_t}`"),
                        at,
                    )
                    .with_note(
                        "`?` on a Result returns its `Err`, but this function returns an Option",
                    )
                    .with_fix("turn the Result into an Option first: `.ok()?`"),
                );
            }
            (Type::Option(_), None) => {}
            (Type::Var(_), err) => {
                let a = self.fresh();
                let r = match err {
                    Some(e) => Type::Result(Box::new(a), Box::new(e)),
                    None => Type::Option(Box::new(a)),
                };
                self.unify(&ret, &r);
            }
            // Another return type is E007, reported by the checker.
            _ => {}
        }
        ok
    }

    fn lambda(&mut self, l: &'p std::sync::Arc<Lambda>, hint: Option<&Type>) -> Type {
        let (hps, hret) = match hint.map(|h| self.shallow(h)) {
            Some(Type::Fn(ps, r, _)) if ps.len() == l.params.len() => (Some(ps), Some(*r)),
            _ => (None, None),
        };
        self.scopes.push(HashMap::new());
        let own = self.own();
        let mut ps = vec![];
        for (i, p) in l.params.iter().enumerate() {
            let t = match &p.ty {
                Some(tr) => {
                    let ctx = PinCtx {
                        what: format!(
                            "the type `{tr}` of parameter `{}` of this function literal",
                            p.name
                        ),
                        skip_top: false,
                        exact: true,
                        targ: None,
                    };
                    let t = self.read_type_pinned(tr, &own, true, Some(&ctx));
                    if let Some(h) = &hps {
                        self.coerce(&h[i], &t, p.at, Ctx::Plain);
                    }
                    t
                }
                None => match &hps {
                    Some(h) => h[i].clone(),
                    None => self.fresh(),
                },
            };
            self.declare(&p.name, t.clone());
            ps.push(t);
        }
        // As for a named function, the body's result is a value given to the caller, so the
        // function types it holds may be pure where effects are allowed, never the other way
        // (E033, B6; F-17). The literal's own type reads the written type again, as a call of
        // a named function reads its signature: what its result meets later does not flow
        // back into the pins of the body.
        let (ret, out) = match &l.ret {
            Some(r) => {
                let ctx = PinCtx {
                    what: format!("the return type `{r}` of this function literal"),
                    skip_top: true,
                    exact: false,
                    targ: None,
                };
                let body = self.read_type_pinned(r, &own, true, Some(&ctx));
                let out = self.read_type(r, &own, false);
                (body, out)
            }
            None => {
                let r = match hret {
                    Some(r) => r,
                    None => self.fresh(),
                };
                (r.clone(), r)
            }
        };
        let loose = l.ret.is_none() && self.shallow(&ret) == Type::Unit;
        let fx = if l.uses.is_empty() {
            self.new_fx(vec![])
        } else {
            self.new_fx(l.uses.iter().map(|(u, _)| u.clone()))
        };
        let acc = if l.uses.is_empty() {
            fx
        } else {
            self.new_fx(vec![])
        };
        self.acc.push(acc);
        let inner = if l.uses.is_empty() {
            self.allowed.last().cloned().unwrap_or_default()
        } else {
            l.uses.iter().map(|(u, _)| u.clone()).collect()
        };
        self.allowed.push(inner);
        self.rets.push(if loose {
            Ret::LooseLambda
        } else {
            Ret::Lambda(ret.clone())
        });
        let want = if loose {
            Want::Discard
        } else {
            Want::Check(ret.clone())
        };
        self.block(&l.body, want, l.at);
        self.rets.pop();
        self.allowed.pop();
        self.acc.pop();
        self.scopes.pop();
        let t = Type::Fn(ps, Box::new(out), fx);
        self.lambda_types.push((l.at, t.clone()));
        t
    }

    fn field(&mut self, rt: &Type, name: &str, at: Span, name_at: Span) -> Type {
        match self.shallow(rt) {
            Type::Tuple(ts) => match name.parse::<usize>().ok().and_then(|i| ts.get(i)) {
                Some(t) => t.clone(),
                None => {
                    let n = ts.len();
                    self.error(
                        Diag::error(
                            "E005",
                            format!("a tuple of {n} values has no element `.{name}`"),
                            at,
                        )
                        .with_note(format!(
                            "the elements are `.0` to `.{}`",
                            n.saturating_sub(1)
                        )),
                    );
                    Type::Unknown
                }
            },
            Type::Record(n, args) => {
                let Some(d) = self.records.get(n.as_str()).copied() else {
                    return Type::Unknown;
                };
                match d.fields.iter().find(|(f, _)| f == name) {
                    Some((_, ft)) => {
                        let inst = Self::inst_for(&d.type_params, &args);
                        self.read_type(ft, &inst, false)
                    }
                    None => {
                        let mut diag =
                            Diag::error("E005", format!("type `{n}` has no field `{name}`"), at);
                        if let Some(s) = closest(name, d.fields.iter().map(|(f, _)| f.as_str())) {
                            let only =
                                closest_unique(name, d.fields.iter().map(|(f, _)| f.as_str()));
                            diag = diag
                                .with_fix(format!("did you mean `{s}`?"))
                                .with_rename(name_at, name, only);
                        } else {
                            let fields: Vec<String> =
                                d.fields.iter().map(|(f, _)| format!("`{f}`")).collect();
                            diag = diag.with_note(format!("its fields are {}", fields.join(", ")));
                        }
                        self.error(diag);
                        Type::Unknown
                    }
                }
            }
            Type::Var(_) | Type::Unknown | Type::Never => Type::Unknown,
            other => {
                let shown = self.show(&other);
                let mut d = Diag::error("E005", format!("`{shown}` has no field `{name}`"), at);
                if builtins::method_arity(name).is_some() {
                    d = d.with_fix(format!("`{name}` is a method: write `.{name}()`"));
                }
                self.error(d);
                Type::Unknown
            }
        }
    }

    fn method(
        &mut self,
        recv: &'p Expr,
        name: &str,
        args: &'p [Expr],
        at: Span,
        name_at: Span,
    ) -> Type {
        let rt = self.expr(recv, Want::Infer);
        if !builtins::method_takes(name, args.len()) {
            // E015 or E002, reported by the checker; for E015, the std functions it may mean.
            if builtins::method_arity(name).is_none()
                && !matches!(
                    self.shallow(&rt),
                    Type::Var(_) | Type::Unknown | Type::Never
                )
            {
                let shown = self.show(&rt);
                let found: Vec<(String, bool)> = std_functions()
                    .iter()
                    .filter(|(_, f, t, n)| f == name && *t == shown && *n == args.len() + 1)
                    .map(|(m, f, _, _)| {
                        let full = format!("std.{m}.{f}");
                        (m.to_string(), self.fns.contains_key(full.as_str()))
                    })
                    .collect();
                if !found.is_empty() {
                    self.facts.std_calls.insert(at, found);
                }
            }
            self.args(args, &[]);
            return Type::Unknown;
        }
        if name == "to_str" {
            return Type::Str;
        }
        let r = self.shallow(&rt);
        if matches!(r, Type::Var(_) | Type::Unknown | Type::Never) {
            self.args(args, &[]);
            return Type::Unknown;
        }
        let Some((ps, ret, needs)) = self.method_sig(&r, name) else {
            self.args(args, &[]);
            let shown = self.show(&r);
            let mut d = Diag::error("E104", format!("`{shown}` has no method `.{name}()`"), at);
            let names = methods_of(&r);
            // The same question asked of the other one of Option and Result.
            let twin = match (&r, name) {
                (Type::Option(_), "is_ok") => Some("is_some"),
                (Type::Option(_), "is_err") => Some("is_none"),
                (Type::Result(..), "is_some") => Some("is_ok"),
                (Type::Result(..), "is_none") => Some("is_err"),
                (Type::Option(_), "or_err") => Some("ok_or"),
                (Type::Result(..), "ok_or") => Some("or_err"),
                _ => None,
            };
            if let Some(s) = twin.or_else(|| closest(name, names.iter().copied())) {
                let only = twin.or_else(|| closest_unique(name, names.iter().copied()));
                d = d
                    .with_fix(format!("did you mean `.{s}()`?"))
                    .with_rename(name_at, name, only);
            } else if names.len() > 1 {
                let list: Vec<String> = names.iter().map(|m| format!("`.{m}()`")).collect();
                d = d.with_note(format!("the methods of `{shown}` are {}", list.join(", ")));
            } else {
                d = d.with_note(format!("`{shown}` has only `.to_str()`"));
            }
            self.error(d);
            return Type::Unknown;
        };
        // A method whose number of arguments depends on the type (`insert`).
        if ps.len() != args.len() {
            self.args(args, &[]);
            let shown = self.show(&r);
            self.error(Diag::error(
                "E002",
                format!(
                    "`.{name}()` on a `{shown}` takes {} argument(s), but {} were given",
                    ps.len(),
                    args.len()
                ),
                at,
            ));
            return Type::Unknown;
        }
        if name == "sum"
            && let Type::List(t) = &r
            && let Some(&span) = self.within.last()
        {
            self.sums.push((span, (**t).clone()));
        }
        // `.sum_by(f)` of an empty list is `0.0` when `f` gives Floats.
        if name == "sum_by"
            && let Some(&span) = self.within.last()
        {
            self.sums.push((span, ret.clone()));
        }
        self.args(args, &ps);
        for p in &ps {
            if let Type::Fn(_, _, fx) = p {
                self.include_fx(*fx);
            }
        }
        for (t, need) in needs {
            self.need(&t, need, at, format!("`.{name}()`"));
        }
        ret
    }

    /// The parameter types, result type and needs of a built-in method, or None if
    /// the receiver's type has no such method.
    fn method_sig(&mut self, recv: &Type, name: &str) -> Option<MethodSig> {
        use Type::*;
        let b = Box::new;
        let none = |ps: Vec<Type>, r: Type| Some((ps, r, vec![]));
        match recv {
            Str => match name {
                "len" | "code" => none(vec![], Int),
                "is_empty" | "is_digit" | "is_alpha" | "is_space" => none(vec![], Bool),
                "upper" | "lower" | "trim" | "reverse" => none(vec![], Str),
                "contains" | "starts_with" | "ends_with" => none(vec![Str], Bool),
                "index_of" => none(vec![Str], Option(b(Int))),
                "slice" => none(vec![Int, Int], Str),
                "replace" => none(vec![Str, Str], Str),
                "repeat" => none(vec![Int], Str),
                "split" => none(vec![Str], List(b(Str))),
                "words" | "lines" | "chars" => none(vec![], List(b(Str))),
                "parse_int" => none(vec![], Result(b(Int), b(Str))),
                "parse_big" => none(vec![], Result(b(BigInt), b(Str))),
                "slice_from" => none(vec![Int], Str),
                "split_once" => none(vec![Str], Option(b(Tuple(vec![Str, Str])))),
                "parse_float" => none(vec![], Result(b(Float), b(Str))),
                "trim_start" | "trim_end" => none(vec![], Str),
                "strip_prefix" | "strip_suffix" => none(vec![Str], Option(b(Str))),
                "pad_start" | "pad_end" => none(vec![Int, Str], Str),
                "bytes" => none(vec![], Bytes),
                _ => None,
            },
            Bytes => match name {
                "len" => none(vec![], Int),
                "is_empty" => none(vec![], Bool),
                "get" => none(vec![Int], Option(b(Int))),
                "slice" => none(vec![Int, Int], Bytes),
                "utf8" => none(vec![], Result(b(Str), b(Str))),
                _ => None,
            },
            Set(t) => {
                let t = (**t).clone();
                let st = Set(b(t.clone()));
                match name {
                    "len" => none(vec![], Int),
                    "is_empty" => none(vec![], Bool),
                    "contains" => none(vec![t.clone()], Bool),
                    "insert" => none(vec![t], Unit),
                    "remove" => none(vec![t], Bool),
                    "union" | "intersection" | "difference" => none(vec![st.clone()], st),
                    "to_list" => none(vec![], List(b(t))),
                    _ => None,
                }
            }
            BigInt => match name {
                "to_int" => none(vec![], Option(b(Int))),
                _ => None,
            },
            Heap(t) => {
                let t = (**t).clone();
                match name {
                    "len" => none(vec![], Int),
                    "is_empty" => none(vec![], Bool),
                    "push" => none(vec![t], Unit),
                    "pop" | "peek" => none(vec![], Option(b(t))),
                    _ => None,
                }
            }
            Int => match name {
                "abs" | "to_int" => none(vec![], Int),
                "to_float" => none(vec![], Float),
                "pow" => none(vec![Int], Int),
                "clamp" => none(vec![Int, Int], Int),
                _ => None,
            },
            Float => match name {
                "abs" | "to_float" | "floor" | "ceil" | "round" | "sqrt" | "ln" | "exp" | "sin"
                | "cos" => none(vec![], Float),
                "to_int" => none(vec![], Int),
                "pow" => none(vec![Float], Float),
                "fixed" => none(vec![Int], Str),
                _ => None,
            },
            List(t) => {
                let t = (**t).clone();
                let lt = List(b(t.clone()));
                match name {
                    "len" => none(vec![], Int),
                    "is_empty" => none(vec![], Bool),
                    "get" => none(vec![Int], Option(b(t))),
                    "first" | "last" | "pop" => none(vec![], Option(b(t))),
                    "contains" => Some((vec![t.clone()], Bool, vec![(t, Need::Bound(Bound::Eq))])),
                    "index_of" => Some((
                        vec![t.clone()],
                        Option(b(Int)),
                        vec![(t, Need::Bound(Bound::Eq))],
                    )),
                    "slice" => none(vec![Int, Int], lt),
                    "slice_from" => none(vec![Int], lt),
                    "min" | "max" => Some((
                        vec![],
                        Option(b(t.clone())),
                        vec![(t, Need::Bound(Bound::Ord))],
                    )),
                    "reverse" => none(vec![], lt),
                    "sort" => Some((vec![], lt, vec![(t, Need::Sortable)])),
                    "sum" => Some((vec![], t.clone(), vec![(t, Need::Num)])),
                    "join" => none(vec![Str], Str),
                    "push" => none(vec![t], Unit),
                    "insert" => none(vec![Int, t], Unit),
                    "remove" => none(vec![Int], t),
                    "map" => {
                        let u = self.fresh();
                        let f = self.fn_type(vec![t], u.clone());
                        none(vec![f], List(b(u)))
                    }
                    "filter" => {
                        let f = self.fn_type(vec![t], Bool);
                        none(vec![f], lt)
                    }
                    "any" | "all" => {
                        let f = self.fn_type(vec![t], Bool);
                        none(vec![f], Bool)
                    }
                    "find" => {
                        let f = self.fn_type(vec![t.clone()], Bool);
                        none(vec![f], Option(b(t)))
                    }
                    "count" => {
                        let f = self.fn_type(vec![t], Bool);
                        none(vec![f], Int)
                    }
                    "fold" => {
                        let a = self.fresh();
                        let f = self.fn_type(vec![a.clone(), t], a.clone());
                        none(vec![a.clone(), f], a)
                    }
                    "sort_by" => {
                        let k = self.fresh();
                        let f = self.fn_type(vec![t], k.clone());
                        Some((vec![f], lt, vec![(k, Need::Sortable)]))
                    }
                    "zip" => {
                        let u = self.fresh();
                        none(vec![List(b(u.clone()))], List(b(Tuple(vec![t, u]))))
                    }
                    "enumerate" => none(vec![], List(b(Tuple(vec![Int, t])))),
                    "take" | "drop" => none(vec![Int], lt),
                    "chunks" | "windows" => none(vec![Int], List(b(lt))),
                    "unique" => Some((vec![], lt, vec![(t, Need::Bound(Bound::Eq))])),
                    "concat" => {
                        // Only a list of lists has it.
                        let u = match self.shallow(&t) {
                            List(u) => *u,
                            Var(_) => {
                                let u = self.fresh();
                                self.unify(&t, &List(b(u.clone())));
                                u
                            }
                            _ => return None,
                        };
                        none(vec![], List(b(u)))
                    }
                    "flat_map" => {
                        let u = self.fresh();
                        let f = self.fn_type(vec![t], List(b(u.clone())));
                        none(vec![f], List(b(u)))
                    }
                    "filter_map" => {
                        let u = self.fresh();
                        let f = self.fn_type(vec![t], Option(b(u.clone())));
                        none(vec![f], List(b(u)))
                    }
                    "group_by" => {
                        let k = self.fresh();
                        let f = self.fn_type(vec![t], k.clone());
                        Some((
                            vec![f],
                            Map(b(k.clone()), b(lt), false),
                            vec![(k, Need::Bound(Bound::Key))],
                        ))
                    }
                    "sum_by" => {
                        let n = self.fresh();
                        let f = self.fn_type(vec![t], n.clone());
                        Some((vec![f], n.clone(), vec![(n, Need::Num)]))
                    }
                    _ => None,
                }
            }
            Map(k, v, hashed) => {
                let (k, v, hashed) = ((**k).clone(), (**v).clone(), *hashed);
                match name {
                    // `hashmap.HashMap.to_map()`: the same entries in a sorted `Map`.
                    "to_map" if hashed => none(vec![], Map(b(k), b(v), false)),
                    "len" => none(vec![], Int),
                    "is_empty" => none(vec![], Bool),
                    "get" => none(vec![k], Option(b(v))),
                    "get_or" => none(vec![k, v.clone()], v),
                    "contains" => none(vec![k], Bool),
                    "keys" => none(vec![], List(b(k))),
                    "values" => none(vec![], List(b(v.clone()))),
                    "entries" => none(vec![], List(b(Tuple(vec![k.clone(), v])))),
                    "insert" => none(vec![k, v], Unit),
                    "remove" => none(vec![k], Option(b(v))),
                    _ => None,
                }
            }
            Option(t) => {
                let t = (**t).clone();
                match name {
                    "is_some" | "is_none" => none(vec![], Bool),
                    "unwrap_or" => none(vec![t.clone()], t),
                    "ok_or" => {
                        let e = self.fresh();
                        none(vec![e.clone()], Result(b(t), b(e)))
                    }
                    "map" => {
                        let u = self.fresh();
                        let f = self.fn_type(vec![t], u.clone());
                        none(vec![f], Option(b(u)))
                    }
                    "and_then" => {
                        let u = self.fresh();
                        let ou = Option(b(u));
                        let f = self.fn_type(vec![t], ou.clone());
                        none(vec![f], ou)
                    }
                    "or_else" => {
                        let ot = Option(b(t));
                        let f = self.fn_type(vec![], ot.clone());
                        none(vec![f], ot)
                    }
                    _ => None,
                }
            }
            Result(t, e) => {
                let (t, e) = ((**t).clone(), (**e).clone());
                match name {
                    "is_ok" | "is_err" => none(vec![], Bool),
                    "unwrap_or" => none(vec![t.clone()], t),
                    "ok" => none(vec![], Option(b(t))),
                    "or_err" => {
                        let g = self.fresh();
                        none(vec![g.clone()], Result(b(t), b(g)))
                    }
                    "map" => {
                        let u = self.fresh();
                        let f = self.fn_type(vec![t], u.clone());
                        none(vec![f], Result(b(u), b(e)))
                    }
                    "and_then" => {
                        let u = self.fresh();
                        let ru = Result(b(u), b(e));
                        let f = self.fn_type(vec![t], ru.clone());
                        none(vec![f], ru)
                    }
                    "map_err" => {
                        let g = self.fresh();
                        let f = self.fn_type(vec![e], g.clone());
                        none(vec![f], Result(b(t), b(g)))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn fn_type(&mut self, ps: Vec<Type>, r: Type) -> Type {
        let fx = self.new_fx(vec![]);
        Type::Fn(ps, Box::new(r), fx)
    }
}

/// The signatures of the built-in method `name`, one for each type that has it, as
/// `Str.split_once(Str) -> Option<(Str, Str)>`, for MCP `lookup`. The receiver's own type
/// parameters are `T` (`K` and `V` for a Map, `T` and `E` for a Result), and the method's
/// are `U`, `A`, `G` and on, in the order they appear.
pub fn method_signatures(name: &str) -> Vec<String> {
    use Type::*;
    let p = |n: &str| Param(n.to_string());
    let receivers = [
        Str,
        Int,
        Float,
        BigInt,
        List(Box::new(p("T"))),
        Map(Box::new(p("K")), Box::new(p("V")), false),
        Heap(Box::new(p("T"))),
        Set(Box::new(p("T"))),
        Bytes,
        Option(Box::new(p("T"))),
        Result(Box::new(p("T")), Box::new(p("E"))),
    ];
    let prog = Program::default();
    let mut out = vec![];
    for r in receivers {
        let mut t = Infer::new(&prog);
        let shown = t.show(&r);
        if name == "to_str" {
            out.push(format!("{shown}.to_str() -> Str"));
            continue;
        }
        let Some((ps, ret, _)) = t.method_sig(&r, name) else {
            continue;
        };
        // Name the method's own type variables in the order they appear.
        let mut names: Vec<usize> = vec![];
        fn vars(t: &Type, out: &mut Vec<usize>) {
            match t {
                Type::Var(v) if !out.contains(v) => out.push(*v),
                Type::List(a) | Type::Heap(a) | Type::Set(a) | Type::Option(a) => vars(a, out),
                Type::Map(a, b, _) | Type::Result(a, b) => {
                    vars(a, out);
                    vars(b, out);
                }
                Type::Tuple(ts) | Type::Record(_, ts) | Type::Enum(_, ts) => {
                    ts.iter().for_each(|t| vars(t, out))
                }
                Type::Fn(ps, r, _) => {
                    ps.iter().for_each(|t| vars(t, out));
                    vars(r, out);
                }
                _ => {}
            }
        }
        for x in ps.iter().chain(std::iter::once(&ret)) {
            vars(x, &mut names);
        }
        const LETTERS: [&str; 4] = ["U", "A", "G", "W"];
        for (k, v) in names.iter().enumerate() {
            t.vars[*v].val = Some(Param(LETTERS.get(k).unwrap_or(&"X").to_string()));
        }
        let params: Vec<String> = ps.iter().map(|x| t.show(x)).collect();
        out.push(format!(
            "{shown}.{name}({}) -> {}",
            params.join(", "),
            t.show(&ret)
        ));
    }
    out
}

/// The built-in methods each type has, for "did you mean".
fn methods_of(t: &Type) -> &'static [&'static str] {
    match t {
        Type::Str => &[
            "len",
            "is_empty",
            "upper",
            "lower",
            "trim",
            "contains",
            "starts_with",
            "ends_with",
            "index_of",
            "slice",
            "replace",
            "repeat",
            "split",
            "words",
            "lines",
            "chars",
            "reverse",
            "is_digit",
            "is_alpha",
            "is_space",
            "code",
            "parse_int",
            "parse_big",
            "slice_from",
            "split_once",
            "parse_float",
            "trim_start",
            "trim_end",
            "strip_prefix",
            "strip_suffix",
            "pad_start",
            "pad_end",
            "bytes",
            "to_str",
        ],
        Type::Int => &["abs", "to_float", "to_int", "pow", "clamp", "to_str"],
        Type::Bytes => &["len", "is_empty", "get", "slice", "utf8", "to_str"],
        Type::Set(_) => &[
            "len",
            "is_empty",
            "contains",
            "insert",
            "remove",
            "union",
            "intersection",
            "difference",
            "to_list",
            "to_str",
        ],
        Type::BigInt => &["to_int", "to_str"],
        Type::Heap(_) => &["len", "is_empty", "push", "pop", "peek", "to_str"],
        Type::Float => &[
            "abs", "to_float", "to_int", "floor", "ceil", "round", "sqrt", "pow", "ln", "exp",
            "sin", "cos", "fixed", "to_str",
        ],
        Type::List(_) => &[
            "len",
            "is_empty",
            "get",
            "first",
            "last",
            "contains",
            "index_of",
            "slice",
            "reverse",
            "sort",
            "sum",
            "join",
            "map",
            "filter",
            "fold",
            "any",
            "all",
            "find",
            "count",
            "sort_by",
            "push",
            "pop",
            "insert",
            "remove",
            "slice_from",
            "min",
            "max",
            "zip",
            "enumerate",
            "take",
            "drop",
            "chunks",
            "windows",
            "unique",
            "concat",
            "flat_map",
            "filter_map",
            "group_by",
            "sum_by",
            "to_str",
        ],
        Type::Map(_, _, false) => &[
            "len", "is_empty", "get", "get_or", "contains", "keys", "values", "entries", "insert",
            "remove", "to_str",
        ],
        Type::Map(_, _, true) => &[
            "len", "is_empty", "get", "get_or", "contains", "keys", "values", "entries", "insert",
            "remove", "to_map", "to_str",
        ],
        Type::Option(_) => &[
            "is_some",
            "is_none",
            "unwrap_or",
            "map",
            "and_then",
            "ok_or",
            "or_else",
            "to_str",
        ],
        Type::Result(..) => &[
            "is_ok",
            "is_err",
            "unwrap_or",
            "map",
            "and_then",
            "map_err",
            "ok",
            "or_err",
            "to_str",
        ],
        _ => &["to_str"],
    }
}

/// Expressions that the effect checker may ask about even when their type is
/// not a function, so that it does not warn about them.
fn is_value_of_fn(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Var(_) | ExprKind::Index { .. } | ExprKind::Field { .. } | ExprKind::Apply { .. }
    )
}

fn stmt_at(s: &Stmt) -> Option<Span> {
    match s {
        Stmt::LetPat { at, .. }
        | Stmt::Let { at, .. }
        | Stmt::Assign { at, .. }
        | Stmt::Return { at, .. }
        | Stmt::For { at, .. }
        | Stmt::Expect { at, .. }
        | Stmt::Break { at }
        | Stmt::Continue { at } => Some(*at),
        Stmt::While { cond, .. } => Some(cond.at),
        Stmt::Expr(e) | Stmt::Discard(e) => Some(e.at),
    }
}

/// Whether a `break` in this loop body leaves this loop (not an inner one).
fn has_break(b: &Block) -> bool {
    b.iter().any(|s| match s {
        Stmt::Break { .. } => true,
        Stmt::While { cond, .. } => expr_has_break(cond),
        Stmt::For { iter, .. } => expr_has_break(iter),
        Stmt::Let { value, .. } | Stmt::LetPat { value, .. } => expr_has_break(value),
        Stmt::Assign { target, value, .. } => expr_has_break(target) || expr_has_break(value),
        Stmt::Return { value, .. } => value.as_ref().is_some_and(expr_has_break),
        Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => expr_has_break(expr),
        Stmt::Continue { .. } => false,
    })
}

fn expr_has_break(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If { cond, then, els } => {
            expr_has_break(cond) || has_break(then) || els.as_ref().is_some_and(has_break)
        }
        ExprKind::Match { scrut, arms } => {
            expr_has_break(scrut) || arms.iter().any(|a| expr_has_break(&a.body))
        }
        ExprKind::Block(b) => has_break(b),
        _ => false,
    }
}

/// The edit that makes the Int expression `e` a Float: `2` to `2.0`, and, when
/// `any` is set, `n` to `n.to_float()` for an expression that `.method()` can follow
/// without parentheses.
fn to_float(e: &Expr, any: bool) -> Option<(&'static str, Edit)> {
    match &e.kind {
        ExprKind::Int(n) if *n >= 0 => Some((
            "float-literal",
            Edit::replace(e.at, e.end, format!("{n}.0")),
        )),
        ExprKind::Var(_)
        | ExprKind::Call { .. }
        | ExprKind::Method { .. }
        | ExprKind::Index { .. }
        | ExprKind::Apply { .. }
            if any =>
        {
            Some(("to-float", Edit::insert(e.end, ".to_float()")))
        }
        ExprKind::Field { name, .. } if any && !name.starts_with(|c: char| c.is_ascii_digit()) => {
            Some(("to-float", Edit::insert(e.end, ".to_float()")))
        }
        _ => None,
    }
}

// ---------- typed holes (E031) ----------

/// How well a name in scope fits a hole.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// Its type is the expected type.
    Exact,
    /// It can give a value of the expected type: a field, an element, the value in an
    /// `Option` or `Result`, or the result of a call.
    Produces,
    Other,
}

impl Fit {
    fn name(self) -> &'static str {
        match self {
            Fit::Exact => "exact",
            Fit::Produces => "produces",
            Fit::Other => "other",
        }
    }
}

/// At most this many suggestions are listed for a hole.
const HOLE_SUGGESTIONS: usize = 5;
/// At most this many names in scope are shown in the text form.
const HOLE_NAMES_SHOWN: usize = 8;

fn hole_text(name: &str) -> String {
    if name.is_empty() {
        "_".into()
    } else {
        format!("?{name}")
    }
}

impl<'p> Infer<'p> {
    /// A hole where a value goes: it has the expected type, or a fresh one that
    /// inference may fix later. It is reported when the declaration ends.
    fn hole(&mut self, e: &Expr, name: &str, want: &Want) -> Type {
        let (ty, used) = match want {
            Want::Check(t) => (t.clone(), true),
            Want::Infer => (self.fresh(), true),
            Want::Discard => (Type::Unit, false),
        };
        let mut scope: Vec<(String, Type)> = vec![];
        if let Some(r) = &self.result {
            scope.push(("result".into(), r.clone()));
        }
        for s in self.scopes.iter().rev() {
            let mut names: Vec<(&String, &Type)> = s.iter().collect();
            names.sort_by(|a, b| a.0.cmp(b.0));
            for (n, t) in names {
                // `let _ = x` binds no name that code can use, and `_` is itself a hole;
                // nor can the hidden item of `for (a, b) in ...` be written (erratum E46).
                if n == "_" || n.starts_with('$') || n.starts_with('?') {
                    continue;
                }
                if !scope.iter().any(|(m, _)| m == n) {
                    scope.push((n.clone(), t.clone()));
                }
            }
        }
        self.holes.push(HoleSite {
            name: name.to_string(),
            at: e.at,
            end: e.end,
            ty: ty.clone(),
            used,
            scope,
            effects: self.allowed.last().cloned().unwrap_or_default(),
        });
        ty
    }

    fn is_open(&self, t: &Type) -> bool {
        matches!(self.shallow(t), Type::Var(_) | Type::Unknown | Type::Never)
    }

    /// True if a value of type `t` fits where `want` is expected.
    fn fits(&mut self, t: &Type, want: &Type) -> bool {
        !self.is_open(t) && !self.is_open(want) && self.probe(t, want)
    }

    /// Reports every hole of the declaration (E031). Nothing it learns while looking
    /// for candidates stays: inference variables are put back as they were.
    fn report_holes(&mut self) {
        let holes = std::mem::take(&mut self.holes);
        if holes.is_empty() {
            return;
        }
        let (vars, fxs) = (self.vars.clone(), self.fxs.clone());
        for h in holes {
            let d = self.hole_diag(&h);
            self.vars.clone_from(&vars);
            self.fxs.clone_from(&fxs);
            self.error(d);
        }
    }

    fn hole_diag(&mut self, h: &HoleSite) -> Diag {
        let expected = self.resolve(&h.ty);
        let open = self.is_open(&expected);
        let shown = self.show(&expected);
        let params: Vec<&str> = self
            .current
            .map(|f| f.params.iter().map(|p| p.name.as_str()).collect())
            .unwrap_or_default();
        // (name, type, kind, fit), and the candidate expressions of the exact type.
        let mut names: Vec<(String, String, &'static str, Fit)> = vec![];
        let (mut exact, mut fields, mut calls): (Vec<String>, Vec<String>, Vec<String>) =
            (vec![], vec![], vec![]);
        for (n, t) in &h.scope {
            let t = self.resolve(t);
            let kind = if n == "result" && self.result.is_some() {
                "result"
            } else if params.contains(&n.as_str()) {
                "parameter"
            } else {
                "variable"
            };
            let mut fit = Fit::Other;
            if !open && h.used {
                if self.fits(&t, &expected) {
                    fit = Fit::Exact;
                    exact.push(n.clone());
                } else {
                    fit = self.produces(n, &t, &expected, h, &mut fields, &mut calls);
                }
            }
            names.push((n.clone(), self.show(&t), kind, fit));
        }
        // Functions that return the expected type, with a call when every argument
        // can be filled from the names in scope.
        if !open && h.used {
            let mut fns: Vec<&'p FnDecl> = self.fns.values().copied().collect();
            fns.sort_by_key(|f| f.at);
            for f in fns {
                if f.name == "main" || self.current.is_some_and(|c| std::ptr::eq(c, f)) {
                    continue;
                }
                // A private function of another module is never offered (RFC 0009,
                // 8.7). The loader names a function `x` of module `m` as `m.x`.
                let module_of = |n: &str| n.rsplit_once('.').map(|(m, _)| m.to_string());
                let here = self.current.and_then(|c| module_of(&c.name));
                if !f.is_pub && module_of(&f.name).is_some() && module_of(&f.name) != here {
                    continue;
                }
                let (ps, r, fx) = self.fn_sig(f, h.at, false);
                if !self.fits(&r, &expected) {
                    continue;
                }
                let ty = self.show(&Type::Fn(ps.clone(), Box::new(r.clone()), fx));
                let effects_ok = f
                    .uses
                    .iter()
                    .all(|(u, _)| !builtins::is_effect_var(u) && h.effects.contains(u));
                if effects_ok && let Some(args) = self.fill_args(&ps, &r, &expected, h) {
                    calls.push(format!("{}({})", f.name, args.join(", ")));
                }
                names.push((f.name.clone(), ty, "function", Fit::Produces));
            }
        }
        names.sort_by_key(|n| n.3);
        let mut candidates: Vec<String> = vec![];
        for c in exact.into_iter().chain(fields).chain(calls) {
            if !candidates.contains(&c) {
                candidates.push(c);
            }
        }
        let suggestions: Vec<&String> = candidates.iter().take(HOLE_SUGGESTIONS).collect();

        let hole = hole_text(&h.name);
        let msg = if !h.used {
            format!("hole `{hole}`: code is missing here; its value is not used")
        } else if open {
            format!("hole `{hole}`: a value is missing here; nothing fixes its type yet")
        } else {
            format!("hole `{hole}` needs a value of type `{shown}`")
        };
        let effects = if h.effects.is_empty() {
            "effects allowed here: none (this code is pure)".to_string()
        } else {
            format!("effects allowed here: {}", h.effects.join(", "))
        };
        let mut shown_names: Vec<String> = names
            .iter()
            .take(HOLE_NAMES_SHOWN)
            .map(|(n, t, _, _)| format!("`{n}: {t}`"))
            .collect();
        if names.len() > HOLE_NAMES_SHOWN {
            shown_names.push(format!("and {} more", names.len() - HOLE_NAMES_SHOWN));
        }
        let scope_note = if names.is_empty() {
            "nothing is in scope here".to_string()
        } else {
            format!("in scope, best fit first: {}", shown_names.join(", "))
        };
        let fix = match suggestions.as_slice() {
            [] if !h.used => "write the missing statement, or remove the hole".to_string(),
            [] if open => "replace it with an expression".to_string(),
            [] => format!("replace it with an expression of type `{shown}`"),
            [one] => format!("fill it with `{one}`"),
            many => {
                let list: Vec<String> = many.iter().map(|s| format!("`{s}`")).collect();
                format!("fill it with one of {}", list.join(", "))
            }
        };
        let json_list = |xs: &[&String]| -> String {
            let items: Vec<String> = xs.iter().map(|x| json_str(x)).collect();
            format!("[{}]", items.join(","))
        };
        let in_scope: Vec<String> = names
            .iter()
            .map(|(n, t, k, f)| {
                format!(
                    "{{\"name\":{},\"type\":{},\"kind\":\"{k}\",\"match\":\"{}\"}}",
                    json_str(n),
                    json_str(t),
                    f.name()
                )
            })
            .collect();
        let effect_refs: Vec<&String> = h.effects.iter().collect();
        let json = format!(
            "{{\"name\":{},\"expected_type\":{},\"value_used\":{},\"effects\":{},\"in_scope\":[{}],\"suggestions\":{},\"candidates\":{}}}",
            if h.name.is_empty() {
                "null".to_string()
            } else {
                json_str(&h.name)
            },
            if open || !h.used {
                "null".to_string()
            } else {
                json_str(&shown)
            },
            h.used,
            json_list(&effect_refs),
            in_scope.join(","),
            json_list(&suggestions),
            candidates.len()
        );
        let mut d = Diag::error("E031", msg, h.at)
            .with_note(effects)
            .with_note(scope_note)
            .with_note("a program with a hole does not run")
            .with_fix(fix)
            .with_extra("hole", json);
        d.set_span(h.at, h.end);
        if let [only] = candidates.as_slice() {
            d = d.with_edit("fill-hole", vec![Edit::replace(h.at, h.end, only.clone())]);
        }
        d
    }

    /// How the name `n` of type `t` can give a value of the expected type. Fields and
    /// calls of the exact type are added to the candidates.
    fn produces(
        &mut self,
        n: &str,
        t: &Type,
        expected: &Type,
        h: &HoleSite,
        fields: &mut Vec<String>,
        calls: &mut Vec<String>,
    ) -> Fit {
        let mut fit = Fit::Other;
        match t {
            Type::Record(rn, args) => {
                if let Some(d) = self.records.get(rn.as_str()).copied() {
                    let inst = Self::inst_for(&d.type_params, args);
                    for (f, ft) in &d.fields {
                        let ft = self.read_type(ft, &inst, false);
                        if self.fits(&ft, expected) {
                            fields.push(format!("{n}.{f}"));
                            fit = Fit::Produces;
                        }
                    }
                }
            }
            Type::Tuple(ts) => {
                for (i, et) in ts.iter().enumerate() {
                    if self.fits(et, expected) {
                        fields.push(format!("{n}.{i}"));
                        fit = Fit::Produces;
                    }
                }
            }
            Type::Option(inner) | Type::Result(inner, _) | Type::List(inner)
                if self.fits(inner, expected) =>
            {
                fit = Fit::Produces;
            }
            Type::Map(_, v, _) if self.fits(v, expected) => fit = Fit::Produces,
            Type::Fn(ps, r, fx) if self.fits(r, expected) => {
                fit = Fit::Produces;
                let fx = self.effects(*fx);
                if fx.iter().all(|e| h.effects.contains(e))
                    && let Some(args) = self.fill_args(ps, r, expected, h)
                {
                    calls.push(format!("{n}({})", args.join(", ")));
                }
            }
            _ => {}
        }
        fit
    }

    /// Arguments for a call with parameter types `ps` and result `r`, each a name in
    /// scope of exactly the parameter's type, once the result is the expected type.
    fn fill_args(
        &mut self,
        ps: &[Type],
        r: &Type,
        expected: &Type,
        h: &HoleSite,
    ) -> Option<Vec<String>> {
        let (vars, fxs) = (self.vars.clone(), self.fxs.clone());
        let mut args = vec![];
        let mut ok = self.unify(r, expected);
        for p in ps {
            if !ok {
                break;
            }
            let found = h.scope.iter().find_map(|(n, t)| {
                let fit = !self.is_open(t) && !self.is_open(p) && self.probe(t, p);
                fit.then(|| (n.clone(), t.clone()))
            });
            match found {
                Some((n, t)) => {
                    self.unify(&t, p);
                    args.push(n);
                }
                None => ok = false,
            }
        }
        self.vars = vars;
        self.fxs = fxs;
        ok.then_some(args)
    }
}
