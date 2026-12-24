/-
  Analysis copy of `Drics/Semantics.lean` for Theorem 6. The reduction rules are the model's,
  with two differences that only make the bookkeeping exact:
  * a step records **which primitive** it performs (`Act.op o`), not only its label, so the
    trace says whose code an operation comes from;
  * the syntactic equalities of (Cmp-Lex) compare erased values (`Tm.er`), so two values that
    differ only in colours compare as the model's values do.
-/
import Drics.Col.Typing

namespace Drics.Col

variable [Sig] [Coloring]

/-- Trace labels: silent, or the label `ℓ` of an operation. -/
inductive Act where
  | silent
  | op (o : Nat)

/-- Evaluation frames (call by value, left to right). -/
inductive Frame where
  | appL (t₂ : Tm)
  | appR (v₁ : Tm)
  | letF (t₂ : Tm)
  | iteF (t₁ t₂ : Tm)
  | opF (o : Nat)
  | eappF (ε : Eff)
  | tappF (τ : Ty)
  | tupF (vs ts : List Tm)
  | projF (i : Nat)
  | eqL (t₂ : Tm)
  | eqR (v₁ : Tm)
  | ltL (t₂ : Tm)
  | ltR (v₁ : Tm)
  | withP (l : Label) (t : Tm)
  | withB (l : Label) (v : Tm)

def Frame.plug : Frame → Tm → Tm
  | .appL t₂, t => .app t t₂
  | .appR v₁, t => .app v₁ t
  | .letF t₂, t => .let_ t t₂
  | .iteF t₁ t₂, t => .ite t t₁ t₂
  | .opF o, t => .op o t
  | .eappF ε, t => .eapp t ε
  | .tappF τ, t => .tapp t τ
  | .tupF vs ts, t => .tup (vs ++ t :: ts)
  | .projF i, t => .proj t i
  | .eqL t₂, t => .eq t t₂
  | .eqR v₁, t => .eq v₁ t
  | .ltL t₂, t => .lt t t₂
  | .ltR v₁, t => .lt v₁ t
  | .withP l t₂, t => .with_ l t t₂
  | .withB l v, t => .with_ l v t

/-- The positions to the left of the hole hold values. -/
def Frame.ok : Frame → Prop
  | .appR v₁ => Value v₁
  | .tupF vs _ => ∀ v ∈ vs, Value v
  | .eqR v₁ => Value v₁
  | .ltR v₁ => Value v₁
  | .withB _ v => Value v
  | _ => True

/-- The labels a frame captures: the body of `with ℓ = v in □` captures `ℓ`. -/
def Frame.capt : Frame → Atom → Prop
  | .withB l _, a => ∃ c, a = .lab l c
  | _, _ => False

def Frame.ren (ρ : Nat → Nat) : Frame → Frame
  | .appL t₂ => .appL (t₂.ren ρ)
  | .appR v₁ => .appR (v₁.ren ρ)
  | .letF t₂ => .letF (t₂.ren (upRen ρ))
  | .iteF t₁ t₂ => .iteF (t₁.ren ρ) (t₂.ren ρ)
  | .opF o => .opF o
  | .eappF ε => .eappF ε
  | .tappF τ => .tappF τ
  | .tupF vs ts => .tupF (vs.map (Tm.ren ρ)) (ts.map (Tm.ren ρ))
  | .projF i => .projF i
  | .eqL t₂ => .eqL (t₂.ren ρ)
  | .eqR v₁ => .eqR (v₁.ren ρ)
  | .ltL t₂ => .ltL (t₂.ren ρ)
  | .ltR v₁ => .ltR (v₁.ren ρ)
  | .withP l t => .withP l (t.ren ρ)
  | .withB l v => .withB l (v.ren ρ)

def Frame.subst (σ : Nat → Tm) : Frame → Frame
  | .appL t₂ => .appL (t₂.subst σ)
  | .appR v₁ => .appR (v₁.subst σ)
  | .letF t₂ => .letF (t₂.subst (upTm σ))
  | .iteF t₁ t₂ => .iteF (t₁.subst σ) (t₂.subst σ)
  | .opF o => .opF o
  | .eappF ε => .eappF ε
  | .tappF τ => .tappF τ
  | .tupF vs ts => .tupF (vs.map (Tm.subst σ)) (ts.map (Tm.subst σ))
  | .projF i => .projF i
  | .eqL t₂ => .eqL (t₂.subst σ)
  | .eqR v₁ => .eqR (v₁.subst σ)
  | .ltL t₂ => .ltL (t₂.subst σ)
  | .ltR v₁ => .ltR (v₁.subst σ)
  | .withP l t => .withP l (t.subst σ)
  | .withB l v => .withB l (v.subst σ)

/-- Closed values of a base type: the results `r` "of the right type" of an operation. -/
inductive BaseVal : Base → Tm → Prop where
  | int (n : Int) : BaseVal .int (.int n)
  | bool (b : Bool) : BaseVal .bool (.bool b)
  | unit : BaseVal .unit .unit

/-- Function-like values; `==` on two of them stops the program (R006). -/
inductive IsFn : Tm → Prop where
  | lam (τ : Ty) (t : Tm) : IsFn (.lam τ t)
  | elam (v : Tm) : IsFn (.elam v)
  | tlam (bs : List Bound) (v : Tm) : IsFn (.tlam bs v)
  | prov (l : Label) (hs : List Tm) : IsFn (.prov l hs)

/-- `Calls t o v k`: `t = E[op_o(v)]` where `E` does not capture `lbl o`, and `k = E[x]` for a
    fresh variable `x` (index 0, the other variables shifted). -/
inductive Calls : Tm → Nat → Tm → Tm → Prop where
  | here {o v} : BaseVal (Sig.tin o) v → Calls (.op o v) o v (.var 0)
  | frame {F : Frame} {t : Tm} {o : Nat} {v k : Tm} : F.ok → ¬ F.capt (.lab (Sig.lbl o) false) →
      Calls t o v k →
      Calls (F.plug t) o v ((F.ren Nat.succ).plug k)

/-- `t —α→ t'`. -/
inductive Step : Tm → Act → Tm → Prop where
  /-- β-reduction (silent). -/
  | beta {τ t v} : Value v → Step (.app (.lam τ t) v) .silent (t.subst0 v)
  | letv {v t} : Value v → Step (.let_ v t) .silent (t.subst0 v)
  | iteT {t₁ t₂} : Step (.ite (.bool true) t₁ t₂) .silent t₁
  | iteF {t₁ t₂} : Step (.ite (.bool false) t₁ t₂) .silent t₂
  | ebeta {v ε} : Step (.eapp (.elam v) ε) .silent (v.substT0 (.eff ε))
  /-- `(Λα:B̄. v) [τ] —→ v[τ/α]` (draft 2). -/
  | tbeta {bs v τ} : Step (.tapp (.tlam bs v) τ) .silent (v.substT0 (.ty τ))
  | proj {vs i v} : (∀ u ∈ vs, Value u) → vs[i]? = some v → Step (.proj (.tup vs) i) .silent v
  /-- `op_ℓ(v) —ℓ→ r` for some result `r` of the right type (and an argument `v` of the
      right type). -/
  | op {o v r} : BaseVal (Sig.tin o) v → BaseVal (Sig.tout o) r →
      Step (.op o v) (.op o) r
  /-- `==` (Amendment B, B4; FINDINGS.md, F-08). -/
  | eqInt {a b : Int} : Step (.eq (.int a) (.int b)) .silent (.bool (decide (a = b)))
  | eqBool {a b : Bool} : Step (.eq (.bool a) (.bool b)) .silent (.bool (a == b))
  | eqUnit : Step (.eq .unit .unit) .silent (.bool true)
  | eqNil : Step (.eq (.tup []) (.tup [])) .silent (.bool true)
  | eqCons {v w vs ws} : Value v → Value w → (∀ u ∈ vs, Value u) → (∀ u ∈ ws, Value u) →
      Step (.eq (.tup (v :: vs)) (.tup (w :: ws))) .silent
        (.ite (.eq v w) (.eq (.tup vs) (.tup ws)) (.bool false))
  | eqRec {R vs ws} : (∀ u ∈ vs, Value u) → (∀ u ∈ ws, Value u) →
      Step (.eq (.recv R vs) (.recv R ws)) .silent (.eq (.tup vs) (.tup ws))
  | eqFun {v w} : IsFn v → IsFn w → Step (.eq v w) .silent .abort
  /-- `<` on base types: the usual order, `false < true`. -/
  | ltInt {a b : Int} : Step (.lt (.int a) (.int b)) .silent (.bool (decide (a < b)))
  | ltBool {a b : Bool} : Step (.lt (.bool a) (.bool b)) .silent (.bool (!a && b))
  /-- (Cmp-Lex) -/
  | ltLex {ts ts' us us' vs ws v w} : ts = us ++ v :: vs → ts' = us' ++ w :: ws →
      us.map Tm.er = us'.map Tm.er →
      (∀ u ∈ ts, Value u) → (∀ u ∈ ts', Value u) → vs.length = ws.length → v.er ≠ w.er →
      Step (.lt (.tup ts) (.tup ts')) .silent (.lt v w)
  /-- (Cmp-Lex), "and false if every vᵢ = wᵢ". -/
  | ltSame {vs ws} : (∀ u ∈ vs, Value u) → vs.map Tm.er = ws.map Tm.er →
      Step (.lt (.tup vs) (.tup ws)) .silent (.bool false)
  /-- "A record compares as the tuple of its field values in declaration order." -/
  | ltRec {R vs ws} : (∀ u ∈ vs, Value u) → (∀ u ∈ ws, Value u) →
      Step (.lt (.recv R vs) (.recv R ws)) .silent (.lt (.tup vs) (.tup ws))
  /-- Leaving `with` with a value. -/
  | withV {l h w} : Value h → Value w → Step (.with_ l h w) .silent w
  /-- Inside `with ℓ = p in t`, an `op_ℓ` is replaced by a call to `p`'s operation. The call
      runs outside the `with` (Amendment B, B3; FINDINGS.md, F-03). -/
  | handle {l l' hs o f t v k} : hs[o]? = some f → Calls t o v k → Sig.lbl o = l →
      Step (.with_ l (.prov l' hs) t) .silent
        (.let_ (.app f v) (.with_ l ((Tm.prov l' hs).ren Nat.succ) k))
  /-- Congruence; a `with ℓ` frame does not let label `ℓ` through. -/
  | ctx {F : Frame} {t : Tm} {α : Act} {t' : Tm} : F.ok → Step t α t' →
      (∀ o, α = .op o → ¬ F.capt (.lab (Sig.lbl o) false)) →
      Step (F.plug t) α (F.plug t')
  /-- `abort` stops the whole program (`⊥` is `abort` at the top; Amendment B, B2; FINDINGS.md, F-02). -/
  | abortF {F : Frame} : F.ok → Step (F.plug .abort) .silent .abort

/-- `t —α₁→ … —αₙ→ t'` with trace `[α₁, …, αₙ]`. -/
inductive Steps : Tm → List Act → Tm → Prop where
  | refl (t : Tm) : Steps t [] t
  | step {t α t' tr t''} : Step t α t' → Steps t' tr t'' → Steps t (α :: tr) t''

end Drics.Col
