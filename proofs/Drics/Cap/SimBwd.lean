/-
  Theorem 5: backward simulation. Every step of `⟪t⟫` comes from a step of `t`.
-/
import Drics.Cap.Simulation

namespace Drics.Cap

variable [Sig]

theorem map_run_inj {S : Eff} {l₁ l₂ : List Tm} (h₁ : ∀ t ∈ l₁, withFree t)
    (h₂ : ∀ t ∈ l₂, withFree t) (he : l₁.map (run S) = l₂.map (run S)) : l₁ = l₂ := by
  have e₁ : l₁ = (l₁.map (run S)).map TTm.er := by
    rw [List.map_map]; conv => lhs; rw [← List.map_id l₁]
    exact List.map_congr_left (fun t ht => (er_run S t (h₁ t ht)).symm)
  have e₂ : l₂ = (l₂.map (run S)).map TTm.er := by
    rw [List.map_map]; conv => lhs; rw [← List.map_id l₂]
    exact List.map_congr_left (fun t ht => (er_run S t (h₂ t ht)).symm)
  rw [e₁, e₂, he]

theorem baseVal_of_run {S : Eff} {b : Base} {t : Tm} (h : TBaseVal b (run S t)) : BaseVal b t := by
  generalize hr : run S t = r at h
  cases h <;> cases t <;> simp at hr <;> (try subst hr) <;> constructor

theorem tbaseVal_inv {S : Eff} {b : Base} {r : TTm} (h : TBaseVal b r) :
    ∃ r₀, BaseVal b r₀ ∧ r = run S r₀ := by
  cases h
  · exact ⟨.int _, .int _, rfl⟩
  · exact ⟨.bool _, .bool _, rfl⟩
  · exact ⟨.unit, .unit, rfl⟩

theorem isFn_of_run {S : Eff} {t : Tm} (h : TIsFn (run S t)) : IsFn t := by
  generalize hr : run S t = r at h
  cases h <;> cases t <;> simp at hr <;> constructor

theorem values_of_run {S : Eff} {ts : List Tm} (h : ∀ u ∈ ts.map (run S), TValue u) :
    ∀ u ∈ ts, Value u :=
  fun u hu => value_of_run (h _ (List.mem_map_of_mem hu))

theorem ok_of_runF {S : Eff} {F : Frame} (hF : fwf F) (h : (runF S F).ok) : F.ok := by
  cases F <;> simp only [runF, TFrame.ok, Frame.ok, fwf] at h hF ⊢
  all_goals first
    | exact hF.elim
    | exact value_of_run h
    | exact values_of_run h
    | trivial

theorem capt_of_fwf {F : Frame} (h : fwf F) (a : Atom) : ¬ F.capt a := by
  cases F <;> simp [Frame.capt, fwf] at h ⊢

theorem run_plug_inv {S : Eff} {t : Tm} {G : TFrame} {u : TTm} (heq : run S t = G.plug u)
    (hw : withFree t) : ∃ F t₀, t = F.plug t₀ ∧ fwf F ∧ runF S F = G ∧ run S t₀ = u := by
  cases G <;> cases t <;> simp [TFrame.plug] at heq
  case appL.app t₁ t₂ =>
    obtain ⟨h1, h2, rfl⟩ := heq
    exact ⟨.appL t₂, t₁, rfl, hw.2, by simp [runF, h2], h1⟩
  case appR.app t₁ t₂ =>
    obtain ⟨h1, h2, rfl⟩ := heq
    exact ⟨.appR t₁, t₂, rfl, hw.1, by simp [runF, h1], h2⟩
  case letF.let_ t₁ t₂ => exact ⟨.letF t₂, t₁, rfl, hw.2, by simp [runF, heq.2], heq.1⟩
  case iteF.ite c t₁ t₂ =>
    exact ⟨.iteF t₁ t₂, c, rfl, hw.2, by simp [runF, heq.2.1, heq.2.2], heq.1⟩
  case opF.op o t₀ => obtain ⟨rfl, rfl, h⟩ := heq; exact ⟨.opF _, t₀, rfl, trivial, rfl, h⟩
  case eappF.eapp t₀ ε => obtain ⟨h, rfl⟩ := heq; exact ⟨.eappF _, t₀, rfl, trivial, rfl, h⟩
  case tappF.tapp t₀ τ => obtain ⟨h, rfl⟩ := heq; exact ⟨.tappF _, t₀, rfl, trivial, rfl, h⟩
  case projF.proj t₀ i => obtain ⟨h, rfl⟩ := heq; exact ⟨.projF _, t₀, rfl, trivial, rfl, h⟩
  case eqL.eq t₁ t₂ => exact ⟨.eqL t₂, t₁, rfl, hw.2, by simp [runF, heq.2], heq.1⟩
  case eqR.eq t₁ t₂ => exact ⟨.eqR t₁, t₂, rfl, hw.1, by simp [runF, heq.1], heq.2⟩
  case ltL.lt t₁ t₂ => exact ⟨.ltL t₂, t₁, rfl, hw.2, by simp [runF, heq.2], heq.1⟩
  case ltR.lt t₁ t₂ => exact ⟨.ltR t₁, t₂, rfl, hw.1, by simp [runF, heq.1], heq.2⟩
  case tupF.tup vs ts ts₀ =>
    simp only [withFree, withFreeL_eq] at hw
    obtain ⟨l₁, l₂, rfl, rfl, h2⟩ := List.map_eq_append_iff.mp heq
    obtain ⟨c₀, l₃, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp h2
    exact ⟨.tupF l₁ l₃, c₀, rfl, ⟨fun v hv => hw v (by simp [hv]), fun v hv => hw v (by simp [hv])⟩,
      rfl, rfl⟩

theorem sim_bwd {S : Eff} {s s' : TTm} {α : Act} (hs : TStep s α s') :
    ∀ {t : Tm} {Δ : List Kind} {Γ : List Ty} {τ : Ty} {ε : Eff}, run S t = s →
      HasType Mode.paper Δ Γ t τ ε → withFree t → ∃ t', Step t α t' ∧ s' = run S t' := by
  induction hs with
  | @beta τ b v S' hv =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, rfl, rfl⟩ := heq
    cases t₁ <;> simp at h1
    obtain ⟨rfl, rfl⟩ := h1
    have hv' := value_of_run hv
    refine ⟨_, .beta hv', ?_⟩
    rw [run_subst0 S _ hv', run_value hv']
  | @letv v b hv =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    obtain ⟨rfl, rfl⟩ := heq
    have hv' := value_of_run hv
    refine ⟨_, .letv hv', ?_⟩
    rw [run_subst0 S _ hv', run_value hv']; rfl
  | iteT =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i c t₁ t₂
    obtain ⟨hc, rfl, rfl⟩ := heq
    cases c <;> simp at hc
    subst hc; exact ⟨_, .iteT, rfl⟩
  | iteF =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i c t₁ t₂
    obtain ⟨hc, rfl, rfl⟩ := heq
    cases c <;> simp at hc
    subst hc; exact ⟨_, .iteF, rfl⟩
  | @ebeta v ε₀ =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₀ ε₁
    obtain ⟨h1, rfl⟩ := heq
    cases t₀ <;> simp at h1
    subst h1
    obtain ⟨_, _, h2, _⟩ := inv_eapp h
    exact ⟨_, .ebeta, (run_substT0 S (value_of_elam_typed h2) _).symm⟩
  | @tbeta bs v τ₀ =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₀ τ₁
    obtain ⟨h1, rfl⟩ := heq
    cases t₀ <;> simp at h1
    obtain ⟨rfl, rfl⟩ := h1
    obtain ⟨_, _, _, h2, _⟩ := inv_tapp h
    exact ⟨_, .tbeta, (run_substT0 S (value_of_tlam_typed h2) _).symm⟩
  | @proj vs i v hvs hi =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₀ i'
    obtain ⟨h1, rfl⟩ := heq
    cases t₀ <;> simp at h1
    subst h1
    simp only [List.getElem?_map, Option.map_eq_some_iff] at hi
    obtain ⟨u, hu, rfl⟩ := hi
    exact ⟨u, .proj (values_of_run hvs) hu, rfl⟩
  | @op o S' v r hS hv hr =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    obtain ⟨rfl, rfl, rfl⟩ := heq
    obtain ⟨r₀, hr₀, rfl⟩ := tbaseVal_inv (S := S) hr
    exact ⟨r₀, .op (baseVal_of_run hv) hr₀, rfl⟩
  | eqInt =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    subst h1 h2; exact ⟨_, .eqInt, rfl⟩
  | eqBool =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    subst h1 h2; exact ⟨_, .eqBool, rfl⟩
  | eqUnit =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    exact ⟨_, .eqUnit, rfl⟩
  | eqNil =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    subst h1 h2; exact ⟨_, .eqNil, rfl⟩
  | @eqCons v w vs ws hv hw' hvs hws =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    obtain ⟨v₀, vs₀, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp h1
    obtain ⟨w₀, ws₀, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp h2
    exact ⟨_, .eqCons (value_of_run hv) (value_of_run hw') (values_of_run hvs) (values_of_run hws),
      by simp⟩
  | @eqRec R vs ws hvs hws =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    obtain ⟨rfl, rfl⟩ := h1
    obtain ⟨h2, rfl⟩ := h2
    subst h2
    exact ⟨_, .eqRec (values_of_run hvs) (values_of_run hws), by simp⟩
  | eqFun hv hw' =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    obtain ⟨rfl, rfl⟩ := heq
    exact ⟨_, .eqFun (isFn_of_run hv) (isFn_of_run hw'), rfl⟩
  | ltInt =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    subst h1 h2; exact ⟨_, .ltInt, rfl⟩
  | ltBool =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    subst h1 h2; exact ⟨_, .ltBool, rfl⟩
  | @ltLex ts ts' us vs ws v w e1 e2 hts hts' hl hne =>
    intro t Δ Γ T ε heq h hw
    subst e1 e2
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    rename_i l₁ l₂
    simp only [withFree, withFreeL_eq] at hw
    obtain ⟨a₁, b₁, rfl, ha₁, hb₁⟩ := List.map_eq_append_iff.mp h1
    obtain ⟨v₀, vs₀, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp hb₁
    obtain ⟨a₂, b₂, rfl, ha₂, hb₂⟩ := List.map_eq_append_iff.mp h2
    obtain ⟨w₀, ws₀, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp hb₂
    subst ha₁
    have ha : a₁ = a₂ := map_run_inj (fun t ht => hw.1 t (by simp [ht]))
      (fun t ht => hw.2 t (by simp [ht])) ha₂.symm
    subst ha
    refine ⟨_, .ltLex rfl rfl (values_of_run (by simpa using hts)) (values_of_run (by simpa using hts'))
      (by simpa using hl) (fun he => hne (by rw [he])), rfl⟩
  | @ltSame vs hvs =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    rename_i l₁ l₂
    simp only [withFree, withFreeL_eq] at hw
    have := map_run_inj (S := S) hw.1 hw.2 (h1.trans h2.symm)
    subst this h1
    exact ⟨_, .ltSame (values_of_run hvs), rfl⟩
  | @ltRec R vs ws hvs hws =>
    intro t Δ Γ T ε heq h hw
    cases t <;> simp at heq
    rename_i t₁ t₂
    obtain ⟨h1, h2⟩ := heq
    cases t₁ <;> simp at h1; cases t₂ <;> simp at h2
    obtain ⟨rfl, rfl⟩ := h1
    obtain ⟨h2, rfl⟩ := h2
    subst h2
    exact ⟨_, .ltRec (values_of_run hvs) (values_of_run hws), by simp⟩
  | ctx hok _ ih =>
    intro t Δ Γ T ε heq h hw
    obtain ⟨F, t₀, rfl, hF, rfl, rfl⟩ := run_plug_inv heq hw
    obtain ⟨τ₀, ε₀, h0, _, _⟩ := frame_typing h
    obtain ⟨t₀', hs', rfl⟩ := ih rfl h0 (withFree_plug.mp hw).2
    exact ⟨_, .ctx (ok_of_runF hF hok) hs' (fun l _ => capt_of_fwf hF _), (run_plug S hF _).symm⟩
  | abortF hok =>
    intro t Δ Γ T ε heq h hw
    obtain ⟨F, t₀, rfl, hF, rfl, h0⟩ := run_plug_inv heq hw
    have hw0 := (withFree_plug.mp hw).2
    cases t₀ <;> simp at h0
    · exact ⟨_, .abortF (ok_of_runF hF hok), rfl⟩
    · exact hw0.elim

end Drics.Cap
