/-
  Termination of well-typed terms, the core of Theorem 4 (Purity of contracts).

  The model has no recursion, so every well-typed term terminates. The proof is a unary
  logical relation (reducibility) for the call-by-value semantics with nondeterministic
  operations: `Ev V t` says that every reduction sequence from `t` is finite and every value
  reached satisfies `V`. Type variables are interpreted by arbitrary candidates (impredicative
  `Prop`), as in Girard's proof for System F.
-/
import Drics.EffectSafety

namespace Drics

variable [Sig]

/-! ### Values do not step; unique decomposition -/

/-! Simplification lemmas for `Value`, one per constructor. -/

@[simp] theorem value_int' (n : Int) : Value (.int n) := .int n
@[simp] theorem value_bool' (b : Bool) : Value (.bool b) := .bool b
@[simp] theorem value_unit' : Value .unit := .unit
@[simp] theorem value_lam' (τ : Ty) (t : Tm) : Value (.lam τ t) := .lam τ t
@[simp] theorem value_elam' (v : Tm) : Value (.elam v) := .elam v
@[simp] theorem value_tlam' (bs : List Bound) (v : Tm) : Value (.tlam bs v) := .tlam bs v
@[simp] theorem value_prov' (l : Label) (hs : List Tm) : Value (.prov l hs) := .prov l hs
@[simp] theorem value_tup_iff (vs : List Tm) : Value (.tup vs) ↔ ∀ v ∈ vs, Value v :=
  ⟨fun h => by cases h; assumption, fun h => .tup _ h⟩
@[simp] theorem value_recv_iff (R : Nat) (vs : List Tm) :
    Value (.recv R vs) ↔ ∀ v ∈ vs, Value v :=
  ⟨fun h => by cases h; assumption, fun h => .recv _ _ h⟩
@[simp] theorem not_value_var (n : Nat) : ¬ Value (.var n) := fun h => by cases h
@[simp] theorem not_value_app (a b : Tm) : ¬ Value (.app a b) := fun h => by cases h
@[simp] theorem not_value_let (a b : Tm) : ¬ Value (.let_ a b) := fun h => by cases h
@[simp] theorem not_value_ite (a b c : Tm) : ¬ Value (.ite a b c) := fun h => by cases h
@[simp] theorem not_value_op (o : Nat) (a : Tm) : ¬ Value (.op o a) := fun h => by cases h
@[simp] theorem not_value_abort : ¬ Value .abort := fun h => by cases h
@[simp] theorem not_value_eapp (a : Tm) (ε : Eff) : ¬ Value (.eapp a ε) := fun h => by cases h
@[simp] theorem not_value_tapp (a : Tm) (τ : Ty) : ¬ Value (.tapp a τ) := fun h => by cases h
@[simp] theorem not_value_proj (a : Tm) (i : Nat) : ¬ Value (.proj a i) := fun h => by cases h
@[simp] theorem not_value_eq (a b : Tm) : ¬ Value (.eq a b) := fun h => by cases h
@[simp] theorem not_value_lt (a b : Tm) : ¬ Value (.lt a b) := fun h => by cases h
@[simp] theorem not_value_with (l : Label) (a b : Tm) : ¬ Value (.with_ l a b) :=
  fun h => by cases h

theorem IsFn.value {v : Tm} (h : IsFn v) : Value v := by cases h <;> constructor

theorem value_plug {F : Frame} {t : Tm} (h : Value (F.plug t)) : Value t := by
  cases F <;> simp [Frame.plug] at h
  exact h t (by simp)

theorem value_no_step {t t' : Tm} {α : Act} (hs : Step t α t') (hv : Value t) : False := by
  induction hs with
  | ctx _ _ _ ih => exact ih (value_plug hv)
  | abortF => exact not_value_abort (value_plug hv)
  | _ => simp at hv

theorem abort_no_step {t' : Tm} {α : Act} (hs : Step .abort α t') : False := by
  generalize he : Tm.abort = s at hs
  cases hs with
  | @ctx F t α t' _ _ _ => cases F <;> simp [Frame.plug] at he
  | @abortF F _ => cases F <;> simp [Frame.plug] at he
  | _ => cases he

theorem append_cons_inj : ∀ {vs vs' : List Tm} {t u : Tm} {ts ts' : List Tm},
    (∀ v ∈ vs, Value v) → (∀ v ∈ vs', Value v) → ¬ Value t → ¬ Value u →
    vs ++ t :: ts = vs' ++ u :: ts' → vs = vs' ∧ t = u ∧ ts = ts'
  | [], [], _, _, _, _, _, _, _, _, h => by simp at h; exact ⟨rfl, h⟩
  | [], v' :: vs', _, _, _, _, _, h2, h3, _, h => by
    simp at h; obtain ⟨rfl, _⟩ := h; exact absurd (h2 _ (by simp)) h3
  | v :: vs, [], _, _, _, _, h1, _, _, h4, h => by
    simp at h; obtain ⟨rfl, _⟩ := h; exact absurd (h1 _ (by simp)) h4
  | v :: vs, v' :: vs', _, _, _, _, h1, h2, h3, h4, h => by
    simp at h
    obtain ⟨rfl, h⟩ := h
    obtain ⟨e1, e2, e3⟩ := append_cons_inj (fun x hx => h1 x (by simp [hx]))
      (fun x hx => h2 x (by simp [hx])) h3 h4 h
    exact ⟨by rw [e1], e2, e3⟩

theorem plug_inj {F G : Frame} {t u : Tm} (hF : F.ok) (hG : G.ok) (ht : ¬ Value t)
    (hu : ¬ Value u) (h : F.plug t = G.plug u) : F = G ∧ t = u := by
  cases F <;> cases G <;> simp [Frame.plug, Frame.ok] at h hF hG ⊢
  all_goals first
    | (obtain ⟨h1, h2⟩ := h; subst_vars; simp_all)
    | (obtain ⟨h1, h2, h3⟩ := h; subst_vars; simp_all)
    | simp_all
    | skip
  all_goals
    obtain ⟨e1, e2, e3⟩ := append_cons_inj hF hG ht hu h
    exact ⟨⟨e1, e3⟩, e2⟩

/-! ### Step inversion -/

theorem step_frame_inv {F : Frame} {t s : Tm} {α : Act} (hF : F.ok) (hnv : ¬ Value t)
    (hw : ∀ l h, F ≠ .withB l h) (hs : Step (F.plug t) α s) :
    (∃ t', Step t α t' ∧ s = F.plug t') ∨ (t = .abort ∧ s = .abort) := by
  generalize hp : F.plug t = s0 at hs
  cases hs with
  | @ctx G u α' u' hG hst _ =>
    obtain ⟨rfl, rfl⟩ := plug_inj hG hF (fun hv => value_no_step hst hv) hnv hp.symm
    exact Or.inl ⟨_, hst, rfl⟩
  | @abortF G hG =>
    obtain ⟨rfl, rfl⟩ := plug_inj hG hF not_value_abort hnv hp.symm
    exact Or.inr ⟨rfl, rfl⟩
  | eqFun hf hg =>
    exfalso
    cases F <;> simp [Frame.plug] at hp
    · exact hnv (hp.1 ▸ hf.value)
    · exact hnv (hp.2 ▸ hg.value)
  | handle =>
    exfalso
    cases F <;> simp [Frame.plug] at hp
    · exact hnv (by rw [hp.2.1]; constructor)
    · exact hw _ _ rfl
  | withV hh hw' =>
    exfalso
    cases F <;> simp [Frame.plug] at hp
    · exact hnv (hp.2.1 ▸ hh)
    · exact hw _ _ rfl
  | op hv _ =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    exact hnv (hp.2 ▸ hv.value)
  | _ =>
    exfalso
    cases F <;> simp_all [Frame.plug]

/-- Steps of `with ℓ = h in t` for a value `h`. -/
theorem step_with_inv {l : Label} {h t s : Tm} {α : Act} (hh : Value h)
    (hs : Step (.with_ l h t) α s) :
    (∃ t', Step t α t' ∧ (∀ l', α = .lab l' → l' ≠ l) ∧ s = .with_ l h t') ∨
    (t = .abort ∧ s = .abort) ∨ (Value t ∧ s = t) ∨
    (∃ l' hs o f v k, h = .prov l' hs ∧ hs[o]? = some f ∧ Calls t o v k ∧ Sig.lbl o = l ∧
      s = .let_ (.app f v) (.with_ l (h.ren Nat.succ) k)) := by
  generalize hp : Tm.with_ l h t = s0 at hs
  cases hs with
  | @ctx F u α' u' hG hst hcap =>
    cases F <;> simp [Frame.plug] at hp
    · obtain ⟨rfl, rfl, rfl⟩ := hp; exact (value_no_step hst hh).elim
    · obtain ⟨rfl, rfl, rfl⟩ := hp
      refine Or.inl ⟨_, hst, fun l' hl' he => hcap l' hl' (by simp [Frame.capt, he]), rfl⟩
  | @abortF F hG =>
    cases F <;> simp [Frame.plug] at hp
    · obtain ⟨rfl, rfl, rfl⟩ := hp; exact (not_value_abort hh).elim
    · obtain ⟨rfl, rfl, rfl⟩ := hp; exact Or.inr (Or.inl ⟨rfl, rfl⟩)
  | withV _ hw => simp at hp; obtain ⟨rfl, rfl, rfl⟩ := hp; exact Or.inr (Or.inr (Or.inl ⟨hw, rfl⟩))
  | handle hf hc hl =>
    simp at hp; obtain ⟨rfl, rfl, rfl⟩ := hp
    exact Or.inr (Or.inr (Or.inr ⟨_, _, _, _, _, _, rfl, hf, hc, hl, rfl⟩))
  | _ => simp at hp

theorem step_app_val {f v s : Tm} {α : Act} (hf : Value f) (hv : Value v)
    (hs : Step (.app f v) α s) : ∃ τ b, f = .lam τ b ∧ s = b.subst0 v := by
  generalize hp : Tm.app f v = s0 at hs
  cases hs with
  | beta => simp at hp; obtain ⟨rfl, rfl⟩ := hp; exact ⟨_, _, rfl, rfl⟩
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    · exact hp.1 ▸ hf
    · exact hp.2 ▸ hv
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    · exact not_value_abort (hp.1 ▸ hf)
    · exact not_value_abort (hp.2 ▸ hv)
  | _ => simp at hp

theorem step_let_val {v t s : Tm} {α : Act} (hv : Value v) (hs : Step (.let_ v t) α s) :
    s = t.subst0 v := by
  generalize hp : Tm.let_ v t = s0 at hs
  cases hs with
  | letv => simp at hp; obtain ⟨rfl, rfl⟩ := hp; rfl
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    exact hp.1 ▸ hv
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    exact not_value_abort (hp.1 ▸ hv)
  | _ => simp at hp

theorem step_ite_bool {b : Bool} {t₁ t₂ s : Tm} {α : Act}
    (hs : Step (.ite (.bool b) t₁ t₂) α s) : s = t₁ ∨ s = t₂ := by
  generalize hp : Tm.ite (.bool b) t₁ t₂ = s0 at hs
  cases hs with
  | iteT => simp at hp; obtain ⟨_, rfl, rfl⟩ := hp; exact Or.inl rfl
  | iteF => simp at hp; obtain ⟨_, rfl, rfl⟩ := hp; exact Or.inr rfl
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    exact hp.1 ▸ .bool b
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
  | _ => simp at hp

theorem step_eapp_val {v s : Tm} {ε : Eff} {α : Act} (hv : Value v) (hs : Step (.eapp v ε) α s) :
    ∃ u, v = .elam u ∧ s = u.substT0 (.eff ε) := by
  generalize hp : Tm.eapp v ε = s0 at hs
  cases hs with
  | ebeta => simp at hp; obtain ⟨rfl, rfl⟩ := hp; exact ⟨_, rfl, rfl⟩
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    exact hp.1 ▸ hv
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    exact not_value_abort (hp.1 ▸ hv)
  | _ => simp at hp

theorem step_tapp_val {v s : Tm} {τ : Ty} {α : Act} (hv : Value v) (hs : Step (.tapp v τ) α s) :
    ∃ bs u, v = .tlam bs u ∧ s = u.substT0 (.ty τ) := by
  generalize hp : Tm.tapp v τ = s0 at hs
  cases hs with
  | tbeta => simp at hp; obtain ⟨rfl, rfl⟩ := hp; exact ⟨_, _, rfl, rfl⟩
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    exact hp.1 ▸ hv
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    exact not_value_abort (hp.1 ▸ hv)
  | _ => simp at hp

theorem step_proj_val {v s : Tm} {i : Nat} {α : Act} (hv : Value v) (hs : Step (.proj v i) α s) :
    ∃ vs, v = .tup vs ∧ vs[i]? = some s := by
  generalize hp : Tm.proj v i = s0 at hs
  cases hs with
  | proj _ hi => simp at hp; obtain ⟨rfl, rfl⟩ := hp; exact ⟨_, rfl, hi⟩
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    exact hp.1 ▸ hv
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    exact not_value_abort (hp.1 ▸ hv)
  | _ => simp at hp

theorem step_op_val {o : Nat} {v s : Tm} {α : Act} (hv : Value v) (hs : Step (.op o v) α s) :
    BaseVal (Sig.tout o) s := by
  generalize hp : Tm.op o v = s0 at hs
  cases hs with
  | op _ hr => simp at hp; obtain ⟨rfl, rfl⟩ := hp; exact hr
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    exact hp.2 ▸ hv
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    exact not_value_abort (hp.2 ▸ hv)
  | _ => simp at hp

/-- Results of `==` on two values. -/
theorem step_eq_val {v w s : Tm} {α : Act} (hv : Value v) (hw : Value w)
    (hs : Step (.eq v w) α s) :
    (∃ b, s = .bool b) ∨ s = .abort ∨
    (∃ v₁ w₁ vs ws, v = .tup (v₁ :: vs) ∧ w = .tup (w₁ :: ws) ∧
      s = .ite (.eq v₁ w₁) (.eq (.tup vs) (.tup ws)) (.bool false)) ∨
    (∃ R vs ws, v = .recv R vs ∧ w = .recv R ws ∧ s = .eq (.tup vs) (.tup ws)) := by
  generalize hp : Tm.eq v w = s0 at hs
  cases hs with
  | eqInt => exact Or.inl ⟨_, rfl⟩
  | eqBool => exact Or.inl ⟨_, rfl⟩
  | eqUnit => exact Or.inl ⟨_, rfl⟩
  | eqNil => exact Or.inl ⟨_, rfl⟩
  | eqCons =>
    simp at hp; obtain ⟨rfl, rfl⟩ := hp
    exact Or.inr (Or.inr (Or.inl ⟨_, _, _, _, rfl, rfl, rfl⟩))
  | eqRec =>
    simp at hp; obtain ⟨rfl, rfl⟩ := hp
    exact Or.inr (Or.inr (Or.inr ⟨_, _, _, rfl, rfl, rfl⟩))
  | eqFun => exact Or.inr (Or.inl rfl)
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    · exact hp.1 ▸ hv
    · exact hp.2 ▸ hw
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    · exact not_value_abort (hp.1 ▸ hv)
    · exact not_value_abort (hp.2 ▸ hw)
  | _ => simp at hp

/-- Results of `<` on two values. -/
theorem step_lt_val {v w s : Tm} {α : Act} (hv : Value v) (hw : Value w)
    (hs : Step (.lt v w) α s) :
    (∃ b, s = .bool b) ∨
    (∃ ts ts' v₁ w₁, v = .tup ts ∧ w = .tup ts' ∧ v₁ ∈ ts ∧ w₁ ∈ ts' ∧ s = .lt v₁ w₁) ∨
    (∃ R vs ws, v = .recv R vs ∧ w = .recv R ws ∧ s = .lt (.tup vs) (.tup ws)) := by
  generalize hp : Tm.lt v w = s0 at hs
  cases hs with
  | ltInt => exact Or.inl ⟨_, rfl⟩
  | ltBool => exact Or.inl ⟨_, rfl⟩
  | ltSame => exact Or.inl ⟨_, rfl⟩
  | ltLex h1 h2 =>
    simp at hp; obtain ⟨rfl, rfl⟩ := hp
    exact Or.inr (Or.inl ⟨_, _, _, _, rfl, rfl, by simp [h1], by simp [h2], rfl⟩)
  | ltRec =>
    simp at hp; obtain ⟨rfl, rfl⟩ := hp
    exact Or.inr (Or.inr ⟨_, _, _, rfl, rfl, rfl⟩)
  | @ctx F u α' u' hG hst _ =>
    exfalso; apply value_no_step hst
    cases F <;> simp [Frame.plug] at hp
    · exact hp.1 ▸ hv
    · exact hp.2 ▸ hw
  | @abortF F hG =>
    exfalso; cases F <;> simp [Frame.plug] at hp
    · exact not_value_abort (hp.1 ▸ hv)
    · exact not_value_abort (hp.2 ▸ hw)
  | _ => simp at hp

/-! ### `Ev`: termination with a postcondition -/

/-- `Ev V t`: every reduction sequence from `t` is finite, and every value reached is in `V`.
    (Stuck terms and `abort` are allowed; Progress and Preservation exclude them separately.) -/
inductive Ev (V : Tm → Prop) : Tm → Prop where
  | intro {t : Tm} : (Value t → V t) → (∀ α t', Step t α t' → Ev V t') → Ev V t

section EvLemmas
variable {V W : Tm → Prop}

theorem Ev.val {v : Tm} (hv : Value v) (h : V v) : Ev V v :=
  .intro (fun _ => h) (fun _ _ hs => (value_no_step hs hv).elim)

theorem Ev.abort : Ev V .abort :=
  .intro (fun h => (not_value_abort h).elim) (fun _ _ hs => (abort_no_step hs).elim)

theorem Ev.stuck {t : Tm} (hnv : ¬ Value t) (hs : ∀ α t', ¬ Step t α t') : Ev V t :=
  .intro (fun h => (hnv h).elim) (fun α t' h => (hs α t' h).elim)

theorem Ev.mono (hVW : ∀ v, V v → W v) {t : Tm} (h : Ev V t) : Ev W t := by
  induction h with
  | intro hv _ ih => exact .intro (fun h => hVW _ (hv h)) (fun α t' hs => ih α t' hs)

theorem Ev.value_of {v : Tm} (h : Ev V v) (hv : Value v) : V v := by
  cases h with
  | intro h1 _ => exact h1 hv

theorem Ev.of_value_eq {t : Tm} (h : Ev V t) (hstep : ∀ α t', Step t α t' → Ev V t') : Ev V t := h

/-- The frame lemma: if `t` terminates in `V`, and `F[v]` terminates in `W` for every `v ∈ V`,
    then `F[t]` terminates in `W`. Not for `with` bodies, which capture operations. -/
theorem Ev.frame {F : Frame} (hF : F.ok) (hw : ∀ l h, F ≠ .withB l h) {t : Tm} (h : Ev V t)
    (hk : ∀ v, Value v → V v → Ev W (F.plug v)) : Ev W (F.plug t) := by
  induction h with
  | @intro t hv _ ih =>
    by_cases hval : Value t
    · exact hk t hval (hv hval)
    · refine .intro (fun h => (hval (value_plug h)).elim) ?_
      intro α s hs
      rcases step_frame_inv hF hval hw hs with ⟨t', hst, rfl⟩ | ⟨rfl, rfl⟩
      · exact ih α t' hst
      · exact .abort

end EvLemmas

/-- `Ev` implies strong normalization: no infinite reduction sequence. -/
def SN (t : Tm) : Prop := Acc (fun t' t => ∃ α, Step t α t') t

theorem Ev.sn {V : Tm → Prop} {t : Tm} (h : Ev V t) : SN t := by
  induction h with
  | intro _ _ ih => exact Acc.intro _ (fun t' ⟨α, hs⟩ => ih α t' hs)

/-! ### Comparisons terminate -/

/-- A size that also decreases from a record to the tuple of its fields. -/
noncomputable def msize (t : Tm) : Nat := sizeOf t + match t with | .recv _ _ => 1 | _ => 0

theorem msize_le (t : Tm) : msize t ≤ sizeOf t + 1 := by
  unfold msize; split <;> omega

theorem Ev.bool {b : Bool} : Ev (BaseVal .bool) (.bool b) := Ev.val (.bool b) (.bool b)

theorem ev_ite_bool {V : Tm → Prop} {t₁ t₂ : Tm} (h₁ : Ev V t₁) (h₂ : Ev V t₂) :
    ∀ c, Value c → BaseVal .bool c → Ev V (Frame.plug (.iteF t₁ t₂) c) := by
  intro c _ hc
  cases hc with
  | bool b =>
    refine .intro (fun h => by simp [Frame.plug] at h) ?_
    intro α s hs
    rcases step_ite_bool hs with rfl | rfl
    · exact h₁
    · exact h₂

theorem ev_eq_aux : ∀ n, ∀ v w, msize v < n → Value v → Value w → Ev (BaseVal .bool) (.eq v w)
  | 0, _, _, h, _, _ => absurd h (Nat.not_lt_zero _)
  | n + 1, v, w, hn, hv, hw => by
    refine .intro (fun h => by simp at h) ?_
    intro α s hs
    rcases step_eq_val hv hw hs with ⟨b, rfl⟩ | rfl | ⟨v₁, w₁, vs, ws, rfl, rfl, rfl⟩ |
      ⟨R, vs, ws, rfl, rfl, rfl⟩
    · exact .bool
    · exact .abort
    · have hvs := (value_tup_iff _).mp hv
      have hws := (value_tup_iff _).mp hw
      simp only [List.mem_cons, forall_eq_or_imp] at hvs hws
      have := msize_le v₁
      have e1 := ev_eq_aux n v₁ w₁ (by simp [msize] at hn; omega) hvs.1 hws.1
      have e2 := ev_eq_aux n (.tup vs) (.tup ws) (by simp [msize] at hn ⊢; omega)
        (.tup _ hvs.2) (.tup _ hws.2)
      exact Ev.frame (F := .iteF _ _) trivial (fun _ _ h => by cases h) e1
        (ev_ite_bool e2 .bool)
    · have hvs := (value_recv_iff _ _).mp hv
      have hws := (value_recv_iff _ _).mp hw
      exact ev_eq_aux n (.tup vs) (.tup ws) (by simp [msize] at hn ⊢; omega)
        (.tup _ hvs) (.tup _ hws)

theorem ev_eq {v w : Tm} (hv : Value v) (hw : Value w) : Ev (BaseVal .bool) (.eq v w) :=
  ev_eq_aux _ v w (Nat.lt_succ_self _) hv hw

theorem ev_lt_aux : ∀ n, ∀ v w, msize v < n → Value v → Value w → Ev (BaseVal .bool) (.lt v w)
  | 0, _, _, h, _, _ => absurd h (Nat.not_lt_zero _)
  | n + 1, v, w, hn, hv, hw => by
    refine .intro (fun h => by simp at h) ?_
    intro α s hs
    rcases step_lt_val hv hw hs with ⟨b, rfl⟩ | ⟨ts, ts', v₁, w₁, rfl, rfl, h1, h2, rfl⟩ |
      ⟨R, vs, ws, rfl, rfl, rfl⟩
    · exact .bool
    · have hvs := (value_tup_iff _).mp hv
      have hws := (value_tup_iff _).mp hw
      have := List.sizeOf_lt_of_mem h1
      have := msize_le v₁
      exact ev_lt_aux n v₁ w₁ (by simp [msize] at hn; omega) (hvs _ h1) (hws _ h2)
    · have hvs := (value_recv_iff _ _).mp hv
      have hws := (value_recv_iff _ _).mp hw
      exact ev_lt_aux n (.tup vs) (.tup ws) (by simp [msize] at hn ⊢; omega)
        (.tup _ hvs) (.tup _ hws)

theorem ev_lt {v w : Tm} (hv : Value v) (hw : Value w) : Ev (BaseVal .bool) (.lt v w) :=
  ev_lt_aux _ v w (Nat.lt_succ_self _) hv hw

/-! ### The semantic types -/

/-- The candidate for an effect variable (whose type-level slot holds no type). -/
def cunit : Tm → Prop := BaseVal .unit

/-- What a provider for `ℓ` must satisfy: its operations terminate on arguments of the right
    type, with a result of the right type. -/
def SemProv (l : Label) (v : Tm) : Prop :=
  ∀ l' hs, v = .prov l' hs → ∀ o h, Sig.lbl o = l → hs[o]? = some h → Value h ∧
    ∀ τ b, h = .lam τ b → ∀ w, BaseVal (Sig.tin o) w → Ev (BaseVal (Sig.tout o)) (b.subst0 w)

mutual
/-- `⟦τ⟧ρ`, a set of closed values. -/
def SemTy : Ty → (Nat → Tm → Prop) → Tm → Prop
  | .base b, _ => BaseVal b
  | .arr a _ b, ρ => fun v => ∀ τ t, v = .lam τ t → ∀ w, Value w → SemTy a ρ w →
      Ev (SemTy b ρ) (t.subst0 w)
  | .eall τ, ρ => fun v => ∀ u, v = .elam u → ∀ ε, Ev (SemTy τ (fun n => match n with
      | 0 => cunit | n + 1 => ρ n)) (u.substT0 (.eff ε))
  | .tvar n, ρ => ρ n
  | .tall _ τ, ρ => fun v => ∀ bs u, v = .tlam bs u → ∀ (τ' : Ty) (C : Tm → Prop),
      Ev (SemTy τ (fun n => match n with | 0 => C | n + 1 => ρ n)) (u.substT0 (.ty τ'))
  | .prod τs, ρ => fun v => ∀ vs, v = .tup vs → SemL τs ρ vs
  | .named _ _, _ => fun _ => True
  | .list _, _ => fun _ => True
  | .option _, _ => fun _ => True
  | .map _ _, _ => fun _ => True
  | .result _ _, _ => fun _ => True
  | .heap _, _ => fun _ => True
  | .prov l _, _ => SemProv l
def SemL : List Ty → (Nat → Tm → Prop) → List Tm → Prop
  | [], _, [] => True
  | τ :: τs, ρ, v :: vs => SemTy τ ρ v ∧ SemL τs ρ vs
  | _, _, _ => False
end

/-- Extending a candidate environment. -/
def ccons (C : Tm → Prop) (ρ : Nat → Tm → Prop) : Nat → Tm → Prop
  | 0 => C
  | n + 1 => ρ n

theorem SemTy.eall_eq (τ : Ty) (ρ : Nat → Tm → Prop) (v : Tm) :
    SemTy (.eall τ) ρ v = ∀ u, v = .elam u → ∀ ε, Ev (SemTy τ (ccons cunit ρ)) (u.substT0 (.eff ε)) := by
  simp only [SemTy]
  have : (fun n => match n with | 0 => cunit | n + 1 => ρ n) = ccons cunit ρ := by
    funext n; cases n <;> rfl
  rw [this]

theorem SemTy.tall_eq (bs : List Bound) (τ : Ty) (ρ : Nat → Tm → Prop) (v : Tm) :
    SemTy (.tall bs τ) ρ v = ∀ bs' u, v = .tlam bs' u → ∀ (τ' : Ty) (C : Tm → Prop),
      Ev (SemTy τ (ccons C ρ)) (u.substT0 (.ty τ')) := by
  simp only [SemTy]
  have : ∀ C : Tm → Prop, (fun n => match n with | 0 => C | n + 1 => ρ n) = ccons C ρ := by
    intro C; funext n; cases n <;> rfl
  simp only [this]

theorem SemL.iff (τs : List Ty) (ρ : Nat → Tm → Prop) (vs : List Tm) :
    SemL τs ρ vs ↔ vs.length = τs.length ∧ ∀ p ∈ vs.zip τs, SemTy p.2 ρ p.1 := by
  induction τs generalizing vs with
  | nil => cases vs <;> simp [SemL]
  | cons τ τs ih =>
    cases vs with
    | nil => simp [SemL]
    | cons v vs =>
      simp only [SemL, ih, List.length_cons, List.zip_cons_cons, List.mem_cons, forall_eq_or_imp,
        Nat.add_right_cancel_iff]
      exact ⟨fun ⟨a, b, c⟩ => ⟨b, a, c⟩, fun ⟨a, b, c⟩ => ⟨b, a, c⟩⟩

theorem SemL.map_eq {f : Ty → Ty} {ρ ρ' : Nat → Tm → Prop} :
    ∀ (τs : List Ty), (∀ τ ∈ τs, SemTy (f τ) ρ = SemTy τ ρ') → SemL (τs.map f) ρ = SemL τs ρ'
  | [], _ => by funext vs; cases vs <;> simp [SemL]
  | τ :: τs, h => by
    funext vs
    cases vs with
    | nil => simp [SemL]
    | cons v vs =>
      simp only [List.map, SemL]
      rw [h τ (by simp), SemL.map_eq τs (fun τ' h' => h τ' (by simp [h']))]

/-- The renaming lemma for semantic types. -/
theorem SemTy.ren : ∀ (τ : Ty) (r : Nat → Nat) (ρ : Nat → Tm → Prop),
    SemTy (τ.ren r) ρ = SemTy τ (fun n => ρ (r n)) := by
  intro τ
  induction τ using Ty.rec' with
  | arr a ε b iha ihb => intro r ρ; funext v; simp only [Ty.ren, SemTy, iha, ihb]
  | eall τ ih =>
    intro r ρ; funext v; simp only [Ty.ren, SemTy.eall_eq, ih]
    have : (fun n => ccons cunit ρ (upRen r n)) = ccons cunit (fun n => ρ (r n)) := by
      funext n; cases n <;> rfl
    rw [this]
  | tall bs τ ih =>
    intro r ρ; funext v; simp only [Ty.ren, SemTy.tall_eq, ih]
    have : ∀ C, (fun n => ccons C ρ (upRen r n)) = ccons C (fun n => ρ (r n)) := by
      intro C; funext n; cases n <;> rfl
    simp only [this]
  | prod τs ih =>
    intro r ρ; funext v
    simp only [Ty.ren, Ty.renL_eq, SemTy]
    rw [SemL.map_eq τs (fun τ h => ih τ h r ρ)]
  | _ => intros; rfl

/-- The substitution lemma for semantic types. -/
theorem SemTy.subst : ∀ (τ : Ty) (θ : Nat → TArg) (ρ : Nat → Tm → Prop),
    SemTy (τ.subst θ) ρ = SemTy τ (fun n => SemTy (θ n).toTy ρ) := by
  intro τ
  induction τ using Ty.rec' with
  | arr a ε b iha ihb => intro θ ρ; funext v; simp only [Ty.subst, SemTy, iha, ihb]
  | eall τ ih =>
    intro θ ρ; funext v; simp only [Ty.subst, SemTy.eall_eq, ih]
    have : (fun n => SemTy (upS θ n).toTy (ccons cunit ρ)) =
        ccons cunit (fun n => SemTy (θ n).toTy ρ) := by
      funext n; cases n with
      | zero => rfl
      | succ n => simp only [upS, ← TArg.toTy_ren, SemTy.ren]; rfl
    rw [this]
  | tall bs τ ih =>
    intro θ ρ; funext v; simp only [Ty.subst, SemTy.tall_eq, ih]
    have : ∀ C, (fun n => SemTy (upS θ n).toTy (ccons C ρ)) =
        ccons C (fun n => SemTy (θ n).toTy ρ) := by
      intro C; funext n; cases n with
      | zero => rfl
      | succ n => simp only [upS, ← TArg.toTy_ren, SemTy.ren]; rfl
    simp only [this]
  | prod τs ih =>
    intro θ ρ; funext v
    simp only [Ty.subst, Ty.substL_eq, SemTy]
    rw [SemL.map_eq τs (fun τ h => ih τ h θ ρ)]
  | tvar n => intros; rfl
  | _ => intros; rfl

theorem SemTy.inst0 (τ : Ty) (a : TArg) (ρ : Nat → Tm → Prop) :
    SemTy (τ.subst (cons0 a)) ρ = SemTy τ (ccons (SemTy a.toTy ρ) ρ) := by
  rw [SemTy.subst]; congr 1; funext n; cases n <;> rfl

theorem SemTy.sub {s : Bool} {τ τ' : Ty} (h : SubTy s τ τ') : ∀ (ρ : Nat → Tm → Prop) (v : Tm),
    SemTy τ ρ v → SemTy τ' ρ v := by
  induction h with
  | refl => exact fun _ _ h => h
  | arr _ _ _ _ iha ihb =>
    intro ρ v h τ t hv w hw hs
    exact (h τ t hv w hw (iha ρ w hs)).mono (fun u hu => ihb ρ u hu)

theorem SemL.append {ρ : Nat → Tm → Prop} : ∀ {a : List Ty} {x : List Tm} {b : List Ty}
    {y : List Tm}, SemL a ρ x → SemL b ρ y → SemL (a ++ b) ρ (x ++ y)
  | [], [], _, _, _, h => h
  | _ :: _, _ :: _, _, _, ⟨h1, h2⟩, h => ⟨h1, SemL.append h2 h⟩
  | [], _ :: _, _, _, h, _ => h.elim
  | _ :: _, [], _, _, h, _ => h.elim

theorem SemL.get {ρ : Nat → Tm → Prop} : ∀ {τs : List Ty} {vs : List Tm} {i : Nat} {τ : Ty}
    {v : Tm}, SemL τs ρ vs → τs[i]? = some τ → vs[i]? = some v → SemTy τ ρ v
  | [], [], _, _, _, _, h, _ => by simp at h
  | τ :: τs, v :: vs, 0, _, _, ⟨h1, _⟩, h, h' => by simp at h h'; subst h; subst h'; exact h1
  | τ :: τs, v :: vs, i + 1, _, _, ⟨_, h2⟩, h, h' => SemL.get h2 (by simpa using h) (by simpa using h')
  | [], _ :: _, _, _, _, h, _, _ => h.elim
  | _ :: _, [], _, _, _, h, _, _ => h.elim

/-! ### Substitution algebra used by the fundamental lemma -/

def tscons (w : Tm) (γ : Nat → Tm) : Nat → Tm
  | 0 => w
  | n + 1 => γ n

theorem tm_ren_succ_subst0 (x r : Tm) : (x.ren Nat.succ).subst0 r = x := by
  simp only [Tm.subst0, Tm.subst_ren]
  have : (tcons r ∘ Nat.succ) = Tm.var := rfl
  rw [this, Tm.subst_var]

theorem upTm_subst0 (t : Tm) (γ : Nat → Tm) (w : Tm) :
    (t.subst (upTm γ)).subst0 w = t.subst (tscons w γ) := by
  simp only [Tm.subst0, Tm.subst_subst]
  congr 1; funext n; cases n with
  | zero => rfl
  | succ n => simp only [Tm.comp, upTm]; exact tm_ren_succ_subst0 _ _

theorem Tm.substT_var : ∀ (t : Tm), t.substT TArg.var = t := by
  intro t
  rw [show (TArg.var) = (fun n => TArg.var (id n)) from rfl, ← Tm.renT_eq_substT]
  induction t using Tm.rec' with
  | elam v ih => simp [Tm.renT, upRen_id, ih]
  | tlam bs v ih => simp [Tm.renT, upRen_id, ih]
  | lam τ t ih => simp [Tm.renT, ih, Ty.ren_eq_subst, Ty.subst_id]
  | tapp t τ ih => simp [Tm.renT, ih, Ty.ren_eq_subst, Ty.subst_id]
  | eapp t ε ih =>
    simp only [Tm.renT, ih, Eff.ren]
    have : (fun n => Eff.evar (id n)) = Eff.evar := rfl
    rw [this, Eff.subst_evar]
  | tup ts ih =>
    simp only [Tm.renT, Tm.renTL_eq]; congr 1
    conv => rhs; rw [← List.map_id ts]
    exact List.map_congr_left ih
  | recv R ts ih =>
    simp only [Tm.renT, Tm.renTL_eq]; congr 1
    conv => rhs; rw [← List.map_id ts]
    exact List.map_congr_left ih
  | prov l ts ih =>
    simp only [Tm.renT, Tm.renTL_eq]; congr 1
    conv => rhs; rw [← List.map_id ts]
    exact List.map_congr_left ih
  | _ => simp_all [Tm.renT]

theorem upTmT_substT0 (v : Tm) (θ : Nat → TArg) (γ : Nat → Tm) (a : TArg) :
    ((v.substT (upS θ)).subst (upTmT γ)).substT0 a =
      (v.substT (TArg.comp (upS θ) (cons0 a))).subst γ := by
  simp only [Tm.substT0, Tm.substT_subst, Tm.substT_substT]
  congr 1; funext n
  simp only [upTmT, Tm.substT_renT]
  have : (cons0 a ∘ Nat.succ) = TArg.var := rfl
  rw [this, Tm.substT_var]

theorem Frame.plug_subst (F : Frame) (t : Tm) (σ : Nat → Tm) :
    (F.plug t).subst σ = (F.subst σ).plug (t.subst σ) := by
  cases F <;> simp [Frame.plug, Frame.subst, Tm.subst]

theorem Frame.ren_succ_subst0 (F : Frame) (r : Tm) : (F.ren Nat.succ).subst (tcons r) = F := by
  have h1 : ∀ x : Tm, (x.ren Nat.succ).subst (tcons r) = x := fun x => tm_ren_succ_subst0 x r
  have h2 : ∀ x : Tm, (x.ren (upRen Nat.succ)).subst (upTm (tcons r)) = x := by
    intro x
    rw [Tm.subst_ren, upTm_ren]
    have : (tcons r ∘ Nat.succ) = Tm.var := rfl
    rw [this, upTm_var, Tm.subst_var]
  have h3 : ∀ xs : List Tm, (xs.map (Tm.ren Nat.succ)).map (Tm.subst (tcons r)) = xs := by
    intro xs; simp only [List.map_map]
    conv => rhs; rw [← List.map_id xs]
    exact List.map_congr_left (fun x _ => h1 x)
  cases F <;> simp only [Frame.ren, Frame.subst, h1, h2, h3]

theorem calls_arg {t : Tm} {o : Nat} {v k : Tm} (hc : Calls t o v k) : BaseVal (Sig.tin o) v := by
  induction hc with
  | here hv => exact hv
  | frame _ _ _ ih => exact ih

theorem calls_step {t : Tm} {o : Nat} {v k : Tm} (hc : Calls t o v k) {r : Tm}
    (hr : BaseVal (Sig.tout o) r) : Step t (.lab (Sig.lbl o)) (k.subst0 r) := by
  induction hc with
  | here hv => exact .op hv hr
  | @frame F t o v k hok hcap _ ih =>
    have : ((F.ren Nat.succ).plug k).subst0 r = F.plug (k.subst0 r) := by
      simp only [Tm.subst0, Frame.plug_subst, Frame.ren_succ_subst0]
    rw [this]
    exact .ctx hok (ih hr) (fun l hl hc => by cases hl; exact hcap hc)

/-! ### `with` terminates when its provider's operations do -/

theorem ev_with {l : Label} {h : Tm} (hh : Value h) (hp : SemProv l h) {V : Tm → Prop} {t : Tm}
    (ht : Ev V t) : Ev V (.with_ l h t) := by
  induction ht with
  | @intro t hv _ ih =>
    refine .intro (fun h => (not_value_with _ _ _ h).elim) ?_
    intro α s hs
    rcases step_with_inv hh hs with ⟨t', hst, _, rfl⟩ | ⟨rfl, rfl⟩ | ⟨hval, rfl⟩ |
      ⟨l', hs', o, f, v, k, rfl, hf, hc, hl, rfl⟩
    · exact ih α t' hst
    · exact .abort
    · exact .val hval (hv hval)
    · obtain ⟨hfv, hsem⟩ := hp l' hs' rfl o f hl hf
      have hv' := calls_arg hc
      have happ : Ev (BaseVal (Sig.tout o)) (.app f v) := by
        refine .intro (fun h => (not_value_app _ _ h).elim) ?_
        intro α' s' hs'
        obtain ⟨τ, b, rfl, rfl⟩ := step_app_val hfv hv'.value hs'
        exact hsem τ b rfl v hv'
      refine Ev.frame (F := .letF _) trivial (fun _ _ h => by cases h) happ ?_
      intro r hrv hr
      refine .intro (fun h => (not_value_let _ _ h).elim) ?_
      intro α' s' hstep
      rw [step_let_val hrv hstep]
      simp only [Tm.subst0, Tm.subst]
      rw [show ((Tm.prov l' hs').ren Nat.succ).subst (tcons r) = Tm.prov l' hs' from
        tm_ren_succ_subst0 _ r]
      exact ih _ _ (calls_step hc hr)

/-! ### The fundamental lemma -/

def SemCtx (Γ : List Ty) (ρ : Nat → Tm → Prop) (γ : Nat → Tm) : Prop :=
  ∀ n τ, Γ[n]? = some τ → Value (γ n) ∧ SemTy τ ρ (γ n)

theorem SemCtx.cons {Γ : List Ty} {ρ : Nat → Tm → Prop} {γ : Nat → Tm} (h : SemCtx Γ ρ γ)
    {τ : Ty} {w : Tm} (hv : Value w) (hw : SemTy τ ρ w) : SemCtx (τ :: Γ) ρ (tscons w γ) := by
  intro n τ' hn
  cases n with
  | zero => simp at hn; subst hn; exact ⟨hv, hw⟩
  | succ n => exact h n τ' (by simpa using hn)

theorem SemCtx.shift {Γ : List Ty} {ρ : Nat → Tm → Prop} {γ : Nat → Tm} (h : SemCtx Γ ρ γ)
    (C : Tm → Prop) : SemCtx (shiftCtx Γ) (ccons C ρ) γ := by
  intro n τ hn
  simp only [shiftCtx, List.getElem?_map, Option.map_eq_some_iff] at hn
  obtain ⟨τ0, h0, rfl⟩ := hn
  obtain ⟨h1, h2⟩ := h n τ0 h0
  refine ⟨h1, ?_⟩
  rw [SemTy.ren]; exact h2

theorem not_withB_appL (t : Tm) : ∀ l h, Frame.appL t ≠ .withB l h := fun _ _ h => by cases h

theorem fundamental {m : Mode} {Δ : List Kind} {Γ : List Ty} {t : Tm} {τ : Ty} {ε : Eff}
    (h : HasType m Δ Γ t τ ε) :
    ∀ (θ : Nat → TArg) (γ : Nat → Tm) (ρ : Nat → Tm → Prop), SemCtx Γ ρ γ →
      Ev (SemTy τ ρ) ((t.substT θ).subst γ) := by
  induction h with
  | var hn =>
    intro θ γ ρ hγ
    obtain ⟨h1, h2⟩ := hγ _ _ hn
    exact .val h1 h2
  | int n => intros; exact .val (.int n) (.int n)
  | bool b => intros; exact .val (.bool b) (.bool b)
  | unit => intros; exact .val .unit .unit
  | lam _ ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine .val (.lam _ _) ?_
    intro τ' t' heq w hw hsw
    cases heq
    rw [upTm_subst0]
    exact ih θ _ ρ (hγ.cons hw hsw)
  | app _ _ ih₁ ih₂ =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .appL _) trivial (fun _ _ h => by cases h) (ih₁ θ γ ρ hγ) ?_
    intro v₁ hv₁ hs₁
    refine Ev.frame (F := .appR v₁) hv₁ (fun _ _ h => by cases h) (ih₂ θ γ ρ hγ) ?_
    intro v₂ hv₂ hs₂
    refine .intro (fun h => (not_value_app _ _ h).elim) ?_
    intro α s hs
    obtain ⟨τ, b, rfl, rfl⟩ := step_app_val hv₁ hv₂ hs
    exact hs₁ τ b rfl v₂ hv₂ hs₂
  | let_ _ _ ih₁ ih₂ =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .letF _) trivial (fun _ _ h => by cases h) (ih₁ θ γ ρ hγ) ?_
    intro v hv hs
    refine .intro (fun h => (not_value_let _ _ h).elim) ?_
    intro α s hs'
    rw [step_let_val hv hs', upTm_subst0]
    exact ih₂ θ _ ρ (hγ.cons hv hs)
  | ite _ _ _ ih₀ ih₁ ih₂ =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    exact Ev.frame (F := .iteF _ _) trivial (fun _ _ h => by cases h) (ih₀ θ γ ρ hγ)
      (ev_ite_bool (ih₁ θ γ ρ hγ) (ih₂ θ γ ρ hγ))
  | op _ ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .opF _) trivial (fun _ _ h => by cases h) (ih θ γ ρ hγ) ?_
    intro v hv _
    refine .intro (fun h => (not_value_op _ _ h).elim) ?_
    intro α s hs
    have hr := step_op_val hv hs
    exact .val hr.value hr
  | abort => intros; exact .abort
  | sub _ _ hst ih =>
    intro θ γ ρ hγ
    exact (ih θ γ ρ hγ).mono (SemTy.sub hst ρ)
  | egen hv _ ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine .val (.elam _) ?_
    rw [SemTy.eall_eq]
    intro u heq ε
    cases heq
    rw [upTmT_substT0]
    exact ih _ γ _ (hγ.shift cunit)
  | @einst Δ Γ t τ ε ε' _ ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .eappF _) trivial (fun _ _ h => by cases h) (ih θ γ ρ hγ) ?_
    intro v hv hs
    refine .intro (fun h => (not_value_eapp _ _ h).elim) ?_
    intro α s hs'
    obtain ⟨u, rfl, rfl⟩ := step_eapp_val hv hs'
    rw [SemTy.eall_eq] at hs
    rw [SemTy.inst0]
    exact hs u rfl _
  | tgen hv _ ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine .val (.tlam _ _) ?_
    rw [SemTy.tall_eq]
    intro bs' u heq τ' C
    cases heq
    rw [upTmT_substT0]
    exact ih _ γ _ (hγ.shift C)
  | @tinst Δ Γ t bs τ τ' ε _ _ ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .tappF _) trivial (fun _ _ h => by cases h) (ih θ γ ρ hγ) ?_
    intro v hv hs
    refine .intro (fun h => (not_value_tapp _ _ h).elim) ?_
    intro α s hs'
    obtain ⟨bs', u, rfl, rfl⟩ := step_tapp_val hv hs'
    rw [SemTy.tall_eq] at hs
    rw [SemTy.inst0]
    exact hs bs' u rfl _ _
  | eqSafe _ _ _ ih₁ ih₂ =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .eqL _) trivial (fun _ _ h => by cases h) (ih₁ θ γ ρ hγ) ?_
    intro v₁ hv₁ _
    exact Ev.frame (F := .eqR v₁) hv₁ (fun _ _ h => by cases h) (ih₂ θ γ ρ hγ)
      (fun v₂ hv₂ _ => ev_eq hv₁ hv₂)
  | eqPanic _ _ _ _ ih₁ ih₂ =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .eqL _) trivial (fun _ _ h => by cases h) (ih₁ θ γ ρ hγ) ?_
    intro v₁ hv₁ _
    exact Ev.frame (F := .eqR v₁) hv₁ (fun _ _ h => by cases h) (ih₂ θ γ ρ hγ)
      (fun v₂ hv₂ _ => ev_eq hv₁ hv₂)
  | lt _ _ _ ih₁ ih₂ =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .ltL _) trivial (fun _ _ h => by cases h) (ih₁ θ γ ρ hγ) ?_
    intro v₁ hv₁ _
    exact Ev.frame (F := .ltR v₁) hv₁ (fun _ _ h => by cases h) (ih₂ θ γ ρ hγ)
      (fun v₂ hv₂ _ => ev_lt hv₁ hv₂)
  | @tup Δ Γ ts τs ε hl _ ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst, Tm.substTL_eq, Tm.substL_eq, List.map_map]
    rw [show (Tm.subst γ ∘ Tm.substT θ) = (fun t => (t.substT θ).subst γ) from rfl]
    -- the components, as a list of terminating terms
    have key : ∀ (rest : List Tm) (τs₂ : List Ty) (vs : List Tm) (τs₁ : List Ty),
        rest.length = τs₂.length →
        (∀ p ∈ rest.zip τs₂, Ev (SemTy p.2 ρ) p.1) →
        (∀ v ∈ vs, Value v) → SemL τs₁ ρ vs →
        Ev (SemTy (.prod (τs₁ ++ τs₂)) ρ) (.tup (vs ++ rest)) := by
      intro rest
      induction rest with
      | nil =>
        intro τs₂ vs τs₁ hl' _ hvs hsl
        cases τs₂ with
        | cons => simp at hl'
        | nil =>
          simp only [List.append_nil]
          exact .val (.tup _ hvs) (fun vs' heq => by cases heq; exact hsl)
      | cons t rest ihr =>
        intro τs₂ vs τs₁ hl' hz hvs hsl
        cases τs₂ with
        | nil => simp at hl'
        | cons τ τs₂ =>
          have ht : Ev (SemTy τ ρ) t := hz (t, τ) (by simp)
          refine Ev.frame (F := .tupF vs rest) hvs (fun _ _ h => by cases h) ht ?_
          intro v hv hsv
          simp only [Frame.plug]
          have e1 : vs ++ v :: rest = (vs ++ [v]) ++ rest := by simp
          have e2 : τs₁ ++ τ :: τs₂ = (τs₁ ++ [τ]) ++ τs₂ := by simp
          rw [e1, e2]
          exact ihr τs₂ (vs ++ [v]) (τs₁ ++ [τ]) (by simpa using hl')
            (fun p hp => hz p (by simp [hp]))
            (fun u hu => by simp at hu; rcases hu with hu | rfl; exact hvs u hu; exact hv)
            (SemL.append hsl ⟨hsv, trivial⟩)
    have := key (ts.map (fun t => (t.substT θ).subst γ)) τs [] [] (by simpa using hl)
      (by
        intro p hp
        rw [List.zip_map_left, List.mem_map] at hp
        obtain ⟨q, hq, rfl⟩ := hp
        exact ih q hq θ γ ρ hγ)
      (by simp) trivial
    simpa using this
  | @proj Δ Γ t τs i τ ε _ hi ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .projF i) trivial (fun _ _ h => by cases h) (ih θ γ ρ hγ) ?_
    intro v hv hs
    refine .intro (fun h => (not_value_proj _ _ h).elim) ?_
    intro α s hs'
    obtain ⟨vs, rfl, hvi⟩ := step_proj_val hv hs'
    have hsl := hs vs rfl
    have hsv := (value_tup_iff _).mp hv
    exact .val (hsv _ (List.mem_of_getElem? hvi)) (SemL.get hsl hi hvi)
  | with_ _ _ _ ih₁ ih₂ =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst]
    refine Ev.frame (F := .withP _ _) trivial (fun _ _ h => by cases h) (ih₁ θ γ ρ hγ) ?_
    intro h hh hsh
    exact ev_with hh hsh (ih₂ θ γ ρ hγ)
  | recv _ _ hv _ _ =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst, Tm.substTL_eq, Tm.substL_eq, List.map_map]
    refine .val ?_ trivial
    refine .recv _ _ (forall_mem_map (fun v h => ((hv v h).substT θ).subst γ))
  | @prov Δ Γ l hs εl _ hval _ ih =>
    intro θ γ ρ hγ
    simp only [Tm.substT, Tm.subst, Tm.substTL_eq, Tm.substL_eq, List.map_map]
    refine .val (.prov _ _) ?_
    intro l' hs' heq o h ho hh
    cases heq
    simp only [List.getElem?_map, Option.map_eq_some_iff] at hh
    obtain ⟨h0, hh0, rfl⟩ := hh
    have hv0 : Value ((h0.substT θ).subst γ) := ((hval o h0 ho hh0).substT θ).subst γ
    refine ⟨hv0, ?_⟩
    intro τ b heq w hw
    have := (ih o h0 ho hh0 θ γ ρ hγ).value_of hv0
    exact this τ b heq w hw.value hw

theorem Tm.subst_substT_var (t : Tm) : (t.substT TArg.var).subst Tm.var = t := by
  rw [Tm.substT_var, Tm.subst_var]

/-- Every closed well-typed term terminates (in every mode). -/
theorem termination {m : Mode} {t : Tm} {τ : Ty} {ε : Eff} (h : HasType m [] [] t τ ε) :
    Ev (SemTy τ (fun _ _ => True)) t := by
  have := fundamental h TArg.var Tm.var (fun _ _ => True) (fun n τ hn => by simp at hn)
  rwa [Tm.subst_substT_var] at this

end Drics
