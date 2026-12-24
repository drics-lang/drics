/-
  Theorem 5, the target calculus: reduction. The rules are those of the core (Section 3 and
  Amendment B) without `with`, except two:
  * a call `(λx:τ. λκ. t) v (cap S)` substitutes `v` for `x` and `cap S` for `κ`;
  * `op_o(cap S, v) —ℓ→ r` only if `ℓ = lbl o` is in `S`: **a primitive needs a capability
    for its label**. With `κ` (a capability that has not been supplied) it does not step.
-/
import Drics.Cap.Syntax
import Drics.Semantics

namespace Drics.Cap

variable [Sig]

inductive TBaseVal : Base → TTm → Prop where
  | int (n : Int) : TBaseVal .int (.int n)
  | bool (b : Bool) : TBaseVal .bool (.bool b)
  | unit : TBaseVal .unit .unit

inductive TIsFn : TTm → Prop where
  | lam (τ : Ty) (t : TTm) : TIsFn (.lam τ t)
  | elam (v : TTm) : TIsFn (.elam v)
  | tlam (bs : List Bound) (v : TTm) : TIsFn (.tlam bs v)
  | prov (l : Label) (hs : List TTm) : TIsFn (.prov l hs)

inductive TFrame where
  | appL (t₂ : TTm) (c : CapE)
  | appR (v₁ : TTm) (c : CapE)
  | letF (t₂ : TTm)
  | iteF (t₁ t₂ : TTm)
  | opF (o : Nat) (c : CapE)
  | eappF (ε : Eff)
  | tappF (τ : Ty)
  | tupF (vs ts : List TTm)
  | projF (i : Nat)
  | eqL (t₂ : TTm)
  | eqR (v₁ : TTm)
  | ltL (t₂ : TTm)
  | ltR (v₁ : TTm)

def TFrame.plug : TFrame → TTm → TTm
  | .appL t₂ c, t => .app t t₂ c
  | .appR v₁ c, t => .app v₁ t c
  | .letF t₂, t => .let_ t t₂
  | .iteF t₁ t₂, t => .ite t t₁ t₂
  | .opF o c, t => .op o c t
  | .eappF ε, t => .eapp t ε
  | .tappF τ, t => .tapp t τ
  | .tupF vs ts, t => .tup (vs ++ t :: ts)
  | .projF i, t => .proj t i
  | .eqL t₂, t => .eq t t₂
  | .eqR v₁, t => .eq v₁ t
  | .ltL t₂, t => .lt t t₂
  | .ltR v₁, t => .lt v₁ t

def TFrame.ok : TFrame → Prop
  | .appR v₁ _ => TValue v₁
  | .tupF vs _ => ∀ v ∈ vs, TValue v
  | .eqR v₁ => TValue v₁
  | .ltR v₁ => TValue v₁
  | _ => True

/-- `t —α→ t'` in the target. -/
inductive TStep : TTm → Act → TTm → Prop where
  /-- A call substitutes the argument and the capability. -/
  | beta {τ t v S} : TValue v → TStep (.app (.lam τ t) v (.lit S)) .silent ((t.csubst (.lit S)).subst0 v)
  | letv {v t} : TValue v → TStep (.let_ v t) .silent (t.subst0 v)
  | iteT {t₁ t₂} : TStep (.ite (.bool true) t₁ t₂) .silent t₁
  | iteF {t₁ t₂} : TStep (.ite (.bool false) t₁ t₂) .silent t₂
  | ebeta {v ε} : TStep (.eapp (.elam v) ε) .silent (v.substT0 (.eff ε))
  | tbeta {bs v τ} : TStep (.tapp (.tlam bs v) τ) .silent (v.substT0 (.ty τ))
  | proj {vs i v} : (∀ u ∈ vs, TValue u) → vs[i]? = some v → TStep (.proj (.tup vs) i) .silent v
  /-- A primitive needs a capability value that grants its label. -/
  | op {o S v r} : S (.lab (Sig.lbl o)) → TBaseVal (Sig.tin o) v → TBaseVal (Sig.tout o) r →
      TStep (.op o (.lit S) v) (.lab (Sig.lbl o)) r
  | eqInt {a b : Int} : TStep (.eq (.int a) (.int b)) .silent (.bool (decide (a = b)))
  | eqBool {a b : Bool} : TStep (.eq (.bool a) (.bool b)) .silent (.bool (a == b))
  | eqUnit : TStep (.eq .unit .unit) .silent (.bool true)
  | eqNil : TStep (.eq (.tup []) (.tup [])) .silent (.bool true)
  | eqCons {v w vs ws} : TValue v → TValue w → (∀ u ∈ vs, TValue u) → (∀ u ∈ ws, TValue u) →
      TStep (.eq (.tup (v :: vs)) (.tup (w :: ws))) .silent
        (.ite (.eq v w) (.eq (.tup vs) (.tup ws)) (.bool false))
  | eqRec {R vs ws} : (∀ u ∈ vs, TValue u) → (∀ u ∈ ws, TValue u) →
      TStep (.eq (.recv R vs) (.recv R ws)) .silent (.eq (.tup vs) (.tup ws))
  | eqFun {v w} : TIsFn v → TIsFn w → TStep (.eq v w) .silent .abort
  | ltInt {a b : Int} : TStep (.lt (.int a) (.int b)) .silent (.bool (decide (a < b)))
  | ltBool {a b : Bool} : TStep (.lt (.bool a) (.bool b)) .silent (.bool (!a && b))
  | ltLex {ts ts' us vs ws v w} : ts = us ++ v :: vs → ts' = us ++ w :: ws →
      (∀ u ∈ ts, TValue u) → (∀ u ∈ ts', TValue u) → vs.length = ws.length → v ≠ w →
      TStep (.lt (.tup ts) (.tup ts')) .silent (.lt v w)
  | ltSame {vs} : (∀ u ∈ vs, TValue u) → TStep (.lt (.tup vs) (.tup vs)) .silent (.bool false)
  | ltRec {R vs ws} : (∀ u ∈ vs, TValue u) → (∀ u ∈ ws, TValue u) →
      TStep (.lt (.recv R vs) (.recv R ws)) .silent (.lt (.tup vs) (.tup ws))
  | ctx {F : TFrame} {t : TTm} {α : Act} {t' : TTm} : F.ok → TStep t α t' →
      TStep (F.plug t) α (F.plug t')
  | abortF {F : TFrame} : F.ok → TStep (F.plug .abort) .silent .abort

inductive TSteps : TTm → List Act → TTm → Prop where
  | refl (t : TTm) : TSteps t [] t
  | step {t α t' tr t''} : TStep t α t' → TSteps t' tr t'' → TSteps t (α :: tr) t''

end Drics.Cap
