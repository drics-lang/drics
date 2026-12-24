/-
  Theorem 5, the target calculus: typing `Δ; Γ; κ : Cap K ⊢ t : τ`.

  There is **no effect** in the judgment, and no ambient authority: the only authority is the
  capability parameter `κ` of the current function, of type `Cap K`. A primitive `op_o(κ, t)`
  needs `lbl o ∈ K`; a call `t₁ t₂ κ` of a function of type `τ₁ → Cap ε → τ₂` (written
  `arr τ₁ ε τ₂`) needs `ε ⊆ K` (a capability for more labels may stand for one for fewer).
  There is no rule for a capability value `cap S`: a program cannot forge one. The body of a
  `Λe` or `Λα` is a value and gets no capability (`Cap ∅`), and the operations of a provider are
  values.

  Subtyping is `SubTy true` of the core: in the reading `arr a ε b = a → Cap ε → b`,
  `ε ⊆ ε'` makes `Cap ε'` a subtype of `Cap ε`, so the function type is contravariant in its
  capability parameter, as it should be.
-/
import Drics.Cap.Semantics

namespace Drics.Cap

variable [Sig]

inductive TType : List Kind → List Ty → Eff → TTm → Ty → Prop where
  | var {Δ Γ K n τ} : Γ[n]? = some τ → TType Δ Γ K (.var n) τ
  | int {Δ Γ K} (n : Int) : TType Δ Γ K (.int n) (.base .int)
  | bool {Δ Γ K} (b : Bool) : TType Δ Γ K (.bool b) (.base .bool)
  | unit {Δ Γ K} : TType Δ Γ K .unit (.base .unit)
  /-- `λx:τ₁. λκ:Cap ε. t : τ₁ → Cap ε → τ₂`. -/
  | lam {Δ Γ K τ₁ t τ₂ ε} : TType Δ (τ₁ :: Γ) ε t τ₂ → TType Δ Γ K (.lam τ₁ t) (.arr τ₁ ε τ₂)
  /-- `t₁ t₂ κ`, with `κ : Cap K` and `Cap K <: Cap ε`. -/
  | app {Δ Γ K t₁ t₂ τ₁ τ₂ ε} : TType Δ Γ K t₁ (.arr τ₁ ε τ₂) → TType Δ Γ K t₂ τ₁ → ε ⊆ K →
      TType Δ Γ K (.app t₁ t₂ .kap) τ₂
  | let_ {Δ Γ K t₁ t₂ τ₁ τ₂} : TType Δ Γ K t₁ τ₁ → TType Δ (τ₁ :: Γ) K t₂ τ₂ →
      TType Δ Γ K (.let_ t₁ t₂) τ₂
  | ite {Δ Γ K c t₁ t₂ τ} : TType Δ Γ K c (.base .bool) → TType Δ Γ K t₁ τ → TType Δ Γ K t₂ τ →
      TType Δ Γ K (.ite c t₁ t₂) τ
  /-- `op_o(κ, t)` needs `κ : Cap K` with `lbl o ∈ K`. -/
  | op {Δ Γ K o t} : TType Δ Γ K t (.base (Sig.tin o)) → K (.lab (Sig.lbl o)) →
      TType Δ Γ K (.op o .kap t) (.base (Sig.tout o))
  | abort {Δ Γ K} (τ : Ty) : TType Δ Γ K .abort τ
  | sub {Δ Γ K t τ τ'} : TType Δ Γ K t τ → SubTy true τ τ' → TType Δ Γ K t τ'
  | egen {Δ Γ K v τ} : TValue v → TType (.eff :: Δ) (shiftCtx Γ) ∅ v τ →
      TType Δ Γ K (.elam v) (.eall τ)
  | einst {Δ Γ K t τ ε} : TType Δ Γ K t (.eall τ) →
      TType Δ Γ K (.eapp t ε) (τ.subst (cons0 (.eff ε)))
  | tgen {Δ Γ K bs v τ} : TValue v → TType (.ty bs :: Δ) (shiftCtx Γ) ∅ v τ →
      TType Δ Γ K (.tlam bs v) (.tall bs τ)
  | tinst {Δ Γ K t bs τ τ'} : TType Δ Γ K t (.tall bs τ) → (∀ B ∈ bs, Bnd true Δ τ' B) →
      TType Δ Γ K (.tapp t τ') (τ.subst (cons0 (.ty τ')))
  | eq {Δ Γ K t₁ t₂ τ} : TType Δ Γ K t₁ τ → TType Δ Γ K t₂ τ → Bnd true Δ τ .eq →
      TType Δ Γ K (.eq t₁ t₂) (.base .bool)
  | lt {Δ Γ K t₁ t₂ τ} : TType Δ Γ K t₁ τ → TType Δ Γ K t₂ τ → Bnd true Δ τ .ord →
      TType Δ Γ K (.lt t₁ t₂) (.base .bool)
  | tup {Δ Γ K ts τs} : ts.length = τs.length → (∀ p ∈ ts.zip τs, TType Δ Γ K p.1 p.2) →
      TType Δ Γ K (.tup ts) (.prod τs)
  | proj {Δ Γ K t τs i τ} : TType Δ Γ K t (.prod τs) → τs[i]? = some τ → TType Δ Γ K (.proj t i) τ
  | recv {Δ Γ K R n fs vs τs} : Sig.decl R = some (.record n fs) → vs.length = fs.length →
      (∀ v ∈ vs, TValue v) → (∀ p ∈ vs.zip fs, TType Δ Γ K p.1 (p.2.inst τs)) →
      TType Δ Γ K (.recv R vs) (.named R τs)
  | prov {Δ Γ K l hs εl} :
      (∀ o, Sig.lbl o = l → ∃ h, hs[o]? = some h) →
      (∀ o h, Sig.lbl o = l → hs[o]? = some h → TValue h) →
      (∀ o h, Sig.lbl o = l → hs[o]? = some h →
        TType Δ Γ ∅ h (.arr (.base (Sig.tin o)) εl (.base (Sig.tout o)))) →
      TType Δ Γ K (.prov l hs) (.prov l εl)

end Drics.Cap
