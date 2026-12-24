/-
  The bridge for Theorem 6: every run of the model (`Drics.OSteps`, which records the
  primitive each step performs) from the erasure of a coloured term is matched by a run of the
  coloured semantics with the same primitives. So the coloured effect system speaks about every
  run of the model.
-/
import Drics.Col.EffectSafety
import Drics.Sandbox

namespace Drics.Col

variable [Sig] [Coloring]

def PAct.col : Drics.PAct → Act
  | .silent => .silent
  | .op o => .op o

def Frame.er : Frame → Drics.Frame
  | .appL t₂ => .appL t₂.er
  | .appR v₁ => .appR v₁.er
  | .letF t₂ => .letF t₂.er
  | .iteF t₁ t₂ => .iteF t₁.er t₂.er
  | .opF o => .opF o
  | .eappF ε => .eappF ε.er
  | .tappF τ => .tappF τ.er
  | .tupF vs ts => .tupF (vs.map Tm.er) (ts.map Tm.er)
  | .projF i => .projF i
  | .eqL t₂ => .eqL t₂.er
  | .eqR v₁ => .eqR v₁.er
  | .ltL t₂ => .ltL t₂.er
  | .ltR v₁ => .ltR v₁.er
  | .withP l t => .withP l t.er
  | .withB l v => .withB l v.er

theorem Frame.plug_er (F : Frame) (t : Tm) : (F.plug t).er = F.er.plug t.er := by
  cases F <;> simp [Frame.plug, Frame.er, Tm.er, Drics.Frame.plug]

theorem Frame.ren_er (F : Frame) (ρ : Nat → Nat) : (F.ren ρ).er = F.er.ren ρ := by
  cases F <;> simp [Frame.ren, Frame.er, Drics.Frame.ren, Tm.er_ren, upRen_er]

theorem Frame.ok_of_er {F : Frame} (h : F.er.ok) : F.ok := by
  cases F <;> simp only [Frame.er, Drics.Frame.ok, Frame.ok] at h ⊢
  all_goals first
    | exact Value.of_er h
    | (intro v hv; exact Value.of_er (h _ (List.mem_map_of_mem hv)))
    | trivial

theorem Frame.capt_er (F : Frame) (l : Label) (c : Bool) :
    F.er.capt (.lab l) ↔ F.capt (.lab l c) := by
  cases F <;> simp [Frame.er, Frame.capt, Drics.Frame.capt]

theorem plug_er_inv {F : Drics.Frame} {t : Drics.Tm} {c : Tm} (h : c.er = F.plug t) :
    ∃ (F' : Frame) (c₀ : Tm), c = F'.plug c₀ ∧ F'.er = F ∧ c₀.er = t := by
  cases F <;> simp only [Drics.Frame.plug] at h <;> cases c <;> simp [Tm.er] at h
  case appL.app c₁ c₂ => exact ⟨.appL c₂, c₁, rfl, by simp [Frame.er, h.2], h.1⟩
  case appR.app c₁ c₂ => exact ⟨.appR c₁, c₂, rfl, by simp [Frame.er, h.1], h.2⟩
  case letF.let_ c₁ c₂ => exact ⟨.letF c₂, c₁, rfl, by simp [Frame.er, h.2], h.1⟩
  case iteF.ite c₀ c₁ c₂ => exact ⟨.iteF c₁ c₂, c₀, rfl, by simp [Frame.er, h.2.1, h.2.2], h.1⟩
  case opF.op o c₁ => obtain ⟨rfl, h⟩ := h; exact ⟨.opF _, c₁, rfl, rfl, h⟩
  case eappF.eapp c₁ ε => exact ⟨.eappF ε, c₁, rfl, by simp [Frame.er, h.2], h.1⟩
  case tappF.tapp c₁ τ => exact ⟨.tappF τ, c₁, rfl, by simp [Frame.er, h.2], h.1⟩
  case projF.proj c₁ i => obtain ⟨h, rfl⟩ := h; exact ⟨.projF _, c₁, rfl, rfl, h⟩
  case eqL.eq c₁ c₂ => exact ⟨.eqL c₂, c₁, rfl, by simp [Frame.er, h.2], h.1⟩
  case eqR.eq c₁ c₂ => exact ⟨.eqR c₁, c₂, rfl, by simp [Frame.er, h.1], h.2⟩
  case ltL.lt c₁ c₂ => exact ⟨.ltL c₂, c₁, rfl, by simp [Frame.er, h.2], h.1⟩
  case ltR.lt c₁ c₂ => exact ⟨.ltR c₁, c₂, rfl, by simp [Frame.er, h.1], h.2⟩
  case withP.with_ l c₁ c₂ =>
    obtain ⟨rfl, h1, h2⟩ := h; exact ⟨.withP _ c₂, c₁, rfl, by simp [Frame.er, h2], h1⟩
  case withB.with_ l c₁ c₂ =>
    obtain ⟨rfl, h1, h2⟩ := h; exact ⟨.withB _ c₁, c₂, rfl, by simp [Frame.er, h1], h2⟩
  case tupF.tup vs ts cs =>
    obtain ⟨l₁, l₂, rfl, rfl, h2⟩ := List.map_eq_append_iff.mp h
    obtain ⟨c₀, l₃, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp h2
    exact ⟨.tupF l₁ l₃, c₀, rfl, rfl, rfl⟩

theorem baseVal_of_er {b : Base} : ∀ {c : Tm}, Drics.BaseVal b c.er → BaseVal b c := by
  intro c h; cases c <;> simp only [Tm.er] at h <;> cases h <;> constructor

theorem baseVal_lift {b : Base} {r : Drics.Tm} (h : Drics.BaseVal b r) :
    ∃ r', BaseVal b r' ∧ r'.er = r := by
  cases h
  · exact ⟨.int _, .int _, rfl⟩
  · exact ⟨.bool _, .bool _, rfl⟩
  · exact ⟨.unit, .unit, rfl⟩

theorem isFn_of_er : ∀ {c : Tm}, Drics.IsFn c.er → IsFn c := by
  intro c h; cases c <;> simp only [Tm.er] at h <;> cases h <;> constructor

theorem calls_er {t : Drics.Tm} {o : Nat} {v k : Drics.Tm} (h : Drics.Calls t o v k) :
    ∀ {c : Tm}, c.er = t → ∃ v' k', Calls c o v' k' ∧ v'.er = v ∧ k'.er = k := by
  induction h with
  | here hv =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    obtain ⟨rfl, rfl⟩ := hc
    exact ⟨_, _, .here (baseVal_of_er hv), rfl, rfl⟩
  | frame hok hcap _ ih =>
    intro c hc
    obtain ⟨F', c₀, rfl, rfl, h0⟩ := plug_er_inv hc
    obtain ⟨v', k', h1, h2, h3⟩ := ih h0
    refine ⟨v', _, .frame (Frame.ok_of_er hok) (fun h => hcap ((Frame.capt_er _ _ _).mpr h)) h1,
      h2, ?_⟩
    rw [Frame.plug_er, Frame.ren_er, h3]

theorem values_of_er {cs : List Tm} (h : ∀ u ∈ cs.map Tm.er, Drics.Value u) : ∀ u ∈ cs, Value u :=
  fun u hu => Value.of_er (h _ (List.mem_map_of_mem hu))

/-- The bridge, one step. -/
theorem bridge {t : Drics.Tm} {a : Drics.PAct} {t' : Drics.Tm} (h : Drics.OStep t a t') :
    ∀ {c : Tm}, c.er = t → ∃ c', Step c (PAct.col a) c' ∧ c'.er = t' := by
  induction h with
  | beta hv =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, rfl⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    obtain ⟨rfl, rfl⟩ := h1
    exact ⟨_, .beta (Value.of_er hv), Tm.er_subst0 _ _⟩
  | letv hv =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    obtain ⟨rfl, rfl⟩ := hc
    exact ⟨_, .letv (Value.of_er hv), Tm.er_subst0 _ _⟩
  | iteT =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₀ c₁ c₂
    obtain ⟨h0, rfl, rfl⟩ := hc
    cases c₀ <;> simp [Tm.er] at h0
    subst h0
    exact ⟨_, .iteT, rfl⟩
  | iteF =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₀ c₁ c₂
    obtain ⟨h0, rfl, rfl⟩ := hc
    cases c₀ <;> simp [Tm.er] at h0
    subst h0
    exact ⟨_, .iteF, rfl⟩
  | ebeta =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ ε₁
    obtain ⟨h1, rfl⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    subst h1
    exact ⟨_, .ebeta, by rw [Tm.er_substT0]; rfl⟩
  | tbeta =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ τ₁
    obtain ⟨h1, rfl⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    obtain ⟨rfl, rfl⟩ := h1
    exact ⟨_, .tbeta, by rw [Tm.er_substT0]; rfl⟩
  | proj hvs hi =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ i
    obtain ⟨h1, rfl⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    rename_i cs
    subst h1
    rw [List.getElem?_map, Option.map_eq_some_iff] at hi
    obtain ⟨c₀, h0, rfl⟩ := hi
    exact ⟨c₀, .proj (values_of_er hvs) h0, rfl⟩
  | op hv hr =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    obtain ⟨rfl, rfl⟩ := hc
    obtain ⟨r', hr', rfl⟩ := baseVal_lift hr
    exact ⟨r', .op (baseVal_of_er hv) hr', rfl⟩
  | eqInt =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    subst h1; subst h2
    exact ⟨_, .eqInt, rfl⟩
  | eqBool =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    subst h1; subst h2
    exact ⟨_, .eqBool, rfl⟩
  | eqUnit =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    exact ⟨_, .eqUnit, rfl⟩
  | eqNil =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    subst h1; subst h2
    exact ⟨_, .eqNil, rfl⟩
  | eqCons hv hw hvs hws =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    rename_i cs ds
    obtain ⟨a, as, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp h1
    obtain ⟨b, bs, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp h2
    exact ⟨_, .eqCons (Value.of_er hv) (Value.of_er hw) (values_of_er hvs) (values_of_er hws),
      by simp [Tm.er]⟩
  | eqRec hvs hws =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    obtain ⟨rfl, rfl⟩ := h1
    obtain ⟨h2a, rfl⟩ := h2
    subst h2a
    exact ⟨_, .eqRec (values_of_er hvs) (values_of_er hws), by simp [Tm.er]⟩
  | eqFun hf hg =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    obtain ⟨rfl, rfl⟩ := hc
    exact ⟨_, .eqFun (isFn_of_er hf) (isFn_of_er hg), rfl⟩
  | ltInt =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    subst h1; subst h2
    exact ⟨_, .ltInt, rfl⟩
  | ltBool =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    subst h1; subst h2
    exact ⟨_, .ltBool, rfl⟩
  | ltLex e1 e2 hvs hws hl hne =>
    intro c hc
    subst e1; subst e2
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    obtain ⟨l₁, l₂, rfl, hl₁, h1'⟩ := List.map_eq_append_iff.mp h1
    obtain ⟨a, l₃, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp h1'
    obtain ⟨k₁, k₂, rfl, hk₁, h2'⟩ := List.map_eq_append_iff.mp h2
    obtain ⟨b, k₃, rfl, rfl, rfl⟩ := List.map_eq_cons_iff.mp h2'
    refine ⟨_, .ltLex rfl rfl (hl₁.trans hk₁.symm) ?_ ?_ (by simpa using hl) hne, rfl⟩
    · intro u hu; apply Value.of_er; apply hvs; rw [← hl₁]
      have := List.mem_map_of_mem (f := Tm.er) hu
      simpa only [List.map_append, List.map_cons] using this
    · intro u hu; apply Value.of_er; apply hws; rw [← hk₁]
      have := List.mem_map_of_mem (f := Tm.er) hu
      simpa only [List.map_append, List.map_cons] using this
  | ltSame hvs =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    subst h1
    exact ⟨_, .ltSame (values_of_er hvs) h2.symm, rfl⟩
  | ltRec hvs hws =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    rename_i c₁ c₂
    obtain ⟨h1, h2⟩ := hc
    cases c₁ <;> simp [Tm.er] at h1
    cases c₂ <;> simp [Tm.er] at h2
    obtain ⟨rfl, rfl⟩ := h1
    obtain ⟨h2a, rfl⟩ := h2
    subst h2a
    exact ⟨_, .ltRec (values_of_er hvs) (values_of_er hws), by simp [Tm.er]⟩
  | withV hh hw =>
    intro c hc
    cases c <;> simp [Tm.er] at hc
    obtain ⟨rfl, rfl, rfl⟩ := hc
    exact ⟨_, .withV (Value.of_er hh) (Value.of_er hw), rfl⟩
  | handle hf hc hl =>
    intro c h
    cases c <;> simp [Tm.er] at h
    rename_i l₀ p₀ t₀
    obtain ⟨rfl, hp, rfl⟩ := h
    cases p₀ <;> simp [Tm.er] at hp
    obtain ⟨rfl, rfl⟩ := hp
    rename_i hs₀
    rw [List.getElem?_map, Option.map_eq_some_iff] at hf
    obtain ⟨f₀, hf₀, rfl⟩ := hf
    obtain ⟨v', k', hc', rfl, rfl⟩ := calls_er hc rfl
    refine ⟨_, .handle hf₀ hc' hl, ?_⟩
    simp [Tm.er, Tm.er_ren]
  | @ctx F t₀ α t₁ hok _ hcap ih =>
    intro c hc
    obtain ⟨F', c₀, rfl, rfl, h0⟩ := plug_er_inv hc
    obtain ⟨c₀', h1, h2⟩ := ih h0
    refine ⟨_, .ctx (Frame.ok_of_er hok) h1 ?_, by rw [Frame.plug_er, h2]⟩
    intro o ho h
    cases α with
    | silent => cases ho
    | op o' =>
      simp only [PAct.col, Act.op.injEq] at ho; subst ho
      exact hcap o' rfl ((Frame.capt_er _ _ _).mpr h)
  | abortF hok =>
    intro c hc
    obtain ⟨F', c₀, rfl, rfl, h0⟩ := plug_er_inv hc
    cases c₀ <;> simp [Tm.er] at h0
    exact ⟨_, .abortF (Frame.ok_of_er hok), rfl⟩

theorem bridge_steps {t : Drics.Tm} {tr : List Drics.PAct} {t' : Drics.Tm} (h : Drics.OSteps t tr t') :
    ∀ {c : Tm}, c.er = t → ∃ c', Steps c (tr.map PAct.col) c' ∧ c'.er = t' := by
  induction h with
  | refl => intro c hc; exact ⟨c, .refl _, hc⟩
  | step h1 _ ih =>
    intro c hc
    obtain ⟨c₁, s1, e1⟩ := bridge h1 hc
    obtain ⟨c₂, s2, e2⟩ := ih e1
    exact ⟨c₂, .step s1 s2, e2⟩

end Drics.Col
