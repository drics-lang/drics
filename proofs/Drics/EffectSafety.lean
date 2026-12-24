/-
  Theorem 3 (Effect safety) of docs/CORE_CALCULUS.md, Section 4:
  if `∅ ⊢ t : τ ! ε` and `t —α₁→ … —αₙ→ t'`, every non-silent `αᵢ` is in `ε`.
  "This is the promise in the signature."
-/
import Drics.Progress

namespace Drics

variable [Sig]

/-- One step: a step labelled `ℓ` of a term with effect `ε` has `ℓ ∈ ε`. Holds in every mode. -/
theorem step_label_in_effect {m : Mode} {t t' : Tm} {α : Act} (hs : Step t α t') :
    ∀ {l : Label}, α = .lab l → ∀ {Δ : List Kind} {Γ : List Ty} {T : Ty} {ε : Eff},
      HasType m Δ Γ t T ε → ε (.lab l) := by
  induction hs with
  | op _ _ =>
    intro l hl Δ Γ T ε h
    cases hl
    obtain ⟨_, _, _, he⟩ := inv_op h
    exact he _ (Or.inr rfl)
  | ctx _ _ hcap ih =>
    intro l hl Δ Γ T ε h
    obtain ⟨τ₀, ε₀, ht, hpass, _⟩ := frame_typing h
    exact hpass _ (ih hl ht) (hcap l hl)
  | _ => intro l hl; cases hl

/-- **Theorem 3 (Effect safety).** Proved for `Mode.paper` (it uses Theorem 2), for any
    contexts, so in particular for `∅`. -/
theorem theorem3_effect_safety {Δ : List Kind} {Γ : List Ty} {t t' : Tm} {tr : List Act}
    {τ : Ty} {ε : Eff} (h : HasType Mode.paper Δ Γ t τ ε) (hs : Steps t tr t') :
    ∀ l, Act.lab l ∈ tr → ε (.lab l) := by
  induction hs with
  | refl => intro l hl; simp at hl
  | step h1 _ ih =>
    intro l hl
    simp only [List.mem_cons] at hl
    rcases hl with hl | hl
    · exact step_label_in_effect h1 hl.symm h
    · exact ih (preservation h1 h) l hl

end Drics
