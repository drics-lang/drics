/-
  Section 2 and Section 2.2 of docs/CORE_CALCULUS.md: subtyping and the typing judgment
  `Δ; Γ ⊢ t : τ ! ε`.

  The judgment is indexed by a `Mode`. `Mode.paper` is the text of CORE_CALCULUS.md as changed
  on December 23, 2026 (decisions 1A, 2A and 3A; FINDINGS.md F-04, F-05, F-07), and is the
  model every theorem is proved for. `Mode.dec22` is the rules as they were written before
  December 23, kept only for the historical counterexamples in `Drics/BeforeDec23.lean`.
  The three flags are:
  * `strictEnum`: (Eq-Enum) requires every variant's fields to be `Eq`, and (Eq) has no
    `ε_eq` (2A, F-05);
  * `visibleWith`: `with ℓ = p in t` takes only user-visible labels (1A, F-04);
  * `invariantArg`: subtyping on arrows is invariant in the argument type (3A, F-07).
-/
import Drics.Bounds

namespace Drics

variable [Sig]

structure Mode where
  strictEnum : Bool
  visibleWith : Bool
  invariantArg : Bool

/-- The rules as written in CORE_CALCULUS.md (changed December 23, 2026: 1A, 2A, 3A). -/
def Mode.paper : Mode := ⟨true, true, true⟩
/-- The rules as written before December 23, 2026 (historical; see `Drics/BeforeDec23.lean`). -/
def Mode.dec22 : Mode := ⟨false, false, false⟩

/-- Subtyping (Section 2, paragraph after the rules, and Amendment B, B6): only on effects in
    arrows, covariant in the effect and the result. With `inv = true` (the text since
    December 23, 3A) the argument type is invariant; with `inv = false` (the text before) it is
    contravariant. The premise `SubTy inv a' a` is kept in both, so that one set of lemmas
    serves both readings (with `inv = true` it holds by `refl`). -/
inductive SubTy (inv : Bool) : Ty → Ty → Prop where
  | refl (τ : Ty) : SubTy inv τ τ
  | arr {a a' b b' : Ty} {ε ε' : Eff} :
      SubTy inv a' a → (inv = true → a' = a) → SubTy inv b b' → ε ⊆ ε' →
      SubTy inv (.arr a ε b) (.arr a' ε' b')

/-- `Γ` with every type-level index shifted, for going under `Λe` or `Λα` (the de Bruijn
    reading of `e ∉ fev(Γ)` and `α ∉ ftv(Γ)`). -/
def shiftCtx (Γ : List Ty) : List Ty := Γ.map (Ty.ren Nat.succ)

/-- `Δ; Γ ⊢ t : τ ! ε`. -/
inductive HasType (m : Mode) : List Kind → List Ty → Tm → Ty → Eff → Prop where
  /-- (Var) -/
  | var {Δ Γ n τ} : Γ[n]? = some τ → HasType m Δ Γ (.var n) τ ∅
  /-- Literals ("standard"). -/
  | int {Δ Γ} (n : Int) : HasType m Δ Γ (.int n) (.base .int) ∅
  | bool {Δ Γ} (b : Bool) : HasType m Δ Γ (.bool b) (.base .bool) ∅
  | unit {Δ Γ} : HasType m Δ Γ .unit (.base .unit) ∅
  /-- (Lam) -/
  | lam {Δ Γ τ₁ t τ₂ ε} : HasType m Δ (τ₁ :: Γ) t τ₂ ε → HasType m Δ Γ (.lam τ₁ t) (.arr τ₁ ε τ₂) ∅
  /-- (App) -/
  | app {Δ Γ t₁ t₂ τ₁ τ₂ ε ε₁ ε₂} :
      HasType m Δ Γ t₁ (.arr τ₁ ε τ₂) ε₁ → HasType m Δ Γ t₂ τ₁ ε₂ →
      HasType m Δ Γ (.app t₁ t₂) τ₂ (ε₁ ∪ ε₂ ∪ ε)
  /-- `let` ("standard": the effects of the parts are unioned). -/
  | let_ {Δ Γ t₁ t₂ τ₁ τ₂ ε₁ ε₂} :
      HasType m Δ Γ t₁ τ₁ ε₁ → HasType m Δ (τ₁ :: Γ) t₂ τ₂ ε₂ →
      HasType m Δ Γ (.let_ t₁ t₂) τ₂ (ε₁ ∪ ε₂)
  /-- `if` ("standard"). -/
  | ite {Δ Γ c t₁ t₂ τ ε₀ ε₁ ε₂} :
      HasType m Δ Γ c (.base .bool) ε₀ → HasType m Δ Γ t₁ τ ε₁ → HasType m Δ Γ t₂ τ ε₂ →
      HasType m Δ Γ (.ite c t₁ t₂) τ (ε₀ ∪ ε₁ ∪ ε₂)
  /-- (Op) -/
  | op {Δ Γ o t ε} : HasType m Δ Γ t (.base (Sig.tin o)) ε →
      HasType m Δ Γ (.op o t) (.base (Sig.tout o)) (ε ∪ .single (Sig.lbl o))
  /-- (Abort) -/
  | abort {Δ Γ} (τ : Ty) : HasType m Δ Γ .abort τ (.single .panic)
  /-- (Sub) -/
  | sub {Δ Γ t τ τ' ε ε'} : HasType m Δ Γ t τ ε → ε ⊆ ε' → SubTy m.invariantArg τ τ' →
      HasType m Δ Γ t τ' ε'
  /-- (EGen), with the value restriction. -/
  | egen {Δ Γ v τ} : Value v → HasType m (.eff :: Δ) (shiftCtx Γ) v τ ∅ →
      HasType m Δ Γ (.elam v) (.eall τ) ∅
  /-- (EInst) -/
  | einst {Δ Γ t τ ε ε'} : HasType m Δ Γ t (.eall τ) ε' →
      HasType m Δ Γ (.eapp t ε) (τ.subst (cons0 (.eff ε))) ε'
  /-- (TGen), with the value restriction. -/
  | tgen {Δ Γ bs v τ} : Value v → HasType m (.ty bs :: Δ) (shiftCtx Γ) v τ ∅ →
      HasType m Δ Γ (.tlam bs v) (.tall bs τ) ∅
  /-- (TInst) -/
  | tinst {Δ Γ t bs τ τ' ε} : HasType m Δ Γ t (.tall bs τ) ε →
      (∀ B ∈ bs, Bnd m.strictEnum Δ τ' B) →
      HasType m Δ Γ (.tapp t τ') (τ.subst (cons0 (.ty τ'))) ε
  /-- (Eq). Since December 23 (2A) this is the only rule for `==`: `τ : Eq` under the strict
      (Eq-Enum), and no `ε_eq`. -/
  | eqSafe {Δ Γ t₁ t₂ τ ε₁ ε₂} : HasType m Δ Γ t₁ τ ε₁ → HasType m Δ Γ t₂ τ ε₂ →
      Bnd true Δ τ .eq → HasType m Δ Γ (.eq t₁ t₂) (.base .bool) (ε₁ ∪ ε₂)
  /-- (Eq) with `ε_eq = {Panic}`: only in the rules before December 23 (`Mode.dec22`), where an
      enum with a function payload could be `Eq`. -/
  | eqPanic {Δ Γ t₁ t₂ τ ε₁ ε₂} : m.strictEnum = false →
      HasType m Δ Γ t₁ τ ε₁ → HasType m Δ Γ t₂ τ ε₂ →
      Bnd m.strictEnum Δ τ .eq →
      HasType m Δ Γ (.eq t₁ t₂) (.base .bool) (ε₁ ∪ ε₂ ∪ .single .panic)
  /-- (Ord) -/
  | lt {Δ Γ t₁ t₂ τ ε₁ ε₂} : HasType m Δ Γ t₁ τ ε₁ → HasType m Δ Γ t₂ τ ε₂ →
      Bnd m.strictEnum Δ τ .ord → HasType m Δ Γ (.lt t₁ t₂) (.base .bool) (ε₁ ∪ ε₂)
  /-- Tuples (Amendment B, B1). Every component at the same effect `ε`; with (Sub)
      this is equivalent to the union of the components' effects. -/
  | tup {Δ Γ ts τs ε} : ts.length = τs.length →
      (∀ p ∈ ts.zip τs, HasType m Δ Γ p.1 p.2 ε) → HasType m Δ Γ (.tup ts) (.prod τs) ε
  /-- Projection `t.i`, counted from 0 (Amendment B, B1). -/
  | proj {Δ Γ t τs i τ ε} : HasType m Δ Γ t (.prod τs) ε → τs[i]? = some τ →
      HasType m Δ Γ (.proj t i) τ ε
  /-- (With), with Amendment B, B3: `prov ℓ ε_l` is `Provider⟨ℓ, ε_l⟩`, and `ε_l` is `eff(p)`.
      Since December 23 (1A) `ℓ` must be user-visible. -/
  | with_ {Δ Γ l p t τ ε εp εl} : HasType m Δ Γ p (.prov l εl) εp → HasType m Δ Γ t τ ε →
      (m.visibleWith = true → l.visible) →
      HasType m Δ Γ (.with_ l p t) τ (ε.diff l ∪ εp ∪ εl)
  /-- Record values `R{f = v, …}` (Amendment B, B1). -/
  | recv {Δ Γ R n fs vs τs} : Sig.decl R = some (.record n fs) → vs.length = fs.length →
      (∀ v ∈ vs, Value v) → (∀ p ∈ vs.zip fs, HasType m Δ Γ p.1 (p.2.inst τs) ∅) →
      HasType m Δ Γ (.recv R vs) (.named R τs) ∅
  /-- Provider values (Amendment B, B3): an operation for every primitive with label `ℓ`. -/
  | prov {Δ Γ l hs εl} :
      (∀ o, Sig.lbl o = l → ∃ h, hs[o]? = some h) →
      (∀ o h, Sig.lbl o = l → hs[o]? = some h → Value h) →
      (∀ o h, Sig.lbl o = l → hs[o]? = some h →
        HasType m Δ Γ h (.arr (.base (Sig.tin o)) εl (.base (Sig.tout o))) ∅) →
      HasType m Δ Γ (.prov l hs) (.prov l εl) ∅

end Drics
