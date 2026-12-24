/-
  (Analysis copy of `Drics/Lemmas.lean` for the coloured judgment of Theorem 6.)
  Structural lemmas for the typing judgment: weakening (term renaming), the type-level
  substitution lemma (which includes Lemma 8 of Section 4, "effects are parametric"), the
  term substitution lemma, purity of values, and subtyping facts.
-/
import Drics.Col.Semantics
import Drics.Lemmas

namespace Drics.Col

/-! ### Subtyping -/

section SubTyLemmas
variable {s : Bool}

theorem SubTy.trans_aux : ∀ (τ₂ τ₁ τ₃ : Ty), SubTy s τ₁ τ₂ → SubTy s τ₂ τ₃ → SubTy s τ₁ τ₃ := by
  intro τ₂
  induction τ₂ using Ty.rec' with
  | arr a ε b iha ihb =>
    intro τ₁ τ₃ h₁ h₂
    cases h₁ with
    | refl => exact h₂
    | arr ha hi hb he =>
      cases h₂ with
      | refl => exact .arr ha hi hb he
      | arr ha' hi' hb' he' =>
        exact .arr (iha _ _ ha' ha) (fun h => (hi' h).trans (hi h)) (ihb _ _ hb hb')
          (Eff.Subset.trans he he')
  | _ =>
    intro τ₁ τ₃ h₁ h₂
    cases h₁ with
    | refl => exact h₂

theorem SubTy.trans {τ₁ τ₂ τ₃ : Ty} (h₁ : SubTy s τ₁ τ₂) (h₂ : SubTy s τ₂ τ₃) : SubTy s τ₁ τ₃ :=
  SubTy.trans_aux τ₂ τ₁ τ₃ h₁ h₂

theorem SubTy.subst {τ τ' : Ty} (h : SubTy s τ τ') (θ : Nat → TArg) :
    SubTy s (τ.subst θ) (τ'.subst θ) := by
  induction h with
  | refl => exact .refl _
  | arr _ hi _ he iha ihb => exact .arr iha (fun h => by rw [hi h]) ihb (Eff.subst_mono _ he)

theorem SubTy.arr_inv {a b τ : Ty} {ε : Eff} (h : SubTy s (.arr a ε b) τ) :
    ∃ a' ε' b', τ = .arr a' ε' b' ∧ SubTy s a' a ∧ SubTy s b b' ∧ ε ⊆ ε' ∧
      (s = true → a' = a) := by
  cases h with
  | refl => exact ⟨a, ε, b, rfl, .refl _, .refl _, Eff.Subset.refl _, fun _ => rfl⟩
  | arr ha hi hb he => exact ⟨_, _, _, rfl, ha, hb, he, hi⟩

theorem SubTy.to_arr_inv {a b τ : Ty} {ε : Eff} (h : SubTy s τ (.arr a ε b)) :
    ∃ a' ε' b', τ = .arr a' ε' b' ∧ SubTy s a a' ∧ SubTy s b' b ∧ ε' ⊆ ε ∧
      (s = true → a = a') := by
  cases h with
  | refl => exact ⟨a, ε, b, rfl, .refl _, .refl _, Eff.Subset.refl _, fun _ => rfl⟩
  | arr ha hi hb he => exact ⟨_, _, _, rfl, ha, hb, he, hi⟩

/-- Only arrow types have proper subtypes. -/
theorem SubTy.eq_of_not_arr {τ τ' : Ty} (h : SubTy s τ τ') (hn : ∀ a ε b, τ' ≠ .arr a ε b) :
    τ = τ' := by
  cases h with
  | refl => rfl
  | arr => exact absurd rfl (hn _ _ _)

theorem SubTy.eq_of_not_arr' {τ τ' : Ty} (h : SubTy s τ τ') (hn : ∀ a ε b, τ ≠ .arr a ε b) :
    τ = τ' := by
  cases h with
  | refl => rfl
  | arr => exact absurd rfl (hn _ _ _)

end SubTyLemmas

variable [Sig] [Coloring]

/-! ### Weakening: term renaming -/

theorem HasType.ren {m : Mode} {Δ : List Kind} {Γ : List Ty} {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType m Δ Γ t τ ε) :
    ∀ {Γ' : List Ty} {ρ : Nat → Nat}, (∀ n τ, Γ[n]? = some τ → Γ'[ρ n]? = some τ) →
      HasType m Δ Γ' (t.ren ρ) τ ε := by
  induction h with
  | var hn => intro Γ' ρ hρ; exact .var (hρ _ _ hn)
  | int n => intros; exact .int n
  | bool b => intros; exact .bool b
  | unit => intros; exact .unit
  | lam _ ih =>
    intro Γ' ρ hρ
    refine .lam (ih ?_)
    intro n τ hn
    cases n with
    | zero => simpa [upRen] using hn
    | succ n => simpa [upRen] using hρ _ _ (by simpa using hn)
  | app _ _ ih₁ ih₂ => intro Γ' ρ hρ; exact .app (ih₁ hρ) (ih₂ hρ)
  | let_ _ _ ih₁ ih₂ =>
    intro Γ' ρ hρ
    refine .let_ (ih₁ hρ) (ih₂ ?_)
    intro n τ hn
    cases n with
    | zero => simpa [upRen] using hn
    | succ n => simpa [upRen] using hρ _ _ (by simpa using hn)
  | ite _ _ _ ih₀ ih₁ ih₂ => intro Γ' ρ hρ; exact .ite (ih₀ hρ) (ih₁ hρ) (ih₂ hρ)
  | op _ ih => intro Γ' ρ hρ; exact .op (ih hρ)
  | abort τ c => intros; exact .abort τ c
  | sub _ he hs ih => intro Γ' ρ hρ; exact .sub (ih hρ) he hs
  | egen hv _ ih =>
    intro Γ' ρ hρ
    refine .egen (hv.ren ρ) (ih ?_)
    intro n τ hn
    simp only [shiftCtx, List.getElem?_map, Option.map_eq_some_iff] at hn ⊢
    obtain ⟨τ0, h0, rfl⟩ := hn
    exact ⟨τ0, hρ _ _ h0, rfl⟩
  | einst _ ih => intro Γ' ρ hρ; exact .einst (ih hρ)
  | tgen hv _ ih =>
    intro Γ' ρ hρ
    refine .tgen (hv.ren ρ) (ih ?_)
    intro n τ hn
    simp only [shiftCtx, List.getElem?_map, Option.map_eq_some_iff] at hn ⊢
    obtain ⟨τ0, h0, rfl⟩ := hn
    exact ⟨τ0, hρ _ _ h0, rfl⟩
  | tinst _ hb ih => intro Γ' ρ hρ; exact .tinst (ih hρ) hb
  | eqSafe _ _ he hb ih₁ ih₂ => intro Γ' ρ hρ; exact .eqSafe (ih₁ hρ) (ih₂ hρ) he hb
  | eqPanic hm _ _ he hb ih₁ ih₂ => intro Γ' ρ hρ; exact .eqPanic hm (ih₁ hρ) (ih₂ hρ) he hb
  | lt _ _ he hb ih₁ ih₂ => intro Γ' ρ hρ; exact .lt (ih₁ hρ) (ih₂ hρ) he hb
  | tup hl _ ih =>
    intro Γ' ρ hρ
    simp only [Tm.ren, Tm.renL_eq]
    exact .tup (by simpa using hl) (by intro p hp; rw [List.zip_map_left, List.mem_map] at hp; obtain ⟨q, hq, rfl⟩ := hp; exact ih q hq hρ)
  | proj _ hi ih => intro Γ' ρ hρ; exact .proj (ih hρ) hi
  | with_ _ _ hv ih₁ ih₂ => intro Γ' ρ hρ; exact .with_ (ih₁ hρ) (ih₂ hρ) hv
  | recv hd hl hτ hv _ ih =>
    intro Γ' ρ hρ
    simp only [Tm.ren, Tm.renL_eq]
    exact .recv hd (by simpa using hl) hτ (forall_mem_map (fun v h => (hv v h).ren ρ))
      (by intro p hp; rw [List.zip_map_left, List.mem_map] at hp; obtain ⟨q, hq, rfl⟩ := hp; exact ih q hq hρ)
  | prov he hv _ ih =>
    intro Γ' ρ hρ
    simp only [Tm.ren, Tm.renL_eq]
    refine .prov ?_ ?_ ?_
    · intro o ho; obtain ⟨h, hh⟩ := he o ho; exact ⟨h.ren ρ, by simp [hh]⟩
    · intro o h ho hh
      simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h0, hh0, rfl⟩ := hh
      exact (hv o h0 ho hh0).ren ρ
    · intro o h ho hh
      simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h0, hh0, rfl⟩ := hh
      exact ih o h0 ho hh0 hρ

theorem HasType.weaken {m : Mode} {Δ : List Kind} {Γ : List Ty} {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType m Δ Γ t τ ε) (τ₀ : Ty) : HasType m Δ (τ₀ :: Γ) (t.ren Nat.succ) τ ε :=
  h.ren (fun n τ hn => by simpa using hn)

/-! ### Type-level substitution (Lemma 8) -/

theorem recv_er_subst {fs : List Drics.Ty} {τs τs' : List Ty}
    (h : τs'.map Ty.er = fs.map (·.inst (τs.map Ty.er))) (θ : Nat → TArg) :
    (τs'.map (Ty.subst θ)).map Ty.er = fs.map (·.inst ((τs.map (Ty.subst θ)).map Ty.er)) := by
  have e1 : (τs'.map (Ty.subst θ)).map Ty.er = (τs'.map Ty.er).map (Drics.Ty.subst (fun n => (θ n).er)) := by
    simp only [List.map_map]; apply List.map_congr_left; intro τ _; exact Ty.er_subst τ θ
  have e2 : (τs.map (Ty.subst θ)).map Ty.er = (τs.map Ty.er).map (Drics.Ty.subst (fun n => (θ n).er)) := by
    simp only [List.map_map]; apply List.map_congr_left; intro τ _; exact Ty.er_subst τ θ
  rw [e1, e2, h, List.map_map]
  apply List.map_congr_left; intro f _; exact Drics.inst_subst f _ _

/-- `θ` maps `Δ` to `Δ'` respecting bounds. Both readings of the bound judgment are required:
    the mode's (for (TInst) and (Ord)) and the strict one (for the `ε_eq = ∅` case of (Eq)). -/
def TSubOK (m : Mode) (Δ Δ' : List Kind) (θ : Nat → TArg) : Prop :=
  ∀ n bs, Δ[n]? = some (.ty bs) → ∀ B ∈ bs,
    Bnd m.strictEnum Δ' (θ n).toTy.er B ∧ Bnd true Δ' (θ n).toTy.er B

theorem TSubOK.up {m : Mode} {Δ Δ' : List Kind} {θ : Nat → TArg} (h : TSubOK m Δ Δ' θ) (k : Kind) :
    TSubOK m (k :: Δ) (k :: Δ') (upS θ) := by
  intro n bs hn B hB
  cases n with
  | zero =>
    simp at hn; subst hn
    exact ⟨Bnd.fold (.var rfl hB), Bnd.fold (.var rfl hB)⟩
  | succ n =>
    simp only [upS, ← TArg.toTy_ren, Ty.er_ren]
    have := h n bs (by simpa using hn) B hB
    exact ⟨this.1.shift k, this.2.shift k⟩

theorem TSubOK.shift (m : Mode) (Δ : List Kind) (k : Kind) :
    TSubOK m Δ (k :: Δ) (fun n => .var (n + 1)) := by
  intro n bs hn B hB
  exact ⟨Bnd.fold (.var (by simpa using hn) hB), Bnd.fold (.var (by simpa using hn) hB)⟩

theorem TArg.subst_var (a : TArg) : a.subst TArg.var = a := by
  cases a with
  | var n => rfl
  | ty τ => simp [TArg.subst, Ty.subst_id]
  | eff ε =>
    simp only [TArg.subst]
    have : (fun n => (TArg.var n).toEff) = Eff.evar := rfl
    rw [this, Eff.subst_evar]

theorem cons0_comp (a : TArg) (θ : Nat → TArg) :
    TArg.comp (cons0 a) θ = TArg.comp (upS θ) (cons0 (a.subst θ)) := by
  funext n
  cases n with
  | zero => rfl
  | succ n =>
    simp only [TArg.comp, cons0, upS, TArg.subst_ren]
    have : (cons0 (a.subst θ) ∘ Nat.succ) = TArg.var := rfl
    rw [this, TArg.subst_var]; rfl

theorem subst_cons0 (τ : Ty) (a : TArg) (θ : Nat → TArg) :
    (τ.subst (cons0 a)).subst θ = (τ.subst (upS θ)).subst (cons0 (a.subst θ)) := by
  rw [Ty.subst_subst, Ty.subst_subst, cons0_comp]

theorem shiftCtx_subst (Γ : List Ty) (θ : Nat → TArg) :
    (shiftCtx Γ).map (Ty.subst (upS θ)) = shiftCtx (Γ.map (Ty.subst θ)) := by
  simp only [shiftCtx, List.map_map]
  apply List.map_congr_left
  intro τ _
  simp only [Function.comp, Ty.subst_ren, Ty.ren_subst]
  rfl

theorem HasType.substT {m : Mode} {Δ : List Kind} {Γ : List Ty} {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType m Δ Γ t τ ε) :
    ∀ {Δ' : List Kind} {θ : Nat → TArg}, TSubOK m Δ Δ' θ →
      HasType m Δ' (Γ.map (Ty.subst θ)) (t.substT θ) (τ.subst θ) (ε.subst (effS θ)) := by
  induction h with
  | var hn =>
    intro Δ' θ hθ
    simp only [Eff.empty_subst]
    exact .var (by simp [hn])
  | int n => intros; simpa using .int n
  | bool b => intros; simpa using .bool b
  | unit => intros; simpa using .unit
  | lam _ ih =>
    intro Δ' θ hθ
    simp only [Tm.substT, Ty.subst, Eff.empty_subst]
    exact .lam (ih hθ)
  | app _ _ ih₁ ih₂ =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.union_subst]
    exact .app (ih₁ hθ) (ih₂ hθ)
  | let_ _ _ ih₁ ih₂ =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.union_subst]
    exact .let_ (ih₁ hθ) (ih₂ hθ)
  | ite _ _ _ ih₀ ih₁ ih₂ =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.union_subst]
    exact .ite (ih₀ hθ) (ih₁ hθ) (ih₂ hθ)
  | op _ ih =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.union_subst, Eff.single_subst, Ty.subst_base]
    exact .op (by simpa using ih hθ)
  | abort τ c =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.single_subst]
    exact .abort _ c
  | sub _ he hs ih =>
    intro Δ' θ hθ
    exact .sub (ih hθ) (Eff.subst_mono _ he) (hs.subst θ)
  | egen hv _ ih =>
    intro Δ' θ hθ
    simp only [Tm.substT, Ty.subst, Eff.empty_subst]
    refine .egen (hv.substT _) ?_
    have := ih (hθ.up .eff)
    rw [shiftCtx_subst] at this
    simpa using this
  | einst _ ih =>
    intro Δ' θ hθ
    simp only [Tm.substT]
    rw [subst_cons0]
    exact .einst (ih hθ)
  | tgen hv _ ih =>
    intro Δ' θ hθ
    simp only [Tm.substT, Ty.subst, Eff.empty_subst]
    refine .tgen (hv.substT _) ?_
    have := ih (hθ.up (.ty _))
    rw [shiftCtx_subst] at this
    simpa using this
  | tinst _ hb ih =>
    intro Δ' θ hθ
    simp only [Tm.substT]
    rw [subst_cons0]
    exact .tinst (ih hθ) (fun B hB => by
      rw [Ty.er_subst]; exact Bnd.subst (fun n bs hn B hB => by
        rw [← TArg.er_toTy]; exact (hθ n bs hn B hB).1) (hb B hB))
  | eqSafe _ _ he hb ih₁ ih₂ =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.union_subst, Ty.subst_base]
    refine .eqSafe (ih₁ hθ) (ih₂ hθ) (by rw [Ty.er_subst, Ty.er_subst, he]) ?_
    rw [Ty.er_subst]; exact Bnd.subst (fun n bs hn B hB => by
      rw [← TArg.er_toTy]; exact (hθ n bs hn B hB).2) hb
  | eqPanic hm _ _ he hb ih₁ ih₂ =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.union_subst, Ty.subst_base, Eff.single_subst]
    refine .eqPanic hm (ih₁ hθ) (ih₂ hθ) (by rw [Ty.er_subst, Ty.er_subst, he]) ?_
    rw [Ty.er_subst]; exact Bnd.subst (fun n bs hn B hB => by
      rw [← TArg.er_toTy]; exact (hθ n bs hn B hB).1) hb
  | lt _ _ he hb ih₁ ih₂ =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.union_subst, Ty.subst_base]
    refine .lt (ih₁ hθ) (ih₂ hθ) (by rw [Ty.er_subst, Ty.er_subst, he]) ?_
    rw [Ty.er_subst]; exact Bnd.subst (fun n bs hn B hB => by
      rw [← TArg.er_toTy]; exact (hθ n bs hn B hB).1) hb
  | tup hl _ ih =>
    intro Δ' θ hθ
    simp only [Tm.substT, Tm.substTL_eq, Ty.subst, Ty.substL_eq]
    exact .tup (by simpa using hl) (by intro p hp; rw [List.zip_map, List.mem_map] at hp; obtain ⟨q, hq, rfl⟩ := hp; exact ih q hq hθ)
  | proj _ hi ih =>
    intro Δ' θ hθ
    simp only [Tm.substT]
    refine .proj (ih hθ) ?_
    simp [Ty.subst, hi]
  | with_ _ _ hv ih₁ ih₂ =>
    intro Δ' θ hθ
    simp only [Tm.substT, Eff.union_subst]
    have h1 := ih₁ hθ
    simp only [Ty.subst] at h1
    refine .sub (.with_ h1 (ih₂ hθ) hv) ?_ (.refl _)
    exact Eff.union_mono (Eff.union_mono (Eff.diff_subst _ _ _) (Eff.Subset.refl _))
      (Eff.Subset.refl _)
  | recv hd hl hτ hv _ ih =>
    intro Δ' θ hθ
    simp only [Tm.substT, Tm.substTL_eq, Ty.subst, Ty.substL_eq, Eff.empty_subst]
    refine .recv hd (by simpa using hl) (recv_er_subst hτ θ)
      (forall_mem_map (fun v h => (hv v h).substT θ)) ?_
    intro p hp; rw [List.zip_map, List.mem_map] at hp; obtain ⟨q, hq, rfl⟩ := hp
    have := ih q hq hθ
    rw [Eff.empty_subst] at this
    exact this
  | prov he hv _ ih =>
    intro Δ' θ hθ
    simp only [Tm.substT, Tm.substTL_eq, Ty.subst, Eff.empty_subst]
    refine .prov ?_ ?_ ?_
    · intro o ho; obtain ⟨h, hh⟩ := he o ho; exact ⟨h.substT θ, by simp [hh]⟩
    · intro o h ho hh
      simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h0, hh0, rfl⟩ := hh
      exact (hv o h0 ho hh0).substT θ
    · intro o h ho hh
      simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h0, hh0, rfl⟩ := hh
      have := ih o h0 ho hh0 hθ
      simpa [Ty.subst] using this

theorem Tm.renT_eq_substT : ∀ (t : Tm) (ρ : Nat → Nat), t.renT ρ = t.substT (fun n => .var (ρ n)) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => intro ρ; simp [Tm.renT, Tm.substT, ih, Ty.ren_eq_subst]
  | elam v ih =>
    intro ρ; simp only [Tm.renT, Tm.substT, ih]; congr 2; funext n; cases n <;> rfl
  | tlam bs v ih =>
    intro ρ; simp only [Tm.renT, Tm.substT, ih]; congr 2; funext n; cases n <;> rfl
  | eapp t ε ih => intro ρ; simp [Tm.renT, Tm.substT, ih, Eff.ren]; rfl
  | tapp t τ ih => intro ρ; simp [Tm.renT, Tm.substT, ih, Ty.ren_eq_subst]
  | _ => intros; simp_all [Tm.renT, Tm.substT, List.map_inj_left]

theorem shiftCtx_eq (Γ : List Ty) : shiftCtx Γ = Γ.map (Ty.subst (fun n => .var (n + 1))) := by
  simp only [shiftCtx]
  apply List.map_congr_left
  intro τ _; rw [Ty.ren_eq_subst]

/-- Shifting the type-level indices of a pure term. -/
theorem HasType.shiftT {m : Mode} {Δ : List Kind} {Γ : List Ty} {t : Tm} {τ : Ty}
    (h : HasType m Δ Γ t τ ∅) (k : Kind) :
    HasType m (k :: Δ) (shiftCtx Γ) (t.renT Nat.succ) (τ.ren Nat.succ) ∅ := by
  have := h.substT (TSubOK.shift m Δ k)
  rw [Eff.empty_subst, ← shiftCtx_eq, ← Ty.ren_eq_subst] at this
  rw [Tm.renT_eq_substT]
  exact this

/-! ### Term substitution -/

theorem HasType.subst {m : Mode} {Δ : List Kind} {Γ : List Ty} {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType m Δ Γ t τ ε) :
    ∀ {Γ' : List Ty} {σ : Nat → Tm}, (∀ n τ, Γ[n]? = some τ → HasType m Δ Γ' (σ n) τ ∅) →
      HasType m Δ Γ' (t.subst σ) τ ε := by
  induction h with
  | var hn => intro Γ' σ hσ; exact hσ _ _ hn
  | int n => intros; exact .int n
  | bool b => intros; exact .bool b
  | unit => intros; exact .unit
  | lam _ ih =>
    intro Γ' σ hσ
    refine .lam (ih ?_)
    intro n τ hn
    cases n with
    | zero => simp at hn; subst hn; exact .var rfl
    | succ n => exact (hσ n τ (by simpa using hn)).weaken _
  | app _ _ ih₁ ih₂ => intro Γ' σ hσ; exact .app (ih₁ hσ) (ih₂ hσ)
  | let_ _ _ ih₁ ih₂ =>
    intro Γ' σ hσ
    refine .let_ (ih₁ hσ) (ih₂ ?_)
    intro n τ hn
    cases n with
    | zero => simp at hn; subst hn; exact .var rfl
    | succ n => exact (hσ n τ (by simpa using hn)).weaken _
  | ite _ _ _ ih₀ ih₁ ih₂ => intro Γ' σ hσ; exact .ite (ih₀ hσ) (ih₁ hσ) (ih₂ hσ)
  | op _ ih => intro Γ' σ hσ; exact .op (ih hσ)
  | abort τ c => intros; exact .abort τ c
  | sub _ he hs ih => intro Γ' σ hσ; exact .sub (ih hσ) he hs
  | egen hv _ ih =>
    intro Γ' σ hσ
    refine .egen (hv.subst _) (ih ?_)
    intro n τ hn
    simp only [shiftCtx, List.getElem?_map, Option.map_eq_some_iff] at hn
    obtain ⟨τ0, h0, rfl⟩ := hn
    exact (hσ n τ0 h0).shiftT _
  | einst _ ih => intro Γ' σ hσ; exact .einst (ih hσ)
  | tgen hv _ ih =>
    intro Γ' σ hσ
    refine .tgen (hv.subst _) (ih ?_)
    intro n τ hn
    simp only [shiftCtx, List.getElem?_map, Option.map_eq_some_iff] at hn
    obtain ⟨τ0, h0, rfl⟩ := hn
    exact (hσ n τ0 h0).shiftT _
  | tinst _ hb ih => intro Γ' σ hσ; exact .tinst (ih hσ) hb
  | eqSafe _ _ he hb ih₁ ih₂ => intro Γ' σ hσ; exact .eqSafe (ih₁ hσ) (ih₂ hσ) he hb
  | eqPanic hm _ _ he hb ih₁ ih₂ => intro Γ' σ hσ; exact .eqPanic hm (ih₁ hσ) (ih₂ hσ) he hb
  | lt _ _ he hb ih₁ ih₂ => intro Γ' σ hσ; exact .lt (ih₁ hσ) (ih₂ hσ) he hb
  | tup hl _ ih =>
    intro Γ' σ hσ
    simp only [Tm.subst, Tm.substL_eq]
    exact .tup (by simpa using hl) (by intro p hp; rw [List.zip_map_left, List.mem_map] at hp; obtain ⟨q, hq, rfl⟩ := hp; exact ih q hq hσ)
  | proj _ hi ih => intro Γ' σ hσ; exact .proj (ih hσ) hi
  | with_ _ _ hv ih₁ ih₂ => intro Γ' σ hσ; exact .with_ (ih₁ hσ) (ih₂ hσ) hv
  | recv hd hl hτ hv _ ih =>
    intro Γ' σ hσ
    simp only [Tm.subst, Tm.substL_eq]
    exact .recv hd (by simpa using hl) hτ (forall_mem_map (fun v h => (hv v h).subst σ))
      (by intro p hp; rw [List.zip_map_left, List.mem_map] at hp; obtain ⟨q, hq, rfl⟩ := hp; exact ih q hq hσ)
  | prov he hv _ ih =>
    intro Γ' σ hσ
    simp only [Tm.subst, Tm.substL_eq]
    refine .prov ?_ ?_ ?_
    · intro o ho; obtain ⟨h, hh⟩ := he o ho; exact ⟨h.subst σ, by simp [hh]⟩
    · intro o h ho hh
      simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h0, hh0, rfl⟩ := hh
      exact (hv o h0 ho hh0).subst σ
    · intro o h ho hh
      simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
      obtain ⟨h0, hh0, rfl⟩ := hh
      exact ih o h0 ho hh0 hσ

/-- Substituting a pure term for variable 0. -/
theorem HasType.subst0 {m : Mode} {Δ : List Kind} {Γ : List Ty} {t v : Tm} {τ τ₀ : Ty} {ε : Eff}
    (h : HasType m Δ (τ₀ :: Γ) t τ ε) (hv : HasType m Δ Γ v τ₀ ∅) :
    HasType m Δ Γ (t.subst0 v) τ ε := by
  refine h.subst (fun n τ hn => ?_)
  cases n with
  | zero => simp at hn; subst hn; exact hv
  | succ n => exact .var (by simpa using hn)

/-- Instantiating the outermost type-level index. -/
theorem HasType.substT0 {m : Mode} {Δ : List Kind} {Γ : List Ty} {t : Tm} {τ : Ty} {k : Kind}
    {a : TArg} (h : HasType m (k :: Δ) (shiftCtx Γ) t τ ∅)
    (ha : ∀ bs, k = .ty bs → ∀ B ∈ bs, Bnd m.strictEnum Δ a.toTy.er B ∧ Bnd true Δ a.toTy.er B) :
    HasType m Δ Γ (t.substT0 a) (τ.subst (cons0 a)) ∅ := by
  have hθ : TSubOK m (k :: Δ) Δ (cons0 a) := by
    intro n bs hn B hB
    cases n with
    | zero => simp at hn; exact ha bs hn B hB
    | succ n =>
      simp only [cons0, TArg.toTy]
      exact ⟨Bnd.fold (.var (by simpa using hn) hB), Bnd.fold (.var (by simpa using hn) hB)⟩
  have := h.substT hθ
  rw [Eff.empty_subst] at this
  have hc : (shiftCtx Γ).map (Ty.subst (cons0 a)) = Γ := by
    simp only [shiftCtx, List.map_map]
    conv => rhs; rw [← List.map_id Γ]
    apply List.map_congr_left
    intro τ _
    simp only [Function.comp, Ty.subst_ren]
    exact Ty.subst_id τ
  rw [hc] at this
  exact this

/-! ### Values are pure -/

theorem HasType.value_pure {m : Mode} {Δ : List Kind} {Γ : List Ty} {v : Tm} {τ : Ty} {ε : Eff}
    (h : HasType m Δ Γ v τ ε) (hv : Value v) : HasType m Δ Γ v τ ∅ := by
  induction h with
  | var => cases hv
  | sub _ _ hs ih => exact .sub (ih hv) (Eff.Subset.refl _) hs
  | tup hl _ ih =>
    cases hv with
    | tup _ hvs =>
      refine .tup hl (fun p hp => ih p hp (hvs p.1 (List.of_mem_zip hp).1))
  | int n => exact .int n
  | bool b => exact .bool b
  | unit => exact .unit
  | lam h _ => exact .lam h
  | egen a b _ => exact .egen a b
  | tgen a b _ => exact .tgen a b
  | recv a b c d e _ => exact .recv a b c d e
  | prov a b c _ => exact .prov a b c
  | _ => cases hv

end Drics.Col
