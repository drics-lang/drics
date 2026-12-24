/-
  Theorem 5, first half: `⟦·⟧` produces a well-typed program of the target calculus.
  If `Δ; Γ ⊢ t : τ ! ε` (rules of `Mode.paper`) and `t` has no `with`, then for every `K ⊇ ε`,
  `Δ; Γ; κ : Cap K ⊢ ⟦t⟧ : τ`. The effect `ε` of the source becomes the capability that `⟦t⟧`
  needs.
-/
import Drics.Cap.Translate

namespace Drics.Cap

variable [Sig]

theorem toCap_typed {Δ : List Kind} {Γ : List Ty} {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType Mode.paper Δ Γ t τ ε) : withFree t → ∀ K : Eff, ε ⊆ K → TType Δ Γ K (toCap t) τ := by
  induction h with
  | var hn => intros; exact .var hn
  | int n => intros; exact .int n
  | bool b => intros; exact .bool b
  | unit => intros; exact .unit
  | lam _ ih => intro hw K _; exact .lam (ih hw _ (Eff.Subset.refl _))
  | app _ _ ih₁ ih₂ =>
    intro hw K hK
    exact .app (ih₁ hw.1 K (fun a h => hK a (Or.inl (Or.inl h))))
      (ih₂ hw.2 K (fun a h => hK a (Or.inl (Or.inr h)))) (fun a h => hK a (Or.inr h))
  | let_ _ _ ih₁ ih₂ =>
    intro hw K hK
    exact .let_ (ih₁ hw.1 K (fun a h => hK a (Or.inl h))) (ih₂ hw.2 K (fun a h => hK a (Or.inr h)))
  | ite _ _ _ ih₀ ih₁ ih₂ =>
    intro hw K hK
    exact .ite (ih₀ hw.1 K (fun a h => hK a (Or.inl (Or.inl h))))
      (ih₁ hw.2.1 K (fun a h => hK a (Or.inl (Or.inr h)))) (ih₂ hw.2.2 K (fun a h => hK a (Or.inr h)))
  | op _ ih =>
    intro hw K hK
    exact .op (ih hw K (fun a h => hK a (Or.inl h))) (hK _ (Or.inr rfl))
  | abort τ => intros; exact .abort τ
  | sub _ he hs ih => intro hw K hK; exact .sub (ih hw K (Eff.Subset.trans he hK)) hs
  | egen hv _ ih =>
    intro hw K _; exact .egen (TValue.toCap hv) (ih hw ∅ (Eff.Subset.refl _))
  | einst _ ih => intro hw K hK; exact .einst (ih hw K hK)
  | tgen hv _ ih =>
    intro hw K _; exact .tgen (TValue.toCap hv) (ih hw ∅ (Eff.Subset.refl _))
  | tinst _ hb ih => intro hw K hK; exact .tinst (ih hw K hK) hb
  | eqSafe _ _ hb ih₁ ih₂ =>
    intro hw K hK
    exact .eq (ih₁ hw.1 K (fun a h => hK a (Or.inl h))) (ih₂ hw.2 K (fun a h => hK a (Or.inr h))) hb
  | eqPanic hm => exact absurd hm (by decide)
  | lt _ _ hb ih₁ ih₂ =>
    intro hw K hK
    exact .lt (ih₁ hw.1 K (fun a h => hK a (Or.inl h))) (ih₂ hw.2 K (fun a h => hK a (Or.inr h))) hb
  | tup hl _ ih =>
    intro hw K hK
    simp only [withFree, withFreeL_eq] at hw
    simp only [toCap, toCapL_eq]
    exact .tup (by simpa using hl) (forall_zip_map_left (P := fun a b => TType _ _ K a b)
      (fun p hp => ih p hp (hw _ (List.of_mem_zip hp).1) K hK))
  | proj _ hi ih => intro hw K hK; exact .proj (ih hw K hK) hi
  | with_ => intro hw; exact hw.elim
  | recv hd hl hv _ ih =>
    intro hw K hK
    simp only [withFree, withFreeL_eq] at hw
    simp only [toCap, toCapL_eq]
    exact .recv hd (by simpa using hl) (forall_mem_map (fun v h => TValue.toCap (hv v h)))
      (by
        intro p hp; rw [List.zip_map_left, List.mem_map] at hp; obtain ⟨q, hq, rfl⟩ := hp
        exact ih q hq (hw _ (List.of_mem_zip hq).1) K hK)
  | prov he hv _ ih =>
    intro hw K hK
    simp only [withFree, withFreeL_eq] at hw
    simp only [toCap, toCapL_eq]
    refine .prov ?_ ?_ ?_
    · intro o ho; obtain ⟨h, hh⟩ := he o ho; exact ⟨toCap h, by simp [hh]⟩
    · intro o h ho hh
      simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h0, hh0, rfl⟩ := hh
      exact TValue.toCap (hv o h0 ho hh0)
    · intro o h ho hh
      simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h0, hh0, rfl⟩ := hh
      exact ih o h0 ho hh0 (hw _ (List.mem_of_getElem? hh0)) ∅ (Eff.Subset.refl _)

end Drics.Cap
