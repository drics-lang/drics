# Findings from mechanizing CORE_CALCULUS.md

These come from writing `docs/CORE_CALCULUS.md` (draft 2 with Amendment A, approved December 23,
2026) in Lean 4. CORE_CALCULUS.md is trusted base, so **the Lean model does not change it silently.**
Wherever the text was ambiguous, the model made a choice and recorded it here; wherever it was wrong,
the model proved a counterexample.

**Status, December 23, 2026.** Hardik decided these findings ("yes continue", docs/APPROVALS.md):
1A (F-04), 2A (F-05), 3A (F-07), 4A (F-06), and 6 (write Amendment B for F-01–F-03 and F-08–F-13,
defer Theorems 5–6 to before G3). CORE_CALCULUS.md now has 1A–4A in its rules and theorems, and
Amendment B (Section 7), **approved by Hardik on December 23, 2026** (docs/APPROVALS.md). The Lean model follows the new text:

- `Mode.paper` is the text as changed on December 23. Theorems 1 to 4 and Lemmas 7 and 8 are proved
  for it.
- `Mode.dec22` is the rules as written before December 23. It is kept only for the historical
  counterexamples in `Drics/BeforeDec23.lean` (formerly `Counterexamples.lean`), which show why the
  text was changed. They do not apply to the current text, and `paper_rejects_t05` and
  `paper_rejects_p04` show that the current rules reject the examples.

The findings below are kept as written when they were found, with a **Status** line added to each.
"Proposed correction" sections describe the proposals Hardik chose from.

Severity:

- **A**: a stated theorem or lemma is false as written, with a Lean-checked counterexample.
- **B**: the text is underspecified, so the model had to choose.
- **C**: minor issues, or notes.

Contents:

| # | Severity | Summary | Status (December 23, 2026) |
|---|---|---|---|
| F-01 | B | Missing syntax: no literals or values for most types; Progress needs inhabited result types | Amendment B, B1 (approved December 23, 2026); Theorems 1 and 4 state the assumption |
| F-02 | B | `abort` and `⊥` | Amendment B, B2 (approved December 23, 2026) |
| F-03 | B | `Provider ℓ`, provider values, `eff(p)` and the `with` reduction are undefined | Amendment B, B3 (approved December 23, 2026) |
| F-04 | **A** | `with Panic` (or `with Div`) hides `Panic`, which breaks Theorems 2 and 4 | **Resolved by 1A** in the text; proved |
| F-05 | **A** | (Eq-Enum) with `ε_eq` is not stable under (TInst), which breaks Theorem 2 and Lemma 8 | **Resolved by 2A** in the text; proved. Checker change done in prototype 0.9.8 (E105) |
| F-06 | **A** (prototype) | The prototype accepts contracts that can panic, or that do not terminate | **Resolved by 4A** in the text (Theorem 4(a), table row); proved. Run-time change done in prototype 0.9.8 (R001/R002 with the inner error as a note; 1000000-step limit; all engines) |
| F-07 | **A** | The "effect join of unification" is not two uses of (Sub); the prototype's checker accepts an effect leak | **Resolved by 3A** in the text; model has invariant argument subtyping. Checker change done in prototype 0.9.8 (E033) |
| F-08 | B | No reduction rule for `==`; (Cmp-Lex) uses meta-level equality | Amendment B, B4 (approved December 23, 2026) |
| F-09 | B | (Heap-Wf) and the `Key` requirement are not connected to any typing rule | Amendment B, B5 (approved December 23, 2026) |
| F-10 | B | Subtyping depth is unspecified | Amendment B, B6 (approved December 23, 2026), with 3A |
| F-11 | B | Recursive types with function fields give non-termination without `Div` | Amendment B, B7 (approved December 23, 2026); the core question is open (Section 6); 4A's step limit covers contracts |
| F-12 | B | Theorems 5 and 6 are underspecified, and Theorem 5 is probably false with a dynamic `with` | **Deferred to before G3** (decision 6); Section 4 lists what must be defined first |
| F-13 | C | Smaller points: tuples and projection, well-formedness, `Div`, pure primitives, notation | Amendment B, B1 and B9 (approved December 23, 2026) |
| F-14 | B | Theorem 6: "every exported function's effects" must count every effect in the exports' types, not only their top-level `uses` | **Approved December 23, 2026** (Amendment C, C1; docs/APPROVALS.md). Theorem 6 **proved** under C1 (`theorem6_sandboxing`); the narrow reading is false (`narrow_reading_false`). The prototype's E610 already behaves like C1 |
| F-15 | **A** | Theorem 5 is false with the dynamic `with` of B3 | **Decided: C2(a)** (Hardik, December 23, 2026: Theorem 5 excludes `with`). Lean-checked counterexample (`t5_all_runs_silent`). Theorem 5 **proved without `with`**: F-18 |
| F-16 | B (security) | Audit of every primitive (Theorem 6, Section 4): three intrinsics read more than their label says | **Fixes approved December 23, 2026.** No primitive escapes the effect system; three labels are imprecise (M1–M3), one integrity issue (N1). `src/` changes need issues. 0.9.15 (approved December 23, 2026, docs/APPROVALS.md): N1 fixed (E034, intrinsic calls bind to the built-in), M1 and M2 fixed; M3 and the native `env_vars` filter left as they are |
| F-17 | **A** (prototype) | The checker differential test (executable checker `Drics/Check`, driver `bench/timers/differential/`) finds that `drics check` 0.9.14 (1) makes record and enum type arguments covariant, which lets a pure function perform an effect; (2) decides `Eq`/`Ord` of a recursive generic record by its name, so `==` at an `Eq` type reaches functions (R006); (3) does not check a function literal's written return type for the latent effects of the function it returns | **Approved December 23, 2026 (docs/APPROVALS.md), as the 0.9.17 checker changes.** Found by the first runs |
| F-18 | B | Theorem 5 needs a target calculus, `Cap ℓ` and `⟦·⟧`, which CORE_CALCULUS.md does not define (Section 4, deferral note item (1)) | **Pending Hardik's review of the definitions.** The model defines them (`Drics/Cap/`) and **proves Theorem 5 under C2(a)** (`theorem5_capability_elaboration`, `theorem5_same_traces`). Proposed text for CORE_CALCULUS.md in F-18 |

---

## F-01 (B): the grammar has no literals for most types, and Progress needs inhabited result types

**Status: Amendment B, B1 (approved December 23, 2026)**: the types without values are opaque in the core; tuple, projection and record rules; base `τ_in` and `τ_out`; user-visible primitive labels (Lean: `Sig.lbl_visible`); Theorems 1 and 4 state the inhabited-result assumption.

**Passages.** Section 1:

```
expressions t  ::= x | n | b | () | λx:τ. t | ...
values      v  ::= n | b | () | λx:τ. t | Λe. v | Λα:B̄. v | (v, …, v) | R{f = v, …}
```

Section 3: "`op_ℓ(v) —ℓ→ r` for some result `r` of the right type."

Theorem 1: "If `∅ ⊢ t : τ ! ε`, then `t` is a value, or `t` steps, or `t = abort`".

**Problems.**

1. **No values for most types.** The grammar has no values or literals of type `Float`, `Str`,
   `BigInt`, `List τ`, `Option τ`, `Map τ τ`, `Result τ τ`, `Heap τ`, or any enum.
   - (Cmp-List), heap equality, the list half of Lemma 7 and `==` on enums (the whole reason for
     the `ε_eq` side condition) are therefore unreachable in the core.
   - None of them can be tested or proved meaningful there.
2. **Records and tuples are incomplete.**
   - `R{f = v, …}` is a value but not an expression, so a record can't be built from non-value
     parts.
   - No term reads a record field.
   - No typing rule covers `(t, …, t)`, `t.i` or `R{…}`.
3. **Progress fails for result types without values.** A primitive whose `τ_out` is `Str`, `Float` or
   `BigInt` breaks Progress. `op(())` with `τ_out = Str` is well typed, not a value and not `abort`,
   and it cannot step, because no `r` "of the right type" exists. This is Lean-checked as
   `progress_needs_inhabited`.
4. **The types of `op` are unrestricted.** `τ_in(op)` and `τ_out(op)` can be any types, including
   function types. The model restricts them to base types.
5. **`()` is ambiguous.** It is both the `Unit` value and the empty tuple. The model gives them two
   different terms.
6. **The base of `t.i` is not given.** The text does not say whether `t.i` counts from 0 or from 1.
   The model counts from 0.

**What the model does.**

- `Sig` gives each primitive base input and output types.
- Theorem 1 (and therefore Theorem 4 and Lemma 7) takes the hypothesis
  `hinh : ∀ o, ∃ r, BaseVal (tout o) r`, meaning every result type has a value. Only `Int`, `Bool`
  and `Unit` have values.
- Records have a value form `recv R vs` with a typing rule. Enums have no values.

**Proposed correction.**

1. Add literals for `Float`, `Str` and `BigInt`, and value forms for lists, options, maps, results,
   heaps and enum variants. Alternatively, state explicitly that these types are opaque in the core
   and that their rules are only checked against the prototype.
2. Add the tuple, projection, record and record-field typing rules.
3. State that `τ_in` and `τ_out` are base types, or any closed first-order types with values.
4. Add to Theorem 1 the assumption that every `τ_out(op)` has a value.

---

## F-02 (B): `abort` and `⊥`

**Status: Amendment B, B2 (approved December 23, 2026)**, which is the model's choice below. The Lean rule is `Step.abortF`.

**Passage.** Section 3 says "`abort` steps to a stuck **error state** `⊥` that is distinguished from
being stuck by a type error." Theorem 1 says "… or `t = abort` (when `Panic ∈ ε`)".

**Problems.**

1. `⊥` is not a term and has no type. If `abort —→ ⊥`, Preservation (Theorem 2) has no case for
   that step.
2. Theorem 1 lists `t = abort` as an outcome of its own. That only makes sense if `abort` is final.
3. The text never says what happens to `abort` inside an evaluation context, for example
   `abort + 1` or `f abort`. Either it steps to `⊥` there (a rule for `F[abort]`), or `F[abort]` is
   stuck, and then Progress fails.

**What the model does.**

- `abort` is the final error state: `⊥` is `abort` at the top.
- The rule `F[abort] —→ abort` (the constructor `abortF`) propagates it out of every evaluation
  context.
- Progress reads as written: `t` is a value, or `t` steps, or `t = abort ∧ Panic ∈ ε`.

**Proposed correction.** Replace the `⊥` sentence with "`E[abort] —→ abort` for every evaluation
context `E ≠ □`; `abort` is the error state, distinguished from a stuck term".

---

## F-03 (B): `Provider ℓ`, provider values, `eff(p)` and the `with` reduction are undefined

**Status: Amendment B, B3 (approved December 23, 2026)**: `Provider⟨ℓ, ε⟩`, the (Prov) rule, the `with` reduction below, and dynamic handling.

**Passages.**

(With):
```
          Γ ⊢ p : Provider ℓ ! ε_p      Γ ⊢ t : τ ! ε
(With)  ──────────────────────────────────────────────────
          Γ ⊢ with ℓ = p in t : τ ! (ε \ {ℓ}) ∪ ε_p ∪ eff(p)
```

"`eff(p)` is the latent effect of the provider's operations, so that a fake that itself prints still
counts as `Io`."

Section 3: "Inside `with ℓ = p in t`, an `op_ℓ` is replaced by a call to `p`'s operation, so its label
is whatever `p` does, not `ℓ`."

**Problems.**

1. Section 1 does not define the type `Provider ℓ`, and the grammar has no provider values.
2. `eff(p)` is written as a function of the term `p`, which is not known statically. It has to be
   part of `p`'s type.
3. The reduction rule is not given. Two questions are open:
   - **Is the provider's own call handled again?** Suppose "a fake that itself prints" is a fake
     `Io` provider whose `print` itself calls `print`. If its call ran *inside* the same `with Io`,
     it would be handled again, and that loops forever without `Div`. So the call must run outside
     the handler.
   - **Is handling dynamic or lexical?** Does the `with` intercept an `op_ℓ` that is reached through
     a function value created elsewhere?

**What the model does.**

- `Provider ℓ` is a type `prov ℓ ε_l`, where `ε_l` is `eff(p)`.
- A provider value `prov ℓ hs` holds an operation `hs[o] : τ_in(o) →ε_l τ_out(o)` for every primitive
  `o` with label `ℓ`. The typing rule `HasType.prov` checks this.
- Handling is **dynamic**. The rule is
  `with ℓ = p in E[op(v)] —→ let r = p.op v in with ℓ = p in E[r]`, where `E` has no inner `with ℓ`
  (Lean: `Calls` and `Step.handle`).
- The provider's call runs **outside** the `with`, so its labels are "whatever `p` does".
- A `with ℓ` frame blocks label `ℓ` from passing out of it (`Frame.capt`).

**Proposed correction.**

1. Add `Provider⟨ℓ, ε⟩` to the types and a provider value form to the grammar.
2. Write `eff(p)` as the `ε` of `p`'s type.
3. Add the reduction rule above to Section 3.
4. Say whether handling is dynamic or lexical. This matters for Theorem 5 (F-12).

---

## F-04 (A): `with Panic` hides `Panic`, which breaks Theorems 2 and 4

**Status: resolved by decision 1A (December 23, 2026).** (With) in CORE_CALCULUS.md now requires `ℓ` user-visible; this is `Mode.paper`. The counterexample below is historical (`dec22_purity_fails`, `Mode.dec22`).

**Passage.** (With), above. `ℓ` can be any label, including the internal labels `Panic` and `Div`
("labels ℓ ::= … | Panic | Div (internal, inferred)").

**Problem.**

- Take `P = with Panic = p in abort`, with `p` a provider for `Panic`. There are no `Panic`
  primitives, so `p` holds no operations.
- `P : Bool ! ({Panic} \ {Panic}) ∪ ∅ ∪ ∅ = Bool ! ∅`.
- Yet `P —→ abort`, which is a normal form that is neither `true` nor `false`, and `abort` has no
  type with effect `∅`.
- So Theorem 4 (a contract with effect `∅` ends in `true` or `false`) and Theorem 2 (the effect may
  only shrink) are both false.
- `with Div = p in t` would remove `Div` in the same way and fake `#[total]`.

**Lean-checked counterexample (historical, `Mode.dec22`):** `dec22_purity_fails` in `Drics/BeforeDec23.lean`. It shows that
`p04` is typed at `Bool ! ∅` in `Mode.dec22`, reaches `abort` in one step, that `abort` cannot step
and is not `bool b`, and that `abort` has no type with effect `∅`.

**Proposed correction (chosen as 1A; proved for `Mode.paper`):** (With) requires `ℓ` to be a user-visible label
(`Io … Unsafe`), not `Panic` or `Div`. `paper_rejects_p04` shows that the example is then rejected,
and Theorems 2 to 4 hold. The surface syntax `test "t" with Db = … { … }` only ever names visible
labels anyway.

---

## F-05 (A): (Eq-Enum) with `ε_eq` is not stable under (TInst), which breaks Theorem 2 and Lemma 8

**Status: resolved by decision 2A (December 23, 2026).** (Eq-Enum) now requires every variant's fields to be `Eq`, (Eq) has no `ε_eq`, Lemma 7's exception is gone and Lemma 8 has the bound premise. In Lean, `Mode.paper` uses the strict rule and the `eqPanic` rule exists only for `Mode.dec22`. The counterexamples below are historical (`dec22_preservation_fails`, `dec22_lemma8_fails`). The checker change (E105 for `==` on such an enum) is a separate `src/` task.

**Passages.**

```
            some variant Vⱼ of enum R has Δ ⊢ σ[τ̄/ᾱ] : Eq for every σ ∈ σ̄ⱼ
(Eq-Enum)  ─────────────────────────────────────────────────────────────────
                                Δ ⊢ R⟨τ̄⟩ : Eq

(Eq) … ε_eq = ∅, or {Panic} if Δ ⊢ τ : Eq needs (Eq-Enum) over a variant that holds a function
```

(TInst): "`Δ ⊢ τ' : B` for every `B ∈ B̄`".

Lemma 8: "if `Δ, α:B̄; Γ ⊢ t : σ ! ε`, then `Δ; Γ[τ/α] ⊢ t[τ/α] : σ[τ/α] ! ε`."

**Problem.**

1. **The example.** Take `enum E { A(Int → Int), B }`.
   - `E : Eq` by (Eq-Enum), through variant `B`, which has no fields.
   - `same = Λα:{Eq}. λx:α. x == x` is typed with `ε_eq = ∅`, because `α : Eq` comes from (B-Var),
     not from (Eq-Enum).
   - (TInst) accepts `same [E]`, since `E : Eq`, with type `E →∅ Bool ! ∅`.
2. **Preservation breaks.** `same [E] —→ λx:E. x == x`, and the only derivation of `E : Eq` uses
   (Eq-Enum) with a variant that holds a function. So the `==` now needs `Panic`, and the reduct has
   no type `E →∅ Bool`. Theorem 2 is false.
3. **Lemma 8 breaks.** Lemma 8 as written is false even with the (TInst) premise: it has no bound
   premise at all, and adding `Δ ⊢ τ : B` does not save it.
4. **Generic code can panic while claiming not to.** Generic code that uses `==` can panic while its
   type says it cannot, so the `Panic` that the decision box promises is lost behind a type variable.
5. **The side condition is ambiguous.** "needs (Eq-Enum) over a variant that holds a function" is a
   property of *derivations*, not of the judgment, and "holds" could mean directly or nested (for
   example `List (Int → Int)` inside the variant).

**Lean-checked counterexamples** (historical, `Mode.dec22`; `Drics/BeforeDec23.lean`):

- `dec22_preservation_fails`: `t05 : T05 ! ∅`, `t05 —→ t05'`, and there is no `ε' ⊆ ∅` with
  `t05' : T05 ! ε'`.
- `dec22_lemma8_fails`: the body is typed under `α:{Eq}`, `E : Eq` holds as written, and the
  substituted body has no type with the substituted effect.
- `E_eq_dec22` and `E_not_eq_strict`: `E` is `Eq` by (Eq-Enum) as written, but not under the
  strict reading.

**Prototype (0.9.6), `target/proofs-scratch/f05.drc`.**

- **What it does.** The program declares `enum E { A(Fn(Int) -> Int), B }`,
  `fn same<T: Eq>(x: T) -> Bool { x == x }`, and a function with `requires same(x)`.
- **Result.** `drics check` accepts it. `drics run` stops with `R006 functions cannot be compared`
  inside `same`.

**Model reading of `ε_eq`.** `ε_eq = ∅` exactly when `τ : Eq` is derivable with the strict enum rule
(`Bnd true`, every variant's fields `Eq`). Otherwise `ε_eq = {Panic}`.

**Proposed corrections** (Hardik decides):

- **(a) Proved; chosen as 2A, now `Mode.paper`.** Take the decision box's alternative: (Eq-Enum) requires
  every variant to be `Eq`. An enum with a function payload is then not `Eq`, `ε_eq` is always `∅`,
  and Theorem 2 and Lemma 8 hold. Lemma 8 holds with the premise `Δ ⊢ τ : B` for each `B ∈ B̄`
  (`lemma8_parametric`), and `paper_rejects_t05` shows the example is rejected. This reverses the
  December 22 decision that such enums count as `Eq`.
- **(b) Not mechanized.** Keep (Eq-Enum) for `==` at a concrete enum type, but let (TInst) accept
  `τ'` for the bound `Eq` only through the strict rule. Then `same [E]` is rejected, while `e == e`
  at type `E` is allowed with `Panic`. This keeps the approved decision for direct comparisons. It
  needs a check that the strict judgment is closed under substitution together with the loose one.
- **(c)** Give `{Panic}` to every `==` at a type variable with bound `Eq`. This is simple, but it
  makes every generic `contains` or `index_of` panicky.

Whichever is chosen, rewrite the side condition of (Eq) as a property of the type, not of a
derivation. For example, "`ε_eq = ∅` if `Δ ⊢ τ : Eq` holds with (Eq-Enum) restricted to enums all
of whose variants are `Eq`".

---

## F-06 (A, prototype): the prototype accepts contracts that can panic, or that do not terminate

**Status: resolved by decision 4A (December 23, 2026)**, option (b) with run-time measures: contracts stay free of user-visible effects (E006); a panic in a contract is reported as a contract failure; a step limit stops a contract that does not terminate. Theorem 4 now has part (a), "contracts may abort" (Lean: `theorem4_may_abort`), and part (b), the former statement (`theorem4_purity`). The table row is changed. The run-time part is a separate `src/` task.

**Passage.** Theorem 4, and the mapping table: "`requires P`, `ensures Q` | `P : Bool ! ∅`; that is,
pure and total | E006".

**What the prototype does (0.9.6).** `drics check` accepts all three files below, and they fail
only at run time. The files are in `target/proofs-scratch/`.

| File | Contract | Result of `drics run` |
|---|---|---|
| `f05c.drc` | `requires 10 / x == 0` | `R004 division by zero` |
| `f05.drc` | `requires same(x)` and `requires x == x` at an enum with a function payload | `R006` |
| `f11.drc` | `requires spin(Loop { f: spin })`, where `type Loop { f: Fn(Loop) -> Bool }` and `fn spin(x: Loop) -> Bool { let g = x.f; g(x) }` | `R009` (calls nested more than 10000 deep). It is non-recursive code, so there is no `Div` |

So E006 checks only user-visible effects. `Panic` (and `Div`, see F-11) are not excluded.

**Problem.** Theorem 4's guarantee ("terminates with `true` or `false`") does not hold for the
surface language as implemented. The table row says it does.

**Proposed correction.** Choose one:

- (a) Make the checker require `ε ∩ {Panic, Div} = ∅` for contracts. That would reject
  `requires 10 / x == 0`, which is a usability cost.
- (b) Weaken Theorem 4 and the table to `P : Bool ! ε` with `ε ⊆ {Panic, Div}`, meaning "performs
  no operation; if it ends normally, it ends in `true` or `false`".

Either way, the table row should match the prototype. **This is in `src/`, which this task did not
touch.**

---

## F-07 (A): the "effect join of unification" is not two uses of (Sub)

**Status: resolved by decision 3A (December 23, 2026).** Function types in argument position must match in their effects exactly: subtyping is invariant in the argument type, and the unification paragraph of Section 2.2 now joins effects only where (Sub) allows it. In Lean, `SubTy` takes a flag, and `Mode.paper` uses the invariant rule. `join_not_sub` holds for both readings. The checker change is a separate `src/` task.

**Passage.** Section 2.2: "unifying two function types `τ₁ →ε τ₂` and `τ₁ →ε' τ₂` gives both the
type `τ₁ →(ε ∪ ε') τ₂`. That is two uses of (Sub), one on each side, so it adds no rule: it can only
make the checker require more effects than a value has, never fewer."

**Problem.** That only holds when the arrow is in a covariant position.

- **In the calculus.** If the arrow is the *argument* of another function, (Sub) is contravariant
  there, so raising its effect is not a use of (Sub). `(Int →∅ Int) →∅ Int` is **not** a subtype of
  `(Int →{Io} Int) →∅ Int` (Lean: `join_not_sub`). Unifying `pure_apply : (Int →∅ Int) →∅ Int` with
  `ignore : (Int →{Io} Int) →∅ Int` gives `pure_apply` a type that lets a pure caller pass it an
  `Io` function, and the `Io` is lost.
- **In the prototype (0.9.6)**, these files are in `target/proofs-scratch/`:
  - `join2.drc` puts `pure_apply` and `ignore` in one list, takes `fs[0]` and calls it with a
    printing function from `fn sneaky() -> Int` (no `uses`).
  - `sub.drc` returns `pure_apply` at type `Fn(Fn(Int) -> Int uses Io) -> Int`.
  - `drics check` accepts both. Only a run-time check stops them:
    `R006 pure_apply expects argument h to be Fn(Int) -> Int, but got Fn (<fn noisy>)`.
  - So the static effect system does leak, contrary to the "never fewer" claim, and Theorem 3 holds
    for the prototype only because of that run-time check.

**Proposed correction.**

- In the calculus, state the join only for covariant positions. In a contravariant position,
  unification must *intersect* the effects, or require them to be equal.
- In the prototype, treat function-argument effects contravariantly in unification and subtyping.
  That is a `src/` change and needs an issue.

---

## F-08 (B): no reduction rule for `==`; (Cmp-Lex) uses meta-level equality

**Status: Amendment B, B4 (approved December 23, 2026)**: the `==` rules below, syntactic equality in (Cmp-Lex) and (Cmp-List), and Float NaN left to the Reference.

**Passages.**

- `t == t` is in the grammar and has the typing rule (Eq). Section 3 gives no reduction for it.
  "R006 if two functions meet" appears only in the mapping table.
- (Cmp-Lex): "`v₁ = w₁, …, vₖ₋₁ = wₖ₋₁     vₖ ≠ wₖ` … (and false if every `vᵢ = wᵢ`)".

**Problems.**

1. The model has to define `==`. It uses structural rules on `Int`, `Bool` and `Unit`, unfolds
   tuples into `if v₁ == w₁ then (rest == rest) else false`, compares records as tuples, and steps to
   `abort` when both sides are functions (R006).
2. (Cmp-Lex) and (Cmp-List) use the meta-level `=` and `≠` on values, not `==`. On values that
   contain functions, syntactic equality of lambdas differs from `==`, which aborts. At `Ord` types
   there are no functions, so this is harmless, but the text should say so.
3. **Floats.** `Float` is `Ord` by (Ord-Base), but with NaN, `<` is not a total order and
   `vᵢ = wᵢ` is not `==`. The same goes for `-0.0 = 0.0`. Floats have no values in the core (F-01),
   so the model cannot show this.

**What the model does.** `<` follows (Cmp-Lex): it compares the first differing position under
syntactic equality, which is decidable because `Tm` derives `DecidableEq`.

**Proposed correction.**

1. Add reduction rules for `==`, with the abort case for functions.
2. Say that `=` in (Cmp-Lex) and (Cmp-List) is `==` at the element type.
3. Say how `Float` NaN behaves under `<`, `==` and sorting.

---

## F-09 (B): (Heap-Wf) and the `Key` requirement are not connected to any typing rule

**Status: Amendment B, B5 (approved December 23, 2026)**: no `wf` judgment in the core; (Heap-Wf) and `Key` are checker conditions; the misleading sentence of Amendment A is replaced.

**Passages.**

- "(Heap-Wf) … a type Heap τ, written or inferred, is well formed only if τ : Ord".
- "(Heap-Wf) makes every `Heap τ` in a typed program have `τ : Ord`, so (Eq-Ctor) for `Heap τ` always
  applies through (B-Ord-Eq)."
- "a `Map τ₁ τ₂` that is built or written needs `Δ ⊢ τ₁ : Key`".

**Problems.**

1. No typing rule has a `wf` premise: not (Lam), not (TInst), not the bound rules. So nothing
   enforces (Heap-Wf). For example, `λx:Heap Unit. x == x` is typed, because `Unit : Eq` by
   (Eq-Ctor). But `==` on heaps "compares the items sorted by `<` at τ", and `<` at `Unit` does not
   exist.
2. The last sentence quoted is not a consequence of the rules. It also misdescribes them: (Eq-Ctor)
   for `Heap τ` needs `τ : Eq`, which needs no detour through `Ord`.
3. The `Key` requirement on maps has the same problem: it is prose, not a rule.

**What the model does.** It omits `wf`. It has `eqHeap` from (Eq-Ctor) as written, and no rule for
`Map` keys. Neither affects Theorems 1 to 4, because heaps and maps have no values (F-01).

**Proposed correction.** Either:

- give `Heap τ : Eq` the premise `τ : Ord` (change (Eq-Ctor) for `Heap`), or
- add a judgment `Δ ⊢ τ wf` (well-scoped, correct arity, `Heap` items `Ord`, `Map` keys `Key`) and
  require it in (Lam), (TInst), (EInst) and the declarations.

---

## F-10 (B): subtyping depth is unspecified

**Status: Amendment B, B6 (approved December 23, 2026)**, with 3A: (S-Refl) and (S-Arr) only, argument invariant, no depth under other constructors.

**Passage.** "Subtyping is only on effects in arrows: `τ₁ →ε τ₂ <: τ₁ →ε' τ₂` when `ε ⊆ ε'`,
contravariant in the argument and covariant in the result."

**Problems.**

1. The displayed instance has the same `τ₁` and `τ₂` on both sides, but the sentence goes on about
   variance.
2. The text does not say whether subtyping goes through `List`, `Option`, tuples, records, `∀e`,
   `∀α` or `Provider`.

**What the model does.** It uses reflexivity plus the arrow rule with contravariant and covariant
premises (`SubTy`), and nothing under other constructors. It proves transitivity (`SubTy.trans`) and
stability under substitution. So `List (Int →∅ Int)` is not a subtype of `List (Int →{Io} Int)`.

**Proposed correction.** Give the rules explicitly. Say whether `List`, `Option`, tuples and records
are covariant. Covariance is sound for immutable data and needed by F-07's join inside lists.

---

## F-11 (B): recursive types with function fields give non-termination without `Div`

**Status: Amendment B, B7 (approved December 23, 2026)** records that termination is a statement about the core, which has no field access; 4A's step limit covers contracts. Which correction the core takes is open (CORE_CALCULUS.md Section 6).

**Passages.**

- "The rules are read **coinductively** … for recursive record and enum names".
- "`Div` is added to any recursive call and loop that the termination checker cannot prove
  decreasing."
- Theorem 4: "since `Div` and `Panic` are excluded, terminates".

**Problem.**

- A record type that mentions itself through a function field, `type Loop { f: Fn(Loop) -> Bool }`,
  gives the untyped Ω combinator **without any recursive call**:
  `spin(x) = (x.f)(x)` and `spin(Loop{f: spin})`. So no `Div` is inferred, yet evaluation does not
  terminate.
- The core escapes this only because it has no field access (F-01). The model's termination proof
  relies on that: `SemTy (named R _) = True`.
- With field access, Theorem 4 needs `Div` to be added in some other way, for example to every
  unfolding of a recursive type in a negative position, as in the theory of iso-recursive types.
- The prototype shows this: `f11.drc` (F-06) is accepted as a contract and stops only at the
  10000-call depth limit.

**Proposed correction.** Either:

- forbid recursive types in negative positions (as Coq and Agda do), or
- add `Div` to calls through a function value read from a recursive type, and include field access
  in the core so that the proof covers it.

---

## F-12 (B): Theorems 5 and 6 are underspecified, and Theorem 5 is probably false with a dynamic `with`

**Status: deferred to before G3 (decision 6, December 23, 2026).** CORE_CALCULUS.md Section 4 now says what must be defined first: the target calculus, `Cap ℓ` and `⟦·⟧`; lexical or dynamic `with`; packages and attribution; no global variables. **Update (December 23, 2026; Amendment C1 approved the same day):** Theorem 6 is now stated and proved in the model under the reading of F-14 (attribution by colours, as point 3 of the correction below proposes). Theorem 5's "same traces" is false with the dynamic `with`, Lean-checked (F-15); it is not proved.

**Passages.**

- Theorem 5: "The translation `⟦·⟧` that turns each `uses ℓ` into an extra parameter of type `Cap ℓ`
  produces a well-typed program in a calculus with **no ambient authority**, where `op_ℓ` requires a
  `Cap ℓ` value, and `⟦t⟧` has the same traces as `t`."
- Theorem 6: "no execution of a program that links it performs an operation outside `E` *from that
  package's code*. This follows from 3 and 5, given two language rules …: no global variables, and
  `Unsafe` is an ordinary effect."

**Problems.**

1. **The theorems can't be stated.** The target calculus, `Cap ℓ`, the translation `⟦·⟧` (in
   particular for `Λe` and `t [ε]`) and the meaning of "from that package's code" (the attribution
   of a trace label to a package) are not defined. There are no packages, linking or global
   variables in the core, so Theorem 6 can't be stated in it either.
2. **Dynamic `with` against lexical capabilities.**
   - `with Io = fake in f ()`, where `f` was created outside and prints, sends `f`'s print to the
     fake, because handling is dynamic (F-03).
   - A capability translation passes the capability lexically. `f` captured the *real* `Cap Io`
     when it was created, so `⟦·⟧` would print for real. The traces differ.
   - The reverse also happens: a lambda returned *out* of a `with` loses the handler under dynamic
     semantics, but would keep the fake capability under lexical semantics.
   - Effect polymorphism makes this unavoidable. `Λe. λf:(Unit →e Unit). with Io = fake in f ()`
     cannot know whether `e` contains `Io`.
   - So either `with` must be lexical (then Section 3 and the model change), or Theorem 5's "same
     traces" is false.
3. **Attribution under higher-order code.** "from that package's code" is ambiguous for callbacks.
   When a package's function calls a callback passed in by the caller, the trace label comes from
   the callback's code, but it is performed inside the package's call.

**Status.** Theorems 5 and 6 are **not started**: they can't be stated without the definitions
above.

**Proposed correction.**

1. Define the target calculus and `⟦·⟧`.
2. Decide whether `with` is lexical or dynamic.
3. Define attribution, for example by tagging each `op` with the package that contains it
   syntactically.
4. Restate Theorem 6 as "every label in the trace that is tagged with package P is in `E`".

---

## F-13 (C): smaller points

**Status: Amendment B, B1 (tuples, projection, pure primitives) and B9 (the rest), approved December 23, 2026.** Point 6: Theorem 2 holds with `ε' = ε` for `Mode.paper`. Point 7: Theorem 3 is proved for `Mode.paper` only.

1. **Tuples and projection.** These have no typing rules. The model gives every component a common
   `ε`, which is equivalent to the union by (Sub), and counts `t.i` from 0.
2. **Well-formedness.** There is no well-formedness judgment for types. `λx:α. x` with `α` unbound,
   or `R⟨τ̄⟩` with the wrong arity, are not ruled out. The model does not need one, because
   instantiating declarations commutes with substitution unconditionally.
3. **`Div` is never introduced.** The core has no recursion, so `Div` appears only in label sets.
   `#[total]` therefore has no content in the core.
4. **No pure primitives.** Every `op_ℓ` has a label, so `+`, `len` and comparison of `Str`s are not
   modelled as pure operations. Contracts like `items.len() > 0` have no core counterpart other than
   `<`.
5. **Notation.** In (EInst), `ε` is the instantiated effect and `ε'` the effect of `t`, which is the
   opposite of their roles in (Sub).
6. **Theorem 2 and Lemma 7.** In `Mode.paper`, Theorem 2 holds with `ε' = ε`, which is stronger than
   stated. Lemma 7 follows from Theorem 4, so the model proves it that way.
7. **Theorem 3 in `Mode.dec22`.** Theorem 3 is proved only for `Mode.paper`. F-04 and F-05 concern
   `Panic`, which never appears in a trace, because `abort` is silent. So Theorem 3 probably holds
   for the rules as written too, but it is not proved.
8. **Effects are sets.** The model represents effects as predicates (`Atom → Prop`), not finite sets
   as Section 5 plans. They are more general and need no decidability.

---

## F-14 (B): Theorem 6 needs every effect in the exports' types, not only their `uses`

**Status: approved December 23, 2026 (Amendment C, C1; docs/APPROVALS.md).** Theorem 6 is proved under C1:
`theorem6_sandboxing` (`Drics/Theorem6.lean`). The narrow reading is false: `narrow_reading_false`.

**Passage.** Theorem 6: "If a package's code type-checks with every exported function's effects in
`E`, then no execution of a program that links it performs an operation outside `E` *from that
package's code*."

**Problem.** "Every exported function's effects" can be read as the effect each export declares at
its top level (its `uses`). That reading is false:

- `P = λ_:Unit. λ_:Unit. op_Net ()` has type `Unit →∅ (Unit →{Net} Unit)`. Its top-level effect is
  `∅ ⊆ E = ∅`.
- `main = (x ()) ()`, with `x` bound to `P`, calls the closure `P` returns.
- `let x = P in main` performs the package's `op_Net`, which is outside `E`.

This is the smallest counterexample: one primitive, two lambdas, two applications. The same happens
with a provider in an export's type, and with a callback argument whose effect the export passes on.

**How the model reads the rest.**

- *Linking*: the program is `let x = P in main`. `P` is the package's code (its exports, a value of
  type `τP`; a tuple or record of functions if there are several) and `main` the rest. The core has
  no global variables, so `main` reaches `P` only through `x`.
- *"From that package's code"*: each primitive belongs to one side, `pkg o`. All of `P`'s primitives
  have `pkg o = true` and all of `main`'s `false`. A primitive that both sides use is modelled as two
  primitives with the same label and types.
- *"Performs an operation"*: the reduction of Section 3, recording which primitive each step
  performs (`OSteps`, `Drics/Sandbox.lean`; `steps_iff_osteps` shows it has the same runs and traces
  as `Steps`).
- *Callbacks*: when the package calls a callback from `main`, the operation is `main`'s, not the
  package's. Dynamic `with` (B3) is allowed on both sides, in any nesting.

**The theorem proved** (`Drics/Theorem6.lean`):

```lean
theorem theorem6_sandboxing (pkg : Nat → Bool) (E : Label → Prop)
    {P main : Tm} {τP τ : Ty} {εP ε : Eff}
    (hP : HasType Mode.paper [] [] P τP εP) (hM : HasType Mode.paper [] [τP] main τ ε)
    (hPops : ∀ o ∈ P.ops, pkg o = true) (hMops : ∀ o ∈ main.ops, pkg o = false)
    (hτ : τP.labelsIn (fun l => l.visible → E l))
    (hε : ∀ l, εP (.lab l) → l.visible → E l)
    {tr : List PAct} {t' : Tm} (hs : OSteps (.let_ P main) tr t') :
    ∀ o, PAct.op o ∈ tr → pkg o = true → E (Sig.lbl o)
```

`τP.labelsIn S` says that every label in every effect annotation of `τP`, at any depth, satisfies
`S`: arrows anywhere (results, arguments, inside lists, records and so on) and providers. `Panic` and
`Div` need not be in `E`.

**How it is proved.** It does not follow from Theorems 3 and 5 as the text says. Theorem 5 is false
(F-15), and the proof does not need it.

- `Drics/Col/` is a copy of the calculus in which every label carries a colour (`true` for the
  package). `with ℓ` handles both colours. The copy re-proves preservation and effect safety
  (`Col.preservation`, `Col.effect_safety`): a performed primitive `o` has its label *in the colour of
  `o`* in the term's effect.
- `Col.lift_typing` colours a typing derivation. `P`'s annotations keep the package's colour of a
  label only if it is in `E`; `main`'s keep only `main`'s colour (and both colours of labels in `E`).
  By `hτ`, the two colourings of `τP` are equal, so the program is typed in the coloured calculus.
- `Col.bridge_steps` shows that every run of the model from the erased term is a coloured run with
  the same primitives.
- So the package's colour of a label outside `E` occurs nowhere in the program's coloured effect,
  and coloured effect safety rules it out.

**Proposed amendment (C1).** In Theorem 6, replace "with every exported function's effects in `E`" by
"with every effect that occurs in the types of its exports in `E` (including the effects of the
functions they return or take, and of providers), and every effect of evaluating its exports in
`E`", and replace "This follows from 3 and 5" by "This follows from 3, applied to a copy of the
calculus whose labels record the package that wrote each primitive". The model's reading of linking
and attribution (above) becomes Section 4's definition (deferral note items (3) and (4)).

**The prototype already behaves like C1.** With `effects = ["Io"]` in `drics.toml`,
`target/thm6/pkg/main.drc` declares `fn mk() -> Fn() -> Unit uses Net` with no `uses` of its own.
`drics check` (0.9.x, `target/release/drics`) reports E610 twice: "the return type of fn `mk` uses
`Net`" and "a function literal in fn `mk` uses `Net`". The module budget counts every label written
anywhere in the module, which is at least C1. (The `declares` column of `drics capabilities` shows
only `uses`, which is the narrow reading; that is a display issue, not a soundness one.)

---

## F-15 (A): Theorem 5 is false with the dynamic `with` of B3

**Status: decided December 23, 2026: Hardik chose (a) (Amendment C, C2; docs/APPROVALS.md).** The counterexample is Lean-checked
(`Drics/Theorem5.lean`). Theorem 5 is **not proved** under any of the options below.
**Update (December 24, 2026):** Hardik chose (a) (docs/APPROVALS.md, December 23). Theorem 5 is
now proved for programs without `with`; see F-18.

**Passage.** Theorem 5: "The translation `⟦·⟧` that turns each `uses ℓ` into an extra parameter of
type `Cap ℓ` produces a well-typed program in a calculus with **no ambient authority**, where `op_ℓ`
requires a `Cap ℓ` value, and `⟦t⟧` has the same traces as `t`."

**Counterexample.** With one `Io` primitive and `fake = prov Io [λ_:Unit. ()]`:

```
t5 = (Λe. λf : Unit →e Unit. with Io = fake in f ()) [{Io}] (λ_:Unit. op_Io ())
```

- `t5_typed`: `∅; ∅ ⊢ t5 : Unit ! ε` with `Io ∈ ε`.
- `t5_all_runs_silent`: **no run of `t5` performs `Io`**, or any label. Under B3, the `op_Io` in the
  callback runs inside `with Io = fake`, so `fake` handles it.
- In any `⟦·⟧` of the kind the theorem describes, the generic function cannot know that `e = {Io}`.
  So the capability for `e` comes from the caller, who passes its real `Cap Io` with `f`. The
  callback's `op_Io` uses that capability, so `⟦t5⟧` performs `Io`. `callback_performs_io` is the
  callback's run on its own, which performs `Io`. This half is argued, not checked, because there is
  no target calculus to check it in.
- So the traces differ. This is the smallest example: one primitive, one provider, one effect
  variable. Without the effect variable (`f : Unit →{Io} Unit`), a translation could pass the fake
  capability, because the type shows `Io`.

**Proposed amendment (C2).** Choose one of these:

- (a) **Theorem 5 excludes `with`**: "for every `t` without `with`". This is the alternative that
  Section 4's deferral note already names, and the smallest change. The prototype already behaves
  like (a): it has no `with`. `target/thm6/with.drc` (`with Io = fake in print("x")`) fails to
  parse with `P001: expected an expression, found in`. `--fakes` replaces primitives for the whole
  run, so it is global, not a `with`.
- (b) **`with` becomes lexical**: handlers are bound to the capabilities in scope where code is
  written, not where it runs. This changes Section 3 and B3, and the model's `Calls` and `handle`
  rules.
- (c) **(With) requires the body's effect to have no effect variables.** This keeps dynamic `with`
  and rules out `t5`. It is the weakest restriction that blocks this counterexample, but not proved
  sufficient.

Whichever is chosen, Theorem 5 still needs the target calculus, `Cap ℓ` and `⟦·⟧` (deferral note
item (1)) before it can be stated in Lean. That is a separate calculus, a type-directed translation
and a simulation proof. It is not done.

---

## F-16 (B, security): audit of every primitive against the model

**Status: the fixes M1, M2 and N1 were approved on December 23, 2026 and shipped in 0.9.15 (docs/APPROVALS.md); M3 and the native `env_vars` filter are left as they are.**

Theorem 6 holds for the model's primitives, each of which has one label (`Sig.lbl`). So it holds for
the prototype only if every primitive's label in `src/builtins.rs` covers everything that the
primitive reads from or does to the outside world. The audit read `EFFECTS`, all 68 `FUNCTIONS`
(including the `__fs_*`, `__json_*`, `__regex_*`, `__time_*` and `__random_*` intrinsics), the
derived functions, the methods and the 74 public functions of the `std.` modules, and ran small
programs under `target/audit6/` with `target/release/drics`.

**Labels.** `EFFECTS` has `Io`, `File`, `Clock`, `Env`, `Net` and `Random`. The model also has `Db`
and `Unsafe`, which no primitive uses. `Panic` and `Div` are not effects in the prototype; `abort`
corresponds to the run-time errors, which is B2.

| Primitives | Label in `src/builtins.rs` | Agrees with the model? |
|---|---|---|
| `print`, `eprint`, `read_line`, `read_stdin`, `exit` | `Io` | yes |
| `read_file`, `write_file`, `__fs_read_bytes`, `__fs_write_bytes`, `__fs_append`, `__fs_list`, `__fs_walk`, `__fs_stat`, `__fs_exists`, `__fs_make_dir`, `__fs_remove`, `__fs_remove_tree`, `__fs_rename`, `__fs_copy` | `File` | yes |
| `__fs_temp_dir` (`fs.temp_dir`) | `File` | **M1**: also reads `$TMPDIR` (Env) and the clock (Clock) |
| `now_ms`, `__time_now`, `__time_monotonic`, `__time_sleep` | `Clock` | yes |
| `env_var`, `args`, `env_vars`, `cwd` | `Env` | yes |
| `__time_local_zone` (`time.local_zone`) | `Env` | **M2**: also reads `/etc/localtime` and `/etc/timezone` (File), past an `Env:TZ` grant |
| `__random_int`, `__random_float`, `__random_bytes`, `__random_shuffle`, `__random_pick`, `__random_uuid` | `Random` | yes |
| `__random_token` (`random.token`) | `Random` | **M3**: also writes a warning to stderr (Io) when the run is seeded |
| `range`, `min`, `max`, `Ok`, `Err`, `Some`, `Map`, `Heap`, `big`, `Set`, `Bytes.from_list`, `from_code`, `__json_parse`, `__json_write`, `__regex_*` (7), `__time_days`, `__time_civil`, `__time_check`, `__time_split`, `__time_join`, `__time_format_rfc3339`, `__time_parse_rfc3339`, `__random_seeded`, `__random_next_int`, `__random_next_float` | none (pure) | yes: they compute on their arguments only (`__random_*` here are the explicit, seeded generator) |
| `__r701` | none | yes: it stops the program (R701), which is `abort` |
| the derived functions and the methods | as their bodies | yes (methods checked by reading, not run) |
| `Net`, `Db`, `Unsafe` | no primitive | nothing to check |

**No primitive escapes the effect system**: every primitive that touches the outside world has a
label, and the checker requires the label in the caller (t9: a user function that adds `Io` to an
intrinsic's name gets E003). User code cannot call an intrinsic directly (E014, E601, E613).
Contracts must be pure (E006). There are no global variables (P002).

**M1 to M3 are imprecise labels, not escapes.** Each primitive has *a* label, so the program must
declare that effect. But the primitive also reads or writes something that another label guards, so a
grant of that other label is bypassed.

- **M1** (`stdfs.rs:129-140`): `fs.temp_dir` builds its path from `$TMPDIR`, the process id and the
  clock's nanoseconds. `target/audit6/t23.drc` with `TMPDIR=…/tmpsecret_ABC` prints
  `…/tmpsecret_ABC/drics-875761-…`, and `drics capabilities` shows only `File` and `Io`. Severity:
  low. It leaks one environment variable and the time to code granted only `File`.
- **M2** (`stdtime.rs:311-338`): `time.local_zone` reads `/etc/localtime` and `/etc/timezone`.
  `target/audit6/t24.drc` with `--allow Io,Env:TZ` and `TZ` unset prints `Asia/Kolkata`. Severity:
  low. It reads two files without `File`, and past a grant limited to `TZ`.
- **M3** (`interp.rs:2825-2830`): `random.token` writes a warning to stderr when the run is seeded.
  Severity: very low. It is a diagnostic, not program output, but it is `Io` that the program did not
  declare.

**N1, integrity, not an effect escape** (`checker.rs:1738`, `interp.rs:2106`): a user function named
like an intrinsic takes over the `std.` module's call to it. `target/audit6/t10.drc` defines
`fn __regex_escape` and `regex.escape("a.b")` prints `hijacked`. The effect system still holds, as
t9 shows. But a dependency can change what a `std.` function does in every module that imports it.

**Also seen.** The native backend's `env_vars` has no grant filter (`rt.rs:468`), unlike the
interpreter. This is the same label, but a narrower `Env:` grant is not enforced there.

**Proposed corrections** (for `src/`, after issues):

- M1: label `fs.temp_dir` `File, Env, Clock`, or take the directory from the grant.
- M2: label `time.local_zone` `Env, File`, or read only `TZ`.
- M3: make the warning a checker note, or label it `Io`.
- N1: reject user functions whose names start with `__` (a new error code).
- The native `env_vars`: apply the `Env:` grant filter.

---

## F-17 (A, prototype): first findings of the checker differential test

The executable checker (`lake exe drics-core-check`; `Check.infer_sound` proves that what it accepts
is typed by `HasType Mode.paper`) was run against `bench/timers/bin/drics-0.9.14 check` by
`bench/timers/differential/difftest.py`. Two kinds of program are accepted by the Rust checker and
rejected by the model, outside the documented extra acceptances (B6 covariance of `List`, `Option`,
`Result`, tuples and `Map` values; the value restriction of record fields).

**1. Record and enum type arguments are covariant, also in an argument position (unsound).**

```drics
type R<A> { f: Fn(A) -> Int }
fn mk() -> R<Fn(Unit) -> Int> { R { f: fn(g: Fn(Unit) -> Int) -> Int { g(()) } } }
fn use_io(r: R<(Fn(Unit) -> Int uses Io)>) -> Int {      // pure
    (r.f)(fn(u: Unit) -> Int { print("Io from a pure function")
 1 })
}
fn main() { let n = use_io(mk()) }
```

`drics check` accepts it (`R<Fn(Unit) -> Int>` is taken as a subtype of
`R<Fn(Unit) -> Int uses Io>`, so `r.f` looks pure while it calls an `Io` function); `drics run` stops
it only by the run-time check R012. `drics capabilities` says `main: nothing`. B6 lists no
subtyping under records or enums, and covariance in a parameter that occurs in an argument position
is unsound even for immutable values (the argument of `f` is contravariant). The model rejects the
program (no subtyping under `R⟨τ̄⟩`). Proposed correction (for `src/`, after an issue): no subtyping
under records and enums, or covariance only in the parameters that occur only in covariant
positions (with an addition to B6's note).

**2. A function literal's return type is not checked for latent effects** (a gap, no escape found).
`fn(x: Int) -> (Fn(Unit) -> Int) { fn(y: Unit) -> Int { print("..") 7 } }` is accepted, although the
returned function uses `Io` and the written type is pure. The value keeps its real effect: passing
it to a pure parameter, storing it in a field, a list or a `let` with a written type, and calling it
in a pure function are all rejected (E025, E003), so no effect escapes in these tests. Proposed
correction: check the body against the written return type, as for a named function (E025).

**3. `Eq` and `Ord` of a recursive generic type ignore its arguments (unsound; F-05 again).**

```drics
type R<A> { a: A, b: Option<R<Fn(Int) -> Int>> }
fn same<T: Eq>(x: T, y: T) -> Bool { x == y }
fn main() uses Io {
    let r1: R<Int> = R { a: 1, b: Some(R { a: fn(n: Int) -> Int { n }, b: None }) }
    let r2: R<Int> = R { a: 1, b: Some(R { a: fn(n: Int) -> Int { n + 1 }, b: None }) }
    print(same(r1, r2))
}
```

`drics check` accepts `R<Int> : Eq`; `drics run` aborts with R006 ("functions cannot be compared")
inside `same`, at an `Eq` type, which 2A and Lemma 7 exclude. The coinductive (Eq-Rec) must check
`R<Fn(Int) -> Int> : Eq` for the field `b`, which fails; the checker appears to treat any `R<_>`
met again as proved. The model (`Bnd`, decided by `Check.chk`) rejects it. Proposed correction:
key the cycle check on the instantiated type (`R<τ̄>`), not the name; a non-regular declaration
then needs a depth limit (the Lean checker answers "could not be decided" there).

**Also found, less severe.** (4) The Rust checker rejects with E033 some programs that the model
types, when its unification joins the effects of an inferred type argument used in an argument
position (log category `LEAN_ACCEPTS_RUST_REJECTS`): an incompleteness, not a soundness problem.
(5) `drics check` overflows its stack on about 800 nested record-and-closure literals; that is the
known deep-nesting ICE of clock (a) (bench/timers/RUNNING.md, repro/ice/ice-12-*).

The driver groups the serious ones as `UNSOUND_RUST_RECORD_COVARIANCE`, `UNSOUND_RUST_BOUND` and
`KNOWN_RUST_LITERAL_RETURN_EFFECTS_UNCHECKED`, so the 30-day count cannot start clean until they
are fixed or Hardik accepts them.

**0.9.18: the classifier, not the compiler.** Run run-20261223-213706 (0.9.17) grouped 26 programs as
`UNSOUND_RUST_RECORD_COVARIANCE` and 5 as `UNEXPECTED_LEAN_REJECTS_RUST_ACCEPTS`; none was a Rust bug.
8 were the translation: `ty_json` gives every written arrow `Panic`, a function literal's core type
had none, and record arguments are invariant; a literal's core body is now
`if true { body } else { abort }`, so it carries `Panic` as a written type does. The other 23 were
limits of the unverified elaborator (Elab.lean), which inferred a record value's type arguments from
its fields only and did not instantiate a generic function used as a value or called as `(f)(x)`;
it now uses the expected type (fields, arguments, tuple components, projections, the result of a
generic call) and instantiates such functions, with retries nested at most `retryDepth` deep.
`Check.infer` and `infer_sound` are unchanged. All 31 seeds replay as agreements.

**After 0.9.18: a generic head of any form.** The 30-day clock stopped at hour 2 with one
`UNEXPECTED_LEAN_REJECTS_RUST_ACCEPTS` (seed 20261284785712529): `({ let x5 = (); f0 })(())` with
`f0<T: Eq>` generic, "call of a non-function (a polymorphic type)". Again the elaborator, not
Rust: 0.9.18 inserted holes only when the head of a call was syntactically a variable. Now any
head whose type is `∀α`/`∀e` gets holes for its binders, solved from the argument and the
expected type, and a head reached through `let`, `if` or a projection also takes the expected
type first. The seed now agrees with Rust (accepted). A 20-minute run against 0.9.18 (61,893 programs)
has no UNSOUND_* or UNEXPECTED_*; one LEAN_ACCEPTS_RUST_REJECTS is the known E033 incompleteness (4). `Check.infer` and `infer_sound` are unchanged.

---

## F-18 (B): the target calculus of Theorem 5, and the proof under C2(a)

**Status: Theorem 5 is proved under C2(a)** (`theorem5_capability_elaboration`,
`theorem5_same_traces`, `Drics/Theorem5.lean`; axioms `propext`, `Classical.choice`, `Quot.sound`).
The definitions it needs are new (CORE_CALCULUS.md Section 4, deferral note item (1)); they are
written in the model and **pending Hardik's review** as text for CORE_CALCULUS.md (proposal below).
No existing definition, rule or proved statement was changed.

**Passage.** Theorem 5: "The translation `⟦·⟧` that turns each `uses ℓ` into an extra parameter of
type `Cap ℓ` produces a well-typed program in a calculus with **no ambient authority**, where `op_ℓ`
requires a `Cap ℓ` value, and `⟦t⟧` has the same traces as `t`." C2(a): for every `t` without `with`.

**Problem.** The target calculus, `Cap ℓ` and `⟦·⟧` are not defined, so the theorem cannot be stated
without choosing them.

**Strategy (as planned and done).**

1. *Target calculus* (`Drics/Cap/Syntax.lean`, `Semantics.lean`, `Typing.lean`): the core without
   `with`, in which `λx:τ. t` also binds a capability parameter `κ`, a call `t₁ t₂ c` passes a
   capability `c`, and a primitive `op_o(c, t)` takes one. `c ::= κ | cap S`. Reduction is the
   core's, except `(λx:τ. λκ. t) v (cap S) —→ t[cap S/κ][v/x]` and
   `op_o(cap S, v) —ℓ→ r` **only if `ℓ = lbl o ∈ S`**. The typing `Δ; Γ; κ : Cap K ⊢ t : τ` has no
   effect; `op_o(κ, t)` needs `lbl o ∈ K`, a call of `t₁ : τ₁ → Cap ε → τ₂` needs `ε ⊆ K`, and
   **no rule types `cap S`** (a program cannot forge a capability).
2. *Translation* (`Drics/Cap/Translate.lean`): `⟦λx:τ. t⟧ = λx:τ. λκ. ⟦t⟧`,
   `⟦t₁ t₂⟧ = ⟦t₁⟧ ⟦t₂⟧ κ`, `⟦op_o(t)⟧ = op_o(κ, ⟦t⟧)`, homomorphic on the rest; types unchanged.
   `⟪t⟫ = ⟦t⟧[cap S/κ]` is the program given its root capability.
3. *Typing* (`toCap_typed`): induction on the source derivation.
4. *Simulation*: `s = ⟪t⟫` is a **lockstep bisimulation** (`sim_fwd`, `sim_bwd`) between well-typed
   `with`-free terms and target terms: same labels, silent steps included. Lemmas: `⟦·⟧` commutes
   with term and type substitution (`toCap_subst`, `toCap_substT`); a translated value needs no
   capability (`csubst_value`), so `⟪t[v/x]⟫ = ⟪t⟫[⟦v⟧/x]` (`run_subst0`); `⟪·⟫` commutes with
   frames (`run_plug`, `run_plug_inv`); erasing capabilities inverts `⟦·⟧` (`er_toCap`), so `⟪·⟫`
   is injective, which `<` on tuples needs (`run_inj`, `map_run_inj`); `with`-freedom is preserved
   by reduction (`withFree_step`). The forward direction needs every label in `S`: with `S = ε`,
   that is the one-step Theorem 3 (`step_label_in_effect`). Typing is used for that and to know
   that the body of a `Λ` is a value (the value restriction of (EGen), (TGen)).
5. *No ambient authority* (`no_ambient_authority`): if every `cap S` in a target term has
   `S ⊆ A`, every label of every run is in `A`. Proved on the reduction alone (no typing). `⟦t⟧`
   contains no `cap S` (`toCap_capsLe`).

A logical relation is not needed: the simulation is lockstep because a call takes its argument
and its capability in one step, and without `with` there is only one capability value at run
time, the root.

**The theorem proved.**

```lean
theorem theorem5_capability_elaboration {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType Mode.paper [] [] t τ ε) (hw : withFree t) :
    TType [] [] ε (toCap t) τ ∧                                     -- ⟦t⟧ is well typed, κ : Cap ε
    (∀ A, capsLe A (toCap t)) ∧                                     -- ⟦t⟧ forges no capability
    (∀ tr t', Steps t tr t' → TSteps (run ε t) tr (run ε t')) ∧      -- every run of t is one of ⟪t⟫
    (∀ tr s', TSteps (run ε t) tr s' → ∃ t', Steps t tr t' ∧ s' = run ε t') ∧  -- and back
    (∀ tr s', TSteps (run ε t) tr s' → ∀ l, Act.lab l ∈ tr → ε (.lab l))       -- authority ⊆ ε

theorem theorem5_same_traces ... (tr : List Act) :
    (∃ t', Steps t tr t') ↔ (∃ s', TSteps (run ε t) tr s')
```

**Choices the model makes (for Hardik to review).**

- *`Cap ε`, one parameter per function*, not one `Cap ℓ` parameter per label: `Cap ε` bundles one
  `Cap ℓ` for each `ℓ ∈ ε`. This is what makes effect polymorphism work: for an effect variable `e`,
  `Cap e` is abstract, and `Λe` and `t [ε]` translate unchanged. A per-label translation cannot
  pass "the capabilities of `e`" without knowing `e`.
- *Types are the core's, read differently*: the target type of `τ₁ →ε τ₂` is `τ₁ → Cap ε → τ₂`,
  represented by the same `Ty.arr τ₁ ε τ₂`. (Sub) on arrows is then contravariant in the capability
  (`Cap ε' <: Cap ε` when `ε ⊆ ε'`), as it should be.
- *No attenuation*: a call passes the caller's whole `κ`; the callee's type allows it only `ε`.
  At run time the one capability is the root `cap ε`.
- *`κ` is the parameter of the innermost function*: the target has no syntax to name an outer
  `κ`; the translation never needs it. The bodies of `Λe`, `Λα` and the operations of a provider
  are values and get no capability (`Cap ∅`). Providers stay in the fragment (they are inert
  without `with`).
- *`Panic` and `Div` need no capability*: `abort` is silent, and `Div` is not a trace label.
- `⟦with ℓ = p in t⟧` is `abort`, only to make `⟦·⟧` total; every theorem assumes `withFree t`.

**Not proved (not part of Theorem 5's statement).** Type soundness of the target calculus itself
(its own progress and preservation). It would need a run-time rule typing `cap S : Cap K` for
`K ⊆ S`; estimated 1500 to 2500 lines (a copy of `Lemmas`, `Inversion`, `Preservation`,
`Progress` for `TTm`). It is not needed: the target's behaviour on `⟪t⟫` is that of `t`, which
Theorems 1 to 3 already cover.

**Proposed text for CORE_CALCULUS.md (Section 4, Theorem 5, replacing deferral note item (1)).**

> 5. **Capability elaboration is correct** (for every `t` without `with`, Amendment C2(a)). The
> target calculus is the core without `with`, in which every function takes, besides its
> argument, a capability parameter: `λx:τ. λκ. t`, called as `t₁ t₂ c`; a primitive takes a
> capability, `op_ℓ(c, t)`; `c ::= κ | cap S`. `(λx:τ. λκ. t) v (cap S) —→ t[cap S/κ][v/x]`, and
> `op_ℓ(cap S, v) —ℓ→ r` only if `ℓ ∈ S`. Its typing `Δ; Γ; κ : Cap K ⊢ t : τ` has no effect:
> `op_ℓ(κ, t)` needs `ℓ ∈ K`, a call of a function of type `τ₁ → Cap ε → τ₂` needs `ε ⊆ K`, and no
> rule types `cap S`, so there is no ambient authority. `⟦·⟧` sends `τ₁ →ε τ₂` to
> `τ₁ → Cap ε → τ₂`, `λx:τ. t` to `λx:τ. λκ. ⟦t⟧`, `t₁ t₂` to `⟦t₁⟧ ⟦t₂⟧ κ` and `op_ℓ(t)` to
> `op_ℓ(κ, ⟦t⟧)`, and is homomorphic on the rest (`Λe. v` and `t [ε]` unchanged: `Cap e` is
> abstract). If `∅; ∅ ⊢ t : τ ! ε`, then `∅; ∅; κ : Cap ε ⊢ ⟦t⟧ : τ`, and `⟦t⟧[cap ε/κ]` has the
> same traces as `t`, step for step; it performs only labels in `ε`.

