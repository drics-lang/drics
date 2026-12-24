/-
  Analysis copy of `Drics/Syntax.lean` for Theorem 6 (see `Drics/Theorem6.lean`): the same
  syntax, except that a label atom of an effect carries a **colour** `c : Bool`, which records
  whose code an operation comes from (`true`: the package, `false`: the rest of the program).
  `with ℓ` still names an uncoloured label and handles both colours, so the colours change no
  reduction; they only let the effect system count the package's operations separately.
  Nothing here is part of the calculus of CORE_CALCULUS.md: the theorem is stated about the
  uncoloured model, and `Drics/Col/Erase.lean` relates the two.
-/
import Drics.Syntax

namespace Drics.Col

universe u

/-- Which primitives belong to the package (colour `true`). -/
class Coloring where
  col : Nat → Bool

/-- An atom of an effect set: a label or an effect variable (de Bruijn index). -/
inductive Atom where
  | lab (l : Label) (c : Bool)
  | var (n : Nat)
  deriving DecidableEq

/-- `ε ::= ∅ | {ℓ} | e | ε ∪ ε`, as a set of atoms. -/
def Eff := Atom → Prop

namespace Eff

def empty : Eff := fun _ => False
def single (l : Label) (c : Bool) : Eff := fun a => a = .lab l c
def evar (n : Nat) : Eff := fun a => a = .var n
def union (e₁ e₂ : Eff) : Eff := fun a => e₁ a ∨ e₂ a
/-- `ε \ {ℓ}`, used by (With). -/
def diff (e : Eff) (l : Label) : Eff := fun a => e a ∧ ∀ c, a ≠ .lab l c
def Subset (e₁ e₂ : Eff) : Prop := ∀ a, e₁ a → e₂ a

instance : EmptyCollection Eff := ⟨empty⟩
instance : Union Eff := ⟨union⟩
instance : HasSubset Eff := ⟨Subset⟩

/-- Simultaneous substitution of effects for effect variables (monadic bind on sets). -/
def subst (σ : Nat → Eff) (e : Eff) : Eff :=
  fun a => (∃ l c, a = .lab l c ∧ e (.lab l c)) ∨ ∃ n, e (.var n) ∧ σ n a

def ren (ρ : Nat → Nat) (e : Eff) : Eff := e.subst (fun n => evar (ρ n))

end Eff

/-- Types (Section 1, with `BigInt` and `Heap τ` from Amendment A).
    `prov ℓ ε` is the type `Provider ℓ` that (With) uses but Section 1 does not define;
    `ε` is the latent effect `eff(p)` of the provider's operations (see FINDINGS.md, F-03). -/
inductive Ty where
  | base (b : Base)
  | arr (a : Ty) (ε : Eff) (b : Ty)          -- τ →ε τ
  | eall (τ : Ty)                           -- ∀e. τ          (binds type-level index 0)
  | tvar (n : Nat)                          -- α or e, a type-level index
  | tall (bs : List Bound) (τ : Ty)         -- ∀α:B̄. τ        (binds type-level index 0)
  | prod (τs : List Ty)                     -- τ₁ × … × τₙ
  | named (R : Nat) (τs : List Ty)          -- R⟨τ̄⟩, a record or enum by name
  | list (τ : Ty)
  | option (τ : Ty)
  | map (a b : Ty)
  | result (a b : Ty)
  | heap (τ : Ty)                           -- Amendment A
  | prov (l : Label) (ε : Eff)              -- Provider ℓ (latent effect ε)

/-- What a type-level substitution maps an index to: an index, a type (for a type
    variable) or an effect (for an effect variable). -/
inductive TArg where
  | var (n : Nat)
  | ty (τ : Ty)
  | eff (ε : Eff)

/-- Expressions (Section 1). `elam`/`tlam` are `Λe. v` / `Λα:B̄. v`; the grammar requires a
    value body, which the typing rules (EGen)/(TGen) check. `recv R vs` is the record value
    `R{f₁ = v₁, …}` with fields in declaration order. `prov ℓ hs` is a provider value (not in
    the grammar; see FINDINGS.md, F-03): `hs[o]` is the operation for primitive `o`. -/
inductive Tm where
  | var (n : Nat)
  | int (n : Int)
  | bool (b : Bool)
  | unit
  | lam (τ : Ty) (t : Tm)
  | app (t₁ t₂ : Tm)
  | let_ (t₁ t₂ : Tm)
  | ite (c t₁ t₂ : Tm)
  | op (o : Nat) (t : Tm)
  | abort
  | elam (v : Tm)
  | eapp (t : Tm) (ε : Eff)
  | tlam (bs : List Bound) (v : Tm)
  | tapp (t : Tm) (τ : Ty)
  | tup (ts : List Tm)
  | proj (t : Tm) (i : Nat)
  | eq (t₁ t₂ : Tm)
  | lt (t₁ t₂ : Tm)
  | with_ (l : Label) (p t : Tm)
  | recv (R : Nat) (vs : List Tm)
  | prov (l : Label) (hs : List Tm)

/-- `v ::= n | b | () | λx:τ. t | Λe. v | Λα:B̄. v | (v, …, v) | R{f = v, …}`, plus providers. -/
inductive Value : Tm → Prop where
  | int (n : Int) : Value (.int n)
  | bool (b : Bool) : Value (.bool b)
  | unit : Value .unit
  | lam (τ : Ty) (t : Tm) : Value (.lam τ t)
  | elam (v : Tm) : Value (.elam v)
  | tlam (bs : List Bound) (v : Tm) : Value (.tlam bs v)
  | tup (vs : List Tm) : (∀ v ∈ vs, Value v) → Value (.tup vs)
  | recv (R : Nat) (vs : List Tm) : (∀ v ∈ vs, Value v) → Value (.recv R vs)
  | prov (l : Label) (hs : List Tm) : Value (.prov l hs)

/-- Custom induction principle for `Ty` (a nested inductive). -/
@[elab_as_elim]
def Ty.rec' {motive : Ty → Sort u}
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
  | .arr a ε b => arr a ε b (Ty.rec' base arr eall tvar tall prod named list option map result heap prov a)
      (Ty.rec' base arr eall tvar tall prod named list option map result heap prov b)
  | .eall τ => eall τ (Ty.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .tvar n => tvar n
  | .tall bs τ => tall bs τ (Ty.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .prod τs => prod τs (fun τ _ => Ty.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .named R τs => named R τs (fun τ _ => Ty.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .list τ => list τ (Ty.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .option τ => option τ (Ty.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .map a b => map a b (Ty.rec' base arr eall tvar tall prod named list option map result heap prov a)
      (Ty.rec' base arr eall tvar tall prod named list option map result heap prov b)
  | .result a b => result a b (Ty.rec' base arr eall tvar tall prod named list option map result heap prov a)
      (Ty.rec' base arr eall tvar tall prod named list option map result heap prov b)
  | .heap τ => heap τ (Ty.rec' base arr eall tvar tall prod named list option map result heap prov τ)
  | .prov l ε => prov l ε

section TmRec
variable {motive : Tm → Sort u}
    (var : ∀ n, motive (.var n))
    (int : ∀ n, motive (.int n))
    (bool : ∀ b, motive (.bool b))
    (unit : motive .unit)
    (lam : ∀ τ t, motive t → motive (.lam τ t))
    (app : ∀ t₁ t₂, motive t₁ → motive t₂ → motive (.app t₁ t₂))
    (let_ : ∀ t₁ t₂, motive t₁ → motive t₂ → motive (.let_ t₁ t₂))
    (ite : ∀ c t₁ t₂, motive c → motive t₁ → motive t₂ → motive (.ite c t₁ t₂))
    (op : ∀ o t, motive t → motive (.op o t))
    (abort : motive .abort)
    (elam : ∀ v, motive v → motive (.elam v))
    (eapp : ∀ t ε, motive t → motive (.eapp t ε))
    (tlam : ∀ bs v, motive v → motive (.tlam bs v))
    (tapp : ∀ t τ, motive t → motive (.tapp t τ))
    (tup : ∀ ts, (∀ t ∈ ts, motive t) → motive (.tup ts))
    (proj : ∀ t i, motive t → motive (.proj t i))
    (eq : ∀ t₁ t₂, motive t₁ → motive t₂ → motive (.eq t₁ t₂))
    (lt : ∀ t₁ t₂, motive t₁ → motive t₂ → motive (.lt t₁ t₂))
    (with_ : ∀ l p t, motive p → motive t → motive (.with_ l p t))
    (recv : ∀ R vs, (∀ t ∈ vs, motive t) → motive (.recv R vs))
    (prov : ∀ l hs, (∀ t ∈ hs, motive t) → motive (.prov l hs))

/-- Custom induction principle for `Tm` (a nested inductive). -/
@[elab_as_elim]
def Tm.rec' : ∀ t, motive t
  | .var n => var n
  | .int n => int n
  | .bool b => bool b
  | .unit => unit
  | .lam τ t => lam τ t (Tm.rec' t)
  | .app t₁ t₂ => app t₁ t₂ (Tm.rec' t₁) (Tm.rec' t₂)
  | .let_ t₁ t₂ => let_ t₁ t₂ (Tm.rec' t₁) (Tm.rec' t₂)
  | .ite c t₁ t₂ => ite c t₁ t₂ (Tm.rec' c) (Tm.rec' t₁) (Tm.rec' t₂)
  | .op o t => op o t (Tm.rec' t)
  | .abort => abort
  | .elam v => elam v (Tm.rec' v)
  | .eapp t ε => eapp t ε (Tm.rec' t)
  | .tlam bs v => tlam bs v (Tm.rec' v)
  | .tapp t τ => tapp t τ (Tm.rec' t)
  | .tup ts => tup ts (fun t _ => Tm.rec' t)
  | .proj t i => proj t i (Tm.rec' t)
  | .eq t₁ t₂ => eq t₁ t₂ (Tm.rec' t₁) (Tm.rec' t₂)
  | .lt t₁ t₂ => lt t₁ t₂ (Tm.rec' t₁) (Tm.rec' t₂)
  | .with_ l p t => with_ l p t (Tm.rec' p) (Tm.rec' t)
  | .recv R vs => recv R vs (fun t _ => Tm.rec' t)
  | .prov l hs => prov l hs (fun t _ => Tm.rec' t)

end TmRec

end Drics.Col
