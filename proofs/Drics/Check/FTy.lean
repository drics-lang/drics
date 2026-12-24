/-
  The executable checker, part 1: finite effects `EffF` and computable types `FTy`.

  The model's `Eff` is a predicate on atoms and so is not decidable. The checker works with
  `EffF`, a finite list of atoms, and with `FTy`, the mirror of `Ty` over `EffF`. `EffF.toEff`
  and `FTy.toTy` map them back into the model; the lemmas here say that union, difference,
  subset, renaming and substitution agree with the model's operations.
-/
import Drics.Typing

namespace Drics
namespace Check

/-! ## Finite effects -/

/-- A finite effect: a list of atoms (duplicates are harmless; `union` avoids adding them). -/
abbrev EffF := List Atom

namespace EffF

def toEff (e : EffF) : Eff := fun a => a ∈ e

def union (e₁ e₂ : EffF) : EffF := e₁ ++ e₂.filter (fun a => !(e₁.contains a))
def diff (e : EffF) (l : Label) : EffF := e.filter (fun a => a != .lab l)
def sub (e₁ e₂ : EffF) : Bool := e₁.all (fun a => e₂.contains a)
def equiv (e₁ e₂ : EffF) : Bool := sub e₁ e₂ && sub e₂ e₁

def substAtom (σ : Nat → EffF) : Atom → EffF
  | .lab l => [.lab l]
  | .var n => σ n
def subst (σ : Nat → EffF) (e : EffF) : EffF := e.flatMap (substAtom σ)

def renAtom (ρ : Nat → Nat) : Atom → Atom
  | .lab l => .lab l
  | .var n => .var (ρ n)
def ren (ρ : Nat → Nat) (e : EffF) : EffF := e.map (renAtom ρ)

theorem mem_toEff {e : EffF} {a : Atom} : e.toEff a ↔ a ∈ e := Iff.rfl

@[simp] theorem toEff_nil : toEff [] = ∅ := by
  apply Eff.ext; intro a; simp [toEff, EmptyCollection.emptyCollection, Eff.empty]

theorem toEff_single (l : Label) : toEff [.lab l] = Eff.single l := by
  apply Eff.ext; intro a; simp [toEff, Eff.single]

theorem toEff_union (e₁ e₂ : EffF) : toEff (union e₁ e₂) = toEff e₁ ∪ toEff e₂ := by
  apply Eff.ext; intro a
  simp only [toEff, union, Eff.mem_union, List.mem_append, List.mem_filter]
  constructor
  · rintro (h | ⟨h, _⟩)
    · exact Or.inl h
    · exact Or.inr h
  · rintro (h | h)
    · exact Or.inl h
    · by_cases h1 : a ∈ e₁
      · exact Or.inl h1
      · exact Or.inr ⟨h, by simp [h1]⟩

theorem toEff_diff (e : EffF) (l : Label) : toEff (diff e l) = (toEff e).diff l := by
  apply Eff.ext; intro a
  simp [toEff, diff, Eff.mem_diff]

theorem sub_sound {e₁ e₂ : EffF} (h : sub e₁ e₂ = true) : toEff e₁ ⊆ toEff e₂ := by
  intro a ha
  simp only [sub, List.all_eq_true, List.contains_iff_mem] at h
  exact h a ha

theorem equiv_sound {e₁ e₂ : EffF} (h : equiv e₁ e₂ = true) : toEff e₁ = toEff e₂ := by
  simp only [equiv, Bool.and_eq_true] at h
  apply Eff.ext; intro a
  exact ⟨fun h' => sub_sound h.1 a h', fun h' => sub_sound h.2 a h'⟩

theorem subset_nil {e : EffF} (h : toEff e ⊆ ∅) : e = [] := by
  cases e with
  | nil => rfl
  | cons a e => exact (h a (List.mem_cons_self ..)).elim

theorem toEff_subst (σ : Nat → EffF) (e : EffF) :
    toEff (subst σ e) = (toEff e).subst (fun n => toEff (σ n)) := by
  apply Eff.ext; intro a
  simp only [toEff, subst, List.mem_flatMap, Eff.subst]
  constructor
  · rintro ⟨b, hb, ha⟩
    cases b with
    | lab l =>
      simp [substAtom] at ha
      subst ha; exact Or.inl ⟨l, rfl, hb⟩
    | var n => exact Or.inr ⟨n, hb, ha⟩
  · rintro (⟨l, rfl, hl⟩ | ⟨n, hn, ha⟩)
    · exact ⟨.lab l, hl, by simp [substAtom]⟩
    · exact ⟨.var n, hn, ha⟩

theorem toEff_ren (ρ : Nat → Nat) (e : EffF) : toEff (ren ρ e) = (toEff e).ren ρ := by
  apply Eff.ext; intro a
  simp only [toEff, ren, List.mem_map, Eff.ren, Eff.subst, Eff.evar]
  constructor
  · rintro ⟨b, hb, rfl⟩
    cases b with
    | lab l => exact Or.inl ⟨l, rfl, hb⟩
    | var n => exact Or.inr ⟨n, hb, rfl⟩
  · rintro (⟨l, rfl, hl⟩ | ⟨n, hn, rfl⟩)
    · exact ⟨.lab l, hl, rfl⟩
    · exact ⟨.var n, hn, rfl⟩

end EffF

/-! ## Computable types -/

/-- The mirror of `Ty` with finite effects. -/
inductive FTy where
  | base (b : Base)
  | arr (a : FTy) (ε : EffF) (b : FTy)
  | eall (τ : FTy)
  | tvar (n : Nat)
  | tall (bs : List Bound) (τ : FTy)
  | prod (τs : List FTy)
  | named (R : Nat) (τs : List FTy)
  | list (τ : FTy)
  | option (τ : FTy)
  | map (a b : FTy)
  | result (a b : FTy)
  | heap (τ : FTy)
  | prov (l : Label) (ε : EffF)
  deriving Inhabited

mutual
def FTy.toTy : FTy → Ty
  | .base b => .base b
  | .arr a ε b => .arr a.toTy ε.toEff b.toTy
  | .eall τ => .eall τ.toTy
  | .tvar n => .tvar n
  | .tall bs τ => .tall bs τ.toTy
  | .prod τs => .prod (FTy.toTyL τs)
  | .named R τs => .named R (FTy.toTyL τs)
  | .list τ => .list τ.toTy
  | .option τ => .option τ.toTy
  | .map a b => .map a.toTy b.toTy
  | .result a b => .result a.toTy b.toTy
  | .heap τ => .heap τ.toTy
  | .prov l ε => .prov l ε.toEff
def FTy.toTyL : List FTy → List Ty
  | [] => []
  | τ :: τs => τ.toTy :: FTy.toTyL τs
end

@[simp] theorem FTy.toTyL_eq : ∀ τs, FTy.toTyL τs = τs.map FTy.toTy
  | [] => rfl
  | τ :: τs => by simp [FTy.toTyL, FTy.toTyL_eq τs]

/-- Mirror of `TArg`. -/
inductive FTArg where
  | var (n : Nat)
  | ty (τ : FTy)
  | eff (ε : EffF)

mutual
def FTy.ren (ρ : Nat → Nat) : FTy → FTy
  | .base b => .base b
  | .arr a ε b => .arr (a.ren ρ) (ε.ren ρ) (b.ren ρ)
  | .eall τ => .eall (τ.ren (upRen ρ))
  | .tvar n => .tvar (ρ n)
  | .tall bs τ => .tall bs (τ.ren (upRen ρ))
  | .prod τs => .prod (FTy.renL ρ τs)
  | .named R τs => .named R (FTy.renL ρ τs)
  | .list τ => .list (τ.ren ρ)
  | .option τ => .option (τ.ren ρ)
  | .map a b => .map (a.ren ρ) (b.ren ρ)
  | .result a b => .result (a.ren ρ) (b.ren ρ)
  | .heap τ => .heap (τ.ren ρ)
  | .prov l ε => .prov l (ε.ren ρ)
def FTy.renL (ρ : Nat → Nat) : List FTy → List FTy
  | [] => []
  | τ :: τs => τ.ren ρ :: FTy.renL ρ τs
end

@[simp] theorem FTy.renL_eq (ρ : Nat → Nat) : ∀ τs, FTy.renL ρ τs = τs.map (FTy.ren ρ)
  | [] => rfl
  | τ :: τs => by simp [FTy.renL, FTy.renL_eq ρ τs]

def FTArg.ren (ρ : Nat → Nat) : FTArg → FTArg
  | .var n => .var (ρ n)
  | .ty τ => .ty (τ.ren ρ)
  | .eff ε => .eff (ε.ren ρ)

def FTArg.toTy : FTArg → FTy
  | .var n => .tvar n
  | .ty τ => τ
  | .eff _ => .base .unit

def FTArg.toEffF : FTArg → EffF
  | .var n => [.var n]
  | .ty _ => []
  | .eff ε => ε

def FTArg.toTArg : FTArg → TArg
  | .var n => .var n
  | .ty τ => .ty τ.toTy
  | .eff ε => .eff ε.toEff

def fupS (σ : Nat → FTArg) : Nat → FTArg
  | 0 => .var 0
  | n + 1 => (σ n).ren Nat.succ

mutual
def FTy.subst (σ : Nat → FTArg) : FTy → FTy
  | .base b => .base b
  | .arr a ε b => .arr (a.subst σ) (ε.subst (fun n => (σ n).toEffF)) (b.subst σ)
  | .eall τ => .eall (τ.subst (fupS σ))
  | .tvar n => (σ n).toTy
  | .tall bs τ => .tall bs (τ.subst (fupS σ))
  | .prod τs => .prod (FTy.substL σ τs)
  | .named R τs => .named R (FTy.substL σ τs)
  | .list τ => .list (τ.subst σ)
  | .option τ => .option (τ.subst σ)
  | .map a b => .map (a.subst σ) (b.subst σ)
  | .result a b => .result (a.subst σ) (b.subst σ)
  | .heap τ => .heap (τ.subst σ)
  | .prov l ε => .prov l (ε.subst (fun n => (σ n).toEffF))
def FTy.substL (σ : Nat → FTArg) : List FTy → List FTy
  | [] => []
  | τ :: τs => τ.subst σ :: FTy.substL σ τs
end

@[simp] theorem FTy.substL_eq (σ : Nat → FTArg) : ∀ τs, FTy.substL σ τs = τs.map (FTy.subst σ)
  | [] => rfl
  | τ :: τs => by simp [FTy.substL, FTy.substL_eq σ τs]

def fcons0 (a : FTArg) : Nat → FTArg
  | 0 => a
  | n + 1 => .var n

def finstArgs (τs : List FTy) : Nat → FTArg := fun i => .ty (τs.getD i (.base .unit))
def FTy.inst (σ : FTy) (τs : List FTy) : FTy := σ.subst (finstArgs τs)

/-! ### Agreement with the model -/

mutual
theorem FTy.toTy_ren (ρ : Nat → Nat) : ∀ τ : FTy, (τ.ren ρ).toTy = τ.toTy.ren ρ
  | .base b => by simp [FTy.ren, FTy.toTy]
  | .arr a ε b => by
    simp [FTy.ren, FTy.toTy, Ty.ren, FTy.toTy_ren ρ a, FTy.toTy_ren ρ b, EffF.toEff_ren]
  | .eall τ => by simp [FTy.ren, FTy.toTy, Ty.ren, FTy.toTy_ren (upRen ρ) τ]
  | .tvar n => by simp [FTy.ren, FTy.toTy, Ty.ren]
  | .tall bs τ => by simp [FTy.ren, FTy.toTy, Ty.ren, FTy.toTy_ren (upRen ρ) τ]
  | .prod τs => by
    have := FTy.toTyL_ren ρ τs
    simp only [FTy.renL_eq, FTy.toTyL_eq, Ty.renL_eq] at this
    simp [FTy.ren, FTy.toTy, Ty.ren, this]
  | .named R τs => by
    have := FTy.toTyL_ren ρ τs
    simp only [FTy.renL_eq, FTy.toTyL_eq, Ty.renL_eq] at this
    simp [FTy.ren, FTy.toTy, Ty.ren, this]
  | .list τ => by simp [FTy.ren, FTy.toTy, Ty.ren, FTy.toTy_ren ρ τ]
  | .option τ => by simp [FTy.ren, FTy.toTy, Ty.ren, FTy.toTy_ren ρ τ]
  | .map a b => by simp [FTy.ren, FTy.toTy, Ty.ren, FTy.toTy_ren ρ a, FTy.toTy_ren ρ b]
  | .result a b => by simp [FTy.ren, FTy.toTy, Ty.ren, FTy.toTy_ren ρ a, FTy.toTy_ren ρ b]
  | .heap τ => by simp [FTy.ren, FTy.toTy, Ty.ren, FTy.toTy_ren ρ τ]
  | .prov l ε => by simp [FTy.ren, FTy.toTy, Ty.ren, EffF.toEff_ren]
theorem FTy.toTyL_ren (ρ : Nat → Nat) : ∀ τs : List FTy,
    FTy.toTyL (FTy.renL ρ τs) = Ty.renL ρ (FTy.toTyL τs)
  | [] => rfl
  | τ :: τs => by
    simp only [FTy.renL, FTy.toTyL, Ty.renL, FTy.toTy_ren ρ τ, FTy.toTyL_ren ρ τs]
end

theorem FTArg.toTArg_ren (ρ : Nat → Nat) (a : FTArg) : (a.ren ρ).toTArg = a.toTArg.ren ρ := by
  cases a <;> simp [FTArg.ren, FTArg.toTArg, TArg.ren, FTy.toTy_ren, EffF.toEff_ren]

theorem FTArg.toTy_toTArg (a : FTArg) : a.toTy.toTy = a.toTArg.toTy := by
  cases a <;> simp [FTArg.toTy, FTArg.toTArg, TArg.toTy, FTy.toTy]

theorem FTArg.toEff_toTArg (a : FTArg) : a.toEffF.toEff = a.toTArg.toEff := by
  cases a with
  | var n => apply Eff.ext; intro x; simp [FTArg.toEffF, FTArg.toTArg, TArg.toEff, EffF.toEff, Eff.evar]
  | ty τ => simp [FTArg.toEffF, FTArg.toTArg, TArg.toEff]
  | eff ε => simp [FTArg.toEffF, FTArg.toTArg, TArg.toEff]

theorem fupS_toTArg (σ : Nat → FTArg) :
    (fun n => (fupS σ n).toTArg) = upS (fun n => (σ n).toTArg) := by
  funext n
  cases n with
  | zero => simp [fupS, upS, FTArg.toTArg]
  | succ n => simp [fupS, upS, FTArg.toTArg_ren]

theorem effS_toTArg (σ : Nat → FTArg) :
    (fun n => ((σ n).toEffF).toEff) = effS (fun n => (σ n).toTArg) := by
  funext n; simp [FTArg.toEff_toTArg]

mutual
theorem FTy.toTy_subst (σ : Nat → FTArg) : ∀ τ : FTy,
    (τ.subst σ).toTy = τ.toTy.subst (fun n => (σ n).toTArg)
  | .base b => by simp [FTy.subst, FTy.toTy]
  | .arr a ε b => by
    simp only [FTy.subst, FTy.toTy, Ty.subst, FTy.toTy_subst σ a, FTy.toTy_subst σ b,
      EffF.toEff_subst]
    rw [effS_toTArg]
  | .eall τ => by simp only [FTy.subst, FTy.toTy, Ty.subst, FTy.toTy_subst (fupS σ) τ, fupS_toTArg]
  | .tvar n => by simp [FTy.subst, FTy.toTy, Ty.subst, FTArg.toTy_toTArg]
  | .tall bs τ => by
    simp only [FTy.subst, FTy.toTy, Ty.subst, FTy.toTy_subst (fupS σ) τ, fupS_toTArg]
  | .prod τs => by
    have := FTy.toTyL_subst σ τs
    simp only [FTy.substL_eq, FTy.toTyL_eq, Ty.substL_eq] at this
    simp [FTy.subst, FTy.toTy, Ty.subst, this]
  | .named R τs => by
    have := FTy.toTyL_subst σ τs
    simp only [FTy.substL_eq, FTy.toTyL_eq, Ty.substL_eq] at this
    simp [FTy.subst, FTy.toTy, Ty.subst, this]
  | .list τ => by simp [FTy.subst, FTy.toTy, Ty.subst, FTy.toTy_subst σ τ]
  | .option τ => by simp [FTy.subst, FTy.toTy, Ty.subst, FTy.toTy_subst σ τ]
  | .map a b => by simp [FTy.subst, FTy.toTy, Ty.subst, FTy.toTy_subst σ a, FTy.toTy_subst σ b]
  | .result a b => by
    simp [FTy.subst, FTy.toTy, Ty.subst, FTy.toTy_subst σ a, FTy.toTy_subst σ b]
  | .heap τ => by simp [FTy.subst, FTy.toTy, Ty.subst, FTy.toTy_subst σ τ]
  | .prov l ε => by
    simp only [FTy.subst, FTy.toTy, Ty.subst, EffF.toEff_subst]
    rw [effS_toTArg]
theorem FTy.toTyL_subst (σ : Nat → FTArg) : ∀ τs : List FTy,
    FTy.toTyL (FTy.substL σ τs) = Ty.substL (fun n => (σ n).toTArg) (FTy.toTyL τs)
  | [] => rfl
  | τ :: τs => by
    simp only [FTy.substL, FTy.toTyL, Ty.substL, FTy.toTy_subst σ τ, FTy.toTyL_subst σ τs]
end

theorem fcons0_toTArg (a : FTArg) : (fun n => (fcons0 a n).toTArg) = cons0 a.toTArg := by
  funext n; cases n <;> simp [fcons0, cons0, FTArg.toTArg]

theorem FTy.toTy_subst0 (τ : FTy) (a : FTArg) :
    (τ.subst (fcons0 a)).toTy = τ.toTy.subst (cons0 a.toTArg) := by
  rw [FTy.toTy_subst, fcons0_toTArg]

theorem getD_toTy (τs : List FTy) (i : Nat) :
    (τs.map FTy.toTy).getD i (.base .unit) = (τs.getD i (.base .unit)).toTy := by
  induction τs generalizing i with
  | nil => simp [FTy.toTy]
  | cons τ τs ih => cases i <;> simp_all

theorem FTy.toTy_inst (σ : FTy) (τs : List FTy) :
    (σ.inst τs).toTy = σ.toTy.inst (τs.map FTy.toTy) := by
  simp only [FTy.inst, Ty.inst, FTy.toTy_subst]
  congr 1; funext i
  simp only [finstArgs, instArgs, FTArg.toTArg]
  rw [getD_toTy]

/-! ### Equality up to effect equivalence, subtyping and join -/

mutual
def FTy.teq : FTy → FTy → Bool
  | .base b, .base b' => decide (b = b')
  | .arr a ε b, .arr a' ε' b' => a.teq a' && ε.equiv ε' && b.teq b'
  | .eall τ, .eall τ' => τ.teq τ'
  | .tvar n, .tvar n' => decide (n = n')
  | .tall bs τ, .tall bs' τ' => decide (bs = bs') && τ.teq τ'
  | .prod τs, .prod τs' => FTy.teqL τs τs'
  | .named R τs, .named R' τs' => decide (R = R') && FTy.teqL τs τs'
  | .list τ, .list τ' => τ.teq τ'
  | .option τ, .option τ' => τ.teq τ'
  | .map a b, .map a' b' => a.teq a' && b.teq b'
  | .result a b, .result a' b' => a.teq a' && b.teq b'
  | .heap τ, .heap τ' => τ.teq τ'
  | .prov l ε, .prov l' ε' => decide (l = l') && ε.equiv ε'
  | _, _ => false
def FTy.teqL : List FTy → List FTy → Bool
  | [], [] => true
  | τ :: τs, τ' :: τs' => τ.teq τ' && FTy.teqL τs τs'
  | _, _ => false
end

@[elab_as_elim]
theorem FTy.rec' {motive : FTy → Prop}
    (base : ∀ b, motive (.base b))
    (arr : ∀ a ε b, motive a → motive b → motive (.arr a ε b))
    (eall : ∀ τ, motive τ → motive (.eall τ))
    (tvar : ∀ n, motive (.tvar n))
    (tall : ∀ bs τ, motive τ → motive (.tall bs τ))
    (prod : ∀ τs, (∀ τ ∈ τs, motive τ) → motive (.prod τs))
    (named : ∀ R τs, (∀ τ ∈ τs, motive τ) → motive (.named R τs))
    (list : ∀ τ, motive τ → motive (.list τ))
    (option : ∀ τ, motive τ → motive (.option τ))
    (map : ∀ a b, motive a → motive b → motive (.map a b))
    (result : ∀ a b, motive a → motive b → motive (.result a b))
    (heap : ∀ τ, motive τ → motive (.heap τ))
    (prov : ∀ l ε, motive (.prov l ε)) : ∀ τ, motive τ
  | .base b => base b
  | .arr a ε b => arr a ε b (FTy.rec' base arr eall tvar tall prod named list option map result heap prov a)
      (FTy.rec' base arr eall tvar tall prod named list option map result heap prov b)
  | .eall τ => eall τ (FTy.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .tvar n => tvar n
  | .tall bs τ => tall bs τ (FTy.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .prod τs => prod τs (fun τ _ => FTy.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .named R τs => named R τs (fun τ _ => FTy.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .list τ => list τ (FTy.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .option τ => option τ (FTy.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .map a b => map a b (FTy.rec' base arr eall tvar tall prod named list option map result heap prov a)
      (FTy.rec' base arr eall tvar tall prod named list option map result heap prov b)
  | .result a b => result a b (FTy.rec' base arr eall tvar tall prod named list option map result heap prov a)
      (FTy.rec' base arr eall tvar tall prod named list option map result heap prov b)
  | .heap τ => heap τ (FTy.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .prov l ε => prov l ε

theorem FTy.teqL_aux (τs : List FTy)
    (ih : ∀ τ ∈ τs, ∀ τ', τ.teq τ' = true → τ.toTy = τ'.toTy) :
    ∀ τs', FTy.teqL τs τs' = true → τs.map FTy.toTy = τs'.map FTy.toTy := by
  induction τs with
  | nil => intro τs' h; cases τs' <;> simp [FTy.teqL] at h ⊢
  | cons τ τs ihl =>
    intro τs' h
    cases τs' with
    | nil => simp [FTy.teqL] at h
    | cons τ' τs' =>
      simp only [FTy.teqL, Bool.and_eq_true] at h
      simp only [List.map_cons, ih τ (List.mem_cons_self ..) τ' h.1,
        ihl (fun x hx => ih x (List.mem_cons_of_mem _ hx)) τs' h.2]

theorem FTy.teq_sound : ∀ (τ τ' : FTy), τ.teq τ' = true → τ.toTy = τ'.toTy := by
  intro τ
  induction τ using FTy.rec' with
  | base b => intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, h]
  | arr a ε b iha ihb =>
    intro τ' h; cases τ' <;> simp [FTy.teq] at h
    simp [FTy.toTy, iha _ h.1.1, EffF.equiv_sound h.1.2, ihb _ h.2]
  | eall τ ih => intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, ih _ h]
  | tvar n => intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, h]
  | tall bs τ ih =>
    intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, h.1, ih _ h.2]
  | prod τs ih =>
    intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, FTy.teqL_aux τs ih _ h]
  | named R τs ih =>
    intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, h.1, FTy.teqL_aux τs ih _ h.2]
  | list τ ih => intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, ih _ h]
  | option τ ih => intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, ih _ h]
  | map a b iha ihb =>
    intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, iha _ h.1, ihb _ h.2]
  | result a b iha ihb =>
    intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, iha _ h.1, ihb _ h.2]
  | heap τ ih => intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, ih _ h]
  | prov l ε =>
    intro τ' h; cases τ' <;> simp [FTy.teq] at h; simp [FTy.toTy, h.1, EffF.equiv_sound h.2]

theorem FTy.subTy_of_teq {τ τ' : FTy} (h : τ.teq τ' = true) : SubTy true τ.toTy τ'.toTy := by
  rw [FTy.teq_sound τ τ' h]; exact .refl _

/-- Algorithmic subtyping for `SubTy true` (B6): (S-Arr) with an invariant argument, else equality. -/
def FTy.sub (τ τ' : FTy) : Bool :=
  match τ with
  | .arr a ε b => match τ' with
    | .arr a' ε' b' => a.teq a' && ε.sub ε' && b.sub b'
    | _ => false
  | _ => τ.teq τ'

theorem FTy.sub_sound : ∀ (τ τ' : FTy), τ.sub τ' = true → SubTy true τ.toTy τ'.toTy
  | .arr a ε b, τ', h => by
    cases τ' with
    | arr a' ε' b' =>
      simp only [FTy.sub, Bool.and_eq_true] at h
      have ha := FTy.teq_sound a a' h.1.1
      simp only [FTy.toTy]
      rw [← ha]
      exact SubTy.arr (.refl _) (fun _ => rfl) (FTy.sub_sound b b' h.2) (EffF.sub_sound h.1.2)
    | _ => simp [FTy.sub] at h
  | .base _, _, h | .eall _, _, h | .tvar _, _, h | .tall .., _, h | .prod _, _, h
  | .named .., _, h | .list _, _, h | .option _, _, h | .map .., _, h | .result .., _, h
  | .heap _, _, h | .prov .., _, h => FTy.subTy_of_teq h

/-- The join of two types (the "effects of unification" of Section 2.2): the effects of arrows at
    the top or in a result position are unioned; elsewhere the types must be equal. -/
def FTy.join (τ τ' : FTy) : Option FTy :=
  match τ with
  | .arr a ε b => match τ' with
    | .arr a' ε' b' => if a.teq a' then (b.join b').map (fun c => .arr a (ε.union ε') c) else none
    | _ => none
  | _ => if τ.teq τ' then some τ else none

theorem FTy.join_teq {τ τ' c : FTy} (h : (if τ.teq τ' then some τ else none) = some c) :
    SubTy true τ.toTy c.toTy ∧ SubTy true τ'.toTy c.toTy := by
  split at h
  · rename_i ht; simp at h; subst h
    refine ⟨.refl _, ?_⟩
    rw [FTy.teq_sound _ _ ht]; exact .refl _
  · simp at h

theorem FTy.join_sound : ∀ (τ τ' c : FTy), τ.join τ' = some c →
    SubTy true τ.toTy c.toTy ∧ SubTy true τ'.toTy c.toTy
  | .arr a ε b, τ', c, h => by
    cases τ' with
    | arr a' ε' b' =>
      simp only [FTy.join] at h
      split at h
      · rename_i ha
        cases hj : b.join b' with
        | none => simp [hj] at h
        | some c' =>
          simp [hj] at h; subst h
          have ⟨h1, h2⟩ := FTy.join_sound b b' c' hj
          have ha' := FTy.teq_sound a a' ha
          simp only [FTy.toTy, EffF.toEff_union]
          refine ⟨SubTy.arr (.refl _) (fun _ => rfl) h1 (Eff.subset_union_left _ _), ?_⟩
          rw [ha']
          exact SubTy.arr (.refl _) (fun _ => rfl) h2 (Eff.subset_union_right _ _)
      · simp at h
    | _ => simp [FTy.join] at h
  | .base _, _, _, h | .eall _, _, _, h | .tvar _, _, _, h | .tall .., _, _, h
  | .prod _, _, _, h | .named .., _, _, h | .list _, _, _, h | .option _, _, _, h
  | .map .., _, _, h | .result .., _, _, h | .heap _, _, _, h | .prov .., _, _, h =>
    FTy.join_teq h

end Check
end Drics
