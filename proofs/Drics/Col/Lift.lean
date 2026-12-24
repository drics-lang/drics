/-
  Lifting for Theorem 6: a derivation of the model's judgment for a term whose primitives all
  have colours that `keep` allows gives a derivation of the coloured judgment for the lifted
  term, type and effect.
-/
import Drics.Col.Typing
import Drics.Typing

namespace Drics

-- The primitives that occur in a term.
mutual
def Tm.ops : Tm → List Nat
  | .var _ | .int _ | .bool _ | .unit | .abort => []
  | .lam _ t | .elam t | .eapp t _ | .tlam _ t | .tapp t _ | .proj t _ => t.ops
  | .app t₁ t₂ | .let_ t₁ t₂ | .eq t₁ t₂ | .lt t₁ t₂ | .with_ _ t₁ t₂ => t₁.ops ++ t₂.ops
  | .ite c t₁ t₂ => c.ops ++ t₁.ops ++ t₂.ops
  | .op o t => o :: t.ops
  | .tup ts | .recv _ ts | .prov _ ts => Tm.opsL ts
def Tm.opsL : List Tm → List Nat
  | [] => []
  | t :: ts => t.ops ++ Tm.opsL ts
end

@[simp] theorem Tm.opsL_eq : ∀ ts, Tm.opsL ts = ts.flatMap Tm.ops
  | [] => rfl
  | t :: ts => by simp [Tm.opsL, Tm.opsL_eq ts]

end Drics

namespace Drics.Col

variable [Sig] [Coloring] {keep : Label → Bool → Prop}

theorem liftSub {inv : Bool} {τ τ' : Drics.Ty} (h : Drics.SubTy inv τ τ') :
    SubTy inv (liftT keep τ) (liftT keep τ') := by
  induction h with
  | refl => exact .refl _
  | arr _ hi _ he ih1 ih2 =>
    exact .arr ih1 (fun h => by rw [hi h]) ih2 (liftE_mono he)

theorem liftCtx_shift (Γ : List Drics.Ty) :
    shiftCtx (Γ.map (liftT keep)) = (Drics.shiftCtx Γ).map (liftT keep) := by
  simp [shiftCtx, Drics.shiftCtx, liftT_ren]

/-- The lifting lemma. -/
theorem lift_typing (hk : KeepOK keep) {Δ : List Kind} {Γ : List Drics.Ty} {t : Drics.Tm}
    {τ : Drics.Ty} {ε : Drics.Eff} (h : Drics.HasType Mode.paper Δ Γ t τ ε) :
    (∀ o ∈ t.ops, keep (Sig.lbl o) (Coloring.col o)) →
    HasType Mode.paper Δ (Γ.map (liftT keep)) (liftM keep t) (liftT keep τ) (liftE keep ε) := by
  induction h with
  | var hn => intro _; simp only [liftM, liftE_empty]; exact .var (by simp [hn])
  | int n => intro _; simp only [liftM, liftT, liftE_empty]; exact .int n
  | bool b => intro _; simp only [liftM, liftT, liftE_empty]; exact .bool b
  | unit => intro _; simp only [liftM, liftT, liftE_empty]; exact .unit
  | lam _ ih =>
    intro hops; simp only [liftM, liftT, liftE_empty]
    exact .lam (ih hops)
  | app _ _ ih1 ih2 =>
    intro hops; simp only [liftM, liftE_union]
    exact .app (ih1 fun o ho => hops o (by simp [Tm.ops, ho]))
      (ih2 fun o ho => hops o (by simp [Tm.ops, ho]))
  | let_ _ _ ih1 ih2 =>
    intro hops; simp only [liftM, liftE_union]
    exact .let_ (ih1 fun o ho => hops o (by simp [Tm.ops, ho]))
      (ih2 fun o ho => hops o (by simp [Tm.ops, ho]))
  | ite _ _ _ ih0 ih1 ih2 =>
    intro hops; simp only [liftM, liftE_union]
    exact .ite (ih0 fun o ho => hops o (by simp [Tm.ops, ho]))
      (ih1 fun o ho => hops o (by simp [Tm.ops, ho]))
      (ih2 fun o ho => hops o (by simp [Tm.ops, ho]))
  | @op Δ Γ o t ε _ ih =>
    intro hops; simp only [liftM, liftT, liftE_union]
    refine .sub (.op (ih fun o' ho => hops o' (by simp [Tm.ops, ho]))) ?_ (.refl _)
    intro a ha
    rcases ha with ha | ha
    · exact Or.inl ha
    · simp only [Eff.mem_single] at ha; subst ha
      exact Or.inr ⟨rfl, hops o (by simp [Tm.ops])⟩
  | abort τ =>
    intro _
    obtain ⟨c, hc⟩ := hk .panic
    refine .sub (.abort _ c) ?_ (.refl _)
    intro a ha; simp only [Eff.mem_single] at ha; subst ha; exact ⟨rfl, hc⟩
  | sub _ he hs ih => intro hops; exact .sub (ih hops) (liftE_mono he) (liftSub hs)
  | egen hv _ ih =>
    intro hops; simp only [liftM, liftT, liftE_empty]
    have := ih hops
    rw [← liftCtx_shift] at this
    simpa using HasType.egen (liftM_value hv) (by simpa using this)
  | tgen hv _ ih =>
    intro hops; simp only [liftM, liftT, liftE_empty]
    have := ih hops
    rw [← liftCtx_shift] at this
    simpa using HasType.tgen (liftM_value hv) (by simpa using this)
  | einst _ ih =>
    intro hops; simp only [liftM]
    rw [liftT_subst, cons0_lift]
    exact .einst (ih hops)
  | tinst _ hb ih =>
    intro hops; simp only [liftM]
    rw [liftT_subst, cons0_lift]
    exact .tinst (ih hops) (by rw [er_liftT hk]; exact hb)
  | eqSafe _ _ hb ih1 ih2 =>
    intro hops; simp only [liftM, liftE_union]
    exact .eqSafe (ih1 fun o ho => hops o (by simp [Tm.ops, ho]))
      (ih2 fun o ho => hops o (by simp [Tm.ops, ho])) rfl (by rw [er_liftT hk]; exact hb)
  | eqPanic hm => exact absurd hm (by simp [Mode.paper])
  | lt _ _ hb ih1 ih2 =>
    intro hops; simp only [liftM, liftE_union]
    exact .lt (ih1 fun o ho => hops o (by simp [Tm.ops, ho]))
      (ih2 fun o ho => hops o (by simp [Tm.ops, ho])) rfl (by rw [er_liftT hk]; exact hb)
  | @tup Δ Γ ts τs ε hl _ ih =>
    intro hops; simp only [liftM, liftT, liftML_eq, liftTL_eq]
    refine .tup (by simpa using hl) ?_
    intro p hp
    rw [List.zip_map, List.mem_map] at hp
    obtain ⟨q, hq, rfl⟩ := hp
    exact ih q hq fun o ho => hops o (by
      simp only [Tm.ops, Tm.opsL_eq, List.mem_flatMap]
      exact ⟨q.1, (List.of_mem_zip hq).1, ho⟩)
  | proj _ hi ih =>
    intro hops; simp only [liftM]
    exact .proj (ih hops) (by simp [hi])
  | with_ _ _ hv ih1 ih2 =>
    intro hops; simp only [liftM, liftE_union, liftE_diff]
    exact .with_ (ih1 fun o ho => hops o (by simp [Tm.ops, ho]))
      (ih2 fun o ho => hops o (by simp [Tm.ops, ho])) hv
  | @recv Δ Γ R n fs vs τs hd hl hvs _ ih =>
    intro hops; simp only [liftM, liftT, liftML_eq, liftTL_eq, liftE_empty]
    refine .recv (τs' := (fs.map (·.inst τs)).map (liftT keep)) hd (by simpa using hl) ?_ ?_ ?_
    · have : (Ty.er ∘ liftT keep) = id := funext (er_liftT hk)
      simp [this]; intro a _; exact er_liftT hk _
    · intro v hv; obtain ⟨u, hu, rfl⟩ := List.mem_map.mp hv; exact liftM_value (hvs u hu)
    · intro p hp
      rw [List.map_map, List.zip_map, List.mem_map] at hp
      obtain ⟨q, hq, rfl⟩ := hp
      have := ih q hq fun o ho => hops o (by
        simp only [Tm.ops, Tm.opsL_eq, List.mem_flatMap]
        exact ⟨q.1, (List.of_mem_zip hq).1, ho⟩)
      simpa using this
  | @prov Δ Γ l hs εl h1 h2 _ ih =>
    intro hops; simp only [liftM, liftT, liftML_eq, liftE_empty]
    refine .prov ?_ ?_ ?_
    · intro o ho; obtain ⟨h, hh⟩ := h1 o ho; exact ⟨_, by rw [List.getElem?_map, hh]; rfl⟩
    · intro o h ho hh
      rw [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h', hh', rfl⟩ := hh
      exact liftM_value (h2 o h' ho hh')
    · intro o h ho hh
      rw [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h', hh', rfl⟩ := hh
      have := ih o h' ho hh' fun o' ho' => hops o' (by
        simp only [Tm.ops, Tm.opsL_eq, List.mem_flatMap]
        exact ⟨h', List.mem_of_getElem? hh', ho'⟩)
      simpa [liftT] using this

end Drics.Col
