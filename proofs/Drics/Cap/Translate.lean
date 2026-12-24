/-
  Theorem 5: the translation `⟦·⟧` from the core (without `with`) to the target calculus, and
  `⟪t⟫ = ⟦t⟧[cap S/κ]`, the translated program given the root capability `cap S`.

  `⟦·⟧` turns each function `λx:τ. t` into `λx:τ. λκ. ⟦t⟧` (its `uses`, the latent effect `ε`
  of its type `τ →ε τ'`, becomes the extra parameter `κ : Cap ε`), passes the current `κ` at
  every call, and gives it to every primitive. Types are unchanged (they are read as
  `τ → Cap ε → τ'`). `with` is outside the fragment (Amendment C2(a)); it is sent to `abort`
  only to make `⟦·⟧` total, and every theorem assumes `withFree t`.
-/
import Drics.Cap.Typing
import Drics.Inversion

namespace Drics.Cap

/- `t` contains no `with` (Amendment C2(a)). -/
mutual
def withFree : Tm → Prop
  | .var _ => True
  | .int _ => True
  | .bool _ => True
  | .unit => True
  | .lam _ t => withFree t
  | .app t₁ t₂ => withFree t₁ ∧ withFree t₂
  | .let_ t₁ t₂ => withFree t₁ ∧ withFree t₂
  | .ite c t₁ t₂ => withFree c ∧ withFree t₁ ∧ withFree t₂
  | .op _ t => withFree t
  | .abort => True
  | .elam v => withFree v
  | .eapp t _ => withFree t
  | .tlam _ v => withFree v
  | .tapp t _ => withFree t
  | .tup ts => withFreeL ts
  | .proj t _ => withFree t
  | .eq t₁ t₂ => withFree t₁ ∧ withFree t₂
  | .lt t₁ t₂ => withFree t₁ ∧ withFree t₂
  | .with_ _ _ _ => False
  | .recv _ vs => withFreeL vs
  | .prov _ hs => withFreeL hs
def withFreeL : List Tm → Prop
  | [] => True
  | t :: ts => withFree t ∧ withFreeL ts
end

@[simp] theorem withFreeL_eq : ∀ ts, withFreeL ts ↔ ∀ t ∈ ts, withFree t
  | [] => by simp [withFreeL]
  | t :: ts => by simp [withFreeL, withFreeL_eq ts]

/- `⟦t⟧`. -/
mutual
def toCap : Tm → TTm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ (toCap t)
  | .app t₁ t₂ => .app (toCap t₁) (toCap t₂) .kap
  | .let_ t₁ t₂ => .let_ (toCap t₁) (toCap t₂)
  | .ite c t₁ t₂ => .ite (toCap c) (toCap t₁) (toCap t₂)
  | .op o t => .op o .kap (toCap t)
  | .abort => .abort
  | .elam v => .elam (toCap v)
  | .eapp t ε => .eapp (toCap t) ε
  | .tlam bs v => .tlam bs (toCap v)
  | .tapp t τ => .tapp (toCap t) τ
  | .tup ts => .tup (toCapL ts)
  | .proj t i => .proj (toCap t) i
  | .eq t₁ t₂ => .eq (toCap t₁) (toCap t₂)
  | .lt t₁ t₂ => .lt (toCap t₁) (toCap t₂)
  | .with_ _ _ _ => .abort
  | .recv R vs => .recv R (toCapL vs)
  | .prov l hs => .prov l (toCapL hs)
def toCapL : List Tm → List TTm
  | [] => []
  | t :: ts => toCap t :: toCapL ts
end

@[simp] theorem toCapL_eq : ∀ ts, toCapL ts = ts.map toCap
  | [] => rfl
  | t :: ts => by simp [toCapL, toCapL_eq ts]

/-- `⟪t⟫ = ⟦t⟧[cap S/κ]`. -/
def run (S : Eff) (t : Tm) : TTm := (toCap t).csubst (.lit S)

/-! ### Erasure inverts the translation -/

theorem er_toCap : ∀ (t : Tm), withFree t → (toCap t).er = t := by
  intro t
  induction t using Tm.rec' with
  | tup ts ih =>
    intro h; simp only [withFree, withFreeL_eq] at h
    simp only [toCap, toCapL_eq, TTm.er, TTm.erL_eq, List.map_map]
    congr 1; conv => rhs; rw [← List.map_id ts]
    apply List.map_congr_left; intro t ht; exact ih t ht (h t ht)
  | recv R ts ih =>
    intro h; simp only [withFree, withFreeL_eq] at h
    simp only [toCap, toCapL_eq, TTm.er, TTm.erL_eq, List.map_map]
    congr 1; conv => rhs; rw [← List.map_id ts]
    apply List.map_congr_left; intro t ht; exact ih t ht (h t ht)
  | prov l ts ih =>
    intro h; simp only [withFree, withFreeL_eq] at h
    simp only [toCap, toCapL_eq, TTm.er, TTm.erL_eq, List.map_map]
    congr 1; conv => rhs; rw [← List.map_id ts]
    apply List.map_congr_left; intro t ht; exact ih t ht (h t ht)
  | with_ l p t _ _ => intro h; exact h.elim
  | _ => intros; simp_all [withFree, toCap, TTm.er]

theorem er_run (S : Eff) (t : Tm) (h : withFree t) : (run S t).er = t := by
  simp [run, TTm.er_csubst, er_toCap t h]

theorem run_inj {S : Eff} {t t' : Tm} (h : withFree t) (h' : withFree t')
    (he : run S t = run S t') : t = t' := by
  rw [← er_run S t h, ← er_run S t' h', he]

theorem toCap_inj {t t' : Tm} (h : withFree t) (h' : withFree t')
    (he : toCap t = toCap t') : t = t' := by
  rw [← er_toCap t h, ← er_toCap t' h', he]

/-! ### The translation commutes with substitution -/

theorem toCap_ren : ∀ (t : Tm) (ρ : Nat → Nat), toCap (t.ren ρ) = (toCap t).ren ρ := by
  intro t
  induction t using Tm.rec' with
  | _ => intros; simp_all [toCap, Tm.ren, TTm.ren, List.map_inj_left]

theorem toCap_renT : ∀ (t : Tm) (ρ : Nat → Nat), toCap (t.renT ρ) = (toCap t).renT ρ := by
  intro t
  induction t using Tm.rec' with
  | _ => intros; simp_all [toCap, Tm.renT, TTm.renT, List.map_inj_left]

theorem toCap_substT : ∀ (t : Tm) (σ : Nat → TArg), toCap (t.substT σ) = (toCap t).substT σ := by
  intro t
  induction t using Tm.rec' with
  | _ => intros; simp_all [toCap, Tm.substT, TTm.substT, List.map_inj_left]

theorem upTm_toCap (σ : Nat → Tm) : (fun n => toCap (upTm σ n)) = upT (fun n => toCap (σ n)) := by
  funext n; cases n with
  | zero => rfl
  | succ n => simp [upT, upTm, toCap_ren]

theorem upTmT_toCap (σ : Nat → Tm) : (fun n => toCap (upTmT σ n)) = upTT (fun n => toCap (σ n)) := by
  funext n; simp [upTT, upTmT, toCap_renT]

theorem toCap_subst : ∀ (t : Tm) (σ : Nat → Tm),
    toCap (t.subst σ) = (toCap t).subst (fun n => toCap (σ n)) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => intro σ; simp [toCap, Tm.subst, TTm.subst, ih, upTm_toCap]
  | let_ t₁ t₂ ih₁ ih₂ => intro σ; simp [toCap, Tm.subst, TTm.subst, ih₁, ih₂, upTm_toCap]
  | elam v ih => intro σ; simp [toCap, Tm.subst, TTm.subst, ih, upTmT_toCap]
  | tlam bs v ih => intro σ; simp [toCap, Tm.subst, TTm.subst, ih, upTmT_toCap]
  | _ => intros; simp_all [toCap, Tm.subst, TTm.subst, List.map_inj_left]

theorem tcons_toCap (v : Tm) : (fun n => toCap (tcons v n)) = tconsT (toCap v) := by
  funext n; cases n <;> rfl

theorem toCap_subst0 (t v : Tm) : toCap (t.subst0 v) = (toCap t).subst0 (toCap v) := by
  simp [Tm.subst0, TTm.subst0, toCap_subst, tcons_toCap]

theorem toCap_substT0 (t : Tm) (a : TArg) : toCap (t.substT0 a) = (toCap t).substT0 a := by
  simp [Tm.substT0, TTm.substT0, toCap_substT]

/-! ### Supplying the capability commutes with substitution -/

theorem csubst_substT : ∀ (t : TTm) (c : CapE) (σ : Nat → TArg),
    (t.substT σ).csubst c = (t.csubst c).substT σ := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [TTm.csubst, TTm.substT, List.map_inj_left]

theorem csubst_ren : ∀ (t : TTm) (c : CapE) (ρ : Nat → Nat),
    (t.ren ρ).csubst c = (t.csubst c).ren ρ := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [TTm.csubst, TTm.ren, List.map_inj_left]

theorem csubst_subst : ∀ (t : TTm) (c : CapE) (σ : Nat → TTm), (∀ n, (σ n).csubst c = σ n) →
    (t.subst σ).csubst c = (t.csubst c).subst σ := by
  intro t
  induction t using TTm.rec' with
  | var n => intro c σ h; simp [TTm.subst, TTm.csubst, h]
  | let_ t₁ t₂ ih₁ ih₂ =>
    intro c σ h
    have hu : ∀ n, (upT σ n).csubst c = upT σ n := by
      intro n; cases n with
      | zero => rfl
      | succ n => simp [upT, csubst_ren, h n]
    simp [TTm.csubst, TTm.subst, ih₁ c σ h, ih₂ c _ hu]
  | _ => intros; simp_all [TTm.csubst, TTm.subst, List.map_inj_left]

/-- A translated value needs no capability: `⟦v⟧[c/κ] = ⟦v⟧`. -/
theorem csubst_value {v : Tm} (hv : Value v) (c : CapE) : (toCap v).csubst c = toCap v := by
  induction hv with
  | tup vs _ ih =>
    simp only [toCap, toCapL_eq, TTm.csubst, TTm.csubstL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro u hu; exact ih u hu
  | recv R vs _ ih =>
    simp only [toCap, toCapL_eq, TTm.csubst, TTm.csubstL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro u hu; exact ih u hu
  | _ => rfl

theorem run_value {S : Eff} {v : Tm} (hv : Value v) : run S v = toCap v := csubst_value hv _

theorem run_subst0 (S : Eff) (t : Tm) {v : Tm} (hv : Value v) :
    run S (t.subst0 v) = ((toCap t).csubst (.lit S)).subst0 (toCap v) := by
  simp only [run, toCap_subst0, TTm.subst0]
  apply csubst_subst
  intro n; cases n with
  | zero => exact csubst_value hv _
  | succ n => rfl

/-! ### Values -/

theorem TValue.toCap {v : Tm} (hv : Value v) : TValue (toCap v) := by
  induction hv with
  | tup vs _ ih =>
    simp only [Drics.Cap.toCap, toCapL_eq]; exact .tup _ (forall_mem_map (fun u h => ih u h))
  | recv R vs _ ih =>
    simp only [Drics.Cap.toCap, toCapL_eq]; exact .recv _ _ (forall_mem_map (fun u h => ih u h))
  | _ => constructor

theorem value_of_run {S : Eff} : ∀ {t : Tm}, TValue (run S t) → Value t := by
  intro t
  induction t using Tm.rec' with
  | tup ts ih =>
    intro h
    simp only [run, toCap, toCapL_eq, TTm.csubst, TTm.csubstL_eq, List.map_map] at h
    cases h with
    | tup _ h => exact .tup _ (fun u hu => ih u hu (h _ (List.mem_map_of_mem hu)))
  | recv R ts ih =>
    intro h
    simp only [run, toCap, toCapL_eq, TTm.csubst, TTm.csubstL_eq, List.map_map] at h
    cases h with
    | recv _ _ h => exact .recv _ _ (fun u hu => ih u hu (h _ (List.mem_map_of_mem hu)))
  | _ => intro h; simp [run, toCap, TTm.csubst] at h <;> first | constructor | cases h

theorem value_of_toCap : ∀ {t : Tm}, TValue (toCap t) → Value t := by
  intro t
  induction t using Tm.rec' with
  | tup ts ih =>
    intro h
    simp only [toCap, toCapL_eq] at h
    cases h with
    | tup _ h => exact .tup _ (fun u hu => ih u hu (h _ (List.mem_map_of_mem hu)))
  | recv R ts ih =>
    intro h
    simp only [toCap, toCapL_eq] at h
    cases h with
    | recv _ _ h => exact .recv _ _ (fun u hu => ih u hu (h _ (List.mem_map_of_mem hu)))
  | _ => intro h; simp [toCap] at h <;> first | constructor | cases h

end Drics.Cap
