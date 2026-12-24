/-
  Theorem 4 (Purity of contracts) of docs/CORE_CALCULUS.md, Section 4, as restated on
  December 23, 2026 (decision 4A; FINDINGS.md F-06):
  (a) if `∅ ⊢ P : Bool ! ε` with `ε ⊆ {Panic, Div}`, evaluating `P` performs no operation, and
      every evaluation that stops ends in `true`, `false` or `abort` (contracts may abort);
  (b) if `∅ ⊢ P : Bool ! ∅`, it also terminates, with `true` or `false`.
  Both assume Amendment B, B1: every primitive's result type has a value. Lemma 7 and Lemma 8
  are here too.
-/
import Drics.Termination

namespace Drics

variable [Sig]

/-- **Theorem 4, part (b) (Purity of contracts)**, for `Mode.paper`. If `∅ ⊢ P : Bool ! ∅`:
    1. no reduction sequence from `P` performs an operation (every trace label is silent);
    2. there is no infinite reduction sequence from `P` (strong normalization);
    3. every reduction sequence that cannot be extended ends in `true` or `false`.
    Part 3 uses Progress, so it needs the same assumption on the signature as Theorem 1:
    every primitive's result type has a value. -/
theorem theorem4_purity {P : Tm} (h : HasType Mode.paper [] [] P (.base .bool) ∅)
    (hinh : ∀ o, ∃ r, BaseVal (Sig.tout o) r) :
    (∀ tr P', Steps P tr P' → ∀ α ∈ tr, α = .silent) ∧
    SN P ∧
    (∀ tr P', Steps P tr P' → (∀ α t', ¬ Step P' α t') → ∃ b, P' = .bool b) := by
  refine ⟨?_, (termination h).sn, ?_⟩
  · intro tr P' hs α hα
    cases α with
    | silent => rfl
    | lab l => exact (theorem3_effect_safety h hs l hα).elim
  · intro tr P' hs hnf
    have h' := preservation_steps hs h
    rcases theorem1_progress h' hinh with hv | ⟨α, t', hst⟩ | ⟨_, hp⟩
    · have := value_shape h' hv
      cases this with
      | bool b => exact ⟨b, rfl⟩
    · exact (hnf α t' hst).elim
    · exact hp.elim

/-- Every label in a trace is the label of a primitive, so it is user-visible (Amendment B, B1:
    `Panic` comes only from `abort`, which is silent, and `Div` only from recursion). -/
theorem step_label_visible {t t' : Tm} {α : Act} (hs : Step t α t') :
    ∀ {l : Label}, α = .lab l → l.visible := by
  induction hs with
  | op _ _ => intro l hl; cases hl; exact Sig.lbl_visible _
  | ctx _ _ _ ih => exact ih
  | _ => intro l hl; cases hl

theorem steps_label_visible {t t' : Tm} {tr : List Act} (hs : Steps t tr t') :
    ∀ l, Act.lab l ∈ tr → l.visible := by
  induction hs with
  | refl => intro l hl; simp at hl
  | step h1 _ ih =>
    intro l hl
    simp only [List.mem_cons] at hl
    rcases hl with hl | hl
    · exact step_label_visible h1 hl.symm
    · exact ih l hl

/-- **Theorem 4, part (a): contracts may abort** (decision 4A, December 23, 2026), for
    `Mode.paper`. If `∅ ⊢ P : Bool ! ε` with `ε ⊆ {Panic, Div}`, that is, `P` has no
    user-visible effect (E006):
    1. no reduction sequence from `P` performs an operation;
    2. there is no infinite reduction sequence from `P` (the core has no recursion, so no
       `Div` is ever introduced; in the surface language a step limit plays this role);
    3. every reduction sequence that cannot be extended ends in `true`, `false` or `abort`
       (an `abort` is reported as a contract failure). -/
theorem theorem4_may_abort {P : Tm} {ε : Eff} (h : HasType Mode.paper [] [] P (.base .bool) ε)
    (hε : ε ⊆ .single .panic ∪ .single .div)
    (hinh : ∀ o, ∃ r, BaseVal (Sig.tout o) r) :
    (∀ tr P', Steps P tr P' → ∀ α ∈ tr, α = .silent) ∧
    SN P ∧
    (∀ tr P', Steps P tr P' → (∀ α t', ¬ Step P' α t') → (∃ b, P' = .bool b) ∨ P' = .abort) := by
  refine ⟨?_, (termination h).sn, ?_⟩
  · intro tr P' hs α hα
    cases α with
    | silent => rfl
    | lab l =>
      exfalso
      have hl := theorem3_effect_safety h hs l hα
      have hv : l.visible := steps_label_visible hs l hα
      rcases hε _ hl with hp | hd
      · cases hp; exact hv
      · cases hd; exact hv
  · intro tr P' hs hnf
    have h' := preservation_steps hs h
    rcases theorem1_progress h' hinh with hv | ⟨α, t', hst⟩ | ⟨hp, _⟩
    · have := value_shape h' hv
      cases this with
      | bool b => exact Or.inl ⟨b, rfl⟩
    · exact (hnf α t' hst).elim
    · exact Or.inr hp

theorem empty_union_empty : (∅ ∪ ∅ : Eff) = ∅ := by
  funext a; apply propext; simp

/-- **Lemma 7 (Bound soundness)**, for `Mode.paper`. If `∅ ⊢ τ : Ord` and `v`, `w` are closed values
    of type `τ`, every maximal reduction of `v < w` ends in `true` or `false` (never `abort`), and
    there is no infinite one. The `==` half is the same for `Eq` (strict (Eq-Enum), 2A)
    (`Bnd true`, that is, without (Eq-Enum) over a variant that holds a function). -/
theorem lemma7_ord {τ : Ty} {v w : Tm} {ε₁ ε₂ : Eff} (hb : Bnd true [] τ .ord)
    (hv : Value v) (hw : Value w)
    (h₁ : HasType Mode.paper [] [] v τ ε₁) (h₂ : HasType Mode.paper [] [] w τ ε₂)
    (hinh : ∀ o, ∃ r, BaseVal (Sig.tout o) r) :
    SN (.lt v w) ∧
    (∀ tr t', Steps (.lt v w) tr t' → (∀ α t'', ¬ Step t' α t'') → ∃ b, t' = .bool b) := by
  have h : HasType Mode.paper [] [] (.lt v w) (.base .bool) ∅ := by
    have := HasType.lt (h₁.value_pure hv) (h₂.value_pure hw) hb
    rwa [empty_union_empty] at this
  obtain ⟨_, h2, h3⟩ := theorem4_purity h hinh
  exact ⟨h2, h3⟩

theorem lemma7_eq {τ : Ty} {v w : Tm} {ε₁ ε₂ : Eff} (hb : Bnd true [] τ .eq)
    (hv : Value v) (hw : Value w)
    (h₁ : HasType Mode.paper [] [] v τ ε₁) (h₂ : HasType Mode.paper [] [] w τ ε₂)
    (hinh : ∀ o, ∃ r, BaseVal (Sig.tout o) r) :
    SN (.eq v w) ∧
    (∀ tr t', Steps (.eq v w) tr t' → (∀ α t'', ¬ Step t' α t'') → ∃ b, t' = .bool b) := by
  have h : HasType Mode.paper [] [] (.eq v w) (.base .bool) ∅ := by
    have := HasType.eqSafe (h₁.value_pure hv) (h₂.value_pure hw) hb
    rwa [empty_union_empty] at this
  obtain ⟨_, h2, h3⟩ := theorem4_purity h hinh
  exact ⟨h2, h3⟩

/-- **Lemma 8 (Effects are parametric)**, for `Mode.paper`: instantiating the type variable
    `α:B̄` (de Bruijn index 0) with a `τ` that has every bound in `B̄` keeps the typing, and the
    effect is `ε` with the indices renumbered (`effS` sends the type variable itself to `∅`, as a
    type variable never stands for an effect). It has the premise `Δ ⊢ τ : B` for every `B ∈ B̄`,
    which the text has since December 23 (2A; FINDINGS.md, F-05). -/
theorem lemma8_parametric {Δ : List Kind} {Γ : List Ty} {bs : List Bound} {t : Tm} {σ τ : Ty}
    {ε : Eff} (h : HasType Mode.paper (.ty bs :: Δ) (shiftCtx Γ) t σ ε)
    (hb : ∀ B ∈ bs, Bnd true Δ τ B) :
    HasType Mode.paper Δ Γ (t.substT0 (.ty τ)) (σ.subst (cons0 (.ty τ)))
      (ε.subst (effS (cons0 (.ty τ)))) := by
  have hθ : TSubOK Mode.paper (.ty bs :: Δ) Δ (cons0 (.ty τ)) := by
    intro n bs' hn B hB
    cases n with
    | zero =>
      simp at hn; subst hn
      exact ⟨hb B hB, hb B hB⟩
    | succ n =>
      simp only [cons0, TArg.toTy]
      exact ⟨Bnd.fold (.var (by simpa using hn) hB), Bnd.fold (.var (by simpa using hn) hB)⟩
  have := h.substT hθ
  have hc : (shiftCtx Γ).map (Ty.subst (cons0 (.ty τ))) = Γ := by
    simp only [shiftCtx, List.map_map]
    conv => rhs; rw [← List.map_id Γ]
    apply List.map_congr_left
    intro τ _
    simp only [Function.comp, Ty.subst_ren]
    exact Ty.subst_id τ
  rw [hc] at this
  exact this

end Drics
