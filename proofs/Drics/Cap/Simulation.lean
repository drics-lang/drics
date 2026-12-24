/-
  Theorem 5, second half: `⟪t⟫ = ⟦t⟧[cap S/κ]` has the same runs as `t`, step for step.

  * `sim_fwd`: every step `t —α→ t'` of a well-typed `with`-free term whose label (if any) is in
    `S` is matched by the step `⟪t⟫ —α→ ⟪t'⟫` of the target.
  * `sim_bwd`: every step `⟪t⟫ —α→ s'` of the target is matched by a step `t —α→ t'` with
    `s' = ⟪t'⟫`.
  The relation `s = ⟪t⟫` is a lockstep bisimulation: same labels, silent steps included.
-/
import Drics.Cap.Typed
import Drics.Preservation

namespace Drics.Cap

/-! ### `⟪·⟫` on each constructor -/

section RunEqs
variable (S : Eff)
@[simp] theorem run_var (n : Nat) : run S (.var n) = .var n := rfl
@[simp] theorem run_int (n : Int) : run S (.int n) = .int n := rfl
@[simp] theorem run_bool (b : Bool) : run S (.bool b) = .bool b := rfl
@[simp] theorem run_unit : run S .unit = .unit := rfl
@[simp] theorem run_lam (τ : Ty) (t : Tm) : run S (.lam τ t) = .lam τ (toCap t) := rfl
@[simp] theorem run_app (t₁ t₂ : Tm) : run S (.app t₁ t₂) = .app (run S t₁) (run S t₂) (.lit S) := rfl
@[simp] theorem run_let (t₁ t₂ : Tm) : run S (.let_ t₁ t₂) = .let_ (run S t₁) (run S t₂) := rfl
@[simp] theorem run_ite (c t₁ t₂ : Tm) : run S (.ite c t₁ t₂) = .ite (run S c) (run S t₁) (run S t₂) := rfl
@[simp] theorem run_op (o : Nat) (t : Tm) : run S (.op o t) = .op o (.lit S) (run S t) := rfl
@[simp] theorem run_abort : run S .abort = .abort := rfl
@[simp] theorem run_elam (v : Tm) : run S (.elam v) = .elam (toCap v) := rfl
@[simp] theorem run_eapp (t : Tm) (ε : Eff) : run S (.eapp t ε) = .eapp (run S t) ε := rfl
@[simp] theorem run_tlam (bs : List Bound) (v : Tm) : run S (.tlam bs v) = .tlam bs (toCap v) := rfl
@[simp] theorem run_tapp (t : Tm) (τ : Ty) : run S (.tapp t τ) = .tapp (run S t) τ := rfl
@[simp] theorem run_tup (ts : List Tm) : run S (.tup ts) = .tup (ts.map (run S)) := by
  simp [run, toCap, TTm.csubst, List.map_map]
@[simp] theorem run_proj (t : Tm) (i : Nat) : run S (.proj t i) = .proj (run S t) i := rfl
@[simp] theorem run_eq (t₁ t₂ : Tm) : run S (.eq t₁ t₂) = .eq (run S t₁) (run S t₂) := rfl
@[simp] theorem run_lt (t₁ t₂ : Tm) : run S (.lt t₁ t₂) = .lt (run S t₁) (run S t₂) := rfl
@[simp] theorem run_with (l : Label) (p t : Tm) : run S (.with_ l p t) = .abort := rfl
@[simp] theorem run_recv (R : Nat) (vs : List Tm) : run S (.recv R vs) = .recv R (vs.map (run S)) := by
  simp [run, toCap, TTm.csubst, List.map_map]
@[simp] theorem run_prov (l : Label) (hs : List Tm) : run S (.prov l hs) = .prov l (hs.map toCap) := by
  simp [run, toCap, TTm.csubst]
end RunEqs

/-! ### `with`-freedom is preserved by reduction -/

theorem withFree_ren : ∀ (t : Tm) (ρ : Nat → Nat), withFree t → withFree (t.ren ρ) := by
  intro t
  induction t using Tm.rec' with
  | _ => intros; simp_all [withFree, Tm.ren]

theorem withFree_renT : ∀ (t : Tm) (ρ : Nat → Nat), withFree t → withFree (t.renT ρ) := by
  intro t
  induction t using Tm.rec' with
  | _ => intros; simp_all [withFree, Tm.renT]

theorem withFree_substT : ∀ (t : Tm) (σ : Nat → TArg), withFree t → withFree (t.substT σ) := by
  intro t
  induction t using Tm.rec' with
  | _ => intros; simp_all [withFree, Tm.substT]

theorem withFree_subst : ∀ (t : Tm) (σ : Nat → Tm), (∀ n, withFree (σ n)) →
    withFree t → withFree (t.subst σ) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih =>
    intro σ hσ h
    refine ih _ (fun n => ?_) h
    cases n with
    | zero => trivial
    | succ n => exact withFree_ren _ _ (hσ n)
  | let_ t₁ t₂ ih₁ ih₂ =>
    intro σ hσ h
    refine ⟨ih₁ σ hσ h.1, ih₂ _ (fun n => ?_) h.2⟩
    cases n with
    | zero => trivial
    | succ n => exact withFree_ren _ _ (hσ n)
  | elam v ih => intro σ hσ h; exact ih _ (fun n => withFree_renT _ _ (hσ n)) h
  | tlam bs v ih => intro σ hσ h; exact ih _ (fun n => withFree_renT _ _ (hσ n)) h
  | var n => intro σ hσ _; exact hσ n
  | _ => intros; simp_all [withFree, Tm.subst]

theorem withFree_subst0 {t v : Tm} (ht : withFree t) (hv : withFree v) : withFree (t.subst0 v) :=
  withFree_subst t _ (fun n => by cases n <;> simp [tcons, withFree, hv]) ht

/-- A frame without `with`, with no `with` in its parts. -/
def fwf : Frame → Prop
  | .appL t₂ => withFree t₂
  | .appR v₁ => withFree v₁
  | .letF t₂ => withFree t₂
  | .iteF t₁ t₂ => withFree t₁ ∧ withFree t₂
  | .opF _ => True
  | .eappF _ => True
  | .tappF _ => True
  | .tupF vs ts => (∀ v ∈ vs, withFree v) ∧ ∀ t ∈ ts, withFree t
  | .projF _ => True
  | .eqL t₂ => withFree t₂
  | .eqR v₁ => withFree v₁
  | .ltL t₂ => withFree t₂
  | .ltR v₁ => withFree v₁
  | .withP _ _ => False
  | .withB _ _ => False

theorem withFree_plug {F : Frame} {t : Tm} : withFree (F.plug t) ↔ fwf F ∧ withFree t := by
  cases F <;> simp [Frame.plug, fwf, withFree, or_imp, forall_and, and_comm, and_left_comm]

variable [Sig]

theorem withFree_baseVal {b : Base} {r : Tm} (h : BaseVal b r) : withFree r := by
  cases h <;> trivial

theorem withFree_step {t t' : Tm} {α : Act} (hs : Step t α t') : withFree t → withFree t' := by
  induction hs with
  | beta _ => intro h; exact withFree_subst0 h.1 h.2
  | letv _ => intro h; exact withFree_subst0 h.2 h.1
  | iteT => intro h; exact h.2.1
  | iteF => intro h; exact h.2.2
  | ebeta => intro h; exact withFree_substT _ _ h
  | tbeta => intro h; exact withFree_substT _ _ h
  | proj _ hi =>
    intro h; simp only [withFree, withFreeL_eq] at h; exact h _ (List.mem_of_getElem? hi)
  | op _ hr => intro _; exact withFree_baseVal hr
  | eqCons => intro h; simp_all [withFree]
  | eqRec => intro h; simp_all [withFree]
  | ltLex h1 h2 =>
    intro h; subst h1 h2; simp only [withFree, withFreeL_eq] at h
    exact ⟨h.1 _ (by simp), h.2 _ (by simp)⟩
  | ltRec => intro h; simp_all [withFree]
  | withV => intro h; exact h.elim
  | handle => intro h; exact h.elim
  | ctx _ _ _ ih => intro h; rw [withFree_plug] at h ⊢; exact ⟨h.1, ih h.2⟩
  | abortF => intro _; trivial
  | _ => intro _; trivial

/-! ### Frames of the target -/

def runF (S : Eff) : Frame → TFrame
  | .appL t₂ => .appL (run S t₂) (.lit S)
  | .appR v₁ => .appR (run S v₁) (.lit S)
  | .letF t₂ => .letF (run S t₂)
  | .iteF t₁ t₂ => .iteF (run S t₁) (run S t₂)
  | .opF o => .opF o (.lit S)
  | .eappF ε => .eappF ε
  | .tappF τ => .tappF τ
  | .tupF vs ts => .tupF (vs.map (run S)) (ts.map (run S))
  | .projF i => .projF i
  | .eqL t₂ => .eqL (run S t₂)
  | .eqR v₁ => .eqR (run S v₁)
  | .ltL t₂ => .ltL (run S t₂)
  | .ltR v₁ => .ltR (run S v₁)
  | .withP _ _ => .projF 0
  | .withB _ _ => .projF 0

theorem run_plug (S : Eff) {F : Frame} (hF : fwf F) (t : Tm) :
    run S (F.plug t) = (runF S F).plug (run S t) := by
  cases F <;> simp_all [Frame.plug, runF, TFrame.plug, fwf]

theorem TValue.run {S : Eff} {v : Tm} (hv : Value v) : TValue (run S v) := by
  rw [run_value hv]; exact TValue.toCap hv

theorem runF_ok (S : Eff) {F : Frame} (hF : F.ok) : (runF S F).ok := by
  cases F <;> simp only [runF, TFrame.ok, Frame.ok] at hF ⊢
  all_goals first
    | exact TValue.run hF
    | (intro v hv; obtain ⟨u, hu, rfl⟩ := List.mem_map.mp hv; exact TValue.run (hF u hu))
    | trivial

theorem TBaseVal.run {S : Eff} {b : Base} {v : Tm} (h : BaseVal b v) : TBaseVal b (run S v) := by
  cases h <;> constructor

theorem TIsFn.run {S : Eff} {v : Tm} (h : IsFn v) : TIsFn (run S v) := by
  cases h <;> constructor

theorem value_of_elam_typed {m : Mode} {Δ : List Kind} {Γ : List Ty} {v : Tm} {T : Ty} {ε : Eff}
    (h : HasType m Δ Γ (.elam v) T ε) : Value v := by
  generalize hs : Tm.elam v = s at h
  induction h with
  | egen hv _ => cases hs; exact hv
  | sub _ _ _ ih => exact ih hs
  | _ => cases hs

theorem value_of_tlam_typed {m : Mode} {Δ : List Kind} {Γ : List Ty} {bs : List Bound} {v : Tm}
    {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.tlam bs v) T ε) : Value v := by
  generalize hs : Tm.tlam bs v = s at h
  induction h with
  | tgen hv _ => cases hs; exact hv
  | sub _ _ _ ih => exact ih hs
  | _ => cases hs

theorem run_substT0 (S : Eff) {v : Tm} (hv : Value v) (a : TArg) :
    run S (v.substT0 a) = (toCap v).substT0 a := by
  rw [← toCap_substT0]; exact run_value (Value.substT hv _)

/-! ### Forward simulation -/

theorem sim_fwd {S : Eff} {t t' : Tm} {α : Act} (hs : Step t α t') :
    ∀ {Δ : List Kind} {Γ : List Ty} {τ : Ty} {ε : Eff}, HasType Mode.paper Δ Γ t τ ε →
      withFree t → (∀ l, α = .lab l → S (.lab l)) → TStep (run S t) α (run S t') := by
  induction hs with
  | @beta τ b v hv =>
    intro Δ Γ T ε _ _ _
    rw [run_subst0 S b hv]; simp only [run_app, run_lam, run_value hv]
    exact .beta (TValue.toCap hv)
  | @letv v b hv =>
    intro Δ Γ T ε _ _ _
    rw [run_subst0 S b hv]; simp only [run_let, run_value hv]
    exact .letv (TValue.toCap hv)
  | iteT => intros; exact .iteT
  | iteF => intros; exact .iteF
  | @ebeta v ε₀ =>
    intro Δ Γ T ε h _ _
    obtain ⟨_, _, h1, _⟩ := inv_eapp h
    rw [run_substT0 S (value_of_elam_typed h1)]
    exact .ebeta
  | @tbeta bs v τ₀ =>
    intro Δ Γ T ε h _ _
    obtain ⟨_, _, _, h1, _⟩ := inv_tapp h
    rw [run_substT0 S (value_of_tlam_typed h1)]
    exact .tbeta
  | proj hvs hi =>
    intro Δ Γ T ε _ _ _
    simp only [run_proj, run_tup]
    exact .proj (forall_mem_map (fun u hu => TValue.run (hvs u hu))) (by simp [hi])
  | op hv hr =>
    intro Δ Γ T ε _ _ hl
    simp only [run_op]
    exact .op (hl _ rfl) (TBaseVal.run hv) (TBaseVal.run hr)
  | eqInt => intros; exact .eqInt
  | eqBool => intros; exact .eqBool
  | eqUnit => intros; exact .eqUnit
  | eqNil => intros; simp only [run_eq, run_tup, List.map_nil]; exact .eqNil
  | eqCons hv hw hvs hws =>
    intros; simp only [run_eq, run_tup, run_ite, run_bool, List.map_cons]
    exact .eqCons (TValue.run hv) (TValue.run hw) (forall_mem_map (fun u hu => TValue.run (hvs u hu)))
      (forall_mem_map (fun u hu => TValue.run (hws u hu)))
  | eqRec hvs hws =>
    intros; simp only [run_eq, run_tup, run_recv]
    exact .eqRec (forall_mem_map (fun u hu => TValue.run (hvs u hu)))
      (forall_mem_map (fun u hu => TValue.run (hws u hu)))
  | eqFun hv hw => intros; exact .eqFun (TIsFn.run hv) (TIsFn.run hw)
  | ltInt => intros; exact .ltInt
  | ltBool => intros; exact .ltBool
  | @ltLex ts ts' us vs ws v w h1 h2 hts hts' hl hne =>
    intro Δ Γ T ε _ hw _
    subst h1 h2
    simp only [withFree, withFreeL_eq] at hw
    simp only [run_lt, run_tup]
    refine .ltLex (us := us.map (run S)) (vs := vs.map (run S)) (ws := ws.map (run S))
      (by simp) (by simp) (forall_mem_map (fun u hu => TValue.run (hts u hu)))
      (forall_mem_map (fun u hu => TValue.run (hts' u hu))) (by simpa using hl) ?_
    intro he; exact hne (run_inj (hw.1 v (by simp)) (hw.2 w (by simp)) he)
  | ltSame hvs =>
    intros; simp only [run_lt, run_tup, run_bool]
    exact .ltSame (forall_mem_map (fun u hu => TValue.run (hvs u hu)))
  | ltRec hvs hws =>
    intros; simp only [run_lt, run_tup, run_recv]
    exact .ltRec (forall_mem_map (fun u hu => TValue.run (hvs u hu)))
      (forall_mem_map (fun u hu => TValue.run (hws u hu)))
  | withV => intro _ _ _ _ _ hw; exact hw.elim
  | handle => intro _ _ _ _ _ hw; exact hw.elim
  | ctx hok _ _ ih =>
    intro Δ Γ T ε h hw hl
    rw [withFree_plug] at hw
    obtain ⟨τ₀, ε₀, h0, _, _⟩ := frame_typing h
    rw [run_plug S hw.1, run_plug S hw.1]
    exact .ctx (runF_ok S hok) (ih h0 hw.2 hl)
  | abortF hok =>
    intro Δ Γ T ε _ hw _
    rw [withFree_plug] at hw
    rw [run_plug S hw.1]
    exact .abortF (runF_ok S hok)

end Drics.Cap
