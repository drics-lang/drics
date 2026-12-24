/-
  Attribution for Theorem 6: the reduction relation of `Drics/Semantics.lean`, unchanged except
  that a step that performs an operation records **which primitive** `o` it performs, not only
  its label `lbl o`. `OStep.step` and `Step.ostep` show that it is the same relation.
-/
import Drics.Progress

namespace Drics

variable [Sig]

/-- What a step does: nothing visible, or primitive `o`. -/
inductive PAct where
  | silent
  | op (o : Nat)

def PAct.act : PAct → Act
  | .silent => .silent
  | .op o => .lab (Sig.lbl o)

/-- `t —a→ t'`: the reduction of Section 3, recording which primitive a step performs. -/
inductive OStep : Tm → PAct → Tm → Prop where
  /-- β-reduction (silent). -/
  | beta {τ t v} : Value v → OStep (.app (.lam τ t) v) .silent (t.subst0 v)
  | letv {v t} : Value v → OStep (.let_ v t) .silent (t.subst0 v)
  | iteT {t₁ t₂} : OStep (.ite (.bool true) t₁ t₂) .silent t₁
  | iteF {t₁ t₂} : OStep (.ite (.bool false) t₁ t₂) .silent t₂
  | ebeta {v ε} : OStep (.eapp (.elam v) ε) .silent (v.substT0 (.eff ε))
  /-- `(Λα:B̄. v) [τ] —→ v[τ/α]` (draft 2). -/
  | tbeta {bs v τ} : OStep (.tapp (.tlam bs v) τ) .silent (v.substT0 (.ty τ))
  | proj {vs i v} : (∀ u ∈ vs, Value u) → vs[i]? = some v → OStep (.proj (.tup vs) i) .silent v
  /-- `op_ℓ(v) —ℓ→ r` for some result `r` of the right type (and an argument `v` of the
      right type). -/
  | op {o v r} : BaseVal (Sig.tin o) v → BaseVal (Sig.tout o) r →
      OStep (.op o v) (.op o) r
  /-- `==` (Amendment B, B4; FINDINGS.md, F-08). -/
  | eqInt {a b : Int} : OStep (.eq (.int a) (.int b)) .silent (.bool (decide (a = b)))
  | eqBool {a b : Bool} : OStep (.eq (.bool a) (.bool b)) .silent (.bool (a == b))
  | eqUnit : OStep (.eq .unit .unit) .silent (.bool true)
  | eqNil : OStep (.eq (.tup []) (.tup [])) .silent (.bool true)
  | eqCons {v w vs ws} : Value v → Value w → (∀ u ∈ vs, Value u) → (∀ u ∈ ws, Value u) →
      OStep (.eq (.tup (v :: vs)) (.tup (w :: ws))) .silent
        (.ite (.eq v w) (.eq (.tup vs) (.tup ws)) (.bool false))
  | eqRec {R vs ws} : (∀ u ∈ vs, Value u) → (∀ u ∈ ws, Value u) →
      OStep (.eq (.recv R vs) (.recv R ws)) .silent (.eq (.tup vs) (.tup ws))
  | eqFun {v w} : IsFn v → IsFn w → OStep (.eq v w) .silent .abort
  /-- `<` on base types: the usual order, `false < true`. -/
  | ltInt {a b : Int} : OStep (.lt (.int a) (.int b)) .silent (.bool (decide (a < b)))
  | ltBool {a b : Bool} : OStep (.lt (.bool a) (.bool b)) .silent (.bool (!a && b))
  /-- (Cmp-Lex) -/
  | ltLex {ts ts' us vs ws v w} : ts = us ++ v :: vs → ts' = us ++ w :: ws →
      (∀ u ∈ ts, Value u) → (∀ u ∈ ts', Value u) → vs.length = ws.length → v ≠ w →
      OStep (.lt (.tup ts) (.tup ts')) .silent (.lt v w)
  /-- (Cmp-Lex), "and false if every vᵢ = wᵢ". -/
  | ltSame {vs} : (∀ u ∈ vs, Value u) → OStep (.lt (.tup vs) (.tup vs)) .silent (.bool false)
  /-- "A record compares as the tuple of its field values in declaration order." -/
  | ltRec {R vs ws} : (∀ u ∈ vs, Value u) → (∀ u ∈ ws, Value u) →
      OStep (.lt (.recv R vs) (.recv R ws)) .silent (.lt (.tup vs) (.tup ws))
  /-- Leaving `with` with a value. -/
  | withV {l h w} : Value h → Value w → OStep (.with_ l h w) .silent w
  /-- Inside `with ℓ = p in t`, an `op_ℓ` is replaced by a call to `p`'s operation. The call
      runs outside the `with` (Amendment B, B3; FINDINGS.md, F-03). -/
  | handle {l l' hs o f t v k} : hs[o]? = some f → Calls t o v k → Sig.lbl o = l →
      OStep (.with_ l (.prov l' hs) t) .silent
        (.let_ (.app f v) (.with_ l ((Tm.prov l' hs).ren Nat.succ) k))
  /-- Congruence; a `with ℓ` frame does not let label `ℓ` through. -/
  | ctx {F : Frame} {t : Tm} {α : PAct} {t' : Tm} : F.ok → OStep t α t' → (∀ o, α = .op o → ¬ F.capt (.lab (Sig.lbl o))) →
      OStep (F.plug t) α (F.plug t')
  /-- `abort` stops the whole program (`⊥` is `abort` at the top; Amendment B, B2; FINDINGS.md, F-02). -/
  | abortF {F : Frame} : F.ok → OStep (F.plug .abort) .silent .abort


/-- `t —a₁→ … —aₙ→ t'`. -/
inductive OSteps : Tm → List PAct → Tm → Prop where
  | refl (t : Tm) : OSteps t [] t
  | step {t a t' tr t''} : OStep t a t' → OSteps t' tr t'' → OSteps t (a :: tr) t''

theorem OStep.step {t t' : Tm} {a : PAct} (h : OStep t a t') : Step t a.act t' := by
  induction h with
  | @ctx F t₀ α t₁ hok _ hcap ih =>
    refine .ctx hok ih ?_
    intro l hl
    cases α with
    | silent => cases hl
    | op o => simp only [PAct.act, Act.lab.injEq] at hl; subst hl; exact hcap o rfl
  | beta hv => exact .beta hv
  | letv hv => exact .letv hv
  | iteT => exact .iteT
  | iteF => exact .iteF
  | ebeta => exact .ebeta
  | tbeta => exact .tbeta
  | proj a b => exact .proj a b
  | op a b => exact .op a b
  | eqInt => exact .eqInt
  | eqBool => exact .eqBool
  | eqUnit => exact .eqUnit
  | eqNil => exact .eqNil
  | eqCons a b c d => exact .eqCons a b c d
  | eqRec a b => exact .eqRec a b
  | eqFun a b => exact .eqFun a b
  | ltInt => exact .ltInt
  | ltBool => exact .ltBool
  | ltLex a b c d e f => exact .ltLex a b c d e f
  | ltSame a => exact .ltSame a
  | ltRec a b => exact .ltRec a b
  | withV a b => exact .withV a b
  | handle a b c => exact .handle a b c
  | abortF a => exact .abortF a

theorem Step.ostep {t t' : Tm} {α : Act} (h : Step t α t') : ∃ a, OStep t a t' ∧ a.act = α := by
  induction h with
  | ctx hok _ hcap ih =>
    obtain ⟨a, ha, rfl⟩ := ih
    refine ⟨a, .ctx hok ha ?_, rfl⟩
    intro o ho; subst ho; exact hcap _ rfl
  | beta hv => exact ⟨_, .beta hv, rfl⟩
  | letv hv => exact ⟨_, .letv hv, rfl⟩
  | iteT => exact ⟨_, .iteT, rfl⟩
  | iteF => exact ⟨_, .iteF, rfl⟩
  | ebeta => exact ⟨_, .ebeta, rfl⟩
  | tbeta => exact ⟨_, .tbeta, rfl⟩
  | proj a b => exact ⟨_, .proj a b, rfl⟩
  | op a b => exact ⟨_, .op a b, rfl⟩
  | eqInt => exact ⟨_, .eqInt, rfl⟩
  | eqBool => exact ⟨_, .eqBool, rfl⟩
  | eqUnit => exact ⟨_, .eqUnit, rfl⟩
  | eqNil => exact ⟨_, .eqNil, rfl⟩
  | eqCons a b c d => exact ⟨_, .eqCons a b c d, rfl⟩
  | eqRec a b => exact ⟨_, .eqRec a b, rfl⟩
  | eqFun a b => exact ⟨_, .eqFun a b, rfl⟩
  | ltInt => exact ⟨_, .ltInt, rfl⟩
  | ltBool => exact ⟨_, .ltBool, rfl⟩
  | ltLex a b c d e f => exact ⟨_, .ltLex a b c d e f, rfl⟩
  | ltSame a => exact ⟨_, .ltSame a, rfl⟩
  | ltRec a b => exact ⟨_, .ltRec a b, rfl⟩
  | withV a b => exact ⟨_, .withV a b, rfl⟩
  | handle a b c => exact ⟨_, .handle a b c, rfl⟩
  | abortF a => exact ⟨_, .abortF a, rfl⟩

/-- The recorded runs are exactly the runs of the model: every run of `Steps` is a run of
    `OSteps` with the same trace, and conversely. -/
theorem steps_iff_osteps {t t' : Tm} {tr : List Act} :
    Steps t tr t' ↔ ∃ tr', OSteps t tr' t' ∧ tr'.map PAct.act = tr := by
  constructor
  · intro h
    induction h with
    | refl => exact ⟨[], .refl _, rfl⟩
    | step h1 _ ih =>
      obtain ⟨a, ha, rfl⟩ := h1.ostep
      obtain ⟨tr', h', rfl⟩ := ih
      exact ⟨a :: tr', .step ha h', rfl⟩
  · rintro ⟨tr', h, rfl⟩
    induction h with
    | refl => exact .refl _
    | step h1 _ ih => exact .step h1.step ih

end Drics
