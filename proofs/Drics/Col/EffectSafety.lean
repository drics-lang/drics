/-
  (Analysis copy of `Drics/EffectSafety.lean` for the coloured judgment of Theorem 6.)
  Effect safety with colours: a step that performs primitive `o` is a step of a term whose
  effect contains the coloured label `(lbl o, col o)`.
-/
import Drics.Col.Preservation

namespace Drics.Col

variable [Sig] [Coloring]

theorem step_label_in_effect {m : Mode} {t t' : Tm} {α : Act} (hs : Step t α t') :
    ∀ {o : Nat}, α = .op o → ∀ {Δ : List Kind} {Γ : List Ty} {T : Ty} {ε : Eff},
      HasType m Δ Γ t T ε → ε (.lab (Sig.lbl o) (Coloring.col o)) := by
  induction hs with
  | op _ _ =>
    intro o hl Δ Γ T ε h
    cases hl
    obtain ⟨_, _, _, he⟩ := inv_op h
    exact he _ (Or.inr rfl)
  | @ctx F _ _ _ _ _ hcap ih =>
    intro o hl Δ Γ T ε h
    obtain ⟨τ₀, ε₀, ht, hpass, _⟩ := frame_typing h
    exact hpass _ (ih hl ht) (fun h => hcap o hl ((Frame.capt_col F _ _ _).mp h))
  | _ => intro o hl; cases hl

/-- Coloured Theorem 3: every primitive performed has its coloured label in the effect. -/
theorem effect_safety {Δ : List Kind} {Γ : List Ty} {t t' : Tm} {tr : List Act}
    {τ : Ty} {ε : Eff} (h : HasType Mode.paper Δ Γ t τ ε) (hs : Steps t tr t') :
    ∀ o, Act.op o ∈ tr → ε (.lab (Sig.lbl o) (Coloring.col o)) := by
  induction hs with
  | refl => intro o hl; simp at hl
  | step h1 _ ih =>
    intro o hl
    simp only [List.mem_cons] at hl
    rcases hl with hl | hl
    · exact step_label_in_effect h1 hl.symm h
    · exact ih (preservation h1 h) o hl

end Drics.Col
