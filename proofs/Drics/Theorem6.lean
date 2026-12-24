/-
  Theorem 6 (Sandboxing) of docs/CORE_CALCULUS.md, Section 4, in the model.

  The text: "If a package's code type-checks with every exported function's effects in `E`,
  then no execution of a program that links it performs an operation outside `E` *from that
  package's code*."

  Reading (FINDINGS.md F-14):
  * A program that links package `P` is `let x = P in main`: `P` is the package's code (its
    exports, a value of type `τP`, usually a tuple or record of functions), `main` is the rest.
    There are no global variables in the core (Section 4, deferral note (4)): `main` reaches
    `P` only through `x`.
  * "From that package's code": each primitive `o` belongs to one side, given by `pkg o`. A
    primitive used by both sides is modelled as two primitives with the same label and types.
    `P`'s code contains only primitives with `pkg o = true`, `main` only ones with `false`.
  * "Every exported function's effects in `E`": every user-visible label that occurs anywhere
    in the type `τP` of the exports (the effect of an arrow, at any depth, including returned
    closures, arguments and providers) is in `E`, and so is every user-visible label in the
    effect `εP` of evaluating `P`. The narrower reading, only the top-level `uses` of each
    export, is false: `narrow_reading_false` below.
  * "Performs an operation": the trace of the model's reduction, recorded with the primitive
    each step performs (`OSteps`, `Drics/Sandbox.lean`; `steps_iff_osteps` shows it is the
    reduction of Section 3).

  The proof attributes every label to its package with a coloured copy of the calculus
  (`Drics/Col/`): an atom is a label and a colour, `true` for the package. Coloured effect
  safety, through the bridge `Col.bridge_steps`, says that every primitive the program performs
  has its coloured label in the program's coloured effect; the package's colour of a label
  outside `E` occurs in no coloured type or effect of the program.
-/
import Drics.Col.Bridge
import Drics.Col.Lift

namespace Drics

section Main

variable [Sig]

-- Every label in an effect annotation of a type (at any depth) satisfies `S`.
mutual
def Ty.labelsIn (S : Label → Prop) : Ty → Prop
  | .base _ | .tvar _ => True
  | .arr a ε b => (∀ l, ε (.lab l) → S l) ∧ a.labelsIn S ∧ b.labelsIn S
  | .eall τ | .tall _ τ | .list τ | .option τ | .heap τ => τ.labelsIn S
  | .prod τs | .named _ τs => Ty.labelsInL S τs
  | .map a b | .result a b => a.labelsIn S ∧ b.labelsIn S
  | .prov _ ε => ∀ l, ε (.lab l) → S l
def Ty.labelsInL (S : Label → Prop) : List Ty → Prop
  | [] => True
  | τ :: τs => τ.labelsIn S ∧ Ty.labelsInL S τs
end

theorem Ty.labelsInL_iff (S : Label → Prop) :
    ∀ τs : List Ty, Ty.labelsInL S τs ↔ ∀ τ ∈ τs, τ.labelsIn S
  | [] => by simp [Ty.labelsInL]
  | τ :: τs => by simp [Ty.labelsInL, Ty.labelsInL_iff S τs]

namespace Col

theorem liftE_congr {k₁ k₂ : Label → Bool → Prop} {S : Label → Prop}
    (hS : ∀ l, S l → ∀ c, (k₁ l c ↔ k₂ l c)) {ε : Drics.Eff} (h : ∀ l, ε (.lab l) → S l) :
    liftE k₁ ε = liftE k₂ ε := by
  funext a
  cases a with
  | lab l c =>
    apply propext
    simp only [liftE_lab]
    exact ⟨fun ⟨h1, h2⟩ => ⟨h1, (hS l (h l h1) c).mp h2⟩,
      fun ⟨h1, h2⟩ => ⟨h1, (hS l (h l h1) c).mpr h2⟩⟩
  | var n => rfl

theorem liftT_congr {k₁ k₂ : Label → Bool → Prop} {S : Label → Prop}
    (hS : ∀ l, S l → ∀ c, (k₁ l c ↔ k₂ l c)) :
    ∀ τ : Drics.Ty, τ.labelsIn S → liftT k₁ τ = liftT k₂ τ := by
  intro τ
  induction τ using Drics.Ty.rec' with
  | prod τs ih =>
    intro h; rw [Ty.labelsIn, Ty.labelsInL_iff] at h
    simp only [liftT, liftTL_eq]; congr 1
    exact List.map_congr_left fun τ hm => ih τ hm (h τ hm)
  | named R τs ih =>
    intro h; rw [Ty.labelsIn, Ty.labelsInL_iff] at h
    simp only [liftT, liftTL_eq]; congr 1
    exact List.map_congr_left fun τ hm => ih τ hm (h τ hm)
  | arr a ε b iha ihb =>
    intro h; obtain ⟨he, ha, hb⟩ := h
    simp only [liftT, iha ha, ihb hb, liftE_congr hS he]
  | prov l ε => intro h; simp only [liftT, liftE_congr hS h]
  | map a b iha ihb => intro h; simp only [liftT, iha h.1, ihb h.2]
  | result a b iha ihb => intro h; simp only [liftT, iha h.1, ihb h.2]
  | _ => simp_all [liftT, Ty.labelsIn]

end Col

/-- **Theorem 6 (Sandboxing).** Let `P` be a package's code, typed `∅ ⊢ P : τP ! εP`, and
    `main` the rest of a program, typed `x : τP ⊢ main : τ ! ε`. Suppose every primitive in
    `P` is the package's (`pkg o = true`) and every primitive in `main` is not, and every
    user-visible label in `τP` and in `εP` is in `E`. Then every primitive performed by any
    execution of `let x = P in main` that is the package's has its label in `E`. -/
theorem theorem6_sandboxing (pkg : Nat → Bool) (E : Label → Prop)
    {P main : Tm} {τP τ : Ty} {εP ε : Eff}
    (hP : HasType Mode.paper [] [] P τP εP) (hM : HasType Mode.paper [] [τP] main τ ε)
    (hPops : ∀ o ∈ P.ops, pkg o = true) (hMops : ∀ o ∈ main.ops, pkg o = false)
    (hτ : τP.labelsIn (fun l => l.visible → E l))
    (hε : ∀ l, εP (.lab l) → l.visible → E l)
    {tr : List PAct} {t' : Tm} (hs : OSteps (.let_ P main) tr t') :
    ∀ o, PAct.op o ∈ tr → pkg o = true → E (Sig.lbl o) := by
  letI : Col.Coloring := ⟨pkg⟩
  let kP : Label → Bool → Prop := fun l c => c = true ∨ (l.visible → E l)
  let kC : Label → Bool → Prop := fun l c => c = false ∨ (l.visible → E l)
  have hkP : Col.KeepOK kP := fun _ => ⟨true, Or.inl rfl⟩
  have hkC : Col.KeepOK kC := fun _ => ⟨false, Or.inl rfl⟩
  have cP := Col.lift_typing hkP hP (fun o ho => Or.inl (hPops o ho))
  have cM := Col.lift_typing hkC hM (fun o ho => Or.inl (hMops o ho))
  have heq : Col.liftT kC τP = Col.liftT kP τP :=
    Col.liftT_congr (S := fun l => l.visible → E l)
      (fun l hl c => ⟨fun _ => Or.inr hl, fun _ => Or.inr hl⟩) τP hτ
  simp only [List.map_cons, List.map_nil, heq] at cM cP
  have ht := Col.HasType.let_ cP cM
  have her : (Col.Tm.let_ (Col.liftM kP P) (Col.liftM kC main)).er = .let_ P main := by
    simp [Col.Tm.er, Col.er_liftM hkP, Col.er_liftM hkC]
  obtain ⟨c', hs', _⟩ := Col.bridge_steps hs her
  intro o ho hpk
  have hmem : Col.Act.op o ∈ tr.map Col.PAct.col := List.mem_map.mpr ⟨_, ho, rfl⟩
  have := Col.effect_safety ht hs' o hmem
  have hcol : Col.Coloring.col o = true := hpk
  rw [hcol] at this
  rcases this with ⟨h1, h2⟩ | ⟨h1, h2⟩
  · rcases h2 with h2 | h2
    · exact hε _ h1 (Sig.lbl_visible o)
    · exact h2 (Sig.lbl_visible o)
  · rcases h2 with h2 | h2
    · cases h2
    · exact h2 (Sig.lbl_visible o)

end Main

/-! ## The narrow reading of "every exported function's effects" is false

  Read as "the effect of each export, at the top level" (its `uses`), the hypothesis allows
  `P = λ_:Unit. λ_:Unit. op_Net ()`, of type `Unit →∅ (Unit →{Net} Unit)`: the export's own
  effect is `∅ ⊆ E = ∅`, but the closure it returns performs `Net`, and `main = (x ()) ()`
  runs it. The package's `Net` is performed, outside `E`. -/

section Narrow

/-- One primitive, `0 : Unit → Unit` with label `Net`. -/
@[instance_reducible] def sigNet : Sig where
  lbl := fun _ => .net
  tin := fun _ => .unit
  tout := fun _ => .unit
  decl := fun _ => none
  lbl_visible := fun _ => trivial

attribute [local instance] sigNet

def pNarrow : Tm := .lam (.base .unit) (.lam (.base .unit) (.op 0 .unit))
def mNarrow : Tm := .app (.app (.var 0) .unit) .unit
def tyNarrow : Ty := .arr (.base .unit) ∅ (.arr (.base .unit) (∅ ∪ .single .net) (.base .unit))

theorem pNarrow_typed : HasType Mode.paper [] [] pNarrow tyNarrow ∅ :=
  .lam (.lam (.op (o := 0) .unit))

/-- The export's top-level effect is `∅`: the narrow hypothesis holds for `E = ∅`. -/
theorem pNarrow_top : tyNarrow = .arr (.base .unit) ∅ (.arr (.base .unit) (∅ ∪ .single .net)
    (.base .unit)) := rfl

theorem mNarrow_typed : HasType Mode.paper [] [tyNarrow] mNarrow (.base .unit)
    ((∅ ∪ ∅ ∪ ∅) ∪ ∅ ∪ (∅ ∪ .single .net)) :=
  .app (.app (.var rfl) .unit) .unit

theorem narrow_run :
    OSteps (.let_ pNarrow mNarrow) [.silent, .silent, .silent, .op 0] .unit := by
  refine .step (.letv (.lam _ _)) ?_
  refine .step (t' := .app (.lam (.base .unit) (.op 0 .unit)) .unit)
    (.ctx (F := .appL .unit) trivial (.beta .unit) (fun _ h => by cases h)) ?_
  refine .step (t' := .op 0 .unit) (.beta .unit) ?_
  exact .step (.op (o := 0) (show BaseVal .unit .unit from .unit)
    (show BaseVal .unit .unit from .unit)) (.refl _)

/-- The narrow reading is false: with `E = ∅`, the package's code type-checks and its export
    has top-level effect `∅`, yet the program performs the package's `Net`. -/
theorem narrow_reading_false :
    ∃ (P main : Tm) (τ₁ τ₂ : Ty) (ε₂ : Eff) (tr : List PAct) (t' : Tm),
      HasType Mode.paper [] [] P (.arr τ₁ ∅ τ₂) ∅ ∧ HasType Mode.paper [] [.arr τ₁ ∅ τ₂] main (.base .unit) ε₂ ∧
      (∀ o ∈ P.ops, o = 0) ∧ main.ops = [] ∧
      OSteps (.let_ P main) tr t' ∧ PAct.op 0 ∈ tr ∧ Sig.lbl 0 = .net :=
  ⟨pNarrow, mNarrow, _, _, _, _, _, pNarrow_typed, mNarrow_typed,
    fun o h => by simpa [pNarrow, Tm.ops] using h, rfl, narrow_run, by simp, by rfl⟩

end Narrow

end Drics
