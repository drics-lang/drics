/-
  Theorem 5 (Capability elaboration) of docs/CORE_CALCULUS.md, Section 4, as amended by C2(a)
  (approved by Hardik, December 23, 2026: Theorem 5 excludes `with`). FINDINGS.md F-15, F-18.

  ## Statement proved (`theorem5_capability_elaboration`, end of this file)

  For every closed program `t` **without `with`** with `∅; ∅ ⊢ t : τ ! ε` (`Mode.paper`):
  1. `⟦t⟧` is well typed in the target calculus, `∅; ∅; κ : Cap ε ⊢ ⟦t⟧ : τ`: its only authority
     is the capability parameter `κ` of the program, of type `Cap ε`;
  2. `⟦t⟧` contains no capability value (a program cannot forge one);
  3. same traces: every run `t —tr→* t'` is matched by the run `⟪t⟫ —tr→* ⟪t'⟫` of the program
     given its root capability, `⟪t⟫ = ⟦t⟧[cap ε/κ]`, with the same trace (silent steps
     included), and every run `⟪t⟫ —tr→* s'` comes from a run `t —tr→* t'` with `s' = ⟪t'⟫`;
     so the two have exactly the same set of traces;
  4. every label performed by `⟪t⟫` is in `ε`, because a primitive needs a capability value for
     its label and the root capability is the only one (`no_ambient_authority`).

  ## Strategy (the definitions are new; CORE_CALCULUS.md Section 4, deferral note item (1))

  * **Target calculus** (`Drics/Cap/Syntax.lean`, `Semantics.lean`, `Typing.lean`): the core
    without `with`, where `λx:τ. t` also binds a capability parameter `κ`, every call
    `t₁ t₂ c` passes a capability expression `c`, and every primitive `op_o(c, t)` takes one.
    `c` is `κ` or a capability value `cap S`. Reduction: `(λx. λκ. t) v (cap S) —→
    t[cap S/κ][v/x]`, and `op_o(cap S, v) —lbl o→ r` **only if `lbl o ∈ S`**. Typing
    `Δ; Γ; κ : Cap K ⊢ t : τ` has no effect: `op_o(κ, t)` needs `lbl o ∈ K`, a call of a
    function of type `τ₁ → Cap ε → τ₂` (the core's `τ₁ →ε τ₂`, read with its effect as the type
    of the capability parameter) needs `ε ⊆ K`, and no rule types `cap S`.
  * **Translation** (`Drics/Cap/Translate.lean`): `⟦λx:τ. t⟧ = λx:τ. λκ. ⟦t⟧`,
    `⟦t₁ t₂⟧ = ⟦t₁⟧ ⟦t₂⟧ κ`, `⟦op_o(t)⟧ = op_o(κ, ⟦t⟧)`, homomorphic elsewhere; types unchanged.
    So "each `uses ℓ` becomes an extra parameter": the latent effect `ε` of `τ →ε τ'` becomes the
    parameter `κ : Cap ε`, which bundles one `Cap ℓ` per `ℓ ∈ ε` (and is abstract for an effect
    variable, so `Λe` and `t [ε]` need no change).
  * **Typing** (`Drics/Cap/Typed.lean`, `toCap_typed`): by induction on the source derivation,
    `Δ; Γ ⊢ t : τ ! ε` gives `Δ; Γ; κ : Cap K ⊢ ⟦t⟧ : τ` for every `K ⊇ ε`.
  * **Simulation** (`Drics/Cap/Simulation.lean`, `SimBwd.lean`): `s = ⟪t⟫` is a lockstep
    bisimulation between well-typed `with`-free source terms and target terms. Lemmas: `⟦·⟧`
    commutes with term and type substitution; `⟪·⟫` of a value is `⟦·⟧` of it (a value needs no
    capability); `⟪·⟫` commutes with evaluation frames; erasing capabilities inverts `⟦·⟧`, so
    `⟪·⟫` is injective (for `<` on tuples). The forward direction needs each label in `S`;
    with `S = ε` that is Theorem 3 (`step_label_in_effect`). Typing is used only to know that
    the body of a `Λ` is a value (the value restriction of (EGen) and (TGen)).
  * **No ambient authority** (`Drics/Cap/Authority.lean`): an invariant on capability values,
    preserved by reduction, without typing.

  ## Why `with` is excluded: the counterexample (F-15)

  The term is

      (Λe. λf : Unit →e Unit. with Io = fake in f ()) [{Io}] (λ_. op_Io ())

  where `fake` handles `Io` silently. With the dynamic `with` of B3, the `op_Io` inside the
  callback is handled by `fake`, so **no run performs `Io`** (`t5_all_runs_silent`).

  A translation that "turns each `uses ℓ` into an extra parameter of type `Cap ℓ`" and in which
  "`op_ℓ` requires a `Cap ℓ` value" must give the callback `λ_. op_Io ()`, written outside the
  `with`, the caller's real `Cap Io`: the callback is typed `Unit →{Io} Unit` in the caller's
  scope, and the generic function cannot see that `e = {Io}`, so it cannot pass its own
  `fake` capability for `e`. So `⟦t⟧` performs `Io` (`callback_performs_io` is the callback's
  run on its own), and the traces differ.
-/
import Drics.Termination
import Drics.EffectSafety
import Drics.Cap.Authority

namespace Drics

section T5

/-- Two primitives: `0 : Unit → Unit` with label `Io` and `1 : Unit → Unit` with label `Net`
    (any second label would do; a provider must cover every primitive of its label). -/
@[instance_reducible] def sig5 : Sig where
  lbl := fun o => if o = 0 then .io else .net
  tin := fun _ => .unit
  tout := fun _ => .unit
  decl := fun _ => none
  lbl_visible := fun o => by by_cases h : o = 0 <;> simp [h, Label.visible]

attribute [local instance] sig5

/-- The fake `Io` provider: its one operation returns `()`. -/
def fakeH : Tm := .lam (.base .unit) .unit
def fake : Tm := .prov .io [fakeH]
/-- `with Io = fake in f ()`, with `f` as de Bruijn index 0. -/
def body5 : Tm := .with_ .io fake (.app (.var 0) .unit)
def tyF : Ty := .arr (.base .unit) (Eff.evar 0) (.base .unit)
def gen5 : Tm := .elam (.lam tyF body5)
/-- The callback `λ_. op_Io ()`. -/
def arg5 : Tm := .lam (.base .unit) (.op 0 .unit)
def t5 : Tm := .app (.eapp gen5 (.single .io)) arg5

theorem lbl5_zero : Sig.lbl 0 = .io := rfl
theorem lbl5 (o : Nat) (h : Sig.lbl o = .io) : o = 0 := by
  by_cases hne : o = 0
  · exact hne
  · have : Sig.lbl o = .net := by show (if o = 0 then Label.io else Label.net) = .net; simp [hne]
    rw [this] at h; cases h

theorem fake_typed {Δ : List Kind} {Γ : List Ty} :
    HasType Mode.paper Δ Γ fake (.prov .io ∅) ∅ := by
  refine .prov ?_ ?_ ?_
  · intro o ho; cases lbl5 o ho; exact ⟨_, rfl⟩
  · intro o h ho hh; cases lbl5 o ho; cases hh; exact .lam _ _
  · intro o h ho hh; cases lbl5 o ho; cases hh
    exact (HasType.lam (ε := ∅) .unit : HasType Mode.paper Δ Γ fakeH _ ∅)

/-- The source program is well typed (its effect is `{Io}` up to the form of the set). -/
theorem t5_typed : ∃ ε, HasType Mode.paper [] [] t5 (.base .unit) ε ∧ ε (.lab .io) := by
  have hb : HasType Mode.paper [.eff] [tyF] body5 (.base .unit)
      ((∅ ∪ ∅ ∪ Eff.evar 0).diff .io ∪ ∅ ∪ ∅) :=
    .with_ fake_typed (.app (.var rfl) .unit) (fun _ => trivial)
  have hg : HasType Mode.paper [] [] gen5
      (.eall (.arr tyF ((∅ ∪ ∅ ∪ Eff.evar 0).diff .io ∪ ∅ ∪ ∅) (.base .unit))) ∅ :=
    .egen (.lam _ _) (.lam hb)
  have he := HasType.einst (ε := .single .io) hg
  have ha : HasType Mode.paper [] [] arg5 (tyF.subst (cons0 (.eff (.single .io)))) ∅ := by
    refine .sub (.lam (.op (o := 0) .unit)) (fun _ h => h) (.arr (.refl _) (fun _ => rfl) (.refl _) ?_)
    intro a ha
    simp only [Eff.mem_union, Eff.mem_single] at ha
    rcases ha with ha | ha
    · exact ha.elim
    · subst ha; simp [Ty.subst, Eff.evar_subst, cons0, TArg.toEff, lbl5_zero]
      exact Or.inr ⟨0, rfl, rfl⟩
  refine ⟨_, .app he ha, ?_⟩
  simp [Ty.subst, Eff.evar_subst, cons0, TArg.toEff, Eff.mem_diff]
  exact ⟨0, rfl, rfl⟩

/-! ### Every run of `t5` is silent -/

theorem calls_not_value {t : Tm} {o : Nat} {v k : Tm} (hc : Calls t o v k) : ¬ Value t := by
  induction hc with
  | here _ => intro h; cases h
  | @frame F t o v k hok _ _ ih =>
    intro hv
    cases F <;> simp [Frame.plug] at hv
    case tupF vs ts => exact ih (hv t (by simp))

theorem calls_plug {F : Frame} {t : Tm} {o : Nat} {v k : Tm} (hF : F.ok) (ht : ¬ Value t)
    (hc : Calls (F.plug t) o v k) : ∃ k', Calls t o v k' ∧ ¬ F.capt (.lab (Sig.lbl o)) := by
  generalize hp : F.plug t = s at hc
  cases hc with
  | here hv =>
    cases F <;> simp [Frame.plug] at hp
    obtain ⟨rfl, rfl⟩ := hp; exact (ht hv.value).elim
  | @frame G u o v k hG hcap hc' =>
    obtain ⟨rfl, rfl⟩ := plug_inj hF hG ht (calls_not_value hc') hp
    exact ⟨_, hc', hcap⟩

theorem calls_cases {t : Tm} {o : Nat} {v k : Tm} (hc : Calls t o v k) :
    (t = .op o v ∧ k = .var 0 ∧ BaseVal (Sig.tin o) v) ∨
    ∃ (F : Frame) (u k' : Tm), F.ok ∧ ¬ F.capt (.lab (Sig.lbl o)) ∧ Calls u o v k' ∧ t = F.plug u := by
  cases hc with
  | here hv => exact Or.inl ⟨rfl, rfl, hv⟩
  | frame hok hcap hc' => exact Or.inr ⟨_, _, _, hok, hcap, hc', rfl⟩

theorem calls_app_vals {f w : Tm} {o : Nat} {v k : Tm} (hf : Value f) (hw : Value w) :
    ¬ Calls (.app f w) o v k := by
  intro hc
  rcases calls_cases hc with ⟨h, _⟩ | ⟨F, u, k', _, _, hc', hp⟩
  · cases h
  · cases F <;> simp [Frame.plug] at hp
    · exact calls_not_value hc' (hp.1 ▸ hf)
    · exact calls_not_value hc' (hp.2 ▸ hw)

theorem calls_with_io {X : Tm} {o : Nat} {v k : Tm} (hX : ∀ o v k, Calls X o v k → o = 0) :
    ¬ Calls (.with_ .io fake X) o v k := by
  intro hc
  rcases calls_cases hc with ⟨h, _⟩ | ⟨F, u, k', _, hcap, hc', hp⟩
  · cases h
  · cases F <;> simp [Frame.plug] at hp
    · obtain ⟨rfl, rfl, rfl⟩ := hp; exact calls_not_value hc' (.prov _ _)
    · obtain ⟨rfl, rfl, rfl⟩ := hp
      cases hX _ _ _ hc'
      exact hcap rfl

theorem calls_op_unit {o' o : Nat} {v k : Tm} (hc : Calls (.op o' .unit) o v k) :
    o = o' ∧ v = .unit ∧ k = .var 0 := by
  rcases calls_cases hc with ⟨h, hk, _⟩ | ⟨F, u, k', _, _, hc', hp⟩
  · cases h; exact ⟨rfl, rfl, hk⟩
  · exfalso; cases F <;> simp [Frame.plug] at hp
    obtain ⟨rfl, rfl⟩ := hp; exact calls_not_value hc' .unit

theorem step_op_lab {o : Nat} {v s : Tm} {α : Act} (hv : Value v) (hs : Step (.op o v) α s) :
    α = .lab (Sig.lbl o) := by
  generalize hp : Tm.op o v = s0 at hs
  cases hs with
  | op _ _ => simp at hp; obtain ⟨rfl, rfl⟩ := hp; rfl
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    exact hp.2 ▸ hv
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    exact not_value_abort (hp.2 ▸ hv)
  | _ => simp at hp

theorem silent_of_no_calls {t t' : Tm} {α : Act} (hs : Step t α t')
    (h : ∀ o v k, ¬ Calls t o v k) : α = .silent := by
  cases α with
  | silent => rfl
  | lab l => obtain ⟨o, v, k, hc, _⟩ := step_lab_calls hs rfl; exact (h o v k hc).elim

def fake' : Tm := fake.ren Nat.succ
theorem fake'_eq : fake' = fake := rfl

/-- The terms a run of `t5` passes through. -/
inductive Reach5 : Tm → Prop where
  | s0 : Reach5 t5
  | s1 : Reach5 (.app ((Tm.lam tyF body5).substT0 (.eff (.single .io))) arg5)
  | s2 : Reach5 (.with_ .io fake (.app arg5 .unit))
  | s3 : Reach5 (.with_ .io fake (.op 0 .unit))
  | s4 : Reach5 (.let_ (.app fakeH .unit) (.with_ .io fake' (.var 0)))
  | s5 : Reach5 (.let_ .unit (.with_ .io fake' (.var 0)))
  | s6 : Reach5 (.with_ .io fake .unit)
  | s7 : Reach5 .unit

theorem reach5_step {s s' : Tm} {α : Act} (hr : Reach5 s) (hs : Step s α s') :
    α = .silent ∧ Reach5 s' := by
  cases hr with
  | s0 =>
    have hα : α = .silent := silent_of_no_calls hs (fun o v k hc => by
      obtain ⟨k', hc', _⟩ := calls_plug (F := .appL arg5) trivial (fun h => by cases h) hc
      rcases calls_cases hc' with ⟨h, _⟩ | ⟨F, u, k'', _, _, hc'', hp⟩
      · cases h
      · cases F <;> simp [Frame.plug] at hp
        obtain ⟨rfl, rfl⟩ := hp; exact calls_not_value hc'' (.elam _))
    refine ⟨hα, ?_⟩
    rcases step_frame_inv (F := .appL arg5) trivial (fun h => by cases h) (fun _ _ h => by cases h) hs with
      ⟨t', h1, rfl⟩ | ⟨h, _⟩
    · obtain ⟨u, hu, rfl⟩ := step_eapp_val (.elam _) h1
      cases hu; exact .s1
    · cases h
  | s1 =>
    obtain ⟨τ, hτ⟩ : ∃ τ, (Tm.lam tyF body5).substT0 (.eff (.single .io)) = .lam τ body5 := ⟨_, rfl⟩
    rw [hτ] at hs
    refine ⟨silent_of_no_calls hs (fun o v k => calls_app_vals (.lam _ _) (.lam _ _)), ?_⟩
    obtain ⟨τ', b, h1, rfl⟩ := step_app_val (.lam _ _) (.lam _ _) hs
    cases h1
    have e : body5.subst0 arg5 = .with_ .io fake (.app arg5 .unit) := rfl
    show Reach5 (body5.subst0 arg5); rw [e]; exact .s2
  | s2 =>
    have hX : ∀ o v k, Calls (Tm.app arg5 .unit) o v k → o = 0 :=
      fun o v k hc => (calls_app_vals (.lam _ _) .unit hc).elim
    refine ⟨silent_of_no_calls hs (fun o v k => calls_with_io hX), ?_⟩
    rcases step_with_inv (.prov _ _) hs with ⟨t', h1, _, rfl⟩ | ⟨h, _⟩ | ⟨h, _⟩ |
      ⟨_, _, _, _, _, _, _, _, hc, _, _⟩
    · obtain ⟨τ', b, h2, rfl⟩ := step_app_val (.lam _ _) .unit h1
      cases h2
      have e : (Tm.op 0 .unit).subst0 .unit = .op 0 .unit := rfl
      show Reach5 (.with_ .io fake ((Tm.op 0 .unit).subst0 .unit)); rw [e]; exact .s3
    · cases h
    · cases h
    · exact (calls_app_vals (.lam _ _) .unit hc).elim
  | s3 =>
    have hX : ∀ o v k, Calls (Tm.op 0 .unit) o v k → o = 0 :=
      fun o v k hc => (calls_op_unit hc).1
    refine ⟨silent_of_no_calls hs (fun o v k => calls_with_io hX), ?_⟩
    rcases step_with_inv (.prov _ _) hs with ⟨t', h1, hne, rfl⟩ | ⟨h, _⟩ | ⟨h, _⟩ |
      ⟨l', hs', o, f, v, k, hp, hf, hc, hl, rfl⟩
    · exact (hne _ (step_op_lab .unit h1) rfl).elim
    · cases h
    · cases h
    · cases hp
      obtain ⟨rfl, rfl, rfl⟩ := calls_op_unit hc
      cases hf
      exact .s4
  | s4 =>
    refine ⟨silent_of_no_calls hs (fun o v k hc => by
      obtain ⟨k', hc', _⟩ := calls_plug (F := .letF _) trivial (fun h => by cases h) hc
      exact calls_app_vals (.lam _ _) .unit hc'), ?_⟩
    rcases step_frame_inv (F := .letF _) trivial (fun h => by cases h) (fun _ _ h => by cases h)
      hs with ⟨t', h1, rfl⟩ | ⟨h, _⟩
    · obtain ⟨τ', b, h2, rfl⟩ := step_app_val (.lam _ _) .unit h1
      cases h2; exact .s5
    · cases h
  | s5 =>
    refine ⟨silent_of_no_calls hs (fun o v k hc => by
      rcases calls_cases hc with ⟨h, _⟩ | ⟨F, u, k', _, _, hc', hp⟩
      · cases h
      · cases F <;> simp [Frame.plug] at hp
        obtain ⟨rfl, rfl⟩ := hp; exact calls_not_value hc' .unit), ?_⟩
    rw [step_let_val .unit hs]; exact .s6
  | s6 =>
    have hX : ∀ o v k, Calls Tm.unit o v k → o = 0 :=
      fun o v k hc => (calls_not_value hc .unit).elim
    refine ⟨silent_of_no_calls hs (fun o v k => calls_with_io hX), ?_⟩
    rcases step_with_inv (.prov _ _) hs with ⟨t', h1, _, rfl⟩ | ⟨h, _⟩ | ⟨_, rfl⟩ |
      ⟨_, _, _, _, _, _, _, _, hc, _, _⟩
    · exact (value_no_step h1 .unit).elim
    · cases h
    · exact .s7
    · exact (calls_not_value hc .unit).elim
  | s7 => exact (value_no_step hs .unit).elim

/-- **No run of the source program performs `Io`** (nor any other label). -/
theorem t5_all_runs_silent {tr : List Act} {t' : Tm} (h : Steps t5 tr t') :
    ∀ a ∈ tr, a = .silent := by
  have : ∀ s, Reach5 s → ∀ tr t', Steps s tr t' → ∀ a ∈ tr, a = .silent := by
    intro s hr tr t' h
    induction h with
    | refl => simp
    | step h1 _ ih =>
      obtain ⟨hα, hr'⟩ := reach5_step hr h1
      intro a ha
      simp only [List.mem_cons] at ha
      rcases ha with rfl | ha
      · exact hα
      · exact ih hr' a ha
  exact this _ .s0 _ _ h

/-- The callback, run outside the `with` (as capability passing runs it, with the caller's
    `Cap Io`), performs `Io`. -/
theorem callback_performs_io : Steps (.app arg5 .unit) [.silent, .lab .io] .unit :=
  .step (.beta .unit) (.step (.op (o := 0) (show BaseVal .unit .unit from .unit)
    (show BaseVal .unit .unit from .unit)) (.refl _))

end T5

/-! ## Theorem 5 for programs without `with` (Amendment C2(a)) -/

namespace Cap

variable [Sig]

/-- Every run of a well-typed `with`-free term is a run of `⟪t⟫`, given a root capability `S`
    for the labels of its effect. -/
theorem sim_fwd_steps {S : Eff} {t t' : Tm} {tr : List Act} (hs : Steps t tr t') :
    ∀ {Δ : List Kind} {Γ : List Ty} {τ : Ty} {ε : Eff}, HasType Mode.paper Δ Γ t τ ε →
      withFree t → (∀ l, ε (.lab l) → S (.lab l)) → TSteps (run S t) tr (run S t') := by
  induction hs with
  | refl => intros; exact .refl _
  | step h1 _ ih =>
    intro Δ Γ τ ε h hw hS
    exact .step (sim_fwd h1 h hw (fun l hl => hS l (step_label_in_effect h1 hl h)))
      (ih (preservation h1 h) (withFree_step h1 hw) hS)

/-- Every run of `⟪t⟫` comes from a run of `t`. -/
theorem sim_bwd_steps {S : Eff} {s s' : TTm} {tr : List Act} (hs : TSteps s tr s') :
    ∀ {t : Tm} {Δ : List Kind} {Γ : List Ty} {τ : Ty} {ε : Eff}, run S t = s →
      HasType Mode.paper Δ Γ t τ ε → withFree t → ∃ t', Steps t tr t' ∧ s' = run S t' := by
  induction hs with
  | refl => intro t _ _ _ _ heq _ _; exact ⟨t, .refl _, heq.symm⟩
  | step h1 _ ih =>
    intro t Δ Γ τ ε heq h hw
    obtain ⟨t₁, hs₁, rfl⟩ := sim_bwd h1 heq h hw
    obtain ⟨t', hs', rfl⟩ := ih rfl (preservation hs₁ h) (withFree_step hs₁ hw)
    exact ⟨t', .step hs₁ hs', rfl⟩

end Cap

section Theorem5
variable [Sig]

open Cap in
/-- **Theorem 5 (Capability elaboration), as amended by C2(a).** For a closed program `t`
    without `with`, with `∅; ∅ ⊢ t : τ ! ε`:
    1. `⟦t⟧` is well typed in the target calculus, whose only authority is the program's
       capability parameter `κ : Cap ε`;
    2. `⟦t⟧` contains no capability value;
    3. given its root capability `cap ε`, `⟪t⟫ = ⟦t⟧[cap ε/κ]` has the same runs as `t`, step
       for step (same traces, silent steps included, and final states related by `⟪·⟫`);
    4. every label performed by `⟪t⟫` is in `ε`, granted by its root capability. -/
theorem theorem5_capability_elaboration {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType Mode.paper [] [] t τ ε) (hw : withFree t) :
    TType [] [] ε (toCap t) τ ∧
    (∀ A, capsLe A (toCap t)) ∧
    (∀ tr t', Steps t tr t' → TSteps (run ε t) tr (run ε t')) ∧
    (∀ tr s', TSteps (run ε t) tr s' → ∃ t', Steps t tr t' ∧ s' = run ε t') ∧
    (∀ tr s', TSteps (run ε t) tr s' → ∀ l, Act.lab l ∈ tr → ε (.lab l)) :=
  ⟨toCap_typed h hw ε (Eff.Subset.refl _),
   fun A => toCap_capsLe A t,
   fun _ _ hs => sim_fwd_steps hs h hw (fun _ hl => hl),
   fun _ _ hs => sim_bwd_steps hs rfl h hw,
   fun _ _ hs => no_ambient_authority hs (run_capsLe ε t)⟩

open Cap in
/-- "`⟦t⟧` has the same traces as `t`": the set of traces of `t` and of `⟪t⟫` are equal. -/
theorem theorem5_same_traces {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType Mode.paper [] [] t τ ε) (hw : withFree t) (tr : List Act) :
    (∃ t', Steps t tr t') ↔ (∃ s', TSteps (run ε t) tr s') := by
  obtain ⟨_, _, hf, hb, _⟩ := theorem5_capability_elaboration h hw
  constructor
  · rintro ⟨t', hs⟩; exact ⟨_, hf tr t' hs⟩
  · rintro ⟨s', hs⟩; obtain ⟨t', hs', _⟩ := hb tr s' hs; exact ⟨t', hs'⟩

end Theorem5

end Drics
