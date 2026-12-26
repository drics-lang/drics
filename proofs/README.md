# Lean mechanization of the Drics core calculus

This is a Lean 4 model of `docs/CORE_CALCULUS.md` (draft 2 with Amendment A, and the changes 1A–4A
that Hardik approved on December 23, 2026; it also follows Amendment B, which he approved on December 23, 2026), for gate G1 of `docs/PRODUCTION.md` ("Theorems 1–4 proved in Lean"). It uses only Lean core
and its standard library, with no Mathlib and no other packages.

## Building

```sh
cd proofs && lake build       # builds every module (30 s to 2 min from clean)
./check.sh                    # build + no sorry/admit/axiom + axiom audit of the main theorems
```

The toolchain is pinned in `lean-toolchain` to `leanprover/lean4:v4.37.1` (Lake 5.0.0).
`check.sh`:

- fails if `sorry`, `admit` or `axiom` appears in any `.lean` file outside `Drics/Unfinished/` (or a
  file whose first line is `-- UNFINISHED`);
- runs `Axioms.lean` (`#print axioms` on each main result) and fails unless only `propext`,
  `Classical.choice` and `Quot.sound` are used.

There are no unfinished files at present.

## Status of the theorems

| Statement in CORE_CALCULUS.md §4 | Lean name | Status |
|---|---|---|
| 1. Progress | `theorem1_progress` (Progress.lean) | **proved**, for every mode, with the assumption the text states: every primitive's result type has a value (Amendment B, B1) |
| 2. Preservation | `theorem2_preservation` (Preservation.lean) | **proved** for `Mode.paper` (with `ε' = ε`) |
| 3. Effect safety | `theorem3_effect_safety` (EffectSafety.lean) | **proved** for `Mode.paper`, for any `Δ`, `Γ` and any multi-step trace |
| 4(a). Contracts may abort | `theorem4_may_abort` (Purity.lean) | **proved** for `Mode.paper`: for `P : Bool ! ε` with `ε ⊆ {Panic, Div}`, no operation is performed, no infinite reduction exists in the core, and every final term is `true`, `false` or `abort` |
| 4(b). Purity of contracts | `theorem4_purity` (Purity.lean) | **proved** for `Mode.paper`: for `P : Bool ! ∅`, no operation, no infinite reduction, and every final term is `true` or `false` |
| 5. Capability elaboration | `theorem5_capability_elaboration`, `theorem5_same_traces` (Theorem5.lean); counterexample `t5_typed`, `t5_all_runs_silent`, `callback_performs_io` | **proved** for programs without `with` (Amendment C2(a), approved), with the target calculus, `Cap` and `⟦·⟧` that the model defines (`Drics/Cap/`, FINDINGS F-18; the definitions are pending Hardik's review for CORE_CALCULUS.md). **False** with the dynamic `with` of B3: a Lean-checked counterexample (F-15) |
| 6. Sandboxing | `theorem6_sandboxing` (Theorem6.lean) | **proved** for `Mode.paper`, under the reading of FINDINGS F-14 (Amendment C1, approved December 23, 2026): every effect in the exports' types in `E`. The narrow reading (top-level `uses` only) is false: `narrow_reading_false` |
| Lemma (Theorem 2, draft 2): bound substitution | `Bnd.subst` (Bounds.lean) | **proved** |
| 7. Bound soundness | `lemma7_ord`, `lemma7_eq` (Purity.lean) | **proved** for `Mode.paper` |
| 8. Effects are parametric | `HasType.substT`, `lemma8_parametric` | **proved** for `Mode.paper`, with the bound premise the text has since 2A |
| (auxiliary) termination of well-typed closed terms | `termination` (Termination.lean) | **proved**, every mode |
| (historical) the rules before December 23 | `dec22_preservation_fails`, `dec22_purity_fails`, `dec22_lemma8_fails` (BeforeDec23.lean) | **false**, Lean-checked, for `Mode.dec22`; `paper_rejects_t05`, `paper_rejects_p04` show the current rules reject the examples |

Everything in the table is proved without `sorry`. The axiom audit shows only `propext`,
`Classical.choice` and `Quot.sound`.

### Modes: the current text and the rules before December 23

The typing judgment `HasType m Δ Γ t τ ε` takes a `Mode` with three flags, one per decision that
changed a rule:

- `strictEnum` (2A, F-05): (Eq-Enum) requires every variant's fields to be `Eq`, and (Eq) has no
  `ε_eq` (the rule `eqPanic` needs `strictEnum = false`);
- `visibleWith` (1A, F-04): `with ℓ` takes only user-visible labels;
- `invariantArg` (3A, F-07): subtyping on arrows is invariant in the argument type (`SubTy true`).

`Mode.paper = ⟨true, true, true⟩` is CORE_CALCULUS.md as it now reads, and every theorem is proved
for it. `Mode.dec22 = ⟨false, false, false⟩` is the rules as written before December 23, 2026; it
exists only for the historical counterexamples in `BeforeDec23.lean`. (The earlier `Mode.fixed`, the
proposed corrections, is now `Mode.paper`.) Decision 4A changed a theorem, not a rule, so it has no
flag. Amendment B's choices (B1–B4, B6) are what the model already did; the one addition is
`Sig.lbl_visible` (B1: every primitive's label is user-visible), which Theorem 4(a) uses.

## Files

The modules are listed in dependency order. Line counts are at the time of writing.

| File | Lines | Contents | CORE_CALCULUS.md |
|---|---|---|---|
| `Drics/Syntax.lean` | 241 | `Label` (`Label.visible`), `Atom`, `Eff` (effects as predicates on labels and effect variables) and set operations, `Bound`, `Base`, `Ty`, `TArg`, `Kind` (`Δ`), `Decl`, `class Sig` (primitives `op_ℓ` with `τ_in`, `τ_out` and a user-visible label, B1; record and enum declarations), `Tm`, `Value`, structural recursors | §1 Syntax, Amendment A (BigInt, Heap) |
| `Drics/Subst.lean` | 382 | Renaming and parallel substitution of types and effects (one shared de Bruijn space for `e` and `α`), `Ty.inst` for declarations, and all the composition laws | §5 "de Bruijn indices" |
| `Drics/TmSubst.lean` | 396 | Term-level and type-level renaming and substitution in terms, `subst0` and `substT0`, and their laws | §3 β-reduction |
| `Drics/Bounds.lean` | 275 | The bound judgment `Bnd s Δ τ B` as the greatest fixed point of `BndF`, covering all 13 rules plus (Ord-List) and the `Heap` case of (Eq-Ctor); `Bnd.subst` (the substitution lemma of Theorem 2) and inversion lemmas | §2.1, Amendment A part 1 |
| `Drics/Typing.lean` | 126 | `Mode` (`Mode.paper`, `Mode.dec22`), `SubTy` (subtyping on arrow effects, invariant or contravariant argument), and `HasType`: (Var), (Lam), (App), let, if, literals, (Op), (Abort), (Sub), (EGen), (EInst), (TGen), (TInst), (Eq) (`eqSafe`; `eqPanic` only for `Mode.dec22`), (Ord), (With); plus tuples, projection, records and providers (Amendment B, B1, B3) | §2, §2.2, B1, B3, B6 |
| `Drics/Semantics.lean` | 180 | Evaluation frames, `Calls` (finding the `op_ℓ` that `with ℓ` handles), `Step t α t'` (β, let, if, EInst, TInst, `op_ℓ(v) —ℓ→ r` nondeterministically, `==`, (Cmp-Lex), records, `with`, congruence, abort propagation) and `Steps` with traces | §3, §2.3 (Cmp-Lex), B2–B4 |
| `Drics/Lemmas.lean` | 505 | Subtyping (transitivity, substitution, inversion), weakening, **type-level substitution (Lemma 8)** `HasType.substT`, term substitution `HasType.subst`, and `value_pure` | §4 Lemma 8 |
| `Drics/Inversion.lean` | 415 | Inversion for every term former, canonical forms (`value_shape`), and typing of frames and handled calls | none |
| `Drics/Preservation.lean` | 261 | `preservation`, **Theorem 2** and `preservation_steps` | §4 Theorem 2 |
| `Drics/Progress.lean` | 300 | Progress for `==` and `<` on values, and **Theorem 1** | §4 Theorem 1 |
| `Drics/EffectSafety.lean` | 42 | **Theorem 3** | §4 Theorem 3 |
| `Drics/Termination.lean` | 932 | A logical relation (`Ev`, `SemTy`) and its fundamental lemma; every closed well-typed term is strongly normalizing; termination of `==` and `<` on finite values | §4 Theorem 4, §2.1 "values are finite" |
| `Drics/Purity.lean` | 156 | **Theorem 4** (a) `theorem4_may_abort` and (b) `theorem4_purity`, **Lemma 7**, Lemma 8 in the form of the text | §4 |
| `Drics/BeforeDec23.lean` | 222 | **Historical** (formerly `Counterexamples.lean`): Lean-checked counterexamples for the rules before December 23, 2026 (`Mode.dec22`: F-04, F-05, F-07), the `paper_rejects_*` theorems, and `progress_needs_inhabited` (F-01, still true) | FINDINGS.md |
| `Drics/Sandbox.lean` | 157 | `OStep`/`OSteps`: the reduction, recording which primitive each step performs; `steps_iff_osteps` | §3, Theorem 6 |
| `Drics/Col/*.lean` | 3561 | Analysis copy of the calculus with coloured labels (`Atom.lab ℓ c`): syntax, substitution, erasure and lifting (`Erase`), typing, semantics, lemmas, inversion, preservation, effect safety; `Col.bridge_steps` (every run of the model is a coloured run) and `Col.lift_typing` (colouring a derivation) | Theorem 6 |
| `Drics/Theorem6.lean` | 194 | **Theorem 6** `theorem6_sandboxing`; `narrow_reading_false` | §4 Theorem 6, F-14 |
| `Drics/Cap/*.lean` | 1586 | Theorem 5's target calculus: syntax with capability parameters, arguments and values (`TTm`, `CapE`), substitution and erasure (`Syntax`), reduction in which a primitive needs a capability value (`Semantics`), typing with no effect and no ambient authority (`Typing`); the translation `⟦·⟧` = `toCap` and `⟪t⟫` = `run` (`Translate`); `toCap_typed` (`Typed`); the lockstep simulations `sim_fwd` (`Simulation`) and `sim_bwd` (`SimBwd`); `no_ambient_authority` (`Authority`) | §4 Theorem 5, F-18 |
| `Drics/Theorem5.lean` | 387 | **Theorem 5** under C2(a), `theorem5_capability_elaboration` and `theorem5_same_traces`; the counterexample with dynamic `with` | §4 Theorem 5, F-15, F-18 |
| `Drics/Check/FTy.lean` | 508 | **Executable checker**, part 1: finite effects `EffF` (lists of atoms) and computable types `FTy`, with `toEff`/`toTy` into the model; union, difference, subset, renaming and substitution agree with the model's (`toEff_union`, `toTy_subst`, `toTy_inst`, ...); equality up to effect equivalence (`teq_sound`), algorithmic subtyping (`sub_sound`) and the join of `if` (`join_sound`) | §2, B6 |
| `Drics/Check/Infer.lean` | 787 | Part 2: the decision procedure `chk` for the coinductive `Bnd` (assumption sets, `chk_sound`), annotated terms `FTm`, `infer`, and **`infer_sound`** / `check_sound` | §2, §2.1, §2.2, B1, B3 |
| `Drics/Check/Elab.lean` | 370 | Part 3 (not verified, not trusted): an elaborator that fills the holes the surface infers (type and effect arguments at calls, record type arguments, a provider's latent effect, the type of `abort`); its output is re-checked by `infer`. Also a relaxed mode with the surface's covariance (B6 note), used only to classify differential results | none |
| `Drics/Check/Json.lean` | 265 | Part 4: the JSON request and answer formats, and `mkSig`/`mkFin`, the `Sig` and `FinSig` of a request | none |
| `CheckMain.lean` | 20 | `lake exe drics-core-check` | none |
| `Drics.lean` | 27 | Imports everything | none |
| `Axioms.lean` | 29 | `#print axioms` audit, run by `check.sh` | none |

### How the definitions map to the text

- **Effects.** `ε ::= ∅ | {ℓ} | e | ε ∪ ε` is `Eff := Atom → Prop` with `∅`, `Eff.single`, `Eff.evar`
  and `∪`. Set equality is extensional, so "associative, commutative and idempotent" holds by
  `funext`. `ε \ {ℓ}` is `Eff.diff`.
- **Effect and type variables** are de Bruijn indices in one type-level space. `Δ : List Kind`
  records whether each index is an effect variable (`Kind.eff`) or a type variable with its bounds
  (`Kind.ty B̄`). The side conditions `e ∉ fev(Γ)` and `α ∉ ftv(Γ)` of (EGen) and (TGen) become
  "`Γ` is shifted" (`shiftCtx`).
- **`τ[ε/e]` and `τ[τ'/α]`** are `Ty.subst (cons0 (.eff ε))` and `Ty.subst (cons0 (.ty τ'))`. An
  effect variable inside a type is substituted through `Eff.subst (effS θ)`.
- **Coinductive bounds.** `Bnd s Δ τ B := ∃ X, X ⊆ BndF s Δ X ∧ X τ B`, a Knaster–Tarski greatest
  fixed point. `s = true` is (Eq-Enum) as written since 2A (every variant `Eq`); `s = false` is the
  rule before December 23.
- **(Eq).** `eqSafe` needs `Bnd true` and adds no effect, as the text since 2A. `eqPanic`
  (`ε_eq = {Panic}`, the rule before December 23) needs `strictEnum = false`, so it exists only in
  `Mode.dec22` (F-05).
- **Subtyping.** `SubTy inv` is (S-Refl) and (S-Arr) of Amendment B, B6; with `inv = true` the
  argument types must be equal (3A).
- **`Provider ℓ`** is `Ty.prov ℓ ε_l`, with `ε_l = eff(p)`. Provider values are `Tm.prov ℓ hs` (B3, F-03).
- **`abort` and `⊥`.** `⊥` is `abort` at the top; `F[abort] —→ abort` (B2, F-02).
- **The outside world** ("`op_ℓ(v) —ℓ→ r` for some result `r`") is the constructor `Step.op`,
  which allows any `r` with `BaseVal (tout o) r`.

## The executable checker (`lake exe drics-core-check`)

For the checker differential test (PRODUCTION.md, "the checker differential test clean for 30 days";
CORE_CALCULUS.md §5, "Link to the compiler"). Build it with `lake build drics-core-check` (check.sh
does); the binary is `.lake/build/bin/drics-core-check`.

- **What is proved.** `Check.infer_sound`: if `infer F Δ Γ t = some (τ, ε)` then
  `HasType Mode.paper Δ (Γ.map toTy) t.toTm τ.toTy ε.toEff`, for every signature `[Sig]` that is
  finite in the sense of `FinSig` (primitives from `nops` on all have the label `pad`; declarations
  given as computable `FDecl`s). No `sorry`, no axiom beyond the standard three (Axioms.lean).
  Completeness is **not** proved.
- **Fragment.** Every term former of the model: variables, literals, λ, application, `let`, `if`,
  `op`, `abort`, `Λe`/`[ε]`, `Λα:B̄`/`[τ]`, tuples, projection, `==` and `<` with the coinductive
  bound check (recursive and generic records and enums, strict (Eq-Enum)), `with`, record values and
  providers, plus (Sub) through ascriptions `asc t τ` and at the algorithmic points (an argument,
  the branches of `if` joined, record fields and provider operations). Limits, all on the side of
  rejecting: (Sub) is used only at those points (a term typable only by (Sub) elsewhere, such as a
  tuple of functions joined in an `if`, is rejected); the bound check has a depth limit of 256;
  a provider for `Unsafe` is rejected (the executable's `pad` label); every handler of a provider
  must type-check; `abort` and the arguments of `[ε]`, `[τ]` need an annotation or a hole the
  elaborator can fill.
- **Input and output.** One JSON request per line on stdin, one answer per line on stdout; the
  format is at the top of `Drics/Check/Json.lean`. Example:

  ```sh
  echo '{"sig":{"ops":[["Io","Int","Int"]]},"term":{"app":[{"lam":[{"base":"Int"},{"op":[0,{"var":0}]}]},{"int":3}]}}' \
    | .lake/build/bin/drics-core-check
  {"effect":["Io"],"ok":true,"relaxed":true,"type":{"base":"Int"}}
  ```

  `ok: true` only when the verified `infer` accepts the elaborated term. `relaxed` says whether the
  term is accepted with the surface checker's documented covariance (B6 note), which is not part of
  the model and not proved; it is there to classify differential results.
- The driver of the differential test is `bench/timers/differential/difftest.py`.

## Changes to CORE_CALCULUS.md that came from the proofs

On December 23, 2026 Hardik approved 1A (F-04), 2A (F-05), 3A (F-07) and 4A (F-06), which are now in
the text, and Amendment B (F-01–F-03, F-08–F-13), which is in Section 7 of the text, approved the same day.
Theorems 5 and 6 were deferred to before G3 (F-12); Theorem 6 is proved under Amendment C1 (F-14,
approved December 23), Theorem 5 is false with dynamic `with` (F-15) and proved without `with` (C2(a),
approved December 23; F-18), and the primitive audit is F-16, whose fixes M1, M2 and N1 were approved
and shipped in 0.9.15. Still pending Hardik's review: F-18's target calculus and its text for
CORE_CALCULUS.md (docs/APPROVALS.md, "Pending"). See `FINDINGS.md` for the
status of each finding.
