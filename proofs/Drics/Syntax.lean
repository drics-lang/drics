/-
  Core Drics, Section 1 of docs/CORE_CALCULUS.md: syntax.

  Encoding (Section 5, "Mechanization plan"): de Bruijn indices. Effect variables and type
  variables share one index space (the "type level"), so that one substitution operation
  handles both binders `∀e. τ` and `∀α:B̄. τ`; the kind of each index is recorded in the
  context `Δ` (see `Kind`). Effects are sets, represented as predicates on atoms, so the
  set laws of Section 1 (`∪` associative, commutative, idempotent, unit `∅`) hold up to
  Lean equality (by `funext` and `propext`).
-/

namespace Drics

universe u

/-- `ℓ ::= Io | File | Net | Clock | Env | Random | Db | Unsafe | Panic | Div`. -/
inductive Label where
  | io | file | net | clock | env | random | db | unsafe_   -- `Unsafe` (`unsafe` is a Lean keyword)
  | panic | div
  deriving DecidableEq, Repr

/-- The user-visible labels (the first line of the grammar of `ℓ`). -/
def Label.visible : Label → Prop
  | .panic => False
  | .div => False
  | _ => True

/-- An atom of an effect set: a label or an effect variable (de Bruijn index). -/
inductive Atom where
  | lab (l : Label)
  | var (n : Nat)
  deriving DecidableEq

/-- `ε ::= ∅ | {ℓ} | e | ε ∪ ε`, as a set of atoms. -/
def Eff := Atom → Prop

namespace Eff

def empty : Eff := fun _ => False
def single (l : Label) : Eff := fun a => a = .lab l
def evar (n : Nat) : Eff := fun a => a = .var n
def union (e₁ e₂ : Eff) : Eff := fun a => e₁ a ∨ e₂ a
/-- `ε \ {ℓ}`, used by (With). -/
def diff (e : Eff) (l : Label) : Eff := fun a => e a ∧ a ≠ .lab l
def Subset (e₁ e₂ : Eff) : Prop := ∀ a, e₁ a → e₂ a

instance : EmptyCollection Eff := ⟨empty⟩
instance : Union Eff := ⟨union⟩
instance : HasSubset Eff := ⟨Subset⟩

/-- Simultaneous substitution of effects for effect variables (monadic bind on sets). -/
def subst (σ : Nat → Eff) (e : Eff) : Eff :=
  fun a => (∃ l, a = .lab l ∧ e (.lab l)) ∨ ∃ n, e (.var n) ∧ σ n a

def ren (ρ : Nat → Nat) (e : Eff) : Eff := e.subst (fun n => evar (ρ n))

end Eff

/-- `B ::= Eq | Ord | Key`. -/
inductive Bound where
  | eq | ord | key
  deriving DecidableEq, Repr

/-- The base types `ι` (Section 2.1, with `BigInt` from Amendment A). -/
inductive Base where
  | int | float | str | bool | unit | bigint
  deriving DecidableEq, Repr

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

/-- Kinds of type-level indices: an effect variable, or a type variable with bounds `B̄`.
    `Δ` is a list of kinds, index 0 first. -/
inductive Kind where
  | eff
  | ty (bs : List Bound)

/-- Record and enum declarations (Section 1, last paragraph). The field types mention the
    declared parameters `ᾱ` as type-level indices `0 … n-1`. -/
inductive Decl where
  | record (nparams : Nat) (fields : List Ty)
  | enum (nparams : Nat) (variants : List (List Ty))

/-- The signature the calculus is parametric in: the primitives `op_ℓ` with their labels
    and types `τ_in(op)`, `τ_out(op)`, and the record and enum declarations.
    Primitives are numbered; their argument and result types are base types, and their labels
    are user-visible (Amendment B, B1; FINDINGS.md F-01, F-13). -/
class Sig where
  lbl : Nat → Label
  tin : Nat → Base
  tout : Nat → Base
  decl : Nat → Option Decl
  /-- `op_ℓ` has a user-visible `ℓ`: `Panic` comes only from `abort`, `Div` only from recursion. -/
  lbl_visible : ∀ o, (lbl o).visible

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

end Drics
