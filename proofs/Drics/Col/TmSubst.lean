/-
  (Analysis copy of `Drics/TmSubst.lean` for Theorem 6, verbatim.)
  Renaming and substitution on terms: type-level (`renT`, `substT`) and term-level
  (`ren`, `subst`), with their composition laws. Infrastructure only.
-/
import Drics.Col.Subst

namespace Drics.Col

mutual
def Tm.renT (ρ : Nat → Nat) : Tm → Tm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam (τ.ren ρ) (t.renT ρ)
  | .app t₁ t₂ => .app (t₁.renT ρ) (t₂.renT ρ)
  | .let_ t₁ t₂ => .let_ (t₁.renT ρ) (t₂.renT ρ)
  | .ite c t₁ t₂ => .ite (c.renT ρ) (t₁.renT ρ) (t₂.renT ρ)
  | .op o t => .op o (t.renT ρ)
  | .abort => .abort
  | .elam v => .elam (v.renT (upRen ρ))
  | .eapp t ε => .eapp (t.renT ρ) (ε.ren ρ)
  | .tlam bs v => .tlam bs (v.renT (upRen ρ))
  | .tapp t τ => .tapp (t.renT ρ) (τ.ren ρ)
  | .tup ts => .tup (Tm.renTL ρ ts)
  | .proj t i => .proj (t.renT ρ) i
  | .eq t₁ t₂ => .eq (t₁.renT ρ) (t₂.renT ρ)
  | .lt t₁ t₂ => .lt (t₁.renT ρ) (t₂.renT ρ)
  | .with_ l p t => .with_ l (p.renT ρ) (t.renT ρ)
  | .recv R vs => .recv R (Tm.renTL ρ vs)
  | .prov l hs => .prov l (Tm.renTL ρ hs)
def Tm.renTL (ρ : Nat → Nat) : List Tm → List Tm
  | [] => []
  | t :: ts => t.renT ρ :: Tm.renTL ρ ts
end

mutual
def Tm.substT (σ : Nat → TArg) : Tm → Tm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam (τ.subst σ) (t.substT σ)
  | .app t₁ t₂ => .app (t₁.substT σ) (t₂.substT σ)
  | .let_ t₁ t₂ => .let_ (t₁.substT σ) (t₂.substT σ)
  | .ite c t₁ t₂ => .ite (c.substT σ) (t₁.substT σ) (t₂.substT σ)
  | .op o t => .op o (t.substT σ)
  | .abort => .abort
  | .elam v => .elam (v.substT (upS σ))
  | .eapp t ε => .eapp (t.substT σ) (ε.subst (effS σ))
  | .tlam bs v => .tlam bs (v.substT (upS σ))
  | .tapp t τ => .tapp (t.substT σ) (τ.subst σ)
  | .tup ts => .tup (Tm.substTL σ ts)
  | .proj t i => .proj (t.substT σ) i
  | .eq t₁ t₂ => .eq (t₁.substT σ) (t₂.substT σ)
  | .lt t₁ t₂ => .lt (t₁.substT σ) (t₂.substT σ)
  | .with_ l p t => .with_ l (p.substT σ) (t.substT σ)
  | .recv R vs => .recv R (Tm.substTL σ vs)
  | .prov l hs => .prov l (Tm.substTL σ hs)
def Tm.substTL (σ : Nat → TArg) : List Tm → List Tm
  | [] => []
  | t :: ts => t.substT σ :: Tm.substTL σ ts
end

mutual
def Tm.ren (ρ : Nat → Nat) : Tm → Tm
  | .var n => .var (ρ n)
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ (t.ren (upRen ρ))
  | .app t₁ t₂ => .app (t₁.ren ρ) (t₂.ren ρ)
  | .let_ t₁ t₂ => .let_ (t₁.ren ρ) (t₂.ren (upRen ρ))
  | .ite c t₁ t₂ => .ite (c.ren ρ) (t₁.ren ρ) (t₂.ren ρ)
  | .op o t => .op o (t.ren ρ)
  | .abort => .abort
  | .elam v => .elam (v.ren ρ)
  | .eapp t ε => .eapp (t.ren ρ) ε
  | .tlam bs v => .tlam bs (v.ren ρ)
  | .tapp t τ => .tapp (t.ren ρ) τ
  | .tup ts => .tup (Tm.renL ρ ts)
  | .proj t i => .proj (t.ren ρ) i
  | .eq t₁ t₂ => .eq (t₁.ren ρ) (t₂.ren ρ)
  | .lt t₁ t₂ => .lt (t₁.ren ρ) (t₂.ren ρ)
  | .with_ l p t => .with_ l (p.ren ρ) (t.ren ρ)
  | .recv R vs => .recv R (Tm.renL ρ vs)
  | .prov l hs => .prov l (Tm.renL ρ hs)
def Tm.renL (ρ : Nat → Nat) : List Tm → List Tm
  | [] => []
  | t :: ts => t.ren ρ :: Tm.renL ρ ts
end

def upTm (σ : Nat → Tm) : Nat → Tm
  | 0 => .var 0
  | n + 1 => (σ n).ren Nat.succ

/-- Shift the type-level indices of every term in a term substitution (under `Λ`). -/
def upTmT (σ : Nat → Tm) : Nat → Tm := fun n => (σ n).renT Nat.succ

mutual
def Tm.subst (σ : Nat → Tm) : Tm → Tm
  | .var n => σ n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ (t.subst (upTm σ))
  | .app t₁ t₂ => .app (t₁.subst σ) (t₂.subst σ)
  | .let_ t₁ t₂ => .let_ (t₁.subst σ) (t₂.subst (upTm σ))
  | .ite c t₁ t₂ => .ite (c.subst σ) (t₁.subst σ) (t₂.subst σ)
  | .op o t => .op o (t.subst σ)
  | .abort => .abort
  | .elam v => .elam (v.subst (upTmT σ))
  | .eapp t ε => .eapp (t.subst σ) ε
  | .tlam bs v => .tlam bs (v.subst (upTmT σ))
  | .tapp t τ => .tapp (t.subst σ) τ
  | .tup ts => .tup (Tm.substL σ ts)
  | .proj t i => .proj (t.subst σ) i
  | .eq t₁ t₂ => .eq (t₁.subst σ) (t₂.subst σ)
  | .lt t₁ t₂ => .lt (t₁.subst σ) (t₂.subst σ)
  | .with_ l p t => .with_ l (p.subst σ) (t.subst σ)
  | .recv R vs => .recv R (Tm.substL σ vs)
  | .prov l hs => .prov l (Tm.substL σ hs)
def Tm.substL (σ : Nat → Tm) : List Tm → List Tm
  | [] => []
  | t :: ts => t.subst σ :: Tm.substL σ ts
end

@[simp] theorem Tm.renTL_eq (ρ : Nat → Nat) : ∀ ts, Tm.renTL ρ ts = ts.map (Tm.renT ρ)
  | [] => rfl
  | t :: ts => by simp [Tm.renTL, Tm.renTL_eq ρ ts]
@[simp] theorem Tm.substTL_eq (σ : Nat → TArg) : ∀ ts, Tm.substTL σ ts = ts.map (Tm.substT σ)
  | [] => rfl
  | t :: ts => by simp [Tm.substTL, Tm.substTL_eq σ ts]
@[simp] theorem Tm.renL_eq (ρ : Nat → Nat) : ∀ ts, Tm.renL ρ ts = ts.map (Tm.ren ρ)
  | [] => rfl
  | t :: ts => by simp [Tm.renL, Tm.renL_eq ρ ts]
@[simp] theorem Tm.substL_eq (σ : Nat → Tm) : ∀ ts, Tm.substL σ ts = ts.map (Tm.subst σ)
  | [] => rfl
  | t :: ts => by simp [Tm.substL, Tm.substL_eq σ ts]

/-- Single substitution of a term for index 0. -/
def tcons (v : Tm) : Nat → Tm
  | 0 => v
  | n + 1 => .var n

def Tm.subst0 (t v : Tm) : Tm := t.subst (tcons v)
def Tm.substT0 (t : Tm) (a : TArg) : Tm := t.substT (cons0 a)

section Laws

theorem upRen_comp (ρ ρ' : Nat → Nat) : upRen ρ' ∘ upRen ρ = upRen (ρ' ∘ ρ) := by
  funext n; cases n <;> rfl

/-! ### Type-level laws on terms -/

theorem Tm.renT_renT : ∀ (t : Tm) (ρ ρ' : Nat → Nat), (t.renT ρ).renT ρ' = t.renT (ρ' ∘ ρ) := by
  intro t
  induction t using Tm.rec' with
  | elam v ih => intro ρ ρ'; simp [Tm.renT, ih, upRen_comp]
  | tlam bs v ih => intro ρ ρ'; simp [Tm.renT, ih, upRen_comp]
  | _ => intros; simp_all [Tm.renT, Ty.ren_ren, Eff.ren_ren, List.map_inj_left]

theorem upS_ren (ρ : Nat → Nat) (σ : Nat → TArg) : upS σ ∘ upRen ρ = upS (σ ∘ ρ) := by
  funext n; cases n <;> rfl

theorem Tm.substT_renT : ∀ (t : Tm) (ρ : Nat → Nat) (σ : Nat → TArg),
    (t.renT ρ).substT σ = t.substT (σ ∘ ρ) := by
  intro t
  induction t using Tm.rec' with
  | elam v ih => intro ρ σ; simp [Tm.renT, Tm.substT, ih, upS_ren]
  | tlam bs v ih => intro ρ σ; simp [Tm.renT, Tm.substT, ih, upS_ren]
  | eapp t ε ih => intro ρ σ; simp [Tm.renT, Tm.substT, ih, Eff.subst_ren]; rfl
  | _ => intros; simp_all [Tm.renT, Tm.substT, Ty.subst_ren, List.map_inj_left]

theorem upS_renT (ρ : Nat → Nat) (σ : Nat → TArg) :
    (fun n => (upS σ n).ren (upRen ρ)) = upS (fun n => (σ n).ren ρ) := by
  funext n
  cases n with
  | zero => rfl
  | succ n => simp only [upS]; rw [TArg.ren_ren, TArg.ren_ren]; rfl

theorem Tm.renT_substT : ∀ (t : Tm) (ρ : Nat → Nat) (σ : Nat → TArg),
    (t.substT σ).renT ρ = t.substT (fun n => (σ n).ren ρ) := by
  intro t
  induction t using Tm.rec' with
  | elam v ih => intro ρ σ; simp [Tm.renT, Tm.substT, ih, upS_renT]
  | tlam bs v ih => intro ρ σ; simp [Tm.renT, Tm.substT, ih, upS_renT]
  | eapp t ε ih =>
    intro ρ σ; simp [Tm.renT, Tm.substT, ih, Eff.ren_subst, TArg.toEff_ren]
  | _ => intros; simp_all [Tm.renT, Tm.substT, Ty.ren_subst, List.map_inj_left]

theorem Tm.substT_substT : ∀ (t : Tm) (σ σ' : Nat → TArg),
    (t.substT σ).substT σ' = t.substT (TArg.comp σ σ') := by
  intro t
  induction t using Tm.rec' with
  | elam v ih => intro σ σ'; simp [Tm.substT, ih, upS_comp]
  | tlam bs v ih => intro σ σ'; simp [Tm.substT, ih, upS_comp]
  | eapp t ε ih =>
    intro σ σ'; simp [Tm.substT, ih, Eff.subst_subst, TArg.toEff_subst]; rfl
  | _ => intros; simp_all [Tm.substT, Ty.subst_subst, List.map_inj_left]

/-! ### Term-level laws -/

theorem Tm.ren_ren : ∀ (t : Tm) (ρ ρ' : Nat → Nat), (t.ren ρ).ren ρ' = t.ren (ρ' ∘ ρ) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => intro ρ ρ'; simp [Tm.ren, ih, upRen_comp]
  | let_ t₁ t₂ ih₁ ih₂ => intro ρ ρ'; simp [Tm.ren, ih₁, ih₂, upRen_comp]
  | _ => intros; simp_all [Tm.ren, List.map_inj_left]

theorem upTm_ren (ρ : Nat → Nat) (σ : Nat → Tm) : upTm σ ∘ upRen ρ = upTm (σ ∘ ρ) := by
  funext n; cases n <;> rfl

theorem upTmT_ren (ρ : Nat → Nat) (σ : Nat → Tm) : upTmT σ ∘ ρ = upTmT (σ ∘ ρ) := rfl

theorem Tm.subst_ren : ∀ (t : Tm) (ρ : Nat → Nat) (σ : Nat → Tm),
    (t.ren ρ).subst σ = t.subst (σ ∘ ρ) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => intro ρ σ; simp [Tm.ren, Tm.subst, ih, upTm_ren]
  | let_ t₁ t₂ ih₁ ih₂ => intro ρ σ; simp [Tm.ren, Tm.subst, ih₁, ih₂, upTm_ren]
  | elam v ih => intro ρ σ; simp [Tm.ren, Tm.subst, ih]; rfl
  | tlam bs v ih => intro ρ σ; simp [Tm.ren, Tm.subst, ih]; rfl
  | _ => intros; simp_all [Tm.ren, Tm.subst, List.map_inj_left]

/-- Term renaming commutes with type-level renaming. -/
theorem Tm.ren_renT : ∀ (t : Tm) (ρ ρ' : Nat → Nat), (t.renT ρ').ren ρ = (t.ren ρ).renT ρ' := by
  intro t
  induction t using Tm.rec' with
  | _ => intros; simp_all [Tm.ren, Tm.renT, List.map_inj_left]

theorem Tm.ren_substT : ∀ (t : Tm) (ρ : Nat → Nat) (σ' : Nat → TArg),
    (t.substT σ').ren ρ = (t.ren ρ).substT σ' := by
  intro t
  induction t using Tm.rec' with
  | _ => intros; simp_all [Tm.ren, Tm.substT, List.map_inj_left]

theorem upTm_renTm (ρ : Nat → Nat) (σ : Nat → Tm) :
    (fun n => (upTm σ n).ren (upRen ρ)) = upTm (fun n => (σ n).ren ρ) := by
  funext n
  cases n with
  | zero => rfl
  | succ n => simp only [upTm]; rw [Tm.ren_ren, Tm.ren_ren]; rfl

theorem Tm.ren_subst : ∀ (t : Tm) (ρ : Nat → Nat) (σ : Nat → Tm),
    (t.subst σ).ren ρ = t.subst (fun n => (σ n).ren ρ) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => intro ρ σ; simp [Tm.ren, Tm.subst, ih, upTm_renTm]
  | let_ t₁ t₂ ih₁ ih₂ => intro ρ σ; simp [Tm.ren, Tm.subst, ih₁, ih₂, upTm_renTm]
  | elam v ih =>
    intro ρ σ; simp only [Tm.ren, Tm.subst, ih, upTmT]
    congr 2; funext n; rw [Tm.ren_renT]; rfl
  | tlam bs v ih =>
    intro ρ σ; simp only [Tm.ren, Tm.subst, ih, upTmT]
    congr 2; funext n; rw [Tm.ren_renT]; rfl
  | _ => intros; simp_all [Tm.ren, Tm.subst, List.map_inj_left]

/-- `σ ≫ σ'` on term substitutions. -/
def Tm.comp (σ σ' : Nat → Tm) : Nat → Tm := fun n => (σ n).subst σ'

theorem Tm.renT_subst : ∀ (t : Tm) (ρ : Nat → Nat) (σ : Nat → Tm),
    (t.subst σ).renT ρ = (t.renT ρ).subst (fun n => (σ n).renT ρ) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih =>
    intro ρ σ; simp only [Tm.renT, Tm.subst, ih]
    congr 2; funext n; cases n with
    | zero => rfl
    | succ n => simp only [upTm]; rw [Tm.ren_renT]
  | let_ t₁ t₂ ih₁ ih₂ =>
    intro ρ σ; simp only [Tm.renT, Tm.subst, ih₁, ih₂]
    congr 2; funext n; cases n with
    | zero => rfl
    | succ n => simp only [upTm]; rw [Tm.ren_renT]
  | elam v ih =>
    intro ρ σ; simp only [Tm.renT, Tm.subst, ih, upTmT]
    congr 2; funext n; simp only [upTmT]; rw [Tm.renT_renT, Tm.renT_renT]; rfl
  | tlam bs v ih =>
    intro ρ σ; simp only [Tm.renT, Tm.subst, ih, upTmT]
    congr 2; funext n; simp only [upTmT]; rw [Tm.renT_renT, Tm.renT_renT]; rfl
  | _ => intros; simp_all [Tm.renT, Tm.subst, List.map_inj_left]

theorem Tm.substT_subst : ∀ (t : Tm) (θ : Nat → TArg) (σ : Nat → Tm),
    (t.subst σ).substT θ = (t.substT θ).subst (fun n => (σ n).substT θ) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih =>
    intro θ σ; simp only [Tm.substT, Tm.subst, ih]
    congr 2; funext n; cases n with
    | zero => rfl
    | succ n => simp only [upTm]; rw [Tm.ren_substT]
  | let_ t₁ t₂ ih₁ ih₂ =>
    intro θ σ; simp only [Tm.substT, Tm.subst, ih₁, ih₂]
    congr 2; funext n; cases n with
    | zero => rfl
    | succ n => simp only [upTm]; rw [Tm.ren_substT]
  | elam v ih =>
    intro θ σ; simp only [Tm.substT, Tm.subst, ih, upTmT]
    congr 2; funext n; simp only [upTmT]; rw [Tm.substT_renT, Tm.renT_substT]; rfl
  | tlam bs v ih =>
    intro θ σ; simp only [Tm.substT, Tm.subst, ih, upTmT]
    congr 2; funext n; simp only [upTmT]; rw [Tm.substT_renT, Tm.renT_substT]; rfl
  | _ => intros; simp_all [Tm.substT, Tm.subst, List.map_inj_left]

theorem upTm_comp (σ σ' : Nat → Tm) : Tm.comp (upTm σ) (upTm σ') = upTm (Tm.comp σ σ') := by
  funext n
  cases n with
  | zero => rfl
  | succ n =>
    simp only [Tm.comp, upTm]
    rw [Tm.subst_ren, Tm.ren_subst]; rfl

theorem upTmT_comp (σ σ' : Nat → Tm) :
    Tm.comp (upTmT σ) (upTmT σ') = upTmT (Tm.comp σ σ') := by
  funext n
  simp only [Tm.comp, upTmT]
  rw [Tm.renT_subst]; rfl

theorem Tm.subst_subst : ∀ (t : Tm) (σ σ' : Nat → Tm),
    (t.subst σ).subst σ' = t.subst (Tm.comp σ σ') := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => intro σ σ'; simp [Tm.subst, ih, upTm_comp]
  | let_ t₁ t₂ ih₁ ih₂ => intro σ σ'; simp [Tm.subst, ih₁, ih₂, upTm_comp]
  | elam v ih => intro σ σ'; simp [Tm.subst, ih, upTmT_comp]
  | tlam bs v ih => intro σ σ'; simp [Tm.subst, ih, upTmT_comp]
  | _ => intros; simp_all [Tm.subst, Tm.comp, List.map_inj_left]

theorem upTm_var : upTm Tm.var = Tm.var := by
  funext n; cases n <;> rfl

theorem Tm.subst_var : ∀ (t : Tm), t.subst Tm.var = t := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => simp [Tm.subst, upTm_var, ih]
  | let_ t₁ t₂ ih₁ ih₂ => simp [Tm.subst, upTm_var, ih₁, ih₂]
  | elam v ih =>
    have : upTmT Tm.var = Tm.var := by funext n; rfl
    simp [Tm.subst, this, ih]
  | tlam bs v ih =>
    have : upTmT Tm.var = Tm.var := by funext n; rfl
    simp [Tm.subst, this, ih]
  | tup ts ih =>
    simp only [Tm.subst, Tm.substL_eq]; congr 1
    conv => rhs; rw [← List.map_id ts]
    exact List.map_congr_left ih
  | recv R ts ih =>
    simp only [Tm.subst, Tm.substL_eq]; congr 1
    conv => rhs; rw [← List.map_id ts]
    exact List.map_congr_left ih
  | prov l ts ih =>
    simp only [Tm.subst, Tm.substL_eq]; congr 1
    conv => rhs; rw [← List.map_id ts]
    exact List.map_congr_left ih
  | _ => simp_all [Tm.subst]

theorem Tm.ren_eq_subst : ∀ (t : Tm) (ρ : Nat → Nat), t.ren ρ = t.subst (fun n => .var (ρ n)) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih =>
    intro ρ; simp only [Tm.ren, Tm.subst, ih]; congr 2; funext n; cases n <;> rfl
  | let_ t₁ t₂ ih₁ ih₂ =>
    intro ρ; simp only [Tm.ren, Tm.subst, ih₁, ih₂]; congr 2; funext n; cases n <;> rfl
  | elam v ih => intro ρ; simp only [Tm.ren, Tm.subst, ih]; rfl
  | tlam bs v ih => intro ρ; simp only [Tm.ren, Tm.subst, ih]; rfl
  | _ => intros; simp_all [Tm.ren, Tm.subst, List.map_inj_left]

/-- Values are preserved by every renaming and substitution. -/
theorem Value.ren {t : Tm} (h : Value t) (ρ : Nat → Nat) : Value (t.ren ρ) := by
  induction h with
  | tup vs _ ih => simp only [Tm.ren, Tm.renL_eq]; exact .tup _ (by simpa using ih)
  | recv R vs _ ih => simp only [Tm.ren, Tm.renL_eq]; exact .recv _ _ (by simpa using ih)
  | _ => simp only [Tm.ren]; constructor

theorem Value.subst {t : Tm} (h : Value t) (σ : Nat → Tm) : Value (t.subst σ) := by
  induction h with
  | tup vs _ ih => simp only [Tm.subst, Tm.substL_eq]; exact .tup _ (by simpa using ih)
  | recv R vs _ ih => simp only [Tm.subst, Tm.substL_eq]; exact .recv _ _ (by simpa using ih)
  | _ => simp only [Tm.subst]; constructor

theorem Value.renT {t : Tm} (h : Value t) (ρ : Nat → Nat) : Value (t.renT ρ) := by
  induction h with
  | tup vs _ ih => simp only [Tm.renT, Tm.renTL_eq]; exact .tup _ (by simpa using ih)
  | recv R vs _ ih => simp only [Tm.renT, Tm.renTL_eq]; exact .recv _ _ (by simpa using ih)
  | _ => simp only [Tm.renT]; constructor

theorem Value.substT {t : Tm} (h : Value t) (σ : Nat → TArg) : Value (t.substT σ) := by
  induction h with
  | tup vs _ ih => simp only [Tm.substT, Tm.substTL_eq]; exact .tup _ (by simpa using ih)
  | recv R vs _ ih => simp only [Tm.substT, Tm.substTL_eq]; exact .recv _ _ (by simpa using ih)
  | _ => simp only [Tm.substT]; constructor

end Laws

end Drics.Col
