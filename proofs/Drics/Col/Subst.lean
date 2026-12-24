/-
  Analysis copy of `Drics/Subst.lean` for coloured effects (Theorem 6). The type laws are
  verbatim; the effect laws are adapted to coloured label atoms.
-/
import Drics.Col.Syntax

namespace Drics.Col

/-! ## Effects -/

namespace Eff

theorem ext {e₁ e₂ : Eff} (h : ∀ a, e₁ a ↔ e₂ a) : e₁ = e₂ :=
  funext fun a => propext (h a)

@[simp] theorem subst_lab (σ : Nat → Eff) (e : Eff) (l : Label) (c : Bool) :
    e.subst σ (.lab l c) ↔ e (.lab l c) ∨ ∃ n, e (.var n) ∧ σ n (.lab l c) := by
  simp only [subst]
  constructor
  · rintro (⟨l', c', h, h'⟩ | h)
    · cases h; exact Or.inl h'
    · exact Or.inr h
  · rintro (h | h)
    · exact Or.inl ⟨l, c, rfl, h⟩
    · exact Or.inr h

@[simp] theorem subst_var (σ : Nat → Eff) (e : Eff) (m : Nat) :
    e.subst σ (.var m) ↔ ∃ n, e (.var n) ∧ σ n (.var m) := by
  simp [subst]

theorem subst_subst (σ τ : Nat → Eff) (e : Eff) :
    (e.subst σ).subst τ = e.subst (fun n => (σ n).subst τ) := by
  apply ext; intro a
  cases a with
  | lab l c =>
    simp only [subst_lab, subst_var]
    constructor
    · rintro (h | ⟨n, ⟨k, hk, hn⟩, ht⟩)
      · rcases h with h | ⟨n, hn, hs⟩
        · exact Or.inl h
        · exact Or.inr ⟨n, hn, Or.inl hs⟩
      · exact Or.inr ⟨k, hk, Or.inr ⟨n, hn, ht⟩⟩
    · rintro (h | ⟨n, hn, h | ⟨k, hk, ht⟩⟩)
      · exact Or.inl (Or.inl h)
      · exact Or.inl (Or.inr ⟨n, hn, h⟩)
      · exact Or.inr ⟨k, ⟨n, hn, hk⟩, ht⟩
  | var m =>
    simp only [subst_var]
    constructor
    · rintro ⟨n, ⟨k, hk, hn⟩, ht⟩
      exact ⟨k, hk, n, hn, ht⟩
    · rintro ⟨n, hn, k, hk, ht⟩
      exact ⟨k, ⟨n, hn, hk⟩, ht⟩

@[simp] theorem subst_evar (e : Eff) : e.subst evar = e := by
  apply ext; intro a
  cases a <;> simp [evar]

@[simp] theorem evar_subst (σ : Nat → Eff) (n : Nat) : (evar n).subst σ = σ n := by
  apply ext; intro a
  cases a <;> simp [evar]

@[simp] theorem empty_subst (σ : Nat → Eff) : (∅ : Eff).subst σ = ∅ := by
  apply ext; intro a
  cases a <;> simp [subst, EmptyCollection.emptyCollection, empty]

@[simp] theorem single_subst (σ : Nat → Eff) (l : Label) (c : Bool) :
    (single l c).subst σ = single l c := by
  apply ext; intro a
  cases a <;> simp [subst, single]

@[simp] theorem union_subst (σ : Nat → Eff) (e₁ e₂ : Eff) :
    (e₁ ∪ e₂).subst σ = e₁.subst σ ∪ e₂.subst σ := by
  apply ext; intro a
  simp only [Union.union, union, subst]
  constructor
  · rintro (⟨l, c, h, h' | h'⟩ | ⟨n, h | h, h'⟩)
    · exact Or.inl (Or.inl ⟨l, c, h, h'⟩)
    · exact Or.inr (Or.inl ⟨l, c, h, h'⟩)
    · exact Or.inl (Or.inr ⟨n, h, h'⟩)
    · exact Or.inr (Or.inr ⟨n, h, h'⟩)
  · rintro ((⟨l, c, h, h'⟩ | ⟨n, h, h'⟩) | (⟨l, c, h, h'⟩ | ⟨n, h, h'⟩))
    · exact Or.inl ⟨l, c, h, Or.inl h'⟩
    · exact Or.inr ⟨n, Or.inl h, h'⟩
    · exact Or.inl ⟨l, c, h, Or.inr h'⟩
    · exact Or.inr ⟨n, Or.inr h, h'⟩

theorem subst_mono (σ : Nat → Eff) {e₁ e₂ : Eff} (h : e₁ ⊆ e₂) : e₁.subst σ ⊆ e₂.subst σ := by
  intro a ha
  rcases ha with ⟨l, c, h1, h2⟩ | ⟨n, h1, h2⟩
  · exact Or.inl ⟨l, c, h1, h _ h2⟩
  · exact Or.inr ⟨n, h _ h1, h2⟩

theorem diff_subst (σ : Nat → Eff) (e : Eff) (l : Label) :
    (e.subst σ).diff l ⊆ (e.diff l).subst σ := by
  intro a ⟨ha, hne⟩
  rcases ha with ⟨l', c', h1, h2⟩ | ⟨n, h1, h2⟩
  · subst h1
    exact Or.inl ⟨l', c', rfl, h2, hne⟩
  · exact Or.inr ⟨n, ⟨h1, by simp⟩, h2⟩

theorem ren_ren (ρ ρ' : Nat → Nat) (e : Eff) : (e.ren ρ).ren ρ' = e.ren (ρ' ∘ ρ) := by
  simp [ren, subst_subst, Function.comp_def]

theorem subst_ren (ρ : Nat → Nat) (σ : Nat → Eff) (e : Eff) :
    (e.ren ρ).subst σ = e.subst (σ ∘ ρ) := by
  simp [ren, subst_subst, Function.comp_def]

theorem ren_subst (ρ : Nat → Nat) (σ : Nat → Eff) (e : Eff) :
    (e.subst σ).ren ρ = e.subst (fun n => (σ n).ren ρ) := by
  simp [ren, subst_subst]

/-! Set lemmas used everywhere. -/

theorem Subset.refl (e : Eff) : e ⊆ e := fun _ h => h
theorem Subset.trans {e₁ e₂ e₃ : Eff} (h₁ : e₁ ⊆ e₂) (h₂ : e₂ ⊆ e₃) : e₁ ⊆ e₃ :=
  fun a h => h₂ a (h₁ a h)
theorem empty_subset (e : Eff) : (∅ : Eff) ⊆ e := fun _ h => h.elim
theorem subset_union_left (e₁ e₂ : Eff) : e₁ ⊆ e₁ ∪ e₂ := fun _ h => Or.inl h
theorem subset_union_right (e₁ e₂ : Eff) : e₂ ⊆ e₁ ∪ e₂ := fun _ h => Or.inr h
theorem union_subset {e₁ e₂ e : Eff} (h₁ : e₁ ⊆ e) (h₂ : e₂ ⊆ e) : e₁ ∪ e₂ ⊆ e :=
  fun a h => h.elim (h₁ a) (h₂ a)
theorem union_mono {e₁ e₂ e₁' e₂' : Eff} (h₁ : e₁ ⊆ e₁') (h₂ : e₂ ⊆ e₂') : e₁ ∪ e₂ ⊆ e₁' ∪ e₂' :=
  fun a h => h.elim (fun h => Or.inl (h₁ a h)) (fun h => Or.inr (h₂ a h))
theorem diff_mono {e₁ e₂ : Eff} (l : Label) (h : e₁ ⊆ e₂) : e₁.diff l ⊆ e₂.diff l :=
  fun a ⟨h1, h2⟩ => ⟨h a h1, h2⟩
@[simp] theorem mem_union (e₁ e₂ : Eff) (a : Atom) : (e₁ ∪ e₂) a ↔ e₁ a ∨ e₂ a := Iff.rfl
@[simp] theorem mem_empty (a : Atom) : (∅ : Eff) a ↔ False := Iff.rfl
@[simp] theorem mem_single (l : Label) (c : Bool) (a : Atom) : (single l c) a ↔ a = .lab l c :=
  Iff.rfl
@[simp] theorem mem_diff (e : Eff) (l : Label) (a : Atom) :
    (e.diff l) a ↔ e a ∧ ∀ c, a ≠ .lab l c :=
  Iff.rfl

end Eff

/-! ## Types -/

def upRen (ρ : Nat → Nat) : Nat → Nat
  | 0 => 0
  | n + 1 => ρ n + 1

mutual
def Ty.ren (ρ : Nat → Nat) : Ty → Ty
  | .base b => .base b
  | .arr a ε b => .arr (a.ren ρ) (ε.ren ρ) (b.ren ρ)
  | .eall τ => .eall (τ.ren (upRen ρ))
  | .tvar n => .tvar (ρ n)
  | .tall bs τ => .tall bs (τ.ren (upRen ρ))
  | .prod τs => .prod (Ty.renL ρ τs)
  | .named R τs => .named R (Ty.renL ρ τs)
  | .list τ => .list (τ.ren ρ)
  | .option τ => .option (τ.ren ρ)
  | .map a b => .map (a.ren ρ) (b.ren ρ)
  | .result a b => .result (a.ren ρ) (b.ren ρ)
  | .heap τ => .heap (τ.ren ρ)
  | .prov l ε => .prov l (ε.ren ρ)
def Ty.renL (ρ : Nat → Nat) : List Ty → List Ty
  | [] => []
  | τ :: τs => τ.ren ρ :: Ty.renL ρ τs
end

@[simp] theorem Ty.renL_eq (ρ : Nat → Nat) : ∀ τs, Ty.renL ρ τs = τs.map (Ty.ren ρ)
  | [] => rfl
  | τ :: τs => by simp [Ty.renL, Ty.renL_eq ρ τs]

def TArg.ren (ρ : Nat → Nat) : TArg → TArg
  | .var n => .var (ρ n)
  | .ty τ => .ty (τ.ren ρ)
  | .eff ε => .eff (ε.ren ρ)

def TArg.toTy : TArg → Ty
  | .var n => .tvar n
  | .ty τ => τ
  | .eff _ => .base .unit

def TArg.toEff : TArg → Eff
  | .var n => Eff.evar n
  | .ty _ => ∅
  | .eff ε => ε

def upS (σ : Nat → TArg) : Nat → TArg
  | 0 => .var 0
  | n + 1 => (σ n).ren Nat.succ

mutual
def Ty.subst (σ : Nat → TArg) : Ty → Ty
  | .base b => .base b
  | .arr a ε b => .arr (a.subst σ) (ε.subst (fun n => (σ n).toEff)) (b.subst σ)
  | .eall τ => .eall (τ.subst (upS σ))
  | .tvar n => (σ n).toTy
  | .tall bs τ => .tall bs (τ.subst (upS σ))
  | .prod τs => .prod (Ty.substL σ τs)
  | .named R τs => .named R (Ty.substL σ τs)
  | .list τ => .list (τ.subst σ)
  | .option τ => .option (τ.subst σ)
  | .map a b => .map (a.subst σ) (b.subst σ)
  | .result a b => .result (a.subst σ) (b.subst σ)
  | .heap τ => .heap (τ.subst σ)
  | .prov l ε => .prov l (ε.subst (fun n => (σ n).toEff))
def Ty.substL (σ : Nat → TArg) : List Ty → List Ty
  | [] => []
  | τ :: τs => τ.subst σ :: Ty.substL σ τs
end

@[simp] theorem Ty.substL_eq (σ : Nat → TArg) : ∀ τs, Ty.substL σ τs = τs.map (Ty.subst σ)
  | [] => rfl
  | τ :: τs => by simp [Ty.substL, Ty.substL_eq σ τs]

def TArg.subst (σ : Nat → TArg) : TArg → TArg
  | .var n => σ n
  | .ty τ => .ty (τ.subst σ)
  | .eff ε => .eff (ε.subst (fun n => (σ n).toEff))

/-- Effect substitution induced by a type-level substitution. -/
abbrev effS (σ : Nat → TArg) : Nat → Eff := fun n => (σ n).toEff

/-- Instantiation of a declared field type at type arguments: `σ[τ̄/ᾱ]`. Indices beyond the
    arguments (ill-formed declarations) map to `Unit`; this makes instantiation commute with
    every substitution without a well-formedness side condition. -/
def instArgs (τs : List Ty) : Nat → TArg := fun i => .ty (τs.getD i (.base .unit))
def Ty.inst (σ : Ty) (τs : List Ty) : Ty := σ.subst (instArgs τs)

/-- Single substitution for index 0. -/
def cons0 (a : TArg) : Nat → TArg
  | 0 => a
  | n + 1 => .var n

section TyLaws

@[simp] theorem Ty.ren_base (ρ) (b : Base) : (Ty.base b).ren ρ = .base b := by simp [Ty.ren]
@[simp] theorem Ty.subst_base (σ) (b : Base) : (Ty.base b).subst σ = .base b := by simp [Ty.subst]

theorem Ty.ren_ren : ∀ (τ : Ty) (ρ ρ' : Nat → Nat), (τ.ren ρ).ren ρ' = τ.ren (ρ' ∘ ρ) := by
  intro τ
  induction τ using Ty.rec' with
  | prod τs ih =>
    intro ρ ρ'; simp only [Ty.ren, Ty.renL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ ρ'
  | named R τs ih =>
    intro ρ ρ'; simp only [Ty.ren, Ty.renL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ ρ'
  | eall τ ih =>
    intro ρ ρ'; simp only [Ty.ren, ih]; congr 2; funext n; cases n <;> rfl
  | tall bs τ ih =>
    intro ρ ρ'; simp only [Ty.ren, ih]; congr 2; funext n; cases n <;> rfl
  | _ => intros; simp_all [Ty.ren, Eff.ren_ren]

theorem TArg.ren_ren (a : TArg) (ρ ρ' : Nat → Nat) : (a.ren ρ).ren ρ' = a.ren (ρ' ∘ ρ) := by
  cases a <;> simp [TArg.ren, Ty.ren_ren, Eff.ren_ren]

theorem TArg.toTy_ren (a : TArg) (ρ : Nat → Nat) : a.toTy.ren ρ = (a.ren ρ).toTy := by
  cases a <;> simp [TArg.toTy, TArg.ren, Ty.ren]

theorem TArg.toEff_ren (a : TArg) (ρ : Nat → Nat) : a.toEff.ren ρ = (a.ren ρ).toEff := by
  cases a <;> simp [TArg.toEff, TArg.ren, Eff.ren]

theorem Ty.subst_ren : ∀ (τ : Ty) (ρ : Nat → Nat) (σ : Nat → TArg),
    (τ.ren ρ).subst σ = τ.subst (σ ∘ ρ) := by
  intro τ
  induction τ using Ty.rec' with
  | prod τs ih =>
    intro ρ σ; simp only [Ty.ren, Ty.subst, Ty.renL_eq, Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ σ
  | named R τs ih =>
    intro ρ σ; simp only [Ty.ren, Ty.subst, Ty.renL_eq, Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ σ
  | eall τ ih =>
    intro ρ σ; simp only [Ty.ren, Ty.subst, ih]; congr 2; funext n; cases n <;> rfl
  | tall bs τ ih =>
    intro ρ σ; simp only [Ty.ren, Ty.subst, ih]; congr 2; funext n; cases n <;> rfl
  | _ => intros; simp_all [Ty.ren, Ty.subst, Eff.subst_ren, Function.comp_def]

theorem Ty.ren_subst : ∀ (τ : Ty) (ρ : Nat → Nat) (σ : Nat → TArg),
    (τ.subst σ).ren ρ = τ.subst (fun n => (σ n).ren ρ) := by
  intro τ
  induction τ using Ty.rec' with
  | prod τs ih =>
    intro ρ σ; simp only [Ty.ren, Ty.subst, Ty.renL_eq, Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ σ
  | named R τs ih =>
    intro ρ σ; simp only [Ty.ren, Ty.subst, Ty.renL_eq, Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ σ
  | eall τ ih =>
    intro ρ σ; simp only [Ty.ren, Ty.subst, ih]; congr 2; funext n
    cases n with
    | zero => rfl
    | succ n => simp only [upS]; rw [TArg.ren_ren, TArg.ren_ren]; rfl
  | tall bs τ ih =>
    intro ρ σ; simp only [Ty.ren, Ty.subst, ih]; congr 2; funext n
    cases n with
    | zero => rfl
    | succ n => simp only [upS]; rw [TArg.ren_ren, TArg.ren_ren]; rfl
  | tvar n => intros; simp [Ty.ren, Ty.subst, TArg.toTy_ren]
  | _ => intros; simp_all [Ty.ren, Ty.subst, Eff.ren_subst, TArg.toEff_ren]

theorem TArg.subst_ren (a : TArg) (ρ : Nat → Nat) (σ : Nat → TArg) :
    (a.ren ρ).subst σ = a.subst (σ ∘ ρ) := by
  cases a <;> simp [TArg.ren, TArg.subst, Ty.subst_ren, Eff.subst_ren, Function.comp_def]

theorem TArg.ren_subst (a : TArg) (ρ : Nat → Nat) (σ : Nat → TArg) :
    (a.subst σ).ren ρ = a.subst (fun n => (σ n).ren ρ) := by
  cases a <;> simp [TArg.ren, TArg.subst, Ty.ren_subst, Eff.ren_subst, TArg.toEff_ren]

theorem TArg.toTy_subst (a : TArg) (σ : Nat → TArg) : a.toTy.subst σ = (a.subst σ).toTy := by
  cases a <;> simp [TArg.toTy, TArg.subst, Ty.subst]

theorem TArg.toEff_subst (a : TArg) (σ : Nat → TArg) :
    a.toEff.subst (effS σ) = (a.subst σ).toEff := by
  cases a with
  | var n => simp only [TArg.toEff, TArg.subst, Eff.evar_subst]; rfl
  | ty τ => simp only [TArg.toEff, TArg.subst, Eff.empty_subst]
  | eff ε => rfl

/-- `σ ≫ σ'`: first `σ`, then `σ'`. -/
def TArg.comp (σ σ' : Nat → TArg) : Nat → TArg := fun n => (σ n).subst σ'

theorem upS_comp (σ σ' : Nat → TArg) : TArg.comp (upS σ) (upS σ') = upS (TArg.comp σ σ') := by
  funext n
  cases n with
  | zero => rfl
  | succ n =>
    simp only [TArg.comp, upS, TArg.subst_ren, TArg.ren_subst]
    rfl

theorem Ty.subst_subst : ∀ (τ : Ty) (σ σ' : Nat → TArg),
    (τ.subst σ).subst σ' = τ.subst (TArg.comp σ σ') := by
  intro τ
  induction τ using Ty.rec' with
  | prod τs ih =>
    intro σ σ'; simp only [Ty.subst, Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h σ σ'
  | named R τs ih =>
    intro σ σ'; simp only [Ty.subst, Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h σ σ'
  | eall τ ih => intro σ σ'; simp only [Ty.subst, ih, upS_comp]
  | tall bs τ ih => intro σ σ'; simp only [Ty.subst, ih, upS_comp]
  | tvar n => intros; simp [Ty.subst, TArg.toTy_subst, TArg.comp]
  | _ => intros; simp_all [Ty.subst, Eff.subst_subst, TArg.toEff_subst, TArg.comp]

theorem upS_var : upS TArg.var = TArg.var := by
  funext n; cases n <;> rfl

theorem Ty.subst_id : ∀ (τ : Ty), τ.subst TArg.var = τ := by
  intro τ
  induction τ using Ty.rec' with
  | prod τs ih =>
    simp only [Ty.subst, Ty.substL_eq]; congr 1
    conv => rhs; rw [← List.map_id τs]
    apply List.map_congr_left; intro τ h; exact ih τ h
  | named R τs ih =>
    simp only [Ty.subst, Ty.substL_eq]; congr 1
    conv => rhs; rw [← List.map_id τs]
    apply List.map_congr_left; intro τ h; exact ih τ h
  | eall τ ih => simp only [Ty.subst, upS_var, ih]
  | tall bs τ ih => simp only [Ty.subst, upS_var, ih]
  | _ => simp_all [Ty.subst, TArg.toTy, TArg.toEff]

theorem Ty.ren_eq_subst : ∀ (τ : Ty) (ρ : Nat → Nat), τ.ren ρ = τ.subst (fun n => .var (ρ n)) := by
  intro τ
  induction τ using Ty.rec' with
  | prod τs ih =>
    intro ρ; simp only [Ty.ren, Ty.subst, Ty.renL_eq, Ty.substL_eq]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ
  | named R τs ih =>
    intro ρ; simp only [Ty.ren, Ty.subst, Ty.renL_eq, Ty.substL_eq]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ
  | eall τ ih =>
    intro ρ; simp only [Ty.ren, Ty.subst, ih]; congr 2; funext n; cases n <;> rfl
  | tall bs τ ih =>
    intro ρ; simp only [Ty.ren, Ty.subst, ih]; congr 2; funext n; cases n <;> rfl
  | _ => intros; simp_all [Ty.ren, Ty.subst, TArg.toTy, TArg.toEff, Eff.ren]

theorem inst_subst (σ : Ty) (τs : List Ty) (θ : Nat → TArg) :
    (σ.inst τs).subst θ = σ.inst (τs.map (Ty.subst θ)) := by
  simp only [Ty.inst, Ty.subst_subst]
  congr 1; funext i
  simp only [TArg.comp, instArgs, TArg.subst]
  congr 1
  by_cases h : i < τs.length
  · simp [List.getD_eq_getElem?_getD, List.getElem?_eq_getElem h]
  · simp [List.getD_eq_getElem?_getD, List.getElem?_eq_none (Nat.le_of_not_lt h)]

theorem inst_ren (σ : Ty) (τs : List Ty) (ρ : Nat → Nat) :
    (σ.inst τs).ren ρ = σ.inst (τs.map (Ty.ren ρ)) := by
  rw [Ty.ren_eq_subst, inst_subst]
  congr 1; apply List.map_congr_left; intro τ _; rw [Ty.ren_eq_subst]

end TyLaws

end Drics.Col
