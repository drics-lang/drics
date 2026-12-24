# Core Drics: the formal model of effects

*Draft 2, December 22, 2026. This is the part of Drics that must be proved before Phase 1 ends (see
[PRODUCTION.md](PRODUCTION.md), gate G1). It covers what the review flagged as the riskiest design
choices, effect variables (review L1) and capability passing (review L2), and, since draft 2, the type
abstraction over bounded type variables that prototype 0.5 implements (RFC 0001).*

> **Approved by Hardik, December 22, 2026,** including the rule that `==` on an enum with a function payload may panic, so contracts comparing such enums are not panic-free. **That enum rule was later reversed:** on December 23, 2026 Hardik approved decision 2A (proofs/FINDINGS.md F-05), so (Eq-Enum) now requires every variant's fields to be `Eq`, an enum with a function payload is not `Eq`, and `ε_eq` is gone. Item 5 below is kept as the history of that decision.
>
> **Changed December 23, 2026, approved by Hardik ("yes continue", docs/APPROVALS.md):** decisions 1A
> (`with` takes only user-visible labels, F-04), 2A (strict (Eq-Enum), F-05), 3A (argument types are
> invariant under subtyping and unification, F-07) and 4A (contracts may abort, Theorem 4, F-06) are
> applied in the rules below, each marked where it changes the text. **Amendment B** (Section 7), which
> fills the underspecified points the Lean model found, was **approved by Hardik on December 23, 2026**.
>
> **Changes for Hardik to review (draft 2, trusted base).** Written from RFC 0001's Status section and
> `src/types.rs`; nothing else in this document was changed in meaning.
>
> 1. **Syntax (Section 1):** bounds `B ::= Eq | Ord | Key`; the types `Float`, `Str`, type variables
>    `α`, `∀α:B̄. τ`, tuples `τ₁ × … × τₙ`, records `R⟨τ̄⟩`, `List τ` and `Map τ τ`; the terms
>    `Λα:B̄. v`, `t [τ]`, `t == t` and `t < t`.
> 2. **A bound judgment `Δ ⊢ τ : B` (new Section 2.1)** with thirteen rules: (B-Var), (B-Key-Ord),
>    (B-Ord-Eq), (Eq-Base), (Eq-Ctor), (Eq-Ctor₂), (Eq-Prod), (Eq-Rec), (Eq-Enum), (Ord-Base), (Ord-Prod), (Ord-Rec),
>    (Key-Base). Recursive record and enum types are read coinductively, as the prototype's `seen` set does.
> 3. **Typing rules (new Section 2.2):** (TGen) and (TInst) for type abstraction and instantiation, and
>    (Eq) and (Ord) for comparison. `Δ` is added to the context; the rules of Section 2 carry it unchanged.
> 4. **The derived order (new Section 2.3):** tuples and records compare lexicographically, field by
>    field in declaration order, with the reduction rule (Cmp-Lex).
> 5. *(Decided December 23, 2026: the second option, 2A. See the note at the top.)* **The enum rule (Eq-Enum) follows Hardik's decision** ("an enum with a function payload counts as
>    `Eq`; comparing two function values is still stopped at run time"). In the model that makes `==`
>    on such an enum able to `abort`, so (Eq) adds `Panic` to the effect when the type is `Eq` only
>    through (Eq-Enum). **Decision needed:** keep this (contracts that compare such enums are then not
>    `Panic`-free, which matters for Theorem 4), or make (Eq-Enum) require every variant to be `Eq`.
> 6. **The effect join of unification (Section 2.2, last paragraph):** stated as an instance of (Sub).
>    *(Replaced December 23, 2026 by 3A: it is an instance of (Sub) only outside argument positions.)*
> 7. **Theorems (Section 4):** Progress and Preservation now range over `∀α`; new Lemma 7 (bound
>    soundness) and Lemma 8 (parametricity of effects). Section 5's "out of scope" no longer lists
>    generics over types; traits remain out of scope.
> 8. **Not in the model:** bounds on record and enum type parameters, which prototype 0.5 accepts and
>    ignores (Reference errata E36).

> **AMENDMENT A (prototype 0.9.1), APPROVED BY HARDIK ON DECEMBER 23, 2026, and part of the
> model.** Hardik approved the features (BigInt, `Heap<T>`, and `Ord` on lists) for 0.9.1; he
> approved this formal text on December 23, 2026 ("approve and continue"). It is written from the 0.9.1
> report and checked against `satisfies` in `src/types.rs` and `compare` in `src/interp.rs` of
> prototype 0.9.3. It only adds: the types `BigInt` and `Heap τ` (Section 1), BigInt in the base
> rules, the rules (Ord-List) and (Heap-Wf) and the `Heap` case of (Eq-Ctor) (Section 2.1, "Amendment A,
> part 1"), and the rule (Cmp-List) (Section 2.3, "Amendment A, part 2"). No earlier rule is changed in
> meaning. The Reference (types.md, [types.bigint], [types.heap], [types.ord.list]) describes it.

## Why a formal core

Effects are Drics's main promise: "you can see from a signature what a function can touch". If the rules
have a hole, that promise is false, and library sandboxing (an effect-based security boundary) is false
with it. Type-system holes are found in every language without a mechanized model, as the WebAssembly
work showed when Isabelle mechanization exposed issues in the official spec. So Drics's effect rules are
written down here, small enough to prove in Lean 4, and the compiler's checker is tested against the
proved model.

## 1. Syntax

```
labels      ℓ  ::= Io | File | Net | Clock | Env | Random | Db | Unsafe     (user-visible)
                 | Panic | Div                                               (internal, inferred)
effects     ε  ::= ∅ | {ℓ} | e | ε ∪ ε             e: effect variable
bounds      B  ::= Eq | Ord | Key                    B̄: a finite set of bounds
types       τ  ::= Int | Float | Str | Bool | Unit | τ →ε τ | ∀e. τ
                 | α | ∀α:B̄. τ                       (type variable, bounded type abstraction)
                 | τ₁ × … × τₙ | R⟨τ̄⟩                (tuples; records and enums, by name)
                 | List τ | Option τ | Map τ τ | Result τ τ
expressions t  ::= x | n | b | () | λx:τ. t | t t | let x = t in t
                 | if t then t else t | op_ℓ(t) | abort
                 | Λe. v | t [ε]                    (effect abstraction and instantiation)
                 | Λα:B̄. v | t [τ]                  (type abstraction and instantiation)
                 | (t, …, t) | t.i | t == t | t < t
                 | with ℓ = t in t                   (provide a capability, for test fakes)
values      v  ::= n | b | () | λx:τ. t | Λe. v | Λα:B̄. v | (v, …, v) | R{f = v, …}
```

Effects are **sets**: `∪` is associative, commutative and idempotent, with `∅` as unit. There are no
rows and no ordering, which keeps inference to set constraints.

`op_ℓ` stands for any primitive with effect `ℓ`, such as `print` for `Io`. `abort` is the only way a
well-typed program stops without a value. It models broken contracts, overflow, out-of-bounds access and
`panic`, all of which have effect `Panic`.

A record or enum name `R` has declared type parameters `ᾱ` and, for a record, fields
`fields(R) = f₁:σ₁, …, fₙ:σₙ` in declaration order; for an enum, variants `Vᵢ(σ̄ᵢ)`. `σ[τ̄/ᾱ]` is a field
type at the type arguments `τ̄`. Option and Result are built in, not enums in this sense.

## 2. Typing

The judgment `Δ; Γ ⊢ t : τ ! ε` reads: with the type variables and bounds `Δ = α₁:B̄₁, …` and the
context `Γ`, `t` has type `τ` and may perform effects in `ε`. The rules below are written `Γ ⊢ …`, with
`Δ` carried unchanged; only the rules of Sections 2.1 and 2.2 use it.

```
            x : τ ∈ Γ                                    Γ, x:τ₁ ⊢ t : τ₂ ! ε
(Var)   ─────────────────                (Lam)   ──────────────────────────────
         Γ ⊢ x : τ ! ∅                            Γ ⊢ λx:τ₁. t : τ₁ →ε τ₂ ! ∅

         Γ ⊢ t₁ : τ₁ →ε τ₂ ! ε₁     Γ ⊢ t₂ : τ₁ ! ε₂
(App)   ─────────────────────────────────────────────
              Γ ⊢ t₁ t₂ : τ₂ ! ε₁ ∪ ε₂ ∪ ε

          Γ ⊢ t : τ_in(op) ! ε                                       
(Op)    ─────────────────────────────────────        (Abort)  Γ ⊢ abort : τ ! {Panic}
         Γ ⊢ op_ℓ(t) : τ_out(op) ! ε ∪ {ℓ}

         Γ ⊢ t : τ ! ε     ε ⊆ ε'      τ <: τ'
(Sub)   ─────────────────────────────────────────
                    Γ ⊢ t : τ' ! ε'

          Γ ⊢ v : τ ! ∅      e ∉ fev(Γ)                   Γ ⊢ t : ∀e. τ ! ε'
(EGen)  ────────────────────────────          (EInst)  ────────────────────────────
          Γ ⊢ Λe. v : ∀e. τ ! ∅                           Γ ⊢ t [ε] : τ[ε/e] ! ε'

          Γ ⊢ p : Provider ℓ ! ε_p      Γ ⊢ t : τ ! ε      ℓ user-visible
(With)  ──────────────────────────────────────────────────────────────────
          Γ ⊢ with ℓ = p in t : τ ! (ε \ {ℓ}) ∪ ε_p ∪ eff(p)
```

In (With), `ℓ` must be one of the user-visible labels `Io … Unsafe`, never `Panic` or `Div`: handling
`Panic` would hide an `abort` from the effect, and handling `Div` would fake `#[total]`.
*(changed December 23, 2026, approved by Hardik; proofs/FINDINGS.md F-04)*

`if`, `let` and literals are standard; the effects of the parts are unioned. Subtyping is only on
effects in arrows: `τ₁ →ε τ₂ <: τ₁ →ε' τ₂'` when `ε ⊆ ε'` and `τ₂ <: τ₂'`. It is covariant in the
effect and the result and **invariant in the argument**: the argument types must be the same, so a
function type in argument position must match in its effects exactly. *(changed December 23, 2026, approved by Hardik; proofs/FINDINGS.md F-07)* (Amendment B, B6, gives the depth.) `eff(p)` is the latent effect of the provider's operations, so that a fake that itself prints
still counts as `Io`. EGen has a value restriction, as in ML, which keeps polymorphism sound with state.

### 2.1 Bounds (draft 2)

The judgment `Δ ⊢ τ : B` reads: `τ` has the bound `B`. `ι` ranges over the base types `Int`, `Float`,
`Str`, `Bool`, `Unit`.

```
          α:B̄ ∈ Δ    B ∈ B̄                Δ ⊢ τ : Key                  Δ ⊢ τ : Ord
(B-Var)  ──────────────────   (B-Key-Ord) ─────────────   (B-Ord-Eq) ─────────────
             Δ ⊢ α : B                     Δ ⊢ τ : Ord                  Δ ⊢ τ : Eq

(Eq-Base)  Δ ⊢ ι : Eq

            Δ ⊢ τ : Eq                             Δ ⊢ τ₁ : Eq    Δ ⊢ τ₂ : Eq
(Eq-Ctor)  ─────────────────────────────          ───────────────────────────────── (Eq-Ctor₂)
            Δ ⊢ List τ : Eq, Option τ : Eq          Δ ⊢ Map τ₁ τ₂ : Eq, Result τ₁ τ₂ : Eq

            Δ ⊢ τᵢ : Eq  (each i)            Δ ⊢ σᵢ[τ̄/ᾱ] : Eq  (each field i of R)
(Eq-Prod)  ──────────────────────    (Eq-Rec) ───────────────────────────────────
            Δ ⊢ τ₁ × … × τₙ : Eq                       Δ ⊢ R⟨τ̄⟩ : Eq

            every variant Vⱼ of enum R has Δ ⊢ σ[τ̄/ᾱ] : Eq for every σ ∈ σ̄ⱼ
(Eq-Enum)  ─────────────────────────────────────────────────────────────────
                                Δ ⊢ R⟨τ̄⟩ : Eq

(Ord-Base)  Δ ⊢ ι : Ord     for ι ∈ {Int, Float, Str, Bool}

            Δ ⊢ τᵢ : Ord  (each i)           Δ ⊢ σᵢ[τ̄/ᾱ] : Ord  (each field i of record R)
(Ord-Prod) ───────────────────────   (Ord-Rec) ─────────────────────────────────────────
            Δ ⊢ τ₁ × … × τₙ : Ord                        Δ ⊢ R⟨τ̄⟩ : Ord

(Key-Base)  Δ ⊢ ι : Key     for ι ∈ {Int, Str, Bool}
```

There is no rule for `τ →ε τ`, so a function type has no bound, and neither does anything that needs one
for a function type. `Unit` is `Eq` but not `Ord`; `List`, `Option`, `Map`, `Result`, enums and function types
are not `Ord`; only Int, Str, Bool and bounded variables are `Key`. Option and Result are `Eq` only
when their type arguments are (Eq-Ctor): `Option⟨Int → Int⟩` is not `Eq` although `None` holds no
function. An enum is `Eq` only when every field of every variant is `Eq`, so an enum with a function
payload, such as `enum E { A(Int → Int), B }`, is not `Eq`, and `==` on it is rejected (E105). Before
December 23 one variant without functions was enough; that made (TInst) accept `E` for a bound `Eq`
and broke Theorem 2 and Lemma 8. *(changed December 23, 2026, approved by Hardik; proofs/FINDINGS.md F-05)*

The rules are read **coinductively** (as the greatest fixed point) for recursive record and enum names,
so `Tree⟨Int⟩ : Eq` holds although `Tree`'s fields mention `Tree`. This is what `satisfies` in
`src/types.rs` computes with its `seen` set. Values are finite, so the comparisons below still terminate.

> **Amendment A, part 1 (approved by Hardik, December 23, 2026).**
>
> *Syntax.* `types τ ::= … | BigInt | Heap τ`. `BigInt` is an integer of any size; `Heap τ` is a
> priority queue of `τ`s whose `pop` and `peek` give the least item under `<` at `τ`.
>
> *Base types.* `ι` also ranges over `BigInt`, in all three base rules:
>
> ```
> (Eq-Base)   Δ ⊢ ι : Eq      for ι ∈ {Int, Float, Str, Bool, Unit, BigInt}
> (Ord-Base)  Δ ⊢ ι : Ord     for ι ∈ {Int, Float, Str, Bool, BigInt}
> (Key-Base)  Δ ⊢ ι : Key     for ι ∈ {Int, Str, Bool, BigInt}
> ```
>
> *New and extended rules.*
>
> ```
>               Δ ⊢ τ : Ord                         Δ ⊢ τ : Eq
> (Ord-List)  ────────────────────    (Eq-Ctor)  ─────────────────────────────────────────────
>             Δ ⊢ List τ : Ord                    Δ ⊢ List τ : Eq, Option τ : Eq, Heap τ : Eq
>
>               Δ ⊢ τ : Ord
> (Heap-Wf)   ─────────────────      (a type Heap τ, written or inferred, is well formed only if
>             Δ ⊢ Heap τ wf           τ : Ord; otherwise E105, "τ does not support heap items")
> ```
>
> There is no rule that gives `List τ : Key`, and none that gives `Heap τ` the bound `Ord` or `Key`: a
> list may be `Ord` but is never a map key (E028, E105), and a heap is only `Eq`. So, with this
> amendment, the sentence above reads: `Unit` is `Eq` but not `Ord`; `Option`, `Map`, `Result`, `Heap`,
> enums and function types are not `Ord`, and `List τ` is `Ord` exactly when `τ` is; only Int, Str,
> Bool, BigInt and bounded variables are `Key`. (Heap-Wf) makes every `Heap τ` in a typed program
> have `τ : Ord`, so (Eq-Ctor) for `Heap τ` always applies through (B-Ord-Eq).

### 2.2 Type abstraction and comparison (draft 2)

```
          Δ, α:B̄; Γ ⊢ v : τ ! ∅      α ∉ ftv(Γ)
(TGen)  ─────────────────────────────────────────
          Δ; Γ ⊢ Λα:B̄. v : ∀α:B̄. τ ! ∅

          Δ; Γ ⊢ t : ∀α:B̄. τ ! ε     Δ ⊢ τ' : B  for every B ∈ B̄
(TInst) ──────────────────────────────────────────────────────────
          Δ; Γ ⊢ t [τ'] : τ[τ'/α] ! ε

          Γ ⊢ t₁ : τ ! ε₁    Γ ⊢ t₂ : τ ! ε₂    Δ ⊢ τ : Eq
(Eq)    ──────────────────────────────────────────────────────
          Γ ⊢ t₁ == t₂ : Bool ! ε₁ ∪ ε₂

          Γ ⊢ t₁ : τ ! ε₁    Γ ⊢ t₂ : τ ! ε₂    Δ ⊢ τ : Ord
(Ord)   ──────────────────────────────────────────────────────
          Γ ⊢ t₁ < t₂ : Bool ! ε₁ ∪ ε₂
```

(Eq) has no `ε_eq` any more: with the strict (Eq-Enum), no value of an `Eq` type holds a function, so
`==` at an `Eq` type never aborts. *(changed December 23, 2026, approved by Hardik; proofs/FINDINGS.md F-05)*

(TGen) has the same value restriction as (EGen). `t != t`, `<=`, `>` and `>=` are defined from `==` and
`<`. `contains` and `index_of` need `Eq`; `sort`, `min` and `max` need `Ord`; a `Map τ₁ τ₂` that is built
or written needs `Δ ⊢ τ₁ : Key` (prototype codes E105 and E028).

**Effects of unification.** The prototype infers by unification. Unifying two function types
`τ₁ →ε τ₂` and `τ₁ →ε' τ₂` at the top of a type, or in a result position, gives both the type
`τ₁ →(ε ∪ ε') τ₂`: that is a use of (Sub) on each side, so it adds no rule and can only make the
checker require more effects than a value has, never fewer. A function type in **argument position**
(the parameter type of another function type, at any depth below it) is invariant under (Sub), so
there unification joins nothing: the two effects must be equal, and otherwise the types do not unify.
For example, `(Int →∅ Int) →∅ Int` and `(Int →{Io} Int) →∅ Int` do not unify; before this change their
join let a pure caller pass an `Io` function to a function that promised to call only pure ones.
Inside a list, option, tuple or record (which have no subtyping, B6), a join of element types is the
use of (Sub) on each element before the value is built, and is allowed only where (Sub) allows it.
*(changed December 23, 2026, approved by Hardik; proofs/FINDINGS.md F-07)*

### 2.3 The derived order (draft 2)

`<` on base types is the usual order, with `false < true` and Str ordered lexicographically by Unicode
scalar value. On tuples and records it is lexicographic, element by element or field by field in the order
the fields are declared:

```
                 v₁ = w₁, …, vₖ₋₁ = wₖ₋₁     vₖ ≠ wₖ
(Cmp-Lex)  ───────────────────────────────────────────────────────    (and false if every vᵢ = wᵢ)
            (v₁, …, vₙ) < (w₁, …, wₙ)  —→  vₖ < wₖ
```

A record `R{f₁ = v₁, …}` compares as the tuple of its field values in declaration order. By (Ord-Prod) and
(Ord-Rec), every `vₖ < wₖ` reached is again at an `Ord` type, so `<` at an `Ord` type never reaches a
function and never aborts.

> **Amendment A, part 2 (approved by Hardik, December 23, 2026).** `<` on
> `BigInt` is the usual order of the integers. Lists compare lexicographically, and a list that is a
> proper prefix of another comes first:
>
> ```
>                 v₁ = w₁, …, vₖ₋₁ = wₖ₋₁     vₖ ≠ wₖ     k ≤ min(m, n)
> (Cmp-List)  ─────────────────────────────────────────────────────────────
>              [v₁, …, vₘ] < [w₁, …, wₙ]  —→  vₖ < wₖ
>
>              vᵢ = wᵢ for every i ≤ min(m, n)
>             ──────────────────────────────────────────   (so [] < [v], and [1, 2] < [1, 2, 0])
>              [v₁, …, vₘ] < [w₁, …, wₙ]  —→  m < n
> ```
>
> By (Ord-List), every `vₖ < wₖ` reached is again at an `Ord` type, so, as for tuples and records, `<`
> on a list at an `Ord` type never reaches a function and never aborts. Two heaps are equal when they
> hold the same multiset of items (`==` at `Heap τ` compares the items sorted by `<` at `τ`), which
> (Heap-Wf) makes well defined.

### How the surface language maps onto the core

| Surface Drics | Core rule | Prototype check |
|---|---|---|
| `fn f(x: T) -> U uses E { body }` | `body : U ! ε` with `ε ⊆ E ∪ {Panic, Div}` | E003 (missing effect), W001 (unused) |
| `fn map<T, U>(xs, f: fn(T) -> U uses e) -> List<U> uses e` | `Λα. Λβ. Λe. λxs. λf. …` with `f : α →e β` | 0.5: checked once (TGen); type and effect arguments inferred per call (TInst, EInst) |
| `fn largest<T: Ord>(xs: List<T>) -> Option<T>` | `Λα:{Ord}. …` | 0.5: E105 for a missing bound, in the body or at a call |
| `a < b`, `xs.sort()`, `min`, `max` on records and tuples | (Ord) with (Ord-Prod), (Ord-Rec); (Cmp-Lex) | 0.5 |
| `a == b` on an enum with a function payload | not typed: the enum is not `Eq` (Eq-Enum, 2A, F-05) | 0.9.8: E105, with a fix that suggests `match` (before 0.9.8: accepted, R006 if two functions met) |
| a function type in argument position, as in `[pure_apply, ignore]` | (S-Arr) keeps the argument type fixed: its effects must match exactly (3A, F-07; B6) | 0.9.8: E033; R006 at run time stays as a second line of defense |
| a type argument of a record or enum, as an `R<Fn(Unit) -> Int>` used as an `R<Fn(Unit) -> Int uses Io>` | no subtyping under `R⟨τ̄⟩` (B6): the arguments are equal, effects included, whatever the variance of the parameter in the fields and payloads | 0.9.17: E033; every function type in a written type argument of a record or enum is fixed as in argument position, and the type arguments of a value whose type is not written are inferred from its fields and uses (before 0.9.17: covariant, unsound where the parameter occurs in a function argument, F-17; R012 at run time) |
| `a == b`, `a < b` or a bound `T: Eq`, `T: Ord`, `T: Data` on a record or enum `R<τ̄>` | (Eq-Rec), (Eq-Enum), (Ord-Rec) at the instantiated `R⟨τ̄⟩`, coinductively (`Check.chk`) | 0.9.17: E105, decided on `R<τ̄>` with the instantiated types assumed while they are decided; past 64 nested records and enums, 20000 in all, or arguments of 2000 types, the answer is no (before 0.9.17: decided by name, unsound, F-17; R006 at run time) |
| `fn(x: A) -> T { body }`, a function literal with a written return type | the body is checked against `T`, as for a named function | 0.9.17: E025 for a returned function with other effects, E033 inside a returned value (before 0.9.17: not checked, F-17) |
| `requires P`, `ensures Q` | `P : Bool ! ε` with `ε ⊆ {Panic, Div}`: no user-visible effect, but **may abort** (Theorem 4) | E006; since 0.9.8 a panic in a contract is reported as a contract failure (R001 or R002, the error as a note), and a step limit (1000000 calls and loop iterations) stops a contract that does not terminate (4A, F-06), on every engine |
| `#[never_panics]` | `ε ∌ Panic` | not yet |
| `#[total]` | `ε ∩ {Panic, Div} = ∅` | not yet |
| `test "t" with Db = FakeDb.new() { … }` | `with Db = p in t` | not yet |

`Panic` and `Div` (may not terminate) are inferred, never written in `uses`. Treating them as effects
answers one of Rattle's open questions ("each statement has its own mechanism"): `#[total]` and
`#[never_panics]` are just effect constraints. `Div` is added to any recursive call and loop that the
termination checker cannot prove decreasing.

## 3. Semantics

Small-step reduction with a trace: `t —α→ t'`, where `α` is a label `ℓ` for an operation, or silent.

- **β-reduction** and the other pure steps are silent.
- `op_ℓ(v) —ℓ→ r` for some result `r` of the right type. The model is non-deterministic in `r`, so the
  outside world is arbitrary.
- `abort` steps to a stuck **error state** `⊥` that is distinguished from being stuck by a type error.
- Inside `with ℓ = p in t`, an `op_ℓ` is replaced by a call to `p`'s operation, so its label is whatever
  `p` does, not `ℓ`.

## 4. Theorems to prove

1. **Progress.** Assume every primitive's result type `τ_out(op)` has a value (Amendment B, B1). If
   `∅ ⊢ t : τ ! ε`, then `t` is a value, or `t` steps, or `t = abort` (when `Panic ∈ ε`). A well-typed
   program is never stuck for a type reason.
2. **Preservation.** If `Γ ⊢ t : τ ! ε` and `t —α→ t'`, then `Γ ⊢ t' : τ ! ε'` for some `ε' ⊆ ε`.
   Draft 2: both theorems include `∀α:B̄`; the new case is `(Λα:B̄. v) [τ] —→ v[τ/α]`, which needs a
   type-substitution lemma that preserves the bound judgment (if `Δ, α:B̄ ⊢ σ : B'` and `Δ ⊢ τ : B` for
   each `B ∈ B̄`, then `Δ ⊢ σ[τ/α] : B'`).
3. **Effect safety.** If `∅ ⊢ t : τ ! ε` and `t —α₁→ … —αₙ→ t'`, every non-silent `αᵢ` is in `ε`.
   *This is the promise in the signature.*
4. **Purity of contracts.** Assume, as for Theorem 1, that every `τ_out(op)` has a value.
   (a) *Contracts may abort.* If `∅ ⊢ P : Bool ! ε` with `ε ⊆ {Panic, Div}`, evaluating `P` performs no
   operation (no evaluation of `P` has a non-silent step), and every evaluation of `P` that cannot step
   further ends in `true`, `false` or `abort`. In the core, which has no recursion, every evaluation of
   `P` is also finite; in the surface language a contract with `Div` may not terminate, and a step limit
   stops it. A contract that ends in `abort`, or hits the step limit, is reported as a contract failure.
   (b) If `∅ ⊢ P : Bool ! ∅`, then in addition `P` has no infinite evaluation, and every evaluation
   that cannot step further ends in `true` or `false`.
   *(changed December 23, 2026, approved by Hardik; proofs/FINDINGS.md F-06)* Before, the theorem had only part (b), and the
   table said contracts are "pure and total", which the prototype never checked.
5. **Capability elaboration is correct.** The translation `⟦·⟧` that turns each `uses ℓ` into an extra
   parameter of type `Cap ℓ` produces a well-typed program in a calculus with **no ambient authority**,
   where `op_ℓ` requires a `Cap ℓ` value, and `⟦t⟧` has the same traces as `t`.
6. **Sandboxing.** If a package's code type-checks with every exported function's effects in `E`, then no
   execution of a program that links it performs an operation outside `E` *from that package's code*.
   This follows from 3 and 5, given two language rules that the proof makes explicit: no global
   variables, and `Unsafe` is an ordinary effect.

7. **Bound soundness (lemma, draft 2).** If `∅ ⊢ τ : Ord` and `v`, `w` are closed values of type `τ`,
   then `v < w` reduces to `true` or `false` without `abort`. If `∅ ⊢ τ : Eq`, the same holds for
   `v == w`. *(changed December 23, 2026, approved by Hardik; proofs/FINDINGS.md F-05)*: the `Eq` half needed an exception for (Eq-Enum) over a
   variant that holds a function, which 2A removed.
8. **Effects are parametric (lemma, draft 2).** Instantiating a type variable does not change effects:
   if `Δ, α:B̄; Γ ⊢ t : σ ! ε` and `Δ ⊢ τ : B` for every `B ∈ B̄`, then
   `Δ; Γ[τ/α] ⊢ t[τ/α] : σ[τ/α] ! ε`. *(changed December 23, 2026, approved by Hardik; proofs/FINDINGS.md F-05)*: the bound premise was missing, and
   the old (Eq-Enum) made the lemma false even with it. So a generic function's
   effects are exactly its `uses` and those of its effect variables, whatever types it is called at.

**Theorems 5 and 6 are deferred to before gate G3** (PRODUCTION.md) *(December 23, 2026, approved by
Hardik; proofs/FINDINGS.md F-12)*. They cannot be stated yet. Before they can be proved, this document
must define: (1) the target calculus, the type `Cap ℓ` and the translation `⟦·⟧`, including `Λe. v`
and `t [ε]`; (2) whether `with` is lexical or dynamic: B3 makes it dynamic, and with a dynamic `with`
"`⟦t⟧` has the same traces as `t`" is probably false, so either `with` becomes lexical or Theorem 5
excludes it; (3) packages, linking and the attribution of each trace label to the package whose code
performs it, including callbacks; and (4) the rule "no global variables" as part of the calculus.
Theorems 1 to 4 and Lemmas 7 and 8, the G1 requirement, do not depend on these.

*Status (December 23, 2026, pending Hardik's review; proofs/FINDINGS.md F-14 to F-16):* Theorem 6 is
proved in the Lean model (`theorem6_sandboxing`) for a reading of linking and attribution that the
model makes explicit, and needs every effect in the exports' types in `E`, not only their `uses`
(proposed Amendment C1; the narrow reading is false). Theorem 5 is false with the dynamic `with` of
B3, Lean-checked (proposed Amendment C2); it is not proved. The audit of every primitive found no
primitive outside the effect system and three imprecise labels (F-16).

Theorem 6 is false if any primitive escapes the effect system. The proof is therefore also an audit: every
primitive in the standard library must be assigned a label in the model.

## 5. Mechanization plan

- **Prover:** Lean 4. It is executable, so the model doubles as a reference type checker, and AI proof
  assistants are strongest in it today. Rocq is the fallback; the WebAssembly community's SpecTec work
  shows that both are practical for language specifications.
- **Encoding:** de Bruijn indices for terms and effect variables; effects as finite sets of labels and
  variables.
- **Size:** the comparable proofs for small effect calculi are a few thousand lines. Draft 2's bounded
  type abstraction is System F with a fixed set of predicates; it adds the substitution lemma above and
  Lemmas 7 and 8, not a new proof technique. Estimate one
  engineer for 3 to 4 months, with AI assistance, for theorems 1 to 4, and 2 more months for 5 and 6.
- **Link to the compiler:** the Lean model exports an executable checker. A property-based test
  generates random core programs, runs both checkers, and fails on any disagreement. This makes the
  proof protect the real compiler, not only the paper rules.
- **Out of scope for this model:** user-defined traits (the bounds of Section 2.1 are a fixed,
  built-in set), mutation, reference counting and
  concurrency. Each gets its own model later only if a review finds a risk there. Memory safety comes
  from implementing the runtime in Rust and from testing (see PRODUCTION.md, Section 4).

## 6. Known open questions

- **Effect inference on recursive groups.** Mutually recursive functions without signatures need a
  fixpoint over effect sets. Drics requires signatures on all top-level functions, which avoids this, but
  closures defined inside loops need a rule.
- **Higher-rank effects.** `fn run(f: fn() -> Unit uses e)` is rank 1 and fine. A parameter that must
  itself be effect-polymorphic is rank 2, which the core forbids. The decision to forbid it needs
  validating against real programs in the Phase 0 follow-up.
- **Recursive types through function fields (F-11, B7).** `type Loop { f: Fn(Loop) -> Bool }` gives a
  non-terminating program without recursion and so without `Div`. The core avoids it only because it
  has no field access. Before field access enters the model, either forbid such negative occurrences
  or add `Div` to calls through function values read from recursive types.
- **`Div` precision.** Overly conservative termination checking makes `#[total]` annoying. Measures
  (decreasing arguments) are planned, as in Rattle, but are not in this model.

## 7. Amendment B: the points the Lean model had to choose (approved by Hardik, December 23, 2026)

> **AMENDMENT B, APPROVED.** Hardik approved writing it on December 23, 2026 (decision 6, "yes
> continue"), and approved the text, with the coordinator's B6 note on surface covariance, the same day
> ("yes continue as suggested", docs/APPROVALS.md). It is part of the model. It fills the points that proofs/FINDINGS.md lists as underspecified (F-01, F-02,
> F-03, F-08 to F-13), each time with the choice the Lean model in `proofs/` already makes, so that
> this text and the model agree. Where a part says "replaces", it replaces the earlier text. No rule of Sections 1 to 4 changes in meaning except where a part says so.

**B1. Values, literals and primitives (F-01).**

- *Values in the core.* The core has values only for `Int` (`n`), `Bool` (`b`), `Unit` (`()`),
  functions (`λx:τ. t`, `Λe. v`, `Λα:B̄. v`), tuples `(v₁, …, vₙ)`, records `R{f = v, …}` and providers
  (B3). `Float`, `Str`, `BigInt`, `List`, `Option`, `Map`, `Result`, `Heap` and enums are **opaque in
  the core**: they have types and bound rules but no values, so (Cmp-List), heap equality and `==` on
  enums are checked against the prototype, not proved.
- *`()` and the empty tuple are different terms*: `()` is the `Unit` value, and the 0-tuple is
  written `( )` of type `×()`, the product of no types.
- *Tuples, projection and records.*

  ```
           Γ ⊢ tᵢ : τᵢ ! ε  (each i)                   Γ ⊢ t : τ₀ × … × τₙ₋₁ ! ε    0 ≤ i < n
  (Tup)  ─────────────────────────────────    (Proj) ──────────────────────────────────────
           Γ ⊢ (t₁, …, tₙ) : τ₁ × … × τₙ ! ε                 Γ ⊢ t.i : τᵢ ! ε

           fields(R) = f₁:σ₁, …, fₙ:σₙ     vᵢ a value with Γ ⊢ vᵢ : σᵢ[τ̄/ᾱ] ! ∅  (each i)
  (Rec)  ─────────────────────────────────────────────────────────────────────────
                               Γ ⊢ R{f₁ = v₁, …, fₙ = vₙ} : R⟨τ̄⟩ ! ∅
  ```

  The components of (Tup) share one `ε`; by (Sub) that is the same as the union of their effects.
  `t.i` counts from 0. A record is built only from values, and the core has **no field access**
  (see B7).
- *Primitives.* Each `op_ℓ` has a base type `τ_in(op)` and a base type `τ_out(op)`, and its label `ℓ`
  is **user-visible**: `Panic` comes only from `abort`, and `Div` only from recursion. Pure built-ins
  such as `+` and `len` are not primitives of the core (B9).
- *Inhabited result types.* Theorems 1 and 4 assume that every `τ_out(op)` has a value, that is, is
  `Int`, `Bool` or `Unit`. Without it Progress is false: `op(())` with `τ_out = Str` is well typed and
  stuck (Lean: `progress_needs_inhabited`).

**B2. `abort` (F-02).** Replaces the `⊥` sentence of Section 3: "For every evaluation frame `F`,
`F[abort] —→ abort`, a silent step. `abort` is the error state: it does not step, and it is
distinguished from a term that is stuck because of a type error." So `abort` inside any evaluation
context reaches the top in finitely many steps, and "`t = abort`" in Theorem 1 is that final state.
Evaluation is call by value, left to right; the frames are `□ t`, `v □`, `let x = □ in t`,
`if □ then t else t`, `op(□)`, `□ [ε]`, `□ [τ]`, `(v, …, □, t, …)`, `□.i`, `□ == t`, `v == □`,
`□ < t`, `v < □`, `with ℓ = □ in t` and `with ℓ = v in □`.

**B3. Providers and the reduction of `with` (F-03).**

- *Type.* `types τ ::= … | Provider⟨ℓ, ε⟩`, the type of a provider for the user-visible label `ℓ`
  whose operations have the latent effect `ε`. In (With), `p : Provider⟨ℓ, ε_l⟩` and `eff(p)` is
  `ε_l`, the `ε` of `p`'s type, not a function of the term `p`.
- *Values.* `v ::= … | prov ℓ {o ↦ h_o}`, with an operation `h_o` for every primitive `o` with label
  `ℓ`:

  ```
            h_o a value with Γ ⊢ h_o : τ_in(o) →ε τ_out(o) ! ∅   for every o with label ℓ
  (Prov)  ─────────────────────────────────────────────────────────────────────────────
            Γ ⊢ prov ℓ {o ↦ h_o} : Provider⟨ℓ, ε⟩ ! ∅
  ```
- *Reduction.* `with ℓ = p in t` evaluates `p`, then `t`. With `p` a provider value:

  ```
  with ℓ = p in w  —→  w                                    (w a value)
  with ℓ = p in E[op_o(v)]  —→  let x = h_o v in with ℓ = p in E[x]
                                       (label(o) = ℓ, v a value of type τ_in(o), E has no frame with ℓ = _ in □)
  ```

  Both steps are silent. The provider's operation runs **outside** the `with`, so its own `op_ℓ` is
  not handled again and its labels are "whatever `p` does". A step labelled `ℓ` never passes out of
  a `with ℓ = v in □` frame: it is handled instead.
- *Handling is dynamic*: the `with` handles every `op_ℓ` that its body reaches while it runs, also
  through a function value made elsewhere; a function value returned out of the `with` is no longer
  handled. This matters for Theorem 5 (Section 4, deferral note).

**B4. The reduction of `==` and the equality in (Cmp-Lex) (F-08).**

```
n == m  —→  (true if n = m, else false)          b == b'  —→  (true if b = b', else false)
() == ()  —→  true                               ( ) == ( )  —→  true
(v₁, v̄) == (w₁, w̄)  —→  if v₁ == w₁ then (v̄) == (w̄) else false
R{f̄ = v̄} == R{f̄ = w̄}  —→  (v̄) == (w̄)
v == w  —→  abort        when v and w are both functions (λ, Λe, Λα) or providers (R006)
```

The last rule is unreachable at an `Eq` type, since no `Eq` type holds a function (2A). On `Bool`,
`b < b'` is `not b and b'` (so `false < true`). In (Cmp-Lex) and (Cmp-List), `vᵢ = wᵢ` and `vₖ ≠ wₖ`
are **syntactic equality of values**, not `==`. At an `Ord` type no value holds a function, so this
does not depend on how functions compare. `Float` NaN and `-0.0` are outside the core (B1); their
behaviour under `<`, `==` and sorting belongs to the Reference.

**B5. (Heap-Wf) and map keys (F-09).** The core has no judgment `Δ ⊢ τ wf`. (Heap-Wf) and "a `Map τ₁ τ₂`
needs `Δ ⊢ τ₁ : Key`" are checks of the surface checker on every type that is written or inferred
(E105, E028); no rule of Section 2 has them as premises. Theorems 1 to 4 do not depend on them, because
heaps and maps have no values in the core (B1). Replaces the last sentence of Amendment A, part 1:
"(Heap-Wf) gives every `Heap τ` that the checker accepts `τ : Ord`, and so `τ : Eq` by (B-Ord-Eq),
which is the premise of (Eq-Ctor) for `Heap τ`."

**B6. The depth of subtyping (F-10).** Subtyping is exactly these two rules:

```
                          ε ⊆ ε'      τ₂ <: τ₂'
(S-Refl)  τ <: τ       (S-Arr)  ────────────────────────────
                                 τ₁ →ε τ₂ <: τ₁ →ε' τ₂'
```

There is no subtyping under `List`, `Option`, `Map`, `Result`, `Heap`, tuples, records, `∀e`, `∀α` or
`Provider`: `List (Int →∅ Int)` is not a subtype of `List (Int →{Io} Int)`. `<:` is transitive and
stable under substitution of types and effects (Lean: `SubTy.trans`, `SubTy.subst`). (S-Arr) keeps the
argument type `τ₁` fixed, as 3A requires.

*The surface checker is allowed more* (coordinator's review, December 23, 2026): because values are
immutable, it treats `List`, `Option`, `Result`, tuples and the values of `Map` **covariantly**, so a
`List<Fn(Int) -> Int>` may be passed where a `List<Fn(Int) -> Int uses Io>` is expected (a pure
function may stand in for one that may print; the prototype accepts this, and since 0.9.8 refuses the
opposite with E033). It must never do the opposite, and an argument position stays exact (3A). This
covariance is not part of the core and is not proved; it is checked by tests
(`a_list_of_pure_functions_may_go_where_effects_are_allowed` and
`a_list_of_effectful_functions_may_not_go_where_none_are_allowed` in tests/language.rs).

**B7. Recursive types and termination (F-11).** The core has no field access and no recursion, so
every well-typed closed term of the core terminates (Lean: `termination`), and no `Div` is ever
introduced. Termination in Theorem 4 is a statement about the core. In the surface language a record
type that mentions itself through a function field gives a non-terminating program without recursion
and so without `Div`; for contracts, 4A's step limit stops it. How the core will treat such types is
open (Section 6).

**B8. Theorems 5 and 6 (F-12).** Deferred to before G3, with the definitions they need listed in
Section 4. They are not part of the G1 requirement.

**B9. Smaller points (F-13).**

1. There is no well-formedness judgment for types: an unbound `α`, or `R⟨τ̄⟩` with the wrong number of
   arguments, is not ruled out by a rule. Theorems 1 to 4 do not need one.
2. In (EInst), `ε` is the instantiated effect and `ε'` the effect of `t`, the opposite of their roles in
   (Sub).
3. Theorem 2 holds with `ε' = ε`, which is stronger than stated. Lemma 7 follows from Theorem 4(b).
4. In the model effects are predicates on labels and effect variables, a generalization of finite sets;
   all the set laws of Section 1 hold.

> *End of Amendment B.*
