//! Static checks that run before any code: names, arity, mutability, types named in
//! signatures, `match` exhaustiveness, loops, and the effect system (`uses`),
//! including effect variables and the effects carried by function values.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::builtins::{self, is_effect_var};

/// What other languages call `.len()`, for E015's "did you mean".
const LENGTH_NAMES: &[&str] = &["length", "size"];
use crate::diag::{Diag, Edit, closest, closest_unique};
use crate::types::{Bound, Facts, key};

/// Checks a program. `facts` are what the type checker (`types.rs`) learned about
/// the effects of function values, which this checker uses where the syntax alone
/// cannot tell them.
pub fn check<'p>(prog: &'p Program, facts: &'p Facts) -> Vec<Diag> {
    let mut c = Checker {
        in_std: false,
        facts,
        tparams: vec![],
        fns: HashMap::new(),
        types: HashMap::new(),
        enums: HashMap::new(),
        variants: HashMap::new(),
        diags: vec![],
        lambda_fx: HashMap::new(),
        shorthand: HashSet::new(),
    };
    c.program(prog);
    // An "unused effect" warning is misleading while there are errors: a
    // missing `uses` in a callee makes the caller's `uses` look unneeded.
    if c.diags.iter().any(|d| d.is_error()) {
        c.diags.retain(|d| d.code != "W001");
    }
    c.diags
}

/// E015's fix for `x.f(args)` when standard modules have a function `f` whose first
/// parameter has `x`'s type (`types::Facts::std_calls`; bench/cost/ANALYSIS.md, L5): "`f` is
/// a function of `std.regex`, not a method: call `regex.find_all(re, text)`". With one such
/// module, imported, an edit rewrites the call (`call-std-function`); only when the text
/// between `x` and the arguments is exactly `.f(`, so that the edit is certain. A module that
/// is not imported gets the advice only, since the `import` goes in the call's own module.
fn std_call_fix(
    d: Diag,
    found: &[(String, bool)],
    recv: &Expr,
    name: &str,
    args: &[Expr],
    name_at: Span,
    end: Span,
) -> Diag {
    let shown = |e: &Expr| match &e.kind {
        ExprKind::Var(v) => v.clone(),
        ExprKind::Int(n) => n.to_string(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Str(p) if p.len() == 1 && matches!(&p[0], StrPiece::Lit(s) if s.len() <= 20) => {
            match &p[0] {
                StrPiece::Lit(s) => format!("{s:?}"),
                StrPiece::Expr(_) => "...".to_string(),
            }
        }
        _ => "...".to_string(),
    };
    let call = |m: &str| {
        let mut parts = vec![shown(recv)];
        parts.extend(args.iter().map(shown));
        format!("`{m}.{name}({})`", parts.join(", "))
    };
    // The imported modules first.
    let mut found = found.to_vec();
    found.sort_by_key(|(_, imported)| !imported);
    let modules: Vec<String> = found.iter().map(|(m, _)| format!("`std.{m}`")).collect();
    let calls: Vec<String> = found
        .iter()
        .map(|(m, imported)| {
            if *imported {
                call(m)
            } else {
                format!("{} (after `import std.{m}`)", call(m))
            }
        })
        .collect();
    let what = format!(
        "`{name}` is a function of {}, not a method",
        modules.join(" and of ")
    );
    let d = d.with_fix(format!("{what}: call {}", calls.join(", or ")));
    // The edit: for the one imported module that has the function.
    let imported: Vec<&(String, bool)> = found.iter().filter(|(_, i)| *i).collect();
    if imported.len() != 1 {
        return d;
    }
    let (m, imported) = imported[0];
    let exact = recv.end + 1 == name_at
        && args
            .first()
            .is_none_or(|a| a.at == name_at + name.len() + 1);
    let simple = matches!(
        recv.kind,
        ExprKind::Var(_)
            | ExprKind::Field { .. }
            | ExprKind::Index { .. }
            | ExprKind::Call { .. }
            | ExprKind::Method { .. }
            | ExprKind::Apply { .. }
    );
    if !exact || !simple || !imported {
        return d;
    }
    let mut edits = vec![Edit::insert(recv.at, format!("{m}.{name}("))];
    match args.first() {
        Some(a) => edits.push(Edit::replace(recv.end, a.at, ", ")),
        None => edits.push(Edit::replace(recv.end, end, ")")),
    }
    d.with_edit("call-std-function", edits)
}

struct Checker<'p> {
    facts: &'p Facts,
    /// True in a function of the standard library, the only place that may call an
    /// intrinsic (`builtins::is_intrinsic`).
    in_std: bool,
    /// The type parameters of the declaration being checked.
    tparams: Vec<String>,
    fns: HashMap<&'p str, &'p FnDecl>,
    types: HashMap<&'p str, &'p TypeDecl>,
    enums: HashMap<&'p str, &'p EnumDecl>,
    variants: HashMap<&'p str, (&'p EnumDecl, &'p Variant)>,
    diags: Vec<Diag>,
    /// The effects inferred for each function literal written without `uses`.
    lambda_fx: HashMap<usize, Vec<String>>,
    /// Where `R { name }` uses a field name as a variable.
    shorthand: HashSet<Span>,
}

/// What the checker knows about a local variable.
#[derive(Clone)]
struct Local {
    mutable: bool,
    /// For a function value whose effects are known: those effects.
    fx: Option<Vec<String>>,
    /// For a function value whose number of parameters is known: that number.
    arity: Option<usize>,
    /// For a `List` of function values with a known type: that function type.
    elem: Option<TypeRef>,
    /// For a function value with a written function type: that type.
    fn_ty: Option<TypeRef>,
    /// For a variable declared with a plain `let`: where the `let` is, so E004 can
    /// offer the edit to `let mut`.
    let_at: Option<Span>,
}

/// What we know while checking one function, function literal or test body.
struct Ctx<'p> {
    /// "fn `main`" or "test \"adds\"", for messages.
    owner: String,
    declared: Vec<String>,
    used: HashSet<String>,
    reported: HashSet<String>,
    scopes: Vec<HashMap<String, Local>>,
    /// Scopes below this index belong to the code around a function literal:
    /// the literal sees copies of those variables and cannot change them.
    captured: usize,
    in_contract: bool,
    allow_result: bool,
    in_test: bool,
    in_lambda: bool,
    /// A function literal without `uses`: its effects are inferred, not declared.
    infer: bool,
    loops: usize,
    ret: Option<&'p TypeRef>,
    /// Where E003's edit adds an effect: the offset, and whether `uses` must be
    /// written too. None where no edit is certain, as in a function literal.
    uses_insert: Option<(Span, bool)>,
    /// Set just before checking a loop body, whose last line's value is thrown away.
    tail_dropped: bool,
}

impl<'p> Ctx<'p> {
    fn new(owner: String, declared: Vec<String>, ret: Option<&'p TypeRef>, in_test: bool) -> Self {
        Ctx {
            owner,
            declared,
            used: HashSet::new(),
            reported: HashSet::new(),
            scopes: vec![HashMap::new()],
            captured: 0,
            in_contract: false,
            allow_result: false,
            in_test,
            in_lambda: false,
            infer: false,
            loops: 0,
            ret,
            uses_insert: None,
            tail_dropped: false,
        }
    }

    fn local(&self, name: &str) -> Option<(usize, &Local)> {
        self.scopes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, s)| s.get(name).map(|l| (i, l)))
    }

    fn lookup(&self, name: &str) -> Option<bool> {
        self.local(name).map(|(_, l)| l.mutable)
    }

    fn declare(&mut self, name: &str, mutable: bool, fx: Option<Vec<String>>) {
        self.scopes.last_mut().unwrap().insert(
            name.to_string(),
            Local {
                mutable,
                fx,
                arity: None,
                elem: None,
                fn_ty: None,
                let_at: None,
            },
        );
    }

    /// Records what is known about a variable of type `t`.
    fn set_type(&mut self, name: &str, t: &TypeRef) {
        if let Some(l) = self.scopes.last_mut().unwrap().get_mut(name) {
            l.arity = fn_arity(t);
            l.fn_ty = t.is_fn().then(|| t.clone());
            l.elem = (t.name == "List")
                .then(|| t.args.first().filter(|e| e.is_fn()).cloned())
                .flatten();
        }
    }

    fn set_arity(&mut self, name: &str, arity: Option<usize>) {
        if let Some(l) = self.scopes.last_mut().unwrap().get_mut(name) {
            l.arity = arity;
        }
    }

    fn visible(&self) -> Vec<String> {
        self.scopes.iter().flat_map(|s| s.keys().cloned()).collect()
    }
}

fn uses_fix(owner: &str, declared: &[String], effect: &str) -> String {
    if declared.is_empty() {
        format!("add `uses {effect}` to the signature of {owner}")
    } else {
        format!(
            "change `uses {}` to `uses {}, {effect}` in {owner}",
            declared.join(", "),
            declared.join(", ")
        )
    }
}

/// Where to add an effect to a `uses` clause: after its last effect, or, with no
/// clause, after the parameters or return type. A return type that is a function type
/// would take the new `uses` as its own, so then there is no certain place.
fn uses_insert(uses: &[(String, Span)], at: Span, ret: Option<&TypeRef>) -> Option<(Span, bool)> {
    match uses.last() {
        Some((name, s)) => Some((s + name.len(), false)),
        None if ret.is_some_and(|r| r.is_fn()) => None,
        None => Some((at, true)),
    }
}

fn names(uses: &[(String, Span)]) -> Vec<String> {
    uses.iter().map(|(u, _)| u.clone()).collect()
}

impl<'p> Checker<'p> {
    fn program(&mut self, prog: &'p Program) {
        let mut seen_tests = HashSet::new();
        for t in &prog.types {
            if builtins::TYPES.iter().any(|(n, _)| *n == t.name) || t.name == "Fn" {
                self.diags.push(Diag::error(
                    "E011",
                    format!("`{}` is a built-in type and cannot be redefined", t.name),
                    t.at,
                ));
            } else if self.types.insert(&t.name, t).is_some() {
                self.diags.push(Diag::error(
                    "E011",
                    format!("type `{}` is defined twice", t.name),
                    t.at,
                ));
            }
        }
        for en in &prog.enums {
            if builtins::TYPES.iter().any(|(n, _)| *n == en.name)
                || en.name == "Fn"
                || self.types.contains_key(en.name.as_str())
                || self.enums.insert(&en.name, en).is_some()
            {
                self.diags.push(Diag::error(
                    "E011",
                    format!("type `{}` is defined twice", en.name),
                    en.at,
                ));
            }
            if en.variants.is_empty() {
                self.diags.push(
                    Diag::error("E026", format!("enum `{}` has no variants", en.name), en.at)
                        .with_fix("add at least one variant, as in `enum Color { Red, Green }`"),
                );
            }
            for v in &en.variants {
                let builtin = matches!(v.name.as_str(), "Ok" | "Err" | "Some" | "None");
                // A variant of an imported module is named `module.Variant` (RFC 0009).
                if !crate::interp::short(&v.name).starts_with(|c: char| c.is_uppercase()) {
                    // The first character, not the first byte: a name may start with `û`.
                    let mut cs = v.name.chars();
                    let cap: String = match cs.next() {
                        Some(c) => c.to_uppercase().chain(cs).collect(),
                        None => String::new(),
                    };
                    self.diags.push(
                        Diag::error(
                            "E027",
                            format!("variant `{}` must start with an uppercase letter", v.name),
                            v.at,
                        )
                        .with_note("in a pattern, a lowercase name binds a variable, so this variant could never be matched")
                        .with_fix(format!("rename it `{cap}`")),
                    );
                } else if builtin || builtins::function(&v.name).is_some() {
                    self.diags.push(Diag::error(
                        "E011",
                        format!("`{}` is built in and cannot be a variant name", v.name),
                        v.at,
                    ));
                } else if let Some((other, _)) = self.variants.get(v.name.as_str()) {
                    self.diags.push(
                        Diag::error(
                            "E011",
                            format!(
                                "variant `{}` is already defined in enum `{}`",
                                v.name, other.name
                            ),
                            v.at,
                        )
                        .with_fix("variant names are global: give each variant its own name"),
                    );
                } else {
                    self.variants.insert(&v.name, (en, v));
                }
            }
        }
        for f in &prog.fns {
            // A user function may shadow a built-in function of the same name, but not
            // the constructors of the built-in types (`Ok`, `Err`, `Some`, `Map`, `Heap`).
            if builtins::is_constructor(&f.name) {
                self.diags.push(
                    Diag::error(
                        "E011",
                        format!(
                            "`{}` is a built-in function and cannot be redefined",
                            f.name
                        ),
                        f.at,
                    )
                    .with_fix("choose another name"),
                );
            } else if self.variants.contains_key(f.name.as_str()) {
                self.diags.push(Diag::error(
                    "E011",
                    format!("`{}` is already the name of an enum variant", f.name),
                    f.at,
                ));
            } else if self.fns.insert(&f.name, f).is_some() {
                self.diags.push(
                    Diag::error(
                        "E011",
                        format!("function `{}` is defined twice", f.name),
                        f.at,
                    )
                    .with_fix("Drics has no overloading: give each function its own name"),
                );
            }
        }
        for t in &prog.tests {
            if !seen_tests.insert(&t.name) {
                self.diags.push(Diag::error(
                    "E011",
                    format!("{} is defined twice", t.label()),
                    t.at,
                ));
            }
        }

        for t in &prog.types {
            self.type_params(&t.type_params);
            let mut fields = HashSet::new();
            for (name, ty) in &t.fields {
                if !fields.insert(name) {
                    self.diags.push(Diag::error(
                        "E011",
                        format!("field `{name}` appears twice in type `{}`", t.name),
                        ty.at,
                    ));
                }
                self.check_type(ty);
                self.no_effect_vars(ty);
            }
        }
        for en in &prog.enums {
            self.type_params(&en.type_params);
            for v in &en.variants {
                for ty in &v.fields {
                    self.check_type(ty);
                    self.no_effect_vars(ty);
                }
            }
        }

        for f in &prog.fns {
            self.function(f);
        }
        for t in &prog.tests {
            self.test(t);
        }
    }

    fn check_type(&mut self, t: &TypeRef) {
        if self.tparams.contains(&t.name) {
            if !t.args.is_empty() {
                self.diags.push(Diag::error(
                    "E106",
                    format!(
                        "wrong number of type arguments for `{}`: a type parameter takes none",
                        t.name
                    ),
                    t.at,
                ));
            }
            return;
        }
        if t.name == "Tuple" {
            for a in &t.args {
                self.check_type(a);
            }
            return;
        }
        if t.is_fn() {
            for a in &t.args {
                self.check_type(a);
            }
            for u in &t.uses {
                if !is_effect_var(u) && !builtins::EFFECTS.iter().any(|(e, _)| e == u) {
                    self.diags
                        .push(Diag::error("E010", format!("unknown effect `{u}`"), t.at));
                }
            }
            return;
        }
        if t.name == "Fn" {
            self.diags.push(
                Diag::error("E012", "`Fn` needs its parameter types", t.at)
                    .with_fix("write it like `Fn(Int) -> Int`"),
            );
            return;
        }
        // A type parameter as a key needs the bound `Key`, which the type checker checks (E105).
        if (t.name == "Map" || t.name == crate::types::HASHMAP)
            && let Some(k) = t.args.first()
            && !matches!(k.name.as_str(), "Int" | "Str" | "Bool" | "BigInt")
            && !self.tparams.contains(&k.name)
        {
            self.diags.push(
                Diag::error(
                    "E028",
                    format!("map keys must be Int, Str, Bool or BigInt, not `{k}`"),
                    k.at,
                )
                .with_fix("use a Str or Int key, such as the value's name or id"),
            );
        }
        if let Some((_, n)) = builtins::TYPES.iter().find(|(name, _)| *name == t.name) {
            if t.args.len() != *n {
                let example = match t.name.as_str() {
                    "List" => "List<Int>",
                    "Option" => "Option<Str>",
                    "Result" => "Result<Int, Str>",
                    "Map" => "Map<Str, Int>",
                    "Heap" => "Heap<Int>",
                    other => other,
                };
                self.diags.push(
                    Diag::error(
                        "E012",
                        format!(
                            "`{}` takes {n} type argument(s), but {} were given",
                            t.name,
                            t.args.len()
                        ),
                        t.at,
                    )
                    .with_fix(format!("write it like `{example}`")),
                );
            }
        } else if let Some(n) = self
            .types
            .get(t.name.as_str())
            .map(|d| d.type_params.len())
            .or_else(|| self.enums.get(t.name.as_str()).map(|d| d.type_params.len()))
        {
            if n == 0 && !t.args.is_empty() {
                self.diags.push(Diag::error(
                    "E012",
                    format!("type `{}` does not take type arguments", t.name),
                    t.at,
                ));
            } else if n != t.args.len() {
                self.diags.push(
                    Diag::error(
                        "E106",
                        format!(
                            "wrong number of type arguments for `{}`: it takes {n}, but {} were given",
                            t.name,
                            t.args.len()
                        ),
                        t.at,
                    )
                    .with_fix(format!("write it like `{}`", example_args(&t.name, n))),
                );
            }
        } else {
            let candidates: Vec<&str> = builtins::TYPES
                .iter()
                .map(|(n, _)| *n)
                .chain(self.types.keys().copied())
                .chain(self.enums.keys().copied())
                .collect();
            let mut d = Diag::error("E005", format!("unknown type `{}`", t.name), t.at);
            if let Some(s) = closest(&t.name, candidates.iter().copied()) {
                d = d.with_fix(format!("did you mean `{s}`?")).with_rename(
                    t.at,
                    &t.name,
                    closest_unique(&t.name, candidates.iter().copied()),
                );
            } else if matches!(t.name.as_str(), "String" | "string" | "str") {
                d = d.with_fix("Drics's string type is `Str`").with_rename(
                    t.at,
                    &t.name,
                    Some("Str"),
                );
            } else if matches!(t.name.as_str(), "i64" | "i32" | "int" | "usize") {
                d = d.with_fix("Drics's integer type is `Int`").with_rename(
                    t.at,
                    &t.name,
                    Some("Int"),
                );
            } else if matches!(t.name.as_str(), "Dict" | "HashMap" | "dict") {
                d = d.with_fix("Drics's map type is `Map<K, V>`");
            }
            self.diags.push(d);
        }
        for a in &t.args {
            self.check_type(a);
        }
    }

    /// Record fields and enum variants hold values that outlive any one call, so
    /// their function types can only name concrete effects.
    fn no_effect_vars(&mut self, t: &TypeRef) {
        for u in &t.uses {
            if is_effect_var(u) {
                self.diags.push(
                    Diag::error(
                        "E023",
                        format!("effect variable `{u}` can only be used in a function's signature"),
                        t.at,
                    )
                    .with_fix("name the effects here, such as `uses Io`"),
                );
            }
        }
        for a in &t.args {
            self.no_effect_vars(a);
        }
    }

    /// Checks a `uses` list. `vars_ok` lists the effect variables that may appear.
    fn check_uses(&mut self, uses: &[(String, Span)], vars_ok: &[String]) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for (u, at) in uses {
            let known = builtins::EFFECTS.iter().any(|(e, _)| e == u);
            if !known && !(is_effect_var(u) && vars_ok.contains(u)) {
                let names: Vec<&str> = builtins::EFFECTS.iter().map(|(e, _)| *e).collect();
                let mut d = Diag::error("E010", format!("unknown effect `{u}`"), *at)
                    .with_note(format!("the effects are {}", names.join(", ")));
                d = match closest(u, names.iter().copied()) {
                    Some(s) => d.with_fix(format!("did you mean `{s}`?")),
                    None if is_effect_var(u) => d.with_note(
                        "a lowercase name is an effect variable, which must also appear in the `uses` of a parameter's function type",
                    ),
                    None => d.with_fix("remove it"),
                };
                self.diags.push(d);
            } else if out.contains(u) {
                self.diags.push(Diag::warning(
                    "W002",
                    format!("effect `{u}` is listed twice"),
                    *at,
                ));
            } else {
                out.push(u.clone());
            }
        }
        out
    }

    fn reserved(&mut self, name: &str, at: Span) {
        if name == "result" {
            self.diags.push(
                Diag::error(
                    "E022",
                    "`result` cannot be a variable name: it is reserved for `ensures`, where it names the function's return value",
                    at,
                )
                .with_fix("choose another name, such as `res` or `out`"),
            );
        }
    }

    /// E032: the value of a call that does nothing else is thrown away, as in
    /// `rows.reverse()` on a line of its own, which makes a new list and changes nothing.
    /// It was warning W007 until 0.9.1; W007 is retired and stays reserved.
    fn result_dropped(&mut self, e: &'p Expr, cx: &Ctx<'p>) {
        match &e.kind {
            ExprKind::Method {
                recv, name, args, ..
            } => {
                if builtins::method_arity(name).is_none()
                    || builtins::MUTATING_METHODS.contains(&name.as_str())
                {
                    return;
                }
                // `xs.map(fn(x) { print(x) })` is run for its effects.
                if let Some((_, i)) = builtins::FN_METHODS.iter().find(|(m, _)| m == name) {
                    match args.get(*i).and_then(|a| self.fx_of(a, cx)) {
                        Some(fx) if fx.is_empty() => {}
                        _ => return,
                    }
                }
                let mut d = Diag::error(
                    "E032",
                    format!(
                        "the result of `.{name}()` is thrown away: it returns a new value and changes nothing"
                    ),
                    e.at,
                );
                let dots = if args.is_empty() { "" } else { "..." };
                // Methods whose result has the receiver's type, so assigning it back
                // is what the line meant.
                const SAME_TYPE: &[&str] = &[
                    "reverse", "sort", "sort_by", "filter", "trim", "upper", "lower", "replace",
                    "slice",
                ];
                match &recv.kind {
                    ExprKind::Var(v) if SAME_TYPE.contains(&name.as_str()) => {
                        d = d.with_fix(format!("assign it: `{v} = {v}.{name}({dots})`"));
                        match cx.local(v) {
                            Some((depth, l)) if depth >= cx.captured => {
                                let mut edits = vec![];
                                if !l.mutable {
                                    match l.let_at {
                                        Some(at) => edits.push(Edit::insert(at + 3, " mut")),
                                        None => return self.diags.push(d),
                                    }
                                }
                                edits.push(Edit::insert(e.at, format!("{v} = ")));
                                d = d.with_edit("assign-result", edits);
                            }
                            _ => {}
                        }
                    }
                    _ => {
                        d = d.with_fix(format!(
                            "use the result, as in `let x = ....{name}({dots})`, or remove the line"
                        ));
                    }
                }
                self.diags.push(d);
            }
            ExprKind::Call { name, .. } if cx.lookup(name).is_none() => {
                let Some(f) = self.fns.get(name.as_str()) else {
                    return;
                };
                if !f.uses.is_empty() || f.ret.as_ref().is_none_or(|r| r.name == "Unit") {
                    return;
                }
                self.diags.push(
                    Diag::error(
                        "E032",
                        format!("the result of `{name}` is thrown away: a function without `uses` only returns a value"),
                        e.at,
                    )
                    .with_fix(format!("use the result, as in `let x = {name}(...)`, or remove the line")),
                );
            }
            _ => {}
        }
    }

    /// For E022 on `let result = ...` as statement `i` of `b`: the edit that renames
    /// it, and every use after it in the block, to `res` (or `out`). There is none when
    /// that is not certain: when the new name is already used there, when `result` is
    /// bound again by something the edit cannot rename, or when a use is a
    /// `R { result }` shorthand, which names a field too.
    fn result_rename(&self, b: &[Stmt], i: usize, cx: &Ctx<'p>) -> Option<Vec<Edit>> {
        let Stmt::Let { name_at, .. } = &b[i] else {
            return None;
        };
        let mut w = Idents::default();
        for s in &b[i + 1..] {
            w.stmt(s);
        }
        if w.blocked {
            return None;
        }
        let to = ["res", "out"].into_iter().find(|n| {
            !w.names.contains(*n) && cx.lookup(n).is_none() && !self.fns.contains_key(*n)
        })?;
        let mut edits = vec![Edit::replace(*name_at, name_at + "result".len(), to)];
        edits.extend(
            w.uses
                .iter()
                .map(|at| Edit::replace(*at, at + "result".len(), to)),
        );
        Some(edits)
    }

    /// Checks type parameters and brings them into scope for `check_type`.
    fn type_params(&mut self, ps: &[TypeParam]) {
        self.tparams.clear();
        for p in ps {
            if self.tparams.contains(&p.name) {
                self.diags.push(Diag::error(
                    "E011",
                    format!("type parameter `{}` appears twice", p.name),
                    p.at,
                ));
            } else if builtins::TYPES.iter().any(|(n, _)| *n == p.name)
                || self.types.contains_key(p.name.as_str())
                || self.enums.contains_key(p.name.as_str())
            {
                self.diags.push(
                    Diag::error(
                        "E011",
                        format!("type parameter `{}` has the name of a type", p.name),
                        p.at,
                    )
                    .with_fix("type parameters are usually one letter, such as `T`"),
                );
            }
            for (b, at) in &p.bounds {
                if Bound::parse(b).is_none() {
                    let mut d = Diag::error("E005", format!("unknown bound `{b}`"), *at).with_note(
                        "the bounds are `Eq`, `Ord`, `Key` and `Data`; there are no user-defined traits",
                    );
                    if let Some(s) = closest(b, ["Eq", "Ord", "Key", "Data"]) {
                        d = d.with_fix(format!("did you mean `{s}`?"));
                    }
                    self.diags.push(d);
                }
            }
            self.tparams.push(p.name.clone());
        }
    }

    fn function(&mut self, f: &'p FnDecl) {
        self.in_std = f.name.starts_with("std.");
        // Names that start with `__` are the standard library's intrinsics: a function of
        // the program named like one took over std's calls to it (proofs/FINDINGS.md,
        // F-16, N1: `fn __regex_escape` changed what `regex.escape` returns).
        let own = f.name.rsplit('.').next().unwrap_or(&f.name);
        if !self.in_std && builtins::is_intrinsic(own) {
            let plain = own.trim_start_matches('_');
            let plain = if plain.is_empty() { "f" } else { plain };
            self.diags.push(
                Diag::error(
                    "E034",
                    format!("`{own}` is a reserved name: names that start with `__` belong to the standard library's intrinsics"),
                    f.at,
                )
                .with_fix(format!("rename the function, for example to `{plain}`")),
            );
        }
        self.type_params(&f.type_params);
        let owner = format!("fn `{}`", f.name);
        // Effect variables a parameter's function type introduces.
        let bound: Vec<String> = f.params.iter().flat_map(|p| fn_type_vars(&p.ty)).collect();
        for (u, at) in &f.uses {
            if is_effect_var(u) && !bound.contains(u) {
                self.diags.push(
                    Diag::error(
                        "E023",
                        format!("effect variable `{u}` is not used by any parameter"),
                        *at,
                    )
                    .with_note("an effect variable stands for the effects of a function passed in, as in `fn apply(f: Fn(Int) -> Int uses e, x: Int) -> Int uses e`")
                    .with_fix(format!("remove `{u}`, or name a concrete effect such as `Io`")),
                );
            }
        }
        // Unbound effect variables were reported above as E023.
        let vars: Vec<String> = names(&f.uses)
            .into_iter()
            .filter(|u| is_effect_var(u))
            .collect();
        let declared = self.check_uses(&f.uses, &vars);
        let mut cx = Ctx::new(owner.clone(), declared.clone(), f.ret.as_ref(), false);
        cx.uses_insert = uses_insert(&f.uses, f.uses_at, f.ret.as_ref());

        for p in &f.params {
            self.check_type(&p.ty);
            self.reserved(&p.name, p.at);
            if cx.lookup(&p.name).is_some() {
                self.diags.push(Diag::error(
                    "E011",
                    format!("parameter `{}` appears twice", p.name),
                    p.at,
                ));
            }
            let fx = p.ty.is_fn().then(|| p.ty.uses.clone());
            cx.declare(&p.name, false, fx);
            cx.set_type(&p.name, &p.ty);
        }
        if let Some(r) = &f.ret {
            self.check_type(r);
            for u in fn_type_vars(r) {
                if !bound.contains(&u) {
                    self.diags.push(
                        Diag::error(
                            "E023",
                            format!("effect variable `{u}` in the return type is not used by any parameter"),
                            r.at,
                        )
                        .with_fix("name the concrete effects the returned function uses, such as `uses Io`"),
                    );
                }
            }
        }
        if f.name == "main" && !f.params.is_empty() {
            self.diags.push(
                Diag::error("E013", "`main` cannot take parameters", f.params[0].at)
                    .with_fix("read input inside `main` instead"),
            );
        }

        cx.in_contract = true;
        for c in &f.requires {
            self.expr(&c.expr, &mut cx);
        }
        if !f.ensures.is_empty() && f.ret.is_none() {
            self.diags.push(
                Diag::error(
                    "E018",
                    format!("{owner} has an `ensures` clause but no return type"),
                    f.ensures[0].expr.at,
                )
                .with_fix("add a return type such as `-> Int`, or remove the `ensures`"),
            );
        }
        cx.allow_result = true;
        for c in &f.ensures {
            self.expr(&c.expr, &mut cx);
        }
        cx.allow_result = false;
        cx.in_contract = false;

        // A derived intrinsic has only its signature (RFC 0011, 4.1).
        if f.intrinsic {
            return;
        }
        let before = self.diags.iter().filter(|d| d.code == "W003").count();
        self.block(&f.body, &mut cx);
        if let Some(Stmt::Expr(tail)) = f.body.last() {
            match &f.ret {
                Some(t) if t.is_fn() => self.fits_fn_type(tail, t, "the return value", &cx),
                None if f.name != "main" && is_plain_value(tail) => self.diags.push(
                    Diag::warning(
                        "W004",
                        format!("{owner} has no return type, so this value is thrown away"),
                        tail.at,
                    )
                    .with_fix("add a return type such as `-> Int` to the signature"),
                ),
                _ => {}
            }
        }
        // A call whose effects are unknown may need any declared effect.
        let unknown_calls = self.diags.iter().filter(|d| d.code == "W003").count() > before;

        for (u, at) in &f.uses {
            if declared.contains(u) && !cx.used.contains(u) && !unknown_calls {
                self.diags.push(
                    Diag::warning(
                        "W001",
                        format!("{owner} declares `uses {u}` but nothing in it needs {u}"),
                        *at,
                    )
                    .with_fix(format!("remove `{u}` from the `uses` list")),
                );
            }
        }
    }

    fn test(&mut self, t: &'p TestDecl) {
        self.in_std = false;
        self.tparams.clear();
        let declared = self.check_uses(&t.uses, &[]);
        let mut cx = Ctx::new(t.label(), declared, None, true);
        cx.uses_insert = uses_insert(&t.uses, t.uses_at, None);
        self.block(&t.body, &mut cx);
    }

    fn lambda(&mut self, l: &'p Lambda, cx: &mut Ctx<'p>) {
        let outer_vars: Vec<String> = cx
            .declared
            .iter()
            .filter(|u| is_effect_var(u))
            .cloned()
            .collect();
        let declared = self.check_uses(&l.uses, &outer_vars);
        let mut inner = Ctx::new(
            "this function literal".into(),
            declared,
            l.ret.as_ref(),
            false,
        );
        inner.in_lambda = true;
        inner.infer = l.uses.is_empty();
        // A function literal inside `ensures` may use `result` too.
        inner.allow_result = cx.allow_result;
        inner.scopes = cx
            .scopes
            .iter()
            .map(|s| {
                s.iter()
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            Local {
                                mutable: false,
                                fx: v.fx.clone(),
                                arity: v.arity,
                                let_at: None,
                                elem: v.elem.clone(),
                                fn_ty: v.fn_ty.clone(),
                            },
                        )
                    })
                    .collect()
            })
            .collect();
        inner.captured = inner.scopes.len();
        inner.scopes.push(HashMap::new());
        let mut seen = HashSet::new();
        for p in &l.params {
            self.reserved(&p.name, p.at);
            if !seen.insert(&p.name) {
                self.diags.push(Diag::error(
                    "E011",
                    format!("parameter `{}` appears twice", p.name),
                    p.at,
                ));
            }
            let fx = match &p.ty {
                Some(t) => {
                    self.check_type(t);
                    t.is_fn().then(|| t.uses.clone())
                }
                None => None,
            };
            inner.declare(&p.name, false, fx);
            if let Some(t) = &p.ty {
                inner.set_type(&p.name, t);
            }
        }
        if let Some(r) = &l.ret {
            self.check_type(r);
        }
        self.block(&l.body, &mut inner);
        // The written return type of a literal holds its result as for a named function
        // (F-17): a function returned must not use effects that type does not allow.
        if let (Some(t), Some(Stmt::Expr(tail))) = (&l.ret, l.body.last())
            && t.is_fn()
        {
            self.fits_fn_type(tail, t, "the return value", &inner);
        }
        if inner.infer {
            let mut fx: Vec<String> = inner.used.iter().cloned().collect();
            fx.sort();
            self.lambda_fx.insert(lambda_key(l), fx);
        }
    }

    fn block(&mut self, b: &'p Block, cx: &mut Ctx<'p>) {
        let tail_dropped = std::mem::take(&mut cx.tail_dropped);
        cx.scopes.push(HashMap::new());
        for (i, s) in b.iter().enumerate() {
            // A value computed and thrown away, before the block's last line, is
            // usually a mistake, such as a line `-1` meant to continue the one above.
            if let Stmt::Expr(e) | Stmt::Discard(e) = s
                && (i + 1 < b.len() || matches!(s, Stmt::Discard(_)))
                && is_plain_value(e)
            {
                self.diags.push(
                    Diag::warning("W004", "this value is computed but never used", e.at).with_fix(
                        "store it with `let`, or join it to the line above: a line that starts with `-`, `(` or `[` begins a new statement",
                    ),
                );
            }
            let before = self.diags.len();
            self.stmt(s, cx);
            if let Stmt::Expr(e) | Stmt::Discard(e) = s
                && (i + 1 < b.len() || matches!(s, Stmt::Discard(_)) || tail_dropped)
            {
                self.result_dropped(e, cx);
            }
            if let Stmt::Let { name, at, .. } = s
                && name == "result"
                && let Some(edits) = self.result_rename(b, i, cx)
                && let Some(d) = self.diags[before..]
                    .iter_mut()
                    .find(|d| d.code == "E022" && d.at == *at)
            {
                *d = d.clone().with_edit("rename-result", edits);
            }
        }
        cx.scopes.pop();
    }

    fn stmt(&mut self, s: &'p Stmt, cx: &mut Ctx<'p>) {
        match s {
            Stmt::LetPat { pat, value, at } => {
                self.expr(value, cx);
                if !irrefutable(pat) {
                    self.diags.push(
                        Diag::error("E030", "a `let` pattern must always match", *at)
                            .with_fix("use `if let` or `match` for a pattern that may not match"),
                    );
                }
                self.pattern(pat, *at, cx);
            }
            Stmt::Let {
                name,
                mutable,
                ty,
                value,
                at,
                ..
            } => {
                self.expr(value, cx);
                let mut fx = if *mutable {
                    None
                } else {
                    self.fx_of(value, cx)
                };
                if let Some(t) = ty {
                    self.check_type(t);
                    if t.is_fn() {
                        self.fits_fn_type(value, t, &format!("`{name}`"), cx);
                        fx = Some(t.uses.clone());
                    }
                }
                self.reserved(name, *at);
                let arity = match (ty, &value.kind) {
                    (Some(t), _) => fn_arity(t),
                    (None, ExprKind::Lambda(l)) if !*mutable => Some(l.params.len()),
                    _ => None,
                };
                if let Some(t) = ty {
                    self.vars_declared(t, cx);
                }
                // An undeclared effect variable was reported once above (E023).
                let fx: Option<Vec<String>> = fx.map(|v| {
                    v.into_iter()
                        .filter(|u| !is_effect_var(u) || cx.declared.contains(u))
                        .collect()
                });
                // `let mut` forgets a function value's effects, so the edit to it is
                // offered only for other values. Type inference maps a value known not
                // to be a function to no effects, so `let x = n` with `n: Int` counts as
                // plain when its syntax does not show a function value.
                let not_fn = match &fx {
                    None => true,
                    Some(v) => v.is_empty() && self.fx_of_syntax(value, cx).is_none(),
                };
                let plain = !*mutable && not_fn && arity.is_none();
                cx.declare(name, *mutable, fx);
                cx.set_arity(name, arity);
                if let Some(t) = ty {
                    cx.set_type(name, t);
                }
                if plain
                    && let Some(l) = cx.scopes.last_mut().unwrap().get_mut(name.as_str())
                    && l.fn_ty.is_none()
                {
                    l.let_at = Some(*at);
                }
            }
            Stmt::Assign { target, value, at } => {
                self.expr(value, cx);
                self.assign_target(target, cx, *at, "assign to");
            }
            Stmt::Return { value, at } => {
                if cx.in_test {
                    self.diags.push(Diag::error(
                        "E017",
                        "`return` cannot be used in a test",
                        *at,
                    ));
                } else if cx.in_contract {
                    self.diags.push(
                        Diag::error("E020", "`return` cannot be used in a contract", *at)
                            .with_fix("a contract is a condition: write it as a Bool expression"),
                    );
                } else if value.is_some() && cx.ret.is_none() && !cx.in_lambda {
                    self.diags.push(
                        Diag::error(
                            "E021",
                            format!("{} has no return type, so `return` cannot give a value", cx.owner),
                            *at,
                        )
                        .with_fix("add a return type such as `-> Int` to the signature, or write a bare `return`"),
                    );
                }
                if let Some(v) = value {
                    self.expr(v, cx);
                    if let Some(t) = cx.ret
                        && t.is_fn()
                    {
                        self.fits_fn_type(v, t, "the return value", cx);
                    }
                }
            }
            Stmt::Break { at } | Stmt::Continue { at } => {
                if cx.loops == 0 {
                    let word = if matches!(s, Stmt::Break { .. }) {
                        "break"
                    } else {
                        "continue"
                    };
                    self.diags.push(
                        Diag::error(
                            "E019",
                            format!("`{word}` can only be used inside a `for` or `while` loop"),
                            *at,
                        )
                        .with_fix("use `return` to leave a function"),
                    );
                }
            }
            Stmt::While { cond, body } => {
                self.expr(cond, cx);
                cx.loops += 1;
                cx.tail_dropped = true;
                self.block(body, cx);
                cx.loops -= 1;
            }
            Stmt::For {
                var,
                iter,
                body,
                at,
                ..
            } => {
                self.expr(iter, cx);
                self.reserved(var, *at);
                // Looping over a list of typed function values gives each its type.
                let elem = match &iter.kind {
                    ExprKind::Var(n) => cx.local(n).and_then(|(_, l)| l.elem.clone()),
                    _ => None,
                };
                cx.scopes.push(HashMap::new());
                cx.declare(var, false, elem.as_ref().map(|t| t.uses.clone()));
                if let Some(t) = &elem {
                    cx.set_type(var, t);
                }
                cx.loops += 1;
                cx.tail_dropped = true;
                self.block(body, cx);
                cx.loops -= 1;
                cx.scopes.pop();
            }
            Stmt::Expect { expr, .. } => self.expr(expr, cx),
            Stmt::Expr(e) | Stmt::Discard(e) => self.expr(e, cx),
        }
    }

    /// Checks that the root variable of an assignment target exists and is `mut`.
    fn assign_target(&mut self, target: &'p Expr, cx: &mut Ctx<'p>, at: Span, verb: &str) {
        match &target.kind {
            ExprKind::Var(name) => match cx.local(name) {
                Some((_, l)) if l.mutable => {}
                Some((depth, _)) if depth < cx.captured => self.diags.push(
                    Diag::error(
                        "E004",
                        format!("cannot {verb} `{name}`: a function literal gets a copy of it, which cannot change"),
                        at,
                    )
                    .with_fix("return the new value from the function literal instead"),
                ),
                Some((_, l)) => {
                    let mut d = Diag::error(
                        "E004",
                        format!("cannot {verb} `{name}`: it is not mutable"),
                        at,
                    )
                    .with_fix(format!("declare it with `let mut {name} = ...`"));
                    if let Some(let_at) = l.let_at {
                        d = d.with_edit("let-mut", vec![Edit::insert(let_at + 3, " mut")]);
                    }
                    self.diags.push(d);
                }
                None => {
                    self.expr(target, cx);
                }
            },
            ExprKind::Field { recv, .. } => self.assign_target(recv, cx, at, verb),
            ExprKind::Index { recv, index } => {
                self.expr(index, cx);
                self.assign_target(recv, cx, at, verb);
            }
            _ => self.diags.push(
                Diag::error("E016", format!("cannot {verb} this expression"), target.at)
                    .with_fix("store it in a `let mut` variable first"),
            ),
        }
    }

    fn need_effect(&mut self, effect: &str, what: &str, at: Span, cx: &mut Ctx<'p>) {
        if cx.in_contract {
            self.diags.push(
                Diag::error(
                    "E006",
                    format!("contracts must be pure, but {what} uses effect `{effect}`"),
                    at,
                )
                .with_fix("contracts may only call functions without `uses`"),
            );
            return;
        }
        if cx.infer || cx.declared.iter().any(|d| d == effect) {
            cx.used.insert(effect.to_string());
            return;
        }
        if cx.reported.insert(effect.to_string()) {
            let mut d = Diag::error(
                "E003",
                format!(
                    "{} calls {what}, which uses effect `{effect}`, but {} does not declare it",
                    cx.owner, cx.owner
                ),
                at,
            )
            .with_fix(uses_fix(&cx.owner, &cx.declared, effect));
            if let Some((pos, first)) = cx.uses_insert {
                let text = if first {
                    format!(" uses {effect}")
                } else {
                    format!(", {effect}")
                };
                d = d.with_edit("add-uses", vec![Edit::insert(pos, text)]);
            }
            self.diags.push(d);
        }
    }

    /// The effects of calling a function value: from the syntax when it shows them,
    /// otherwise from the static types.
    fn fx_of(&self, e: &Expr, cx: &Ctx<'p>) -> Option<Vec<String>> {
        self.fx_of_syntax(e, cx)
            .or_else(|| self.facts.fx.get(&key(e)).cloned())
    }

    /// The effects of calling a function value, when its syntax shows them.
    fn fx_of_syntax(&self, e: &Expr, cx: &Ctx<'p>) -> Option<Vec<String>> {
        match &e.kind {
            ExprKind::Lambda(l) if l.uses.is_empty() => self.lambda_fx.get(&lambda_key(l)).cloned(),
            ExprKind::Lambda(l) => Some(names(&l.uses)),
            // A list of function values: the effects of any of them.
            ExprKind::List(items) if !items.is_empty() => {
                let mut all = vec![];
                for i in items {
                    all.extend(self.fx_of_syntax(i, cx)?);
                }
                all.sort();
                all.dedup();
                Some(all)
            }
            ExprKind::Var(n) => match cx.local(n) {
                Some((_, l)) => l.fx.clone(),
                None => {
                    let f = self.fns.get(n.as_str())?;
                    let fx = names(&f.uses);
                    (!fx.iter().any(|u| is_effect_var(u))).then_some(fx)
                }
            },
            ExprKind::Call { name, .. } if cx.local(name).is_none() => {
                let ret = self.fns.get(name.as_str())?.ret.as_ref()?;
                (ret.is_fn() && !ret.uses.iter().any(|u| is_effect_var(u)))
                    .then(|| ret.uses.clone())
            }
            // `x.f`: when every record with a field `f` gives it the same function
            // type, the value has that type's effects, whatever `x` is.
            ExprKind::Field { name, .. } => {
                let mut found: Option<Vec<String>> = None;
                for t in self.types.values() {
                    for (f, ty) in &t.fields {
                        if f != name {
                            continue;
                        }
                        if !ty.is_fn() || ty.uses.iter().any(|u| is_effect_var(u)) {
                            return None;
                        }
                        let mut fx = ty.uses.clone();
                        fx.sort();
                        match &found {
                            Some(prev) if *prev != fx => return None,
                            _ => found = Some(fx),
                        }
                    }
                }
                found
            }
            _ => None,
        }
    }

    /// A function value given where a function type is expected may only use the
    /// effects that type allows (an effect variable allows any).
    fn fits_fn_type(&mut self, value: &Expr, t: &TypeRef, what: &str, cx: &Ctx<'p>) {
        if t.uses.iter().any(|u| is_effect_var(u)) {
            return;
        }
        if let Some(fx) = self.fx_of(value, cx) {
            for eff in fx {
                if !t.uses.contains(&eff) {
                    self.diags.push(
                        Diag::error(
                            "E025",
                            format!("{what} has type `{t}`, which does not allow effect `{eff}`"),
                            value.at,
                        )
                        .with_fix(format!(
                            "add `uses {eff}` to the function type, or pass a function without that effect"
                        )),
                    );
                }
            }
        } else {
            self.unknown_effects(&format!("the value passed as {what}"), value.at);
        }
    }

    /// `"{name}"` is plain text in Drics; interpolation is `"${name}"`. When the
    /// braces hold a variable in scope, the `$` was probably forgotten.
    fn old_interpolation(&mut self, text: &str, at: Span, cx: &Ctx<'p>) {
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else { break };
            let inner = after[..close].trim();
            let root = inner.split(['.', '[', ' ']).next().unwrap_or("");
            let preceded_by_dollar = rest[..open].ends_with('$');
            if !preceded_by_dollar && !root.is_empty() && cx.lookup(root).is_some() {
                self.diags.push(
                    Diag::warning(
                        "W005",
                        format!(
                            "`{{{inner}}}` is plain text: interpolation is written `${{{inner}}}`"
                        ),
                        at,
                    )
                    .with_fix(format!(
                        "write `${{{inner}}}` to insert the value, or `\\{{` to keep the brace"
                    )),
                );
            }
            rest = &after[close + 1..];
        }
    }

    /// An effect variable in a type must be one the enclosing function declares.
    fn vars_declared(&mut self, t: &TypeRef, cx: &Ctx<'p>) {
        for u in fn_type_vars(t) {
            if !cx.declared.contains(&u) {
                self.diags.push(
                    Diag::error(
                        "E023",
                        format!("effect variable `{u}` is not declared by {}", cx.owner),
                        t.at,
                    )
                    .with_fix(format!("name concrete effects here, or add `uses {u}` to a parameter's function type and to {}", cx.owner)),
                );
            }
        }
    }

    /// W003 is retired (RFC 0001): the static types give every function value known
    /// effects (`Facts`). This remains only as a fallback for a value whose type the
    /// prototype's type checker could not infer at all.
    /// One W003 per place: a call of an unknown function value is also an unknown value
    /// passed as a function value, and saying it twice says nothing more (erratum E38).
    fn unknown_effects(&mut self, what: &str, at: Span) {
        if self.diags.iter().any(|d| d.code == "W003" && d.at == at) {
            return;
        }
        self.diags.push(
            Diag::warning(
                "W003",
                format!("cannot tell which effects {what} has, so they are checked only when the program runs"),
                at,
            )
            .with_fix("give it a function type, as in `f: Fn(Int) -> Int uses e`"),
        );
    }

    fn fn_value_effects(&mut self, f: &Expr, what: &str, at: Span, cx: &mut Ctx<'p>) {
        if let Some(fx) = self.fx_of(f, cx) {
            for eff in fx {
                self.need_effect(&eff, what, at, cx);
            }
        } else {
            // Unknown effects passed for an effect variable: R012 may stop the
            // program, so say so (W003 also turns off the W001 advice).
            self.unknown_effects(&format!("the value passed as {what}"), f.at);
        }
    }

    fn expr(&mut self, e: &'p Expr, cx: &mut Ctx<'p>) {
        match &e.kind {
            // A hole is reported by the type checker (E031).
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::Hole(_) => {}
            ExprKind::Tuple(items) => {
                for i in items {
                    self.expr(i, cx);
                }
            }
            ExprKind::Str(pieces) => {
                for p in pieces {
                    match p {
                        StrPiece::Expr(x) => self.expr(x, cx),
                        StrPiece::Lit(text) => self.old_interpolation(text, e.at, cx),
                    }
                }
            }
            ExprKind::Var(name) => self.var(name, e.at, cx),
            ExprKind::List(items) => {
                for i in items {
                    self.expr(i, cx);
                }
            }
            ExprKind::StructLit { name, fields } => {
                for (fname, v, fat) in fields {
                    if matches!(&v.kind, ExprKind::Var(n) if n == fname) && v.at == *fat {
                        self.shorthand.insert(*fat);
                    }
                    self.expr(v, cx);
                }
                // An opaque type of the standard library has no literal (RFC 0011, 5.2).
                if let Some(maker) = builtins::opaque(name) {
                    let shown = name.strip_prefix("std.").unwrap_or(name);
                    self.diags.push(
                        Diag::error(
                            "E705",
                            format!("`{shown}` is opaque: only `{maker}` makes one"),
                            e.at,
                        )
                        .with_fix(format!("call `{maker}(...)`, and handle its `Err`")),
                    );
                    return;
                }
                match self.types.get(name.as_str()).copied() {
                    None => {
                        let mut d = Diag::error("E005", format!("unknown type `{name}`"), e.at);
                        if let Some(s) = closest(name, self.types.keys().copied()) {
                            d = d.with_fix(format!("did you mean `{s}`?"));
                        } else if self.variants.contains_key(name.as_str()) {
                            d = d.with_fix(format!(
                                "`{name}` is an enum variant: write `{name}(...)`"
                            ));
                        }
                        self.diags.push(d);
                    }
                    Some(t) => {
                        let mut seen = HashSet::new();
                        for (fname, value, fat) in fields {
                            if !seen.insert(fname.as_str()) {
                                self.diags.push(Diag::error(
                                    "E011",
                                    format!("field `{fname}` is given twice"),
                                    *fat,
                                ));
                            } else if let Some((_, fty)) = t.fields.iter().find(|(n, _)| n == fname)
                            {
                                if fty.is_fn() {
                                    self.fits_fn_type(value, fty, &format!("field `{fname}`"), cx);
                                }
                            } else {
                                let mut d = Diag::error(
                                    "E005",
                                    format!("type `{name}` has no field `{fname}`"),
                                    *fat,
                                );
                                if let Some(s) =
                                    closest(fname, t.fields.iter().map(|(n, _)| n.as_str()))
                                {
                                    let only = closest_unique(
                                        fname,
                                        t.fields.iter().map(|(n, _)| n.as_str()),
                                    );
                                    d = d.with_fix(format!("did you mean `{s}`?"));
                                    if !self.shorthand.contains(fat) {
                                        d = d.with_rename(*fat, fname, only);
                                    }
                                }
                                self.diags.push(d);
                            }
                        }
                        let missing: Vec<&str> = t
                            .fields
                            .iter()
                            .map(|(n, _)| n.as_str())
                            .filter(|n| !seen.contains(n))
                            .collect();
                        if !missing.is_empty() {
                            self.diags.push(
                                Diag::error(
                                    "E005",
                                    format!(
                                        "missing field(s) {} in `{name}`",
                                        quote_list(&missing)
                                    ),
                                    e.at,
                                )
                                .with_fix("Drics has no default values: give every field"),
                            );
                        }
                    }
                }
            }
            ExprKind::Call { name, args } => {
                for a in args {
                    self.expr(a, cx);
                }
                if name == "std.regex.new" {
                    self.literal_regex(args);
                }
                self.call(name, args, e.at, key(e), cx);
            }
            ExprKind::Apply { callee, args } => {
                self.expr(callee, cx);
                for a in args {
                    self.expr(a, cx);
                }
                if self.fx_of(callee, cx).is_none() {
                    self.unknown_effects("this function value", e.at);
                }
                self.fn_value_effects(callee, "a function value", e.at, cx);
            }
            ExprKind::Method {
                recv,
                name,
                args,
                name_at,
            } => {
                // `hex.encode(b)` without `import std.hex` (RFC 0011, E703).
                if let ExprKind::Var(m) = &recv.kind
                    && crate::modules::std_source(m).is_some()
                    && cx.lookup(m).is_none()
                    && !self.fns.contains_key(m.as_str())
                    && !self.variants.contains_key(m.as_str())
                {
                    self.diags.push(
                        Diag::error(
                            "E703",
                            format!("`{m}` is a standard module but is not imported"),
                            recv.at,
                        )
                        .with_fix(format!("add `import std.{m}` at the top of the file"))
                        .with_edit(
                            "add-import",
                            vec![Edit::insert(0, format!("import std.{m}\n\n"))],
                        ),
                    );
                    for a in args {
                        self.expr(a, cx);
                    }
                    return;
                }
                self.expr(recv, cx);
                for a in args {
                    self.expr(a, cx);
                }
                match builtins::method_arity(name) {
                    None => {
                        let mut d =
                            Diag::error("E015", format!("unknown method `.{name}()`"), e.at);
                        // Names from other languages for adding to a Map or a List: the
                        // nearest spelling (`.get()` for `.set()`) would be wrong.
                        let other = match (name.as_str(), args.len()) {
                            ("set" | "put" | "add" | "store", 2) => Some("insert"),
                            ("add" | "append" | "push_back", 1) => Some("push"),
                            _ => None,
                        };
                        if let Some(found) = self.facts.std_calls.get(&e.at) {
                            d = std_call_fix(d, found, recv, name, args, *name_at, e.end);
                        } else if let Some(s) = other {
                            let what = if s == "insert" {
                                "`.insert(key, value)` adds to a Map"
                            } else {
                                "`.push(value)` adds to the end of a List"
                            };
                            d = d
                                .with_fix(format!("did you mean `.{s}()`? {what}"))
                                .with_rename(*name_at, name, Some(s));
                        } else if let Some(s) =
                            closest(name, builtins::METHODS.iter().map(|(n, _)| *n))
                        {
                            let only =
                                closest_unique(name, builtins::METHODS.iter().map(|(n, _)| *n));
                            d = d
                                .with_fix(format!("did you mean `.{s}()`?"))
                                .with_rename(*name_at, name, only);
                        } else if args.is_empty()
                            && closest(name, LENGTH_NAMES.iter().copied()).is_some()
                        {
                            // `.length()`, `.size()` and their misspellings (`.lenght()`), within
                            // the same distance as any "did you mean" (`diag::closest`): `.len()`
                            // is too short to be near them (docs/book/ERRATA-FOUND.md, 10).
                            d = d.with_fix("did you mean `.len()`?").with_rename(
                                *name_at,
                                name,
                                Some("len"),
                            );
                        } else if self.fns.contains_key(name.as_str()) {
                            d = d.with_fix(format!(
                                "`{name}` is a function: call it as `{name}(value, ...)`"
                            ));
                        }
                        self.diags.push(d);
                    }
                    Some(_) if !builtins::method_takes(name, args.len()) => {
                        self.diags.push(Diag::error(
                            "E002",
                            format!(
                                "`.{name}()` takes {} argument(s), but {} were given",
                                builtins::method_arities(name),
                                args.len()
                            ),
                            e.at,
                        ))
                    }
                    Some(_) => {}
                }
                if let Some((_, i)) = builtins::FN_METHODS.iter().find(|(m, _)| m == name)
                    && let Some(f) = args.get(*i)
                {
                    self.fn_value_effects(
                        f,
                        &format!("the function passed to `.{name}()`"),
                        e.at,
                        cx,
                    );
                }
                if builtins::MUTATING_METHODS.contains(&name.as_str()) {
                    if cx.in_contract {
                        self.diags.push(Diag::error(
                            "E006",
                            format!("contracts must be pure, but `.{name}()` changes its value"),
                            e.at,
                        ));
                    } else {
                        self.assign_target(recv, cx, e.at, &format!("call `.{name}()` on"));
                    }
                }
            }
            ExprKind::Field { recv, .. } => self.expr(recv, cx),
            ExprKind::Index { recv, index } => {
                self.expr(recv, cx);
                self.expr(index, cx);
            }
            ExprKind::Unary { expr, .. } => self.expr(expr, cx),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left, cx);
                self.expr(right, cx);
            }
            ExprKind::Try(inner) => {
                self.expr(inner, cx);
                let ok = match cx.ret {
                    Some(t) => t.name == "Result" || t.name == "Option",
                    None => cx.in_lambda,
                };
                let ok = ok || cx.in_test;
                if cx.in_contract || !ok {
                    let where_ = if cx.in_contract {
                        "a contract".to_string()
                    } else {
                        cx.owner.clone()
                    };
                    self.diags.push(
                        Diag::error("E007", format!("`?` can only be used in a function that returns Result or Option, not in {where_}"), e.at)
                            .with_fix("handle both cases with `match`, or change the return type to `Result<..., ...>`"),
                    );
                }
            }
            ExprKind::If { cond, then, els } => {
                self.expr(cond, cx);
                self.block(then, cx);
                if let Some(b) = els {
                    self.block(b, cx);
                }
            }
            ExprKind::Match { scrut, arms } => {
                self.expr(scrut, cx);
                for arm in arms {
                    cx.scopes.push(HashMap::new());
                    self.pattern(&arm.pat, arm.at, cx);
                    self.expr(&arm.body, cx);
                    cx.scopes.pop();
                }
                self.exhaustive(arms, e.at);
            }
            ExprKind::Block(b) => self.block(b, cx),
            ExprKind::Lambda(l) => self.lambda(l, cx),
        }
    }

    fn var(&mut self, name: &str, at: Span, cx: &Ctx<'p>) {
        if name == "None" {
            return;
        }
        if name == "result" && cx.lookup(name).is_none() {
            if !cx.allow_result {
                self.diags.push(Diag::error(
                    "E008",
                    "`result` can only be used in an `ensures` clause",
                    at,
                ));
            }
            return;
        }
        if cx.lookup(name).is_some() {
            return;
        }
        if self.fns.contains_key(name) {
            if name == "main" {
                self.diags
                    .push(Diag::error("E013", "`main` cannot be used as a value", at));
            }
            return;
        }
        if let Some((_, v)) = self.variants.get(name) {
            if !v.fields.is_empty() {
                let blanks = vec!["..."; v.fields.len()].join(", ");
                self.diags.push(
                    Diag::error(
                        "E002",
                        format!("variant `{name}` holds {} value(s)", v.fields.len()),
                        at,
                    )
                    .with_fix(format!("write `{name}({blanks})`")),
                );
            }
            return;
        }
        let mut d = Diag::error("E001", format!("unknown variable `{name}`"), at);
        if builtins::function(name).is_some() {
            d = d.with_fix(format!(
                "built-in functions are not values: wrap it, as in `fn(x) {{ {name}(x) }}`"
            ));
        } else {
            let visible = cx.visible();
            let candidates = visible
                .iter()
                .map(|s| s.as_str())
                .chain(self.fns.keys().copied());
            let candidates: Vec<&str> = candidates.collect();
            if let Some(s) = closest(name, candidates.iter().copied()) {
                d = d.with_fix(format!("did you mean `{s}`?"));
                // `R { nme }` names the field too, so renaming it is not certain.
                if !self.shorthand.contains(&at) {
                    d = d.with_rename(at, name, closest_unique(name, candidates.iter().copied()));
                }
            }
        }
        self.diags.push(d);
    }

    fn call(&mut self, name: &str, args: &'p [Expr], at: Span, k: usize, cx: &mut Ctx<'p>) {
        let argc = args.len();
        if cx.lookup(name).is_some() {
            // Calling a function held in a variable.
            if let Some((_, l)) = cx.local(name)
                && let Some(n) = l.arity
                && n != argc
            {
                self.diags.push(Diag::error(
                    "E002",
                    format!("`{name}` takes {n} argument(s), but {argc} were given"),
                    at,
                ));
            }
            // A function value given to a parameter of a written function type must fit it.
            if let Some(t) = cx.local(name).and_then(|(_, l)| l.fn_ty.clone()) {
                let params = &t.args[..t.args.len() - 1];
                for (i, (p, a)) in params.iter().zip(args).enumerate() {
                    if p.is_fn() {
                        self.fits_fn_type(a, p, &format!("parameter {} of `{name}`", i + 1), cx);
                    }
                }
            }
            let fx = cx
                .local(name)
                .and_then(|(_, l)| l.fx.clone())
                .or_else(|| self.facts.callee.get(&k).cloned());
            match fx {
                Some(fx) => {
                    for eff in fx {
                        self.need_effect(&eff, &format!("`{name}`"), at, cx);
                    }
                }
                None => self.unknown_effects(&format!("`{name}`"), at),
            }
            return;
        }
        if let Some((en, v)) = self.variants.get(name).copied() {
            if v.fields.len() != argc {
                self.diags.push(Diag::error(
                    "E002",
                    format!(
                        "variant `{}.{name}` holds {} value(s), but {argc} were given",
                        en.name,
                        v.fields.len()
                    ),
                    at,
                ));
            }
            for (t, a) in v.fields.iter().zip(args) {
                if t.is_fn() {
                    self.fits_fn_type(a, t, &format!("this value of `{name}`"), cx);
                }
            }
            return;
        }
        // `hashmap.HashMap()`, after `import std.hashmap` (RFC 0013 stage 2): pure, like `Map()`.
        if name == crate::types::HASHMAP && self.types.contains_key(name) {
            if argc != 0 {
                self.diags.push(Diag::error(
                    "E002",
                    format!("`hashmap.HashMap` takes 0 argument(s), but {argc} were given"),
                    at,
                ));
            }
            return;
        }
        if let Some(b) = builtins::function(name).filter(|_| {
            (!self.fns.contains_key(name) || builtins::binds_to_intrinsic(name))
                && (self.in_std || !builtins::is_intrinsic(name))
        }) {
            if b.arity != argc {
                self.diags.push(
                    Diag::error(
                        "E002",
                        format!(
                            "`{name}` takes {} argument(s), but {argc} were given",
                            b.arity
                        ),
                        at,
                    )
                    .with_note(format!("signature: {}", b.signature)),
                );
            }
            if let Some(eff) = b.effect {
                self.need_effect(eff, &format!("`{name}`"), at, cx);
            }
            return;
        }
        if let Some(f) = self.fns.get(name).copied() {
            if f.params.len() != argc {
                let params: Vec<String> = f
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, p.ty))
                    .collect();
                self.diags.push(
                    Diag::error(
                        "E002",
                        format!(
                            "`{name}` takes {} argument(s), but {argc} were given",
                            f.params.len()
                        ),
                        at,
                    )
                    .with_note(format!("signature: fn {name}({})", params.join(", "))),
                );
            }
            if name == "main" {
                self.diags
                    .push(Diag::error("E013", "`main` cannot be called from code", at));
            }
            for (p, a) in f.params.iter().zip(args) {
                if p.ty.is_fn() {
                    self.fits_fn_type(a, &p.ty, &format!("parameter `{}` of `{name}`", p.name), cx);
                }
            }
            for (eff, _) in &f.uses {
                if !is_effect_var(eff) {
                    self.need_effect(eff, &format!("`{name}`"), at, cx);
                    continue;
                }
                // An effect variable stands for the effects of the functions passed in.
                for (p, a) in f.params.iter().zip(args) {
                    if fn_type_vars(&p.ty).contains(eff) {
                        let what = format!("the function passed to `{name}`");
                        self.fn_value_effects(a, &what, at, cx);
                    }
                }
            }
            return;
        }
        let candidates: Vec<&str> = builtins::FUNCTIONS
            .iter()
            .map(|b| b.name)
            .filter(|n| !builtins::is_intrinsic(n))
            .chain(self.fns.keys().copied())
            .chain(self.variants.keys().copied())
            .collect();
        let mut d = Diag::error("E014", format!("unknown function `{name}`"), at);
        if let Some(s) = closest(name, candidates.iter().copied()) {
            d = d.with_fix(format!("did you mean `{s}`?")).with_rename(
                at,
                name,
                closest_unique(name, candidates.iter().copied()),
            );
        } else if self.types.contains_key(name) {
            d = d.with_fix(format!(
                "to build a `{name}`, write `{name} {{ field: value, ... }}`"
            ));
        } else if builtins::method_arity(name).is_some() {
            d = d.with_fix(format!("`{name}` is a method: write `value.{name}(...)`"));
        }
        self.diags.push(d);
    }

    /// Checks the variants a pattern names, and declares the names it binds.
    fn pattern(&mut self, p: &Pat, arm_at: Span, cx: &mut Ctx<'p>) {
        match p {
            Pat::Bind(n) => {
                self.reserved(n, arm_at);
                cx.declare(n, false, None);
            }
            Pat::Ok(i) | Pat::Err(i) | Pat::Some(i) => self.pattern(i, arm_at, cx),
            Pat::Tuple(subs, _) => {
                for p in subs {
                    self.pattern(p, arm_at, cx);
                }
            }
            Pat::Or(alts, at) => {
                for alt in alts {
                    let mut binds = vec![];
                    pattern_binds(alt, &mut binds);
                    if let Some(name) = binds.first() {
                        self.diags.push(
                            Diag::error(
                                "E029",
                                format!("`{name}` is bound in one alternative of a `|` pattern"),
                                *at,
                            )
                            .with_fix("alternatives joined by `|` cannot bind names: use `_`, or write a separate arm"),
                        );
                    }
                    self.pattern(alt, arm_at, cx);
                }
            }
            Pat::Variant(name, subs, at) => {
                match self.variants.get(name.as_str()).copied() {
                    None => {
                        let mut d = Diag::error("E024", format!("unknown variant `{name}`"), *at);
                        if let Some(s) = closest(name, self.variants.keys().copied()) {
                            d = d.with_fix(format!("did you mean `{s}`?"));
                        } else {
                            d = d.with_note("patterns can be Ok, Err, Some, None, enum variants, literals, names and `_`");
                        }
                        self.diags.push(d);
                    }
                    Some((_, v)) if v.fields.len() != subs.len() => {
                        self.diags.push(Diag::error(
                            "E002",
                            format!(
                                "variant `{name}` holds {} value(s), but the pattern has {}",
                                v.fields.len(),
                                subs.len()
                            ),
                            *at,
                        ));
                    }
                    Some(_) => {}
                }
                let fields = self.variants.get(name.as_str()).map(|(_, v)| &v.fields);
                for (i, s) in subs.iter().enumerate() {
                    self.pattern(s, *at, cx);
                    // A name bound to a payload of function type has that type's effects.
                    if let (Pat::Bind(n), Some(t)) = (s, fields.and_then(|f| f.get(i)))
                        && t.is_fn()
                    {
                        let fx = (!t.uses.iter().any(|u| is_effect_var(u))).then(|| t.uses.clone());
                        cx.declare(n, false, fx);
                        cx.set_type(n, t);
                    }
                }
            }
            _ => {}
        }
    }

    /// E700: `regex.new` with a literal pattern that the engine refuses is an error before
    /// the run (RFC 0011, 5.1). A pattern built at run time gets the same text as an `Err`.
    fn literal_regex(&mut self, args: &[Expr]) {
        let Some(ExprKind::Str(pieces)) = args.first().map(|a| &a.kind) else {
            return;
        };
        let mut pattern = String::new();
        for p in pieces {
            match p {
                StrPiece::Lit(s) => pattern.push_str(s),
                StrPiece::Expr(_) => return,
            }
        }
        if let Err(bad) = crate::stdregex::compile(&pattern) {
            let mut d = Diag::error(
                "E700",
                format!(
                    "the regex `{}` is invalid: {}",
                    crate::stdregex::shown_pattern(&pattern),
                    bad.why
                ),
                args[0].at,
            );
            if bad.backtracking {
                d = d.with_fix(crate::stdregex::LINEAR_FIX);
            } else {
                d = d.with_note("the syntax is RE2's, without backreferences and look-around (docs/reference/builtins.md, 7.10)");
            }
            self.diags.push(d);
        }
    }

    /// E009: a `match` must cover every value of its scrutinee. The arms are a pattern
    /// matrix, and `uncovered` looks for a value that no row matches (Maranget's usefulness
    /// check), so nested patterns count: `Ok(Some(x))`, `Ok(None)` and `Err(_)` cover a
    /// `Result<Option<T>, E>` (programs/DOGFOOD.md, F17). The missing case it reports is the
    /// first one in declaration order, with `_` for whatever it holds.
    fn exhaustive(&mut self, arms: &[Arm], at: Span) {
        let rows: Vec<Vec<&Pat>> = arms.iter().map(|a| vec![&a.pat]).collect();
        let Some(w) = self.uncovered(rows, 1) else {
            return;
        };
        let m = w.first().map(Witness::show).unwrap_or_else(|| "_".into());
        self.diags.push(
            Diag::error(
                "E009",
                format!("this `match` does not cover every case: `{m}` is missing"),
                at,
            )
            .with_fix(format!("add an arm `{m} => ...`")),
        );
    }

    /// A list of `n` values that no row of `rows` matches, or None if every list is
    /// matched. A column whose patterns cannot be told apart without types (an unknown
    /// variant, a wrong number of values, patterns of two kinds) counts as covered: those
    /// mistakes have their own errors.
    fn uncovered<'a>(&self, rows: Vec<Vec<&'a Pat>>, n: usize) -> Option<Vec<Witness>> {
        if n == 0 {
            return rows.is_empty().then(Vec::new);
        }
        // An or-pattern at the head is one row per alternative.
        let mut flat: Vec<Vec<&'a Pat>> = vec![];
        for r in rows {
            expand_or(r, &mut flat);
        }
        let mut heads: Vec<Ctor> = vec![];
        for r in &flat {
            if let Some(c) = self.ctor(r[0]) {
                let c = c?;
                if !heads.contains(&c) {
                    heads.push(c)
                }
            }
        }
        let wild_rows = || -> Vec<Vec<&'a Pat>> {
            flat.iter()
                .filter(|r| is_wild(r[0]))
                .map(|r| r[1..].to_vec())
                .collect()
        };
        if heads.is_empty() {
            let mut w = self.uncovered(wild_rows(), n - 1)?;
            w.insert(0, Witness::Wild);
            return Some(w);
        }
        let family = heads[0].family();
        if heads.iter().any(|c| c.family() != family) {
            return None;
        }
        let all = self.all_ctors(&heads[0])?;
        let complete = all
            .as_ref()
            .is_some_and(|a| a.iter().all(|c| heads.contains(c)));
        if complete {
            for c in all.unwrap_or_default() {
                let k = self.arity(&c)?;
                let spec: Vec<Vec<&'a Pat>> = flat
                    .iter()
                    .filter_map(|r| self.specialize(r, &c, k))
                    .collect();
                if let Some(mut w) = self.uncovered(spec, k + n - 1) {
                    let rest = w.split_off(k);
                    let mut out = vec![Witness::Ctor(c, w)];
                    out.extend(rest);
                    return Some(out);
                }
            }
            return None;
        }
        let mut w = self.uncovered(wild_rows(), n - 1)?;
        let head = match all.and_then(|a| a.into_iter().find(|c| !heads.contains(c))) {
            Some(c) => {
                let k = self.arity(&c)?;
                Witness::Ctor(c, vec![Witness::Wild; k])
            }
            None => Witness::Wild,
        };
        w.insert(0, head);
        Some(w)
    }

    /// The constructor a pattern starts with: None for `_` and names, Some(None) for a
    /// pattern that the check cannot use (an unknown variant, or one with the wrong number
    /// of values).
    fn ctor(&self, p: &Pat) -> Option<Option<Ctor>> {
        Some(Some(match p {
            Pat::Wild | Pat::Bind(_) | Pat::Or(..) => return None,
            Pat::Int(n) => Ctor::Int(*n),
            Pat::Str(s) => Ctor::Str(s.clone()),
            Pat::Bool(b) => Ctor::Bool(*b),
            Pat::Ok(_) => Ctor::Ok,
            Pat::Err(_) => Ctor::Err,
            Pat::Some(_) => Ctor::Some,
            Pat::None => Ctor::None,
            Pat::Tuple(subs, _) => Ctor::Tuple(subs.len()),
            Pat::Variant(name, subs, _) => match self.variants.get(name.as_str()) {
                Some((en, v)) if v.fields.len() == subs.len() => {
                    Ctor::Variant(en.name.clone(), v.name.clone())
                }
                _ => return Some(None),
            },
        }))
    }

    /// Every constructor of the type that `c` belongs to, in declaration order: Some(None)
    /// for a type with too many to list (Int, Str); None if the check cannot tell.
    fn all_ctors(&self, c: &Ctor) -> Option<Option<Vec<Ctor>>> {
        Some(Some(match c {
            Ctor::Int(_) | Ctor::Str(_) => return Some(None),
            Ctor::Bool(_) => vec![Ctor::Bool(true), Ctor::Bool(false)],
            Ctor::Ok | Ctor::Err => vec![Ctor::Ok, Ctor::Err],
            Ctor::Some | Ctor::None => vec![Ctor::Some, Ctor::None],
            Ctor::Tuple(n) => vec![Ctor::Tuple(*n)],
            Ctor::Variant(en, _) => {
                let d = self.enums.get(en.as_str())?;
                d.variants
                    .iter()
                    .map(|v| Ctor::Variant(en.clone(), v.name.clone()))
                    .collect()
            }
        }))
    }

    /// How many values the constructor holds.
    fn arity(&self, c: &Ctor) -> Option<usize> {
        Some(match c {
            Ctor::Int(_) | Ctor::Str(_) | Ctor::Bool(_) | Ctor::None => 0,
            Ctor::Ok | Ctor::Err | Ctor::Some => 1,
            Ctor::Tuple(n) => *n,
            Ctor::Variant(en, name) => self
                .enums
                .get(en.as_str())?
                .variants
                .iter()
                .find(|v| v.name == *name)?
                .fields
                .len(),
        })
    }

    /// The row for the values that `c` holds, followed by the rest of the row, if the row's
    /// first pattern can match `c` (it is `c`, `_` or a name).
    fn specialize<'a>(&self, row: &[&'a Pat], c: &Ctor, k: usize) -> Option<Vec<&'a Pat>> {
        let head = row[0];
        let mut out: Vec<&'a Pat> = match head {
            _ if is_wild(head) => vec![&WILD; k],
            _ if self.ctor(head) != Some(Some(c.clone())) => return None,
            Pat::Ok(x) | Pat::Err(x) | Pat::Some(x) => vec![&**x],
            Pat::Tuple(subs, _) | Pat::Variant(_, subs, _) => subs.iter().collect(),
            _ => vec![],
        };
        out.extend_from_slice(&row[1..]);
        Some(out)
    }
}

/// `_`, for the values of a constructor that a row matches with `_` or a name.
static WILD: Pat = Pat::Wild;

fn is_wild(p: &Pat) -> bool {
    matches!(p, Pat::Wild | Pat::Bind(_))
}

/// The rows of `row`, one for each alternative of an or-pattern at its head.
fn expand_or<'a>(row: Vec<&'a Pat>, out: &mut Vec<Vec<&'a Pat>>) {
    match row[0] {
        Pat::Or(alts, _) => {
            for a in alts {
                let mut r = row.clone();
                r[0] = a;
                expand_or(r, out);
            }
        }
        _ => out.push(row),
    }
}

/// The head of a pattern, for the exhaustiveness check.
#[derive(Clone, PartialEq, Debug)]
enum Ctor {
    Int(i64),
    Str(String),
    Bool(bool),
    Ok,
    Err,
    Some,
    None,
    Tuple(usize),
    /// An enum and one of its variants.
    Variant(String, String),
}

impl Ctor {
    /// Which type the constructor belongs to: constructors of two kinds in one column are
    /// a type error, reported elsewhere.
    fn family(&self) -> String {
        match self {
            Ctor::Int(_) => "Int".into(),
            Ctor::Str(_) => "Str".into(),
            Ctor::Bool(_) => "Bool".into(),
            Ctor::Ok | Ctor::Err => "Result".into(),
            Ctor::Some | Ctor::None => "Option".into(),
            Ctor::Tuple(n) => format!("tuple {n}"),
            Ctor::Variant(en, _) => en.clone(),
        }
    }
}

/// A value that no arm matches, as E009 shows it.
#[derive(Clone, Debug)]
enum Witness {
    Wild,
    Ctor(Ctor, Vec<Witness>),
}

impl Witness {
    fn is_wild(&self) -> bool {
        match self {
            Witness::Wild => true,
            // A tuple of `_` is shown as `_`: `Ok(_)`, not `Ok((_, _))`.
            Witness::Ctor(Ctor::Tuple(_), xs) => xs.iter().all(Witness::is_wild),
            _ => false,
        }
    }

    fn show(&self) -> String {
        if self.is_wild() {
            return "_".into();
        }
        let Witness::Ctor(c, xs) = self else {
            return "_".into();
        };
        let inner = || xs.iter().map(Witness::show).collect::<Vec<_>>().join(", ");
        match c {
            Ctor::Int(n) => n.to_string(),
            Ctor::Str(s) => format!("{s:?}"),
            Ctor::Bool(b) => b.to_string(),
            Ctor::Ok => format!("Ok({})", inner()),
            Ctor::Err => format!("Err({})", inner()),
            Ctor::Some => format!("Some({})", inner()),
            Ctor::None => "None".into(),
            Ctor::Tuple(_) => format!("({})", inner()),
            Ctor::Variant(_, v) if xs.is_empty() => v.clone(),
            Ctor::Variant(_, v) => format!("{v}({})", inner()),
        }
    }
}

/// An example of a generic type with `n` type arguments, for E106.
fn example_args(name: &str, n: usize) -> String {
    let args: Vec<&str> = ["Int", "Str", "Bool", "Float"]
        .iter()
        .cycle()
        .take(n)
        .copied()
        .collect();
    if n == 0 {
        name.to_string()
    } else {
        format!("{name}<{}>", args.join(", "))
    }
}

/// The number of parameters of a function type.
fn fn_arity(t: &TypeRef) -> Option<usize> {
    t.is_fn().then(|| t.args.len() - 1)
}

/// The effect variables a parameter's function type introduces.
fn fn_type_vars(t: &TypeRef) -> Vec<String> {
    let mut out: Vec<String> = t
        .uses
        .iter()
        .filter(|u| is_effect_var(u))
        .cloned()
        .collect();
    for a in &t.args {
        out.extend(fn_type_vars(a));
    }
    out
}

fn quote_list(items: &[&str]) -> String {
    items
        .iter()
        .map(|s| format!("`{s}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// An expression whose only purpose is its value: computing it and throwing the
/// value away does nothing.
fn is_plain_value(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Str(_)
            | ExprKind::Var(_)
            | ExprKind::Unary { .. }
            | ExprKind::Binary { .. }
            | ExprKind::Field { .. }
            | ExprKind::Index { .. }
            | ExprKind::List(_)
            | ExprKind::Lambda(_)
    )
}

fn pattern_binds(p: &Pat, out: &mut Vec<String>) {
    match p {
        Pat::Bind(n) => out.push(n.clone()),
        Pat::Ok(i) | Pat::Err(i) | Pat::Some(i) => pattern_binds(i, out),
        Pat::Variant(_, subs, _) | Pat::Or(subs, _) | Pat::Tuple(subs, _) => {
            subs.iter().for_each(|s| pattern_binds(s, out))
        }
        _ => {}
    }
}

/// Identifies a function literal by its place in the syntax tree.
fn lambda_key(l: &Lambda) -> usize {
    l as *const Lambda as usize
}

/// A pattern that matches every value of its type: `_`, a name, or a tuple of those.
fn irrefutable(p: &Pat) -> bool {
    match p {
        Pat::Wild | Pat::Bind(_) => true,
        Pat::Tuple(subs, _) => subs.iter().all(irrefutable),
        _ => false,
    }
}

/// The names in some statements, for E022's rename: every identifier, and where
/// `result` is used. `blocked` is set where `result` is bound again or used in a way
/// that a rename cannot follow.
#[derive(Default)]
struct Idents {
    names: HashSet<String>,
    uses: Vec<Span>,
    blocked: bool,
}

impl Idents {
    fn block(&mut self, b: &[Stmt]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn bind(&mut self, name: &str) {
        if name == "result" {
            self.blocked = true;
        }
        self.names.insert(name.to_string());
    }

    fn pat(&mut self, p: &Pat) {
        match p {
            Pat::Bind(n) => self.bind(n),
            Pat::Ok(x) | Pat::Err(x) | Pat::Some(x) => self.pat(x),
            Pat::Variant(_, xs, _) | Pat::Or(xs, _) | Pat::Tuple(xs, _) => {
                xs.iter().for_each(|x| self.pat(x))
            }
            _ => {}
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::LetPat { pat, value, .. } => {
                self.expr(value);
                self.pat(pat);
            }
            Stmt::Let { name, value, .. } => {
                self.expr(value);
                self.bind(name);
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            Stmt::Return { value, .. } => value.iter().for_each(|v| self.expr(v)),
            Stmt::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            Stmt::For {
                var, iter, body, ..
            } => {
                self.expr(iter);
                self.bind(var);
                self.block(body);
            }
            Stmt::Expect { expr, .. } | Stmt::Expr(expr) | Stmt::Discard(expr) => self.expr(expr),
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Var(n) | ExprKind::Call { name: n, .. } => {
                self.names.insert(n.clone());
                if n == "result" {
                    self.uses.push(e.at);
                }
            }
            ExprKind::StructLit { fields, .. } => {
                for (f, v, at) in fields {
                    if f == "result" && v.at == *at {
                        self.blocked = true;
                    }
                }
            }
            ExprKind::Lambda(l) => {
                for p in &l.params {
                    self.bind(&p.name);
                }
            }
            ExprKind::Match { arms, .. } => {
                for a in arms {
                    self.pat(&a.pat);
                }
            }
            _ => {}
        }
        if let ExprKind::Lambda(l) = &e.kind {
            self.block(&l.body);
            return;
        }
        crate::sandbox::walk_children(e, &mut |c| self.expr(c));
        // `walk_children` sees the expressions in nested blocks, but not their `let`s.
        match &e.kind {
            ExprKind::If { then, els, .. } => {
                self.block_binds(then);
                if let Some(b) = els {
                    self.block_binds(b);
                }
            }
            ExprKind::Block(b) => self.block_binds(b),
            _ => {}
        }
    }

    /// The names that the statements of a nested block bind (its expressions are
    /// visited by `expr`).
    fn block_binds(&mut self, b: &[Stmt]) {
        for s in b {
            match s {
                Stmt::Let { name, .. } => self.bind(name),
                Stmt::LetPat { pat, .. } => self.pat(pat),
                Stmt::For { var, body, .. } => {
                    self.bind(var);
                    self.block_binds(body);
                }
                Stmt::While { body, .. } => self.block_binds(body),
                _ => {}
            }
        }
    }
}
