# RFC 0001: Static types with local inference and generics

- **Status:** implemented in prototype 0.5. Accepted by Hardik on December 22, 2026; he approved the implementation decisions the same day:
  - Q1: bounds are written `<T: Ord>`; several are joined with `+`, and `Key` implies `Ord`, which implies `Eq`.
  - Q2: records and tuples derive `Ord`, compared field by field in declaration order.
  - Q3: an unconstrained `[]` is `List<Unit>` with warning W006. An unconstrained `Map()` is E102.
  - Q4: call-site errors show the instantiated types.
  - New codes E101–E106 and W006. E005 also covers a missing record or tuple field and an unknown bound.
  - An enum with a function payload counts as `Eq`; comparing two function values is still stopped at run time.
- **Area:** language
- **Edition:** no. Programs that run correctly today keep their meaning. Some programs that fail at
  run time today (R006) are rejected before running instead.

## Summary

Check every type before the program runs. Signatures stay fully written out; types inside function
bodies are inferred. Add generic functions and generic records and enums, with a small fixed set of
built-in bounds (`Eq`, `Ord`, `Key`) instead of user-defined traits. Every function value gets a
static type, so effects are always known statically. The W003 warning and most uses of R006 and R012 go away.

This is Phase 1 of [PLAN.md](../docs/PLAN.md) ("Real front end").

## Motivation

The prototype checks types only at function boundaries and while the program runs. That costs:

1. **Errors come late.** `fn g(s: Str) -> Int { s.len() + "1" }` passes `drics check` and fails only
   when `g` runs (R006). A model in the DricsBench feedback loop gets no help until a hidden test hits
   the line. One round of `drics check` feedback is the cheapest repair a model gets (RESULTS.md), so
   every error moved from run time to check time makes that loop stronger.
2. **Effects of function values are guessed.** The checker knows a function value's effects only
   when it can see where the value came from (a literal, a named function, a typed parameter). Otherwise
   it warns (W003) and relies on the run-time check (R012). Bugs E26–E31 in the Reference errata are all
   places where that guess was missing. With static types, every value of function type has known
   effects, by construction.
3. **No generics.** `top_n`, `group_by` and a `Stack` cannot be written once for all element types.
   The real programs for gate G0 are expected to show where this hurts.
4. **The interpreter pays for types at run time.** `matches_type` walks whole lists on every call. A
   compiler (Phase 2) needs static types anyway.

## Design

### What is written and what is inferred

- **Written:** function signatures (parameter types, return type, `uses`), record fields, enum
  payloads, and type parameters. These are the documentation that people and AI read, so they are
  never inferred (one way, local reasoning).
- **Inferred:** the types of `let` bindings, function literal parameters when the expected type is
  known, the element type of `[]` and `Map()`, and the type arguments of generic calls.

Inference is **bidirectional and local to one function**: the expected type flows down from
signatures, annotations and parameters, and the actual type flows up from expressions. Unification is
used only for the type variables of one generic call and for unannotated locals. There is no
generalization of `let` bindings: a local function literal has one type.

```drics
fn total(items: List<Item>) -> Int {
    let prices = items.map(fn(i) { i.price })   // i: Item and prices: List<Int>, both inferred
    prices.sum()
}

fn bad() -> Int {
    let xs = []            // E102 if nothing later fixes the element type
    xs.len()
}
```

### Generics

```drics
fn top_n<T>(xs: List<T>, n: Int, key: Fn(T) -> Int uses e) -> List<T> uses e
    requires n >= 0
{
    xs.sort_by(fn(x) { 0 - key(x) }).slice(0, min(n, xs.len()))
}

type Pair<A, B> { first: A, second: B }

enum Tree<T> {
    Leaf,
    Node(Tree<T>, T, Tree<T>),
}
```

- Type parameters are uppercase names in `<...>` after the function, record or enum name.
- **Bounds** come from a fixed, built-in set:
  - `T: Eq` allows `==` and `!=`, and `contains`/`index_of` on `List<T>`. Every type is `Eq` except
    function types and types containing them.
  - `T: Ord` allows `<` and the like, `sort`, `min` and `max`. It covers Int, Float, Str and Bool.
  - `T: Key` allows map keys: Int, Str and Bool, and later enums without payloads.

  There are no user-defined traits in this RFC. They are a separate decision once real programs show a need.
- Generic functions are checked once, against their bounds, not once per use. The interpreter needs no
  change, and the Phase 2 compiler may monomorphize.

### Function values and effects

`Fn(A) -> R uses E` is an ordinary type. A function value of type `Fn(Int) -> Int` is pure. Passing an
effectful one is a type error (today's E025, which becomes a case of E101). Effect variables are
instantiated at each call by unification, exactly as type variables are. Because every function value
has a static type:

- W003 ("cannot tell which effects") is never reported, and is retired.
- R012 stays only as defense in depth, and the effect-safety theorem says it cannot happen in checked code.
- The Reference errata E26, E27, E30 and E31 are fixed by construction.

### Numbers, strings and conversions

No implicit conversions, as today: `1 + 2.0` is a type error (E101, with the fix "convert with
`.to_float()`"). Integer literals are `Int` and float literals are `Float`. Fixed-width integers
(`I32`, `U8` and so on) are a separate RFC.

### New error codes

| Code | Message | Fix |
|---|---|---|
| E101 | expected `{expected}`, found `{found}` | specific hints: `.to_float()`, `.to_str()`, `Some(x)`, `Ok(x)` and so on |
| E102 | cannot infer the type of `{name}` | "add a type: `let xs: List<Int> = []`" |
| E103 | `{type}` is not a function | — |
| E104 | `{type}` has no method `.{name}()` | "did you mean ...?", among that type's methods |
| E105 | `{type}` does not support `{op}`: it is not `Eq` / `Ord` / `Key` | name the bound to add, as in `fn f<T: Ord>` |
| E106 | wrong number of type arguments for `{name}` (generalizes E012) | — |

E005, E012 and E025 remain for compatibility and are reported where they are reported today. Every
new code gets a test and a README entry.

### Effects of this change

No function can do anything new. Effect checking becomes exact where it was approximate.

## Implementation plan (prototype)

1. Add `src/types.rs`: a `Type` enum, with `Var` for inference variables, and unification with an
   occurs check. It is a pass between `checker.rs` and the interpreter. Start with no generics: check
   today's language statically, with every existing test and every DricsBench reference passing, and
   report every new error as E101 to E104.
2. Add type parameters and bounds to the parser, AST and type checker (E105, E106).
3. Retire W003. Keep R006 and R012 in the interpreter as assertions; a fuzz test asserts they never fire on
   checked programs.
4. Update the Reference: the rules are in `types.md` (folded in rather than a new `typing.md` chapter), one paragraph each, and conformance tests.
5. Measure: DricsBench tiers 1 and 2, pass@1 and with feedback, before and after.

## Checklist (all required before acceptance)

- [x] **Principles:** signatures stay explicit; one inference algorithm; no user traits yet; errors
  move earlier and teach (E101's fixes).
- [x] **Reference:** the paragraphs are in `docs/reference/types.md` (done for 0.5).
- [ ] **Proof:** CORE_CALCULUS.md gains type abstraction `Λα. t` alongside `Λe. t`, and bounds as
  a restricted form of predicate. Progress and preservation (Theorems 1 and 2) are re-proved in Lean,
  including for `∀α`.
- [ ] **AI:** the tier 1 and tier 2 pass rates before and after; the feedback-run rate is expected to rise.
- [x] **Compatibility:** every program that runs without R006 today should still check. The 40
  DricsBench references and the examples are the regression suite.
- [ ] **Cost:** check time on the 3 G0 programs (target: under 50 ms each in the prototype).
- [x] **Security:** this only removes ways to call a function value with unknown effects.

## Alternatives

- **Full Hindley–Milner with let-generalization:** less to write, but types of locals become hard to
  predict, and error messages point far from the mistake. Rejected for the "local reasoning" principle.
- **User-defined traits now:** more expressive (custom `Ord` for records), but a large design surface.
  Deferred until real programs show a need. `sort_by` with a key function covers most cases.
- **Gradual typing (keep run-time checks, add optional annotations):** keeps the W003 and R012 gap, and
  gives AI two ways to write the same thing. Rejected.
- **Do nothing:** keeps late errors, approximate effect checking and no generics, which blocks
  Phase 1's exit criterion of a 2,000-line program.

## Open questions

1. Bounds syntax: `<T: Ord>` (as above), or `where T: Ord` after the signature?
2. Should records be usable with `Ord` through a derived, field-by-field order, or always need `sort_by`?
3. Should `[]` with no other use default to `List<Unit>` with a warning, rather than error E102?
4. How should a type error inside a generic function be shown at a call site (the instantiated types, or
   the generic ones)?
