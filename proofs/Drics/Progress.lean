/-
  Theorem 1 (Progress) of docs/CORE_CALCULUS.md, Section 4:
  if `∅ ⊢ t : τ ! ε`, then `t` is a value, or `t` steps, or `t = abort` (when `Panic ∈ ε`).

  Holds in both modes. It needs one hypothesis on the signature: every primitive's result type
  has a value (`op_ℓ(v) —ℓ→ r` needs some `r`); the base types `Float`, `Str` and `BigInt` have
  no values in the core grammar (FINDINGS.md, F-01).
-/
import Drics.Preservation

namespace Drics

variable [Sig]

/-- A step labelled `ℓ` comes from an operation that no frame captures. -/
theorem step_lab_calls {t t' : Tm} {α : Act} (hs : Step t α t') :
    ∀ {l : Label}, α = .lab l → ∃ o v k, Calls t o v k ∧ Sig.lbl o = l := by
  induction hs with
  | op hv _ => intro l hl; cases hl; exact ⟨_, _, _, .here hv, rfl⟩
  | ctx hok _ hcap ih =>
    intro l hl
    obtain ⟨o, v, k, hc, rfl⟩ := ih hl
    exact ⟨o, v, (Frame.ren Nat.succ _).plug k, .frame hok (hcap _ hl) hc, rfl⟩
  | _ => intro l hl; cases hl

/-- The trichotomy of Theorem 1. -/
def Progresses (t : Tm) (ε : Eff) : Prop :=
  Value t ∨ (∃ α t', Step t α t') ∨ (t = .abort ∧ ε (.lab .panic))

theorem frame_progress {F : Frame} {t : Tm} (hok : F.ok)
    (hF : ∀ l, ¬ F.capt (.lab l)) (h : (∃ α t', Step t α t') ∨ t = .abort) :
    ∃ α t', Step (F.plug t) α t' := by
  rcases h with ⟨α, t', hs⟩ | rfl
  · exact ⟨α, F.plug t', .ctx hok hs (fun l _ => hF l)⟩
  · exact ⟨.silent, .abort, .abortF hok⟩

/-- Two lists of the same length are equal or differ first at some position. -/
theorem first_diff {α : Type} : ∀ (l₁ l₂ : List α), l₁.length = l₂.length →
    l₁ = l₂ ∨ ∃ us v vs w ws, l₁ = us ++ v :: vs ∧ l₂ = us ++ w :: ws ∧ v ≠ w ∧
      vs.length = ws.length
  | [], [], _ => Or.inl rfl
  | [], _ :: _, h => by simp at h
  | _ :: _, [], h => by simp at h
  | a :: l₁, b :: l₂, h => by
    by_cases hab : a = b
    · subst hab
      rcases first_diff l₁ l₂ (by simpa using h) with rfl | ⟨us, v, vs, w, ws, h1, h2, h3, h4⟩
      · exact Or.inl rfl
      · exact Or.inr ⟨a :: us, v, vs, w, ws, by simp [h1], by simp [h2], h3, h4⟩
    · exact Or.inr ⟨[], a, l₁, b, l₂, rfl, rfl, hab, by simpa using h⟩

theorem list_progress {ts : List Tm} {P : Tm → Prop}
    (h : ∀ t ∈ ts, Value t ∨ P t) :
    (∀ t ∈ ts, Value t) ∨ ∃ vs t rest, ts = vs ++ t :: rest ∧ (∀ v ∈ vs, Value v) ∧ P t := by
  induction ts with
  | nil => exact Or.inl (by simp)
  | cons t ts ih =>
    rcases h t (by simp) with hv | hp
    · rcases ih (fun u hu => h u (by simp [hu])) with hall | ⟨vs, u, rest, rfl, hvs, hu⟩
      · exact Or.inl (by simp [hv]; exact hall)
      · exact Or.inr ⟨t :: vs, u, rest, rfl, by simp [hv]; exact hvs, hu⟩
    · exact Or.inr ⟨[], t, ts, rfl, by simp, hp⟩

theorem mem_zip_of_mem {α β : Type} {l₁ : List α} {l₂ : List β} {a : α}
    (hl : l₁.length = l₂.length) (h : a ∈ l₁) : ∃ b, (a, b) ∈ l₁.zip l₂ := by
  obtain ⟨i, hi, rfl⟩ := List.getElem_of_mem h
  exact ⟨l₂[i]'(hl ▸ hi), by
    apply List.mem_of_getElem? (i := i)
    rw [List.getElem?_zip_eq_some]
    simp⟩

section
variable {m : Mode}

theorem tup_values {vs : List Tm} (h : Value (.tup vs)) : ∀ v ∈ vs, Value v := by
  cases h; assumption

theorem recv_values {R : Nat} {vs : List Tm} (h : Value (.recv R vs)) : ∀ v ∈ vs, Value v := by
  cases h; assumption

theorem eq_progress {v w : Tm} {τ : Ty} {ε₁ ε₂ : Eff} {s : Bool} (hv : Value v) (hw : Value w)
    (h1 : HasType m [] [] v τ ε₁) (h2 : HasType m [] [] w τ ε₂) (hb : Bnd s [] τ .eq) :
    ∃ t', Step (.eq v w) .silent t' := by
  have s1 := value_shape h1 hv
  have s2 := value_shape h2 hw
  rcases Bnd.eq_shape hb with ⟨_, rfl⟩ | ⟨b, rfl⟩ | ⟨τs, rfl, _⟩ | ⟨R, τs, rfl⟩ | ⟨_, rfl⟩ |
    ⟨_, rfl⟩ | ⟨_, rfl⟩ | ⟨_, _, rfl⟩ | ⟨_, _, rfl⟩ <;> simp only [ValShape] at s1 s2
  · cases s1 <;> cases s2
    · exact ⟨_, .eqInt⟩
    · exact ⟨_, .eqBool⟩
    · exact ⟨_, .eqUnit⟩
  · obtain ⟨vs, rfl⟩ := s1
    obtain ⟨ws, rfl⟩ := s2
    obtain ⟨_, _, h3, _, hl1, _⟩ := inv_tup h1
    obtain ⟨_, _, h4, _, hl2, _⟩ := inv_tup h2
    cases h3; cases h4
    cases vs with
    | nil =>
      cases ws with
      | nil => exact ⟨_, .eqNil⟩
      | cons => simp at hl1 hl2; omega
    | cons v vs =>
      cases ws with
      | nil => simp at hl1 hl2; omega
      | cons w ws =>
        have a := tup_values hv
        have b := tup_values hw
        exact ⟨_, .eqCons (a v (by simp)) (b w (by simp)) (fun u hu => a u (by simp [hu]))
          (fun u hu => b u (by simp [hu]))⟩
  · obtain ⟨vs, _, _, rfl, _⟩ := s1
    obtain ⟨ws, _, _, rfl, _⟩ := s2
    exact ⟨_, .eqRec (recv_values hv) (recv_values hw)⟩

theorem lt_progress {v w : Tm} {τ : Ty} {ε₁ ε₂ : Eff} {s : Bool} (hv : Value v) (hw : Value w)
    (h1 : HasType m [] [] v τ ε₁) (h2 : HasType m [] [] w τ ε₂) (hb : Bnd s [] τ .ord) :
    ∃ t', Step (.lt v w) .silent t' := by
  have s1 := value_shape h1 hv
  have s2 := value_shape h2 hw
  rcases Bnd.ord_shape hb with ⟨_, rfl⟩ | ⟨b, rfl, hbu⟩ | ⟨τs, rfl, _⟩ | ⟨R, _, _, τs, rfl, _⟩ |
    ⟨_, rfl, _⟩ <;> simp only [ValShape] at s1 s2
  · cases s1 <;> cases s2
    · exact ⟨_, .ltInt⟩
    · exact ⟨_, .ltBool⟩
    · exact absurd rfl hbu
  · obtain ⟨vs, rfl⟩ := s1
    obtain ⟨ws, rfl⟩ := s2
    obtain ⟨_, _, h3, _, hl1, _⟩ := inv_tup h1
    obtain ⟨_, _, h4, _, hl2, _⟩ := inv_tup h2
    cases h3; cases h4
    rcases first_diff vs ws (by omega) with rfl | ⟨us, v', vs', w', ws', h5, h6, h7, h8⟩
    · exact ⟨_, .ltSame (tup_values hv)⟩
    · exact ⟨_, .ltLex h5 h6 (tup_values hv) (tup_values hw) h8 h7⟩
  · obtain ⟨vs, _, _, rfl, _⟩ := s1
    obtain ⟨ws, _, _, rfl, _⟩ := s2
    exact ⟨_, .ltRec (recv_values hv) (recv_values hw)⟩

theorem progress_aux {Δ : List Kind} {Γ : List Ty} {t : Tm} {T : Ty} {ε : Eff}
    (h : HasType m Δ Γ t T ε) (hinh : ∀ o, ∃ r, BaseVal (Sig.tout o) r) :
    Δ = [] → Γ = [] → Progresses t ε := by
  induction h with
  | var hn => intro _ hΓ; subst hΓ; simp at hn
  | int => intros; exact Or.inl (.int _)
  | bool => intros; exact Or.inl (.bool _)
  | unit => intros; exact Or.inl .unit
  | lam => intros; exact Or.inl (.lam _ _)
  | egen => intros; exact Or.inl (.elam _)
  | tgen => intros; exact Or.inl (.tlam _ _)
  | recv _ _ hv => intros; exact Or.inl (.recv _ _ hv)
  | prov => intros; exact Or.inl (.prov _ _)
  | abort => intros; exact Or.inr (Or.inr ⟨rfl, rfl⟩)
  | sub _ he _ ih =>
    intro hΔ hΓ
    rcases ih hΔ hΓ with h | h | ⟨h1, h2⟩
    · exact Or.inl h
    · exact Or.inr (Or.inl h)
    · exact Or.inr (Or.inr ⟨h1, he _ h2⟩)
  | @app Δ Γ t₁ t₂ τ₁ τ₂ εf ε₁ ε₂ h1 h2 ih₁ ih₂ =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih₁ rfl rfl with hv1 | hs1 | hab1
    · rcases ih₂ rfl rfl with hv2 | hs2 | hab2
      · have := value_shape h1 hv1
        obtain ⟨τ, b, rfl⟩ := this
        exact ⟨_, _, .beta hv2⟩
      · exact frame_progress (F := .appR t₁) hv1 (fun _ h => h) (Or.inl hs2)
      · exact frame_progress (F := .appR t₁) hv1 (fun _ h => h) (Or.inr hab2.1)
    · exact frame_progress (F := .appL t₂) trivial (fun _ h => h) (Or.inl hs1)
    · exact frame_progress (F := .appL t₂) trivial (fun _ h => h) (Or.inr hab1.1)
  | @let_ Δ Γ t₁ t₂ τ₁ τ₂ ε₁ ε₂ h1 h2 ih₁ ih₂ =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih₁ rfl rfl with hv1 | hs1 | hab1
    · exact ⟨_, _, .letv hv1⟩
    · exact frame_progress (F := .letF t₂) trivial (fun _ h => h) (Or.inl hs1)
    · exact frame_progress (F := .letF t₂) trivial (fun _ h => h) (Or.inr hab1.1)
  | @ite Δ Γ c t₁ t₂ τ ε₀ ε₁ ε₂ h0 _ _ ih₀ _ _ =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih₀ rfl rfl with hv | hs | hab
    · have := value_shape h0 hv
      simp only [ValShape] at this
      cases this with
      | bool b => cases b; exact ⟨_, _, .iteF⟩; exact ⟨_, _, .iteT⟩
    · exact frame_progress (F := .iteF t₁ t₂) trivial (fun _ h => h) (Or.inl hs)
    · exact frame_progress (F := .iteF t₁ t₂) trivial (fun _ h => h) (Or.inr hab.1)
  | @op Δ Γ o t ε h1 ih =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih rfl rfl with hv | hs | hab
    · obtain ⟨r, hr⟩ := hinh o
      exact ⟨_, _, .op (value_shape h1 hv) hr⟩
    · exact frame_progress (F := .opF o) trivial (fun _ h => h) (Or.inl hs)
    · exact frame_progress (F := .opF o) trivial (fun _ h => h)
        (Or.inr hab.1)
  | @einst Δ Γ t τ ε ε' h1 ih =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih rfl rfl with hv | hs | hab
    · obtain ⟨u, rfl⟩ := value_shape h1 hv
      exact ⟨_, _, .ebeta⟩
    · exact frame_progress (F := .eappF ε) trivial (fun _ h => h) (Or.inl hs)
    · exact frame_progress (F := .eappF ε) trivial (fun _ h => h) (Or.inr hab.1)
  | @tinst Δ Γ t bs τ τ' ε h1 _ ih =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih rfl rfl with hv | hs | hab
    · obtain ⟨u, rfl⟩ := value_shape h1 hv
      exact ⟨_, _, .tbeta⟩
    · exact frame_progress (F := .tappF τ') trivial (fun _ h => h) (Or.inl hs)
    · exact frame_progress (F := .tappF τ') trivial (fun _ h => h) (Or.inr hab.1)
  | @eqSafe Δ Γ t₁ t₂ τ ε₁ ε₂ h1 h2 hb ih₁ ih₂ =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih₁ rfl rfl with hv1 | hs1 | hab1
    · rcases ih₂ rfl rfl with hv2 | hs2 | hab2
      · obtain ⟨t', hs⟩ := eq_progress hv1 hv2 h1 h2 hb
        exact ⟨_, _, hs⟩
      · exact frame_progress (F := .eqR t₁) hv1 (fun _ h => h) (Or.inl hs2)
      · exact frame_progress (F := .eqR t₁) hv1 (fun _ h => h) (Or.inr hab2.1)
    · exact frame_progress (F := .eqL t₂) trivial (fun _ h => h) (Or.inl hs1)
    · exact frame_progress (F := .eqL t₂) trivial (fun _ h => h) (Or.inr hab1.1)
  | @eqPanic Δ Γ t₁ t₂ τ ε₁ ε₂ _ h1 h2 hb ih₁ ih₂ =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih₁ rfl rfl with hv1 | hs1 | hab1
    · rcases ih₂ rfl rfl with hv2 | hs2 | hab2
      · obtain ⟨t', hs⟩ := eq_progress hv1 hv2 h1 h2 hb
        exact ⟨_, _, hs⟩
      · exact frame_progress (F := .eqR t₁) hv1 (fun _ h => h) (Or.inl hs2)
      · exact frame_progress (F := .eqR t₁) hv1 (fun _ h => h) (Or.inr hab2.1)
    · exact frame_progress (F := .eqL t₂) trivial (fun _ h => h) (Or.inl hs1)
    · exact frame_progress (F := .eqL t₂) trivial (fun _ h => h) (Or.inr hab1.1)
  | @lt Δ Γ t₁ t₂ τ ε₁ ε₂ h1 h2 hb ih₁ ih₂ =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih₁ rfl rfl with hv1 | hs1 | hab1
    · rcases ih₂ rfl rfl with hv2 | hs2 | hab2
      · obtain ⟨t', hs⟩ := lt_progress hv1 hv2 h1 h2 hb
        exact ⟨_, _, hs⟩
      · exact frame_progress (F := .ltR t₁) hv1 (fun _ h => h) (Or.inl hs2)
      · exact frame_progress (F := .ltR t₁) hv1 (fun _ h => h) (Or.inr hab2.1)
    · exact frame_progress (F := .ltL t₂) trivial (fun _ h => h) (Or.inl hs1)
    · exact frame_progress (F := .ltL t₂) trivial (fun _ h => h) (Or.inr hab1.1)
  | @tup Δ Γ ts τs ε hl _ ih =>
    intro hΔ hΓ; subst hΔ hΓ
    have hall : ∀ t ∈ ts, Value t ∨
        ((∃ α t', Step t α t') ∨ (t = .abort ∧ ε (.lab .panic))) := by
      intro t ht
      obtain ⟨τ, hm⟩ := mem_zip_of_mem hl ht
      exact ih _ hm rfl rfl
    rcases list_progress hall with hv | ⟨vs, t, rest, rfl, hvs, hp⟩
    · exact Or.inl (.tup _ hv)
    · refine Or.inr (Or.inl (frame_progress (F := .tupF vs rest) hvs (fun _ h => h) ?_))
      rcases hp with hp | hp
      · exact Or.inl hp
      · exact Or.inr hp.1
  | @proj Δ Γ t τs i τ ε h1 hi ih =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih rfl rfl with hv | hs | hab
    · obtain ⟨vs, rfl⟩ := value_shape h1 hv
      obtain ⟨τs', _, heq, _, hl, _⟩ := inv_tup h1
      cases heq
      have hi' : i < vs.length := by
        rw [hl]; exact (List.getElem?_eq_some_iff.mp hi).1
      exact ⟨_, _, .proj (tup_values hv) (List.getElem?_eq_getElem hi')⟩
    · exact frame_progress (F := .projF i) trivial (fun _ h => h) (Or.inl hs)
    · exact frame_progress (F := .projF i) trivial (fun _ h => h) (Or.inr hab.1)
  | @with_ Δ Γ l p t τ ε εp εl h1 h2 _ ih₁ ih₂ =>
    intro hΔ hΓ; subst hΔ hΓ
    refine Or.inr (Or.inl ?_)
    rcases ih₁ rfl rfl with hv1 | hs1 | hab1
    · obtain ⟨hs, rfl⟩ := value_shape h1 hv1
      rcases ih₂ rfl rfl with hv2 | ⟨α, t', hs2⟩ | ⟨rfl, _⟩
      · exact ⟨_, _, .withV hv1 hv2⟩
      · by_cases hα : α = .lab l
        · obtain ⟨o, v, k, hc, ho⟩ := step_lab_calls hs2 hα
          obtain ⟨_, _, hex, _, _⟩ := inv_prov h1
          obtain ⟨f, hf⟩ := hex o ho
          exact ⟨_, _, .handle hf hc ho⟩
        · refine ⟨α, (Frame.withB l (.prov l hs)).plug t', .ctx (F := .withB l (.prov l hs)) hv1 hs2 ?_⟩
          intro l' hl' hc
          simp only [Frame.capt] at hc
          cases hc
          exact hα (by simpa using hl')
      · exact ⟨_, _, .abortF (F := .withB l (.prov l hs)) hv1⟩
    · exact frame_progress (F := .withP l t) trivial (fun _ h => h) (Or.inl hs1)
    · exact frame_progress (F := .withP l t) trivial (fun _ h => h)
        (Or.inr hab1.1)

/-- **Theorem 1 (Progress).** A closed well-typed term is a value, steps, or is `abort` with
    `Panic ∈ ε`. Holds for every mode; it assumes every primitive's result type has a value. -/
theorem theorem1_progress {t : Tm} {τ : Ty} {ε : Eff} (h : HasType m [] [] t τ ε)
    (hinh : ∀ o, ∃ r, BaseVal (Sig.tout o) r) :
    Value t ∨ (∃ α t', Step t α t') ∨ (t = .abort ∧ ε (.lab .panic)) :=
  progress_aux h hinh rfl rfl

end

end Drics
