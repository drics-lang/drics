/-
  HISTORICAL: the rules before December 23, 2026.

  Lean-checked counterexamples for the rules of CORE_CALCULUS.md exactly as they were written
  before Hardik's decisions of December 23, 2026 (`Mode.dec22`: the loose (Eq-Enum) with
  `ε_eq`, `with` on any label, contravariant argument subtyping). They are why the text was
  changed (1A, 2A, 3A); they do not apply to the current text, which is `Mode.dec22`, and the
  `paper_rejects_*` theorems show that the current rules reject each example.
  Each one is described in FINDINGS.md.
-/
import Drics.Purity

namespace Drics

/-! ## F-05: Preservation fails for `==` at a type variable instantiated with an enum

  `enum E { A(Int → Int), B }` is `Eq` by (Eq-Enum) as written (variant `B` has no fields), but
  not by the strict reading, because `A` holds a function. The generic function
  `Λα:{Eq}. λx:α. x == x` is typed with `ε_eq = ∅` (B-Var gives `α : Eq` without (Eq-Enum)).
  Instantiated at `E`, it steps to `λx:E. x == x`, whose `==` now "needs (Eq-Enum) over a
  variant that holds a function", so its type must include `Panic`. -/

section F05

/-- One enum, `E = A(Int → Int) | B`, at name 0; one primitive (unused). -/
@[instance_reducible] def sig05 : Sig where
  lbl := fun _ => .io
  tin := fun _ => .unit
  tout := fun _ => .unit
  decl := fun R => if R = 0 then some (.enum 0 [[.arr (.base .int) ∅ (.base .int)], []]) else none
  lbl_visible := fun _ => trivial

attribute [local instance] sig05

def tyE : Ty := .named 0 []

/-- `Λα:{Eq}. λx:α. x == x` applied to `E`. -/
def gen05 : Tm := .tlam [.eq] (.lam (.tvar 0) (.eq (.var 0) (.var 0)))
def t05 : Tm := .tapp gen05 tyE
def t05' : Tm := .lam tyE (.eq (.var 0) (.var 0))

/-- The type both sides should have: `E →(∅ ∪ ∅) Bool`, with no `Panic`. -/
def T05 : Ty := .arr tyE ((∅ ∪ ∅ : Eff).subst (effS (cons0 (.ty tyE)))) (.base .bool)

theorem decl05 : Sig.decl 0 = some (.enum 0 [[.arr (.base .int) ∅ (.base .int)], []]) := rfl

theorem E_eq_dec22 : Bnd false [] tyE .eq :=
  Bnd.fold (.eqEnum rfl decl05 ⟨[], by simp, by simp⟩)

theorem E_not_eq_strict : ¬ Bnd true [] tyE .eq := by
  intro h
  cases Bnd.unfold h with
  | ordEq ho =>
    rcases Bnd.ord_shape ho with ⟨_, h⟩ | ⟨_, h, _⟩ | ⟨_, h, _⟩ | ⟨_, _, _, _, h, hd, _⟩ | ⟨_, h, _⟩
      <;> cases h
    rw [decl05] at hd; cases hd
  | eqRec hd => rw [decl05] at hd; cases hd
  | eqEnum hs => cases hs
  | eqEnumAll _ hd hall =>
    rw [decl05] at hd; cases hd
    have := hall [.arr (.base .int) ∅ (.base .int)] (by simp) (.arr (.base .int) ∅ (.base .int)) (by simp)
    simp only [Ty.inst, Ty.subst] at this
    exact Bnd.not_arr this

theorem t05_typed : HasType Mode.dec22 [] [] t05 T05 ∅ := by
  have hb : Bnd Mode.dec22.strictEnum [] tyE .eq := E_eq_dec22
  have h1 : HasType Mode.dec22 [.ty [.eq]] (shiftCtx []) (.lam (.tvar 0) (.eq (.var 0) (.var 0)))
      (.arr (.tvar 0) (∅ ∪ ∅) (.base .bool)) ∅ :=
    .lam (.eqSafe (.var rfl) (.var rfl) (Bnd.fold (.var rfl (by simp))))
  have h2 := HasType.tinst (τ' := tyE) (.tgen (.lam _ _) h1) (by simpa using hb)
  exact h2

theorem t05_step : Step t05 .silent t05' := by
  have : t05' = (Tm.lam (.tvar 0) (.eq (.var 0) (.var 0))).substT0 (.ty tyE) := by
    simp [t05', Tm.substT0, Tm.substT, Ty.subst, cons0, TArg.toTy]
  rw [this]
  exact .tbeta

theorem inv_var {m : Mode} {Δ : List Kind} {Γ : List Ty} {n : Nat} {T : Ty} {ε : Eff}
    (h : HasType m Δ Γ (.var n) T ε) : ∃ τ, Γ[n]? = some τ ∧ SubTy m.invariantArg τ T := by
  generalize hs : Tm.var n = s at h
  induction h with
  | var hn => cases hs; exact ⟨_, hn, .refl _⟩
  | sub _ _ hst ih => obtain ⟨τ, h1, h2⟩ := ih hs; exact ⟨τ, h1, h2.trans hst⟩
  | _ => cases hs

theorem t05'_not_typed : ¬ HasType Mode.dec22 [] [] t05' T05 ∅ := by
  intro h
  obtain ⟨ε', τ₂, hb, hst⟩ := inv_lam h
  obtain ⟨_, e', _, heq, _, _, hee, _⟩ := SubTy.arr_inv hst
  simp only [T05, Ty.arr.injEq] at heq
  obtain ⟨_, rfl, _⟩ := heq
  have hX : ¬ ((∅ ∪ ∅ : Eff).subst (effS (cons0 (.ty tyE)))) (.lab .panic) := by
    simp [Eff.subst]
  obtain ⟨τ, ε₁, ε₂, εq, h1, _, _, he, halt⟩ := inv_eq hb
  obtain ⟨τ0, h0, hs0⟩ := inv_var h1
  simp at h0; subst h0
  have hτ : tyE = τ := hs0.eq_of_not_arr' (fun _ _ _ h => by cases h)
  subst hτ
  rcases halt with ⟨hb', _⟩ | ⟨_, rfl⟩
  · exact E_not_eq_strict hb'
  · exact hX (hee _ (he _ (Or.inr rfl)))

/-- **Counterexample to Theorem 2 (Preservation) for the rules before December 23.** -/
theorem dec22_preservation_fails :
    HasType Mode.dec22 [] [] t05 T05 ∅ ∧ Step t05 .silent t05' ∧
    ¬ ∃ ε', ε' ⊆ ∅ ∧ HasType Mode.dec22 [] [] t05' T05 ε' := by
  refine ⟨t05_typed, t05_step, ?_⟩
  rintro ⟨ε', hsub, h⟩
  exact t05'_not_typed (.sub h hsub (.refl _))

/-- **Counterexample to Lemma 8 as written before December 23** (no bound premise is stated there; even with the
    premise `Δ ⊢ E : Eq` of (TInst), which holds by (Eq-Enum), it fails). -/
theorem dec22_lemma8_fails :
    HasType Mode.dec22 [.ty [.eq]] (shiftCtx []) (.lam (.tvar 0) (.eq (.var 0) (.var 0)))
      (.arr (.tvar 0) (∅ ∪ ∅) (.base .bool)) ∅ ∧
    Bnd false [] tyE .eq ∧
    (Tm.lam (.tvar 0) (.eq (.var 0) (.var 0))).substT0 (.ty tyE) = t05' ∧
    (Ty.arr (.tvar 0) (∅ ∪ ∅) (.base .bool)).subst (cons0 (.ty tyE)) = T05 ∧
    ¬ HasType Mode.dec22 [] [] t05' T05 ((∅ : Eff).subst (effS (cons0 (.ty tyE)))) := by
  refine ⟨.lam (.eqSafe (.var rfl) (.var rfl) (Bnd.fold (.var rfl (by simp)))), E_eq_dec22,
    by simp [t05', Tm.substT0, Tm.substT, Ty.subst, cons0, TArg.toTy], rfl, ?_⟩
  rw [Eff.empty_subst]
  exact t05'_not_typed

/-- With the current rules (2A: strict (Eq-Enum)), the instantiation is rejected. -/
theorem paper_rejects_t05 {T : Ty} {ε : Eff} : ¬ HasType Mode.paper [] [] t05 T ε := by
  intro h
  obtain ⟨bs, τ, ε', h1, hb, _, _⟩ := inv_tapp h
  obtain ⟨τ', _, heq⟩ := inv_tlam h1
  cases heq
  exact E_not_eq_strict (hb .eq (by simp))

/-! ## F-04: `with Panic = p in abort` is pure and aborts -/

def p04 : Tm := .with_ .panic (.prov .panic []) .abort

theorem p04_typed : HasType Mode.dec22 [] [] p04 (.base .bool) ∅ := by
  have hp : HasType Mode.dec22 [] [] (.prov .panic []) (.prov .panic ∅) ∅ :=
    .prov (fun o ho => by change Label.io = Label.panic at ho; cases ho)
      (fun o h ho => by change Label.io = Label.panic at ho; cases ho)
      (fun o h ho => by change Label.io = Label.panic at ho; cases ho)
  have hw := HasType.with_ hp (.abort (.base .bool)) (fun h => by cases h)
  refine .sub hw ?_ (.refl _)
  intro a ha
  simp only [Eff.mem_union, Eff.mem_diff, Eff.mem_single, Eff.mem_empty, or_false] at ha
  exact ha.2 ha.1

theorem p04_step : Step p04 .silent .abort :=
  .abortF (F := .withB .panic (.prov .panic [])) (.prov _ _)

/-- **Counterexample to Theorem 4 (and to Theorem 2) for the rules before December 23.** A contract
    `P : Bool ! ∅` that evaluates to `abort`, a normal form that is neither `true` nor `false`
    and has no type with effect `∅`. -/
theorem dec22_purity_fails :
    HasType Mode.dec22 [] [] p04 (.base .bool) ∅ ∧ Steps p04 [.silent] .abort ∧
    (∀ α t', ¬ Step .abort α t') ∧ (∀ b, Tm.abort ≠ .bool b) ∧
    ¬ HasType Mode.dec22 [] [] .abort (.base .bool) ∅ := by
  refine ⟨p04_typed, .step p04_step (.refl _), fun _ _ h => abort_no_step h,
    fun _ h => Tm.noConfusion h, fun h => ?_⟩
  exact inv_abort h

/-- With the current rules (1A: only user-visible labels in `with`), `p04` is rejected. -/
theorem paper_rejects_p04 {T : Ty} {ε : Eff} : ¬ HasType Mode.paper [] [] p04 T ε := by
  intro h
  obtain ⟨_, _, _, _, _, _, _, _, hvis⟩ := inv_with h
  exact hvis rfl

end F05

/-! ## F-07: the effect join of unification is not two uses of (Sub)

  Section 2.2 says unifying `τ₁ →ε τ₂` with `τ₁ →ε' τ₂` gives both `τ₁ →(ε ∪ ε') τ₂`, "two uses of
  (Sub)". When the arrow is the argument of another arrow, (Sub) is contravariant there, so the
  join is not a subtype: `(Int →∅ Int) →∅ Int` is not a subtype of `(Int →{Io} Int) →∅ Int`.
  This holds for both readings of subtyping (`s = false`, contravariant, before December 23;
  `s = true`, invariant, since 3A). Since 3A the text joins effects only where (Sub) allows it. -/

section F07

theorem join_not_sub {s : Bool} :
    ¬ SubTy s (.arr (.arr (.base .int) ∅ (.base .int)) ∅ (.base .int))
            (.arr (.arr (.base .int) (.single .io) (.base .int)) ∅ (.base .int)) := by
  intro h
  obtain ⟨a', _, _, heq, ha, _, _, _⟩ := SubTy.arr_inv h
  simp only [Ty.arr.injEq] at heq
  obtain ⟨rfl, _, _⟩ := heq
  obtain ⟨_, _, _, heq, _, _, he, _⟩ := SubTy.arr_inv ha
  simp only [Ty.arr.injEq] at heq
  obtain ⟨_, rfl, _⟩ := heq
  exact he (.lab .io) rfl

end F07

/-! ## F-01: Progress needs every primitive's result type to have a value

  Not historical: this is still true, and it is why Theorem 1 assumes Amendment B, B1 (every
  `τ_out(op)` has a value in the core). -/

section F01

@[instance_reducible] def sig01 : Sig where
  lbl := fun _ => .io
  tin := fun _ => .unit
  tout := fun _ => .str
  decl := fun _ => none
  lbl_visible := fun _ => trivial

attribute [local instance] sig01

/-- `op(())` with result type `Str`: well typed, not a value, not `abort`, and stuck, because the
    core grammar has no values of type `Str`. -/
theorem progress_needs_inhabited :
    HasType Mode.paper [] [] (.op 0 .unit) (.base .str) (∅ ∪ .single .io) ∧
    ¬ Value (.op 0 .unit) ∧ (∀ α t', ¬ Step (.op 0 .unit) α t') := by
  refine ⟨.op .unit, by simp, fun α t' h => ?_⟩
  have := step_op_val .unit h
  cases this

end F01

end Drics
