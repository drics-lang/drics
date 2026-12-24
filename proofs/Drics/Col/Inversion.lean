/-
  (Analysis copy of `Drics/Inversion.lean` for the coloured judgment of Theorem 6.)
  Inversion (generation) lemmas for the typing judgment, canonical forms, and the typing of
  evaluation frames and of `Calls`.
-/
import Drics.Col.Lemmas
import Drics.Inversion

namespace Drics.Col

variable [Sig] [Coloring]

section Inv
variable {m : Mode} {Δ : List Kind} {Γ : List Ty}

theorem inv_lam {τ₁ : Ty} {t : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.lam τ₁ t) T ε) :
    ∃ ε' τ₂, HasType m Δ (τ₁ :: Γ) t τ₂ ε' ∧ SubTy m.invariantArg (.arr τ₁ ε' τ₂) T := by
  generalize hs : Tm.lam τ₁ t = s at h
  induction h with
  | lam h' => cases hs; exact ⟨_, _, h', .refl _⟩
  | sub _ _ hst ih => obtain ⟨ε', τ₂, h1, h2⟩ := ih hs; exact ⟨ε', τ₂, h1, h2.trans hst⟩
  | _ => cases hs

theorem inv_elam {v : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.elam v) T ε) :
    ∃ τ, HasType m (.eff :: Δ) (shiftCtx Γ) v τ ∅ ∧ T = .eall τ := by
  generalize hs : Tm.elam v = s at h
  induction h with
  | egen _ h' => cases hs; exact ⟨_, h', rfl⟩
  | sub _ _ hst ih =>
    obtain ⟨τ, h1, rfl⟩ := ih hs
    exact ⟨τ, h1, (hst.eq_of_not_arr' (fun _ _ _ h => by cases h)).symm⟩
  | _ => cases hs

theorem inv_tlam {bs : List Bound} {v : Tm} {T : Ty} {ε : Eff}
    (h : HasType m Δ Γ (.tlam bs v) T ε) :
    ∃ τ, HasType m (.ty bs :: Δ) (shiftCtx Γ) v τ ∅ ∧ T = .tall bs τ := by
  generalize hs : Tm.tlam bs v = s at h
  induction h with
  | tgen _ h' => cases hs; exact ⟨_, h', rfl⟩
  | sub _ _ hst ih =>
    obtain ⟨τ, h1, rfl⟩ := ih hs
    exact ⟨τ, h1, (hst.eq_of_not_arr' (fun _ _ _ h => by cases h)).symm⟩
  | _ => cases hs

theorem inv_app {t₁ t₂ : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.app t₁ t₂) T ε) :
    ∃ τ₁ εf τ₂ ε₁ ε₂, HasType m Δ Γ t₁ (.arr τ₁ εf τ₂) ε₁ ∧ HasType m Δ Γ t₂ τ₁ ε₂ ∧
      SubTy m.invariantArg τ₂ T ∧ ε₁ ∪ ε₂ ∪ εf ⊆ ε := by
  generalize hs : Tm.app t₁ t₂ = s at h
  induction h with
  | app h1 h2 => cases hs; exact ⟨_, _, _, _, _, h1, h2, .refl _, Eff.Subset.refl _⟩
  | sub _ he hst ih =>
    obtain ⟨a, b, c, d, e, h1, h2, h3, h4⟩ := ih hs
    exact ⟨a, b, c, d, e, h1, h2, h3.trans hst, Eff.Subset.trans h4 he⟩
  | _ => cases hs

theorem inv_let {t₁ t₂ : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.let_ t₁ t₂) T ε) :
    ∃ τ₁ τ₂ ε₁ ε₂, HasType m Δ Γ t₁ τ₁ ε₁ ∧ HasType m Δ (τ₁ :: Γ) t₂ τ₂ ε₂ ∧
      SubTy m.invariantArg τ₂ T ∧ ε₁ ∪ ε₂ ⊆ ε := by
  generalize hs : Tm.let_ t₁ t₂ = s at h
  induction h with
  | let_ h1 h2 => cases hs; exact ⟨_, _, _, _, h1, h2, .refl _, Eff.Subset.refl _⟩
  | sub _ he hst ih =>
    obtain ⟨a, b, c, d, h1, h2, h3, h4⟩ := ih hs
    exact ⟨a, b, c, d, h1, h2, h3.trans hst, Eff.Subset.trans h4 he⟩
  | _ => cases hs

theorem inv_ite {c t₁ t₂ : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.ite c t₁ t₂) T ε) :
    ∃ τ ε₀ ε₁ ε₂, HasType m Δ Γ c (.base .bool) ε₀ ∧ HasType m Δ Γ t₁ τ ε₁ ∧
      HasType m Δ Γ t₂ τ ε₂ ∧ SubTy m.invariantArg τ T ∧ ε₀ ∪ ε₁ ∪ ε₂ ⊆ ε := by
  generalize hs : Tm.ite c t₁ t₂ = s at h
  induction h with
  | ite h0 h1 h2 => cases hs; exact ⟨_, _, _, _, h0, h1, h2, .refl _, Eff.Subset.refl _⟩
  | sub _ he hst ih =>
    obtain ⟨a, b, c, d, h0, h1, h2, h3, h4⟩ := ih hs
    exact ⟨a, b, c, d, h0, h1, h2, h3.trans hst, Eff.Subset.trans h4 he⟩
  | _ => cases hs

theorem inv_op {o : Nat} {t : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.op o t) T ε) :
    ∃ ε', HasType m Δ Γ t (.base (Sig.tin o)) ε' ∧ T = .base (Sig.tout o) ∧
      ε' ∪ .single (Sig.lbl o) (Coloring.col o) ⊆ ε := by
  generalize hs : Tm.op o t = s at h
  induction h with
  | op h1 => cases hs; exact ⟨_, h1, rfl, Eff.Subset.refl _⟩
  | sub _ he hst ih =>
    obtain ⟨ε', h1, rfl, h3⟩ := ih hs
    exact ⟨ε', h1, (hst.eq_of_not_arr' (fun _ _ _ h => by cases h)).symm, Eff.Subset.trans h3 he⟩
  | _ => cases hs

theorem inv_abort {T : Ty} {ε : Eff} (h : HasType m Δ Γ .abort T ε) :
    ∃ c, ε (.lab .panic c) := by
  generalize hs : Tm.abort = s at h
  induction h with
  | abort _ c => exact ⟨c, rfl⟩
  | sub _ he _ ih => obtain ⟨c, hc⟩ := ih hs; exact ⟨c, he _ hc⟩
  | _ => cases hs

theorem inv_eapp {t : Tm} {ε₀ : Eff} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.eapp t ε₀) T ε) :
    ∃ τ ε', HasType m Δ Γ t (.eall τ) ε' ∧ SubTy m.invariantArg (τ.subst (cons0 (.eff ε₀))) T ∧ ε' ⊆ ε := by
  generalize hs : Tm.eapp t ε₀ = s at h
  induction h with
  | einst h1 => cases hs; exact ⟨_, _, h1, .refl _, Eff.Subset.refl _⟩
  | sub _ he hst ih =>
    obtain ⟨a, b, h1, h2, h3⟩ := ih hs
    exact ⟨a, b, h1, h2.trans hst, Eff.Subset.trans h3 he⟩
  | _ => cases hs

theorem inv_tapp {t : Tm} {τ' : Ty} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.tapp t τ') T ε) :
    ∃ bs τ ε', HasType m Δ Γ t (.tall bs τ) ε' ∧ (∀ B ∈ bs, Bnd m.strictEnum Δ τ'.er B) ∧
      SubTy m.invariantArg (τ.subst (cons0 (.ty τ'))) T ∧ ε' ⊆ ε := by
  generalize hs : Tm.tapp t τ' = s at h
  induction h with
  | tinst h1 hb => cases hs; exact ⟨_, _, _, h1, hb, .refl _, Eff.Subset.refl _⟩
  | sub _ he hst ih =>
    obtain ⟨a, b, c, h1, h2, h3, h4⟩ := ih hs
    exact ⟨a, b, c, h1, h2, h3.trans hst, Eff.Subset.trans h4 he⟩
  | _ => cases hs

theorem inv_tup {ts : List Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.tup ts) T ε) :
    ∃ τs ε', T = .prod τs ∧ ε' ⊆ ε ∧ ts.length = τs.length ∧
      ∀ p ∈ ts.zip τs, HasType m Δ Γ p.1 p.2 ε' := by
  generalize hs : Tm.tup ts = s at h
  induction h with
  | tup hl h1 => cases hs; exact ⟨_, _, rfl, Eff.Subset.refl _, hl, h1⟩
  | sub _ he hst ih =>
    obtain ⟨τs, ε', rfl, h2, h3, h4⟩ := ih hs
    exact ⟨τs, ε', (hst.eq_of_not_arr' (fun _ _ _ h => by cases h)).symm,
      Eff.Subset.trans h2 he, h3, h4⟩
  | _ => cases hs

theorem inv_proj {t : Tm} {i : Nat} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.proj t i) T ε) :
    ∃ τs τ ε', HasType m Δ Γ t (.prod τs) ε' ∧ τs[i]? = some τ ∧ SubTy m.invariantArg τ T ∧ ε' ⊆ ε := by
  generalize hs : Tm.proj t i = s at h
  induction h with
  | proj h1 hi => cases hs; exact ⟨_, _, _, h1, hi, .refl _, Eff.Subset.refl _⟩
  | sub _ he hst ih =>
    obtain ⟨a, b, c, h1, h2, h3, h4⟩ := ih hs
    exact ⟨a, b, c, h1, h2, h3.trans hst, Eff.Subset.trans h4 he⟩
  | _ => cases hs

theorem inv_eq {t₁ t₂ : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.eq t₁ t₂) T ε) :
    ∃ τ τ' ε₁ ε₂ εq, HasType m Δ Γ t₁ τ ε₁ ∧ HasType m Δ Γ t₂ τ' ε₂ ∧ τ.er = τ'.er ∧
      T = .base .bool ∧ ε₁ ∪ ε₂ ∪ εq ⊆ ε ∧
      ((Bnd true Δ τ.er .eq ∧ εq = ∅) ∨ (Bnd m.strictEnum Δ τ.er .eq ∧ εq = .single .panic false)) := by
  generalize hs : Tm.eq t₁ t₂ = s at h
  induction h with
  | eqSafe h1 h2 he hb =>
    cases hs
    refine ⟨_, _, _, _, ∅, h1, h2, he, rfl, ?_, Or.inl ⟨hb, rfl⟩⟩
    exact Eff.union_subset (Eff.Subset.refl _) (Eff.empty_subset _)
  | eqPanic hm h1 h2 he hb =>
    cases hs; exact ⟨_, _, _, _, _, h1, h2, he, rfl, Eff.Subset.refl _, Or.inr ⟨hb, rfl⟩⟩
  | sub _ he hst ih =>
    obtain ⟨a, a', b, c, d, h1, h2, h3, rfl, h4, h5⟩ := ih hs
    exact ⟨a, a', b, c, d, h1, h2, h3, (hst.eq_of_not_arr' (fun _ _ _ h => by cases h)).symm,
      Eff.Subset.trans h4 he, h5⟩
  | _ => cases hs

theorem inv_lt {t₁ t₂ : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ (.lt t₁ t₂) T ε) :
    ∃ τ τ' ε₁ ε₂, HasType m Δ Γ t₁ τ ε₁ ∧ HasType m Δ Γ t₂ τ' ε₂ ∧ τ.er = τ'.er ∧
      T = .base .bool ∧ ε₁ ∪ ε₂ ⊆ ε ∧ Bnd m.strictEnum Δ τ.er .ord := by
  generalize hs : Tm.lt t₁ t₂ = s at h
  induction h with
  | lt h1 h2 he hb => cases hs; exact ⟨_, _, _, _, h1, h2, he, rfl, Eff.Subset.refl _, hb⟩
  | sub _ he hst ih =>
    obtain ⟨a, a', b, c, h1, h2, h3, rfl, h4, h5⟩ := ih hs
    exact ⟨a, a', b, c, h1, h2, h3, (hst.eq_of_not_arr' (fun _ _ _ h => by cases h)).symm,
      Eff.Subset.trans h4 he, h5⟩
  | _ => cases hs

theorem inv_with {l : Label} {p t : Tm} {T : Ty} {ε : Eff}
    (h : HasType m Δ Γ (.with_ l p t) T ε) :
    ∃ τ εt εp εl, HasType m Δ Γ p (.prov l εl) εp ∧ HasType m Δ Γ t τ εt ∧ SubTy m.invariantArg τ T ∧
      εt.diff l ∪ εp ∪ εl ⊆ ε ∧ (m.visibleWith = true → l.visible) := by
  generalize hs : Tm.with_ l p t = s at h
  induction h with
  | with_ h1 h2 hv => cases hs; exact ⟨_, _, _, _, h1, h2, .refl _, Eff.Subset.refl _, hv⟩
  | sub _ he hst ih =>
    obtain ⟨a, b, c, d, h1, h2, h3, h4, h5⟩ := ih hs
    exact ⟨a, b, c, d, h1, h2, h3.trans hst, Eff.Subset.trans h4 he, h5⟩
  | _ => cases hs

theorem inv_recv {R : Nat} {vs : List Tm} {T : Ty} {ε : Eff}
    (h : HasType m Δ Γ (.recv R vs) T ε) :
    ∃ n fs τs τs', Sig.decl R = some (.record n fs) ∧ T = .named R τs ∧ vs.length = fs.length ∧
      τs'.map Ty.er = fs.map (·.inst (τs.map Ty.er)) ∧
      ∀ p ∈ vs.zip τs', HasType m Δ Γ p.1 p.2 ∅ := by
  generalize hs : Tm.recv R vs = s at h
  induction h with
  | recv hd hl hτ _ h1 => cases hs; exact ⟨_, _, _, _, hd, rfl, hl, hτ, h1⟩
  | sub _ _ hst ih =>
    obtain ⟨a, b, c, d, h1, rfl, h3, h4, h5⟩ := ih hs
    exact ⟨a, b, c, d, h1, (hst.eq_of_not_arr' (fun _ _ _ h => by cases h)).symm, h3, h4, h5⟩
  | _ => cases hs

theorem inv_prov {l : Label} {hs : List Tm} {T : Ty} {ε : Eff}
    (h : HasType m Δ Γ (.prov l hs) T ε) :
    ∃ εl, T = .prov l εl ∧
      (∀ o, Sig.lbl o = l → ∃ h, hs[o]? = some h) ∧
      (∀ o h, Sig.lbl o = l → hs[o]? = some h → Value h) ∧
      (∀ o h, Sig.lbl o = l → hs[o]? = some h →
        HasType m Δ Γ h (.arr (.base (Sig.tin o)) εl (.base (Sig.tout o))) ∅) := by
  generalize hq : Tm.prov l hs = s at h
  induction h with
  | prov h1 h2 h3 => cases hq; exact ⟨_, rfl, h1, h2, h3⟩
  | sub _ _ hst ih =>
    obtain ⟨a, rfl, h2, h3, h4⟩ := ih hq
    exact ⟨a, (hst.eq_of_not_arr' (fun _ _ _ h => by cases h)).symm, h2, h3, h4⟩
  | _ => cases hq

/-! ### Canonical forms -/

/-- The shape of a value of type `T`. -/
def ValShape (v : Tm) : Ty → Prop
  | .base b => BaseVal b v
  | .arr _ _ _ => ∃ τ t, v = .lam τ t
  | .eall _ => ∃ u, v = .elam u
  | .tall bs _ => ∃ u, v = .tlam bs u
  | .prod _ => ∃ vs, v = .tup vs
  | .named R _ => ∃ vs n fs, v = .recv R vs ∧ Sig.decl R = some (.record n fs)
  | .prov l _ => ∃ hs, v = .prov l hs
  | _ => False

theorem value_shape {v : Tm} {T : Ty} {ε : Eff} (h : HasType m Δ Γ v T ε) (hv : Value v) :
    ValShape v T := by
  induction h with
  | var => cases hv
  | int n => exact .int n
  | bool b => exact .bool b
  | unit => exact .unit
  | lam => exact ⟨_, _, rfl⟩
  | egen => exact ⟨_, rfl⟩
  | tgen => exact ⟨_, rfl⟩
  | tup => exact ⟨_, rfl⟩
  | recv hd => exact ⟨_, _, _, rfl, hd⟩
  | prov => exact ⟨_, rfl⟩
  | sub _ _ hst ih =>
    have := ih hv
    cases hst with
    | refl => exact this
    | arr => exact this
  | _ => cases hv

theorem BaseVal.value {b : Base} {r : Tm} (h : BaseVal b r) : Value r := by
  cases h <;> constructor

theorem BaseVal.typed {b : Base} {r : Tm} (h : BaseVal b r) : HasType m Δ Γ r (.base b) ∅ := by
  cases h
  · exact .int _
  · exact .bool _
  · exact .unit

/-- A closed value of a base type is exactly a `BaseVal`: so `BaseVal` is "a result of the
    right type" in the rule for `op_ℓ(v)`. -/
theorem baseVal_iff {b : Base} {r : Tm} :
    (Value r ∧ HasType m Δ Γ r (.base b) ∅) ↔ BaseVal b r :=
  ⟨fun ⟨hv, h⟩ => value_shape h hv, fun h => ⟨h.value, h.typed⟩⟩

end Inv

/-! ### Frames -/

theorem Tm.ren_id (t : Tm) : t.ren id = t := by
  rw [Tm.ren_eq_subst]; exact Tm.subst_var t

theorem upRen_id : upRen id = id := by funext n; cases n <;> rfl

theorem Tm.ren_id' : Tm.ren id = id := funext Tm.ren_id

theorem Frame.ren_id (F : Frame) : F.ren id = F := by
  cases F <;> simp [Frame.ren, Tm.ren_id, Tm.ren_id', upRen_id]

theorem Frame.ok_ren {F : Frame} (h : F.ok) (ρ : Nat → Nat) : (F.ren ρ).ok := by
  cases F <;> simp_all [Frame.ok, Frame.ren]
  all_goals first
    | exact h.ren ρ
    | (intro v hv; exact (h v hv).ren ρ)

theorem Frame.capt_ren {F : Frame} (ρ : Nat → Nat) (a : Atom) : (F.ren ρ).capt a ↔ F.capt a := by
  cases F <;> simp [Frame.capt, Frame.ren]

/-- Capturing does not depend on the colour. -/
theorem Frame.capt_col (F : Frame) (l : Label) (c c' : Bool) :
    F.capt (.lab l c) ↔ F.capt (.lab l c') := by
  cases F <;> simp [Frame.capt]

/-- Splitting a list of types at the position of a hole. -/
theorem split_types {α β : Type} {vs ts : List α} {t : α} {τs : List β}
    (hl : (vs ++ t :: ts).length = τs.length) :
    ∃ τs₁ τ₀ τs₂, τs = τs₁ ++ τ₀ :: τs₂ ∧ τs₁.length = vs.length ∧ τs₂.length = ts.length := by
  refine ⟨τs.take vs.length, τs[vs.length]'(by simp at hl; omega), τs.drop (vs.length + 1), ?_, ?_, ?_⟩
  · simp
  · simp at hl ⊢; omega
  · simp at hl ⊢; omega

theorem zip_hole {α β : Type} {vs ts : List α} {t : α} {τs₁ τs₂ : List β} {τ₀ : β}
    (h : vs.length = τs₁.length) :
    (vs ++ t :: ts).zip (τs₁ ++ τ₀ :: τs₂) = vs.zip τs₁ ++ (t, τ₀) :: ts.zip τs₂ := by
  rw [List.zip_append h]; rfl

section FrameTyping
variable {m : Mode} {Δ : List Kind}

/-- Typing of a term in an evaluation frame: the hole has some type `τ₀` and effect `ε₀`;
    the frame passes every atom of `ε₀` it does not capture; and the hole can be refilled, also
    after a renaming of the context. -/
theorem frame_typing {Γ : List Ty} {F : Frame} {t : Tm} {T : Ty} {ε : Eff}
    (h : HasType m Δ Γ (F.plug t) T ε) :
    ∃ τ₀ ε₀, HasType m Δ Γ t τ₀ ε₀ ∧ (∀ a, ε₀ a → ¬ F.capt a → ε a) ∧
      ∀ (Γ' : List Ty) (ρ : Nat → Nat), (∀ n τ, Γ[n]? = some τ → Γ'[ρ n]? = some τ) →
        ∀ t', HasType m Δ Γ' t' τ₀ ε₀ → HasType m Δ Γ' ((F.ren ρ).plug t') T ε := by
  generalize hs : F.plug t = s at h
  induction h with
  | sub _ he hst ih =>
    obtain ⟨τ₀, ε₀, h1, h2, h3⟩ := ih hs
    exact ⟨τ₀, ε₀, h1, fun a ha hc => he a (h2 a ha hc),
      fun Γ' ρ hρ t' ht' => .sub (h3 Γ' ρ hρ t' ht') he hst⟩
  | app h1 h2 =>
    cases F <;> simp [Frame.plug] at hs
    · obtain ⟨rfl, rfl⟩ := hs
      exact ⟨_, _, h1, fun a ha _ => Or.inl (Or.inl ha),
        fun Γ' ρ hρ t' ht' => .app ht' (h2.ren hρ)⟩
    · obtain ⟨rfl, rfl⟩ := hs
      exact ⟨_, _, h2, fun a ha _ => Or.inl (Or.inr ha),
        fun Γ' ρ hρ t' ht' => .app (h1.ren hρ) ht'⟩
  | let_ h1 h2 =>
    cases F <;> simp [Frame.plug] at hs
    obtain ⟨rfl, rfl⟩ := hs
    refine ⟨_, _, h1, fun a ha _ => Or.inl ha, fun Γ' ρ hρ t' ht' => .let_ ht' (h2.ren ?_)⟩
    intro n τ hn
    cases n with
    | zero => simpa [upRen] using hn
    | succ n => simpa [upRen] using hρ _ _ (by simpa using hn)
  | ite h0 h1 h2 =>
    cases F <;> simp [Frame.plug] at hs
    obtain ⟨rfl, rfl, rfl⟩ := hs
    exact ⟨_, _, h0, fun a ha _ => Or.inl (Or.inl ha),
      fun Γ' ρ hρ t' ht' => .ite ht' (h1.ren hρ) (h2.ren hρ)⟩
  | op h1 =>
    cases F <;> simp [Frame.plug] at hs
    obtain ⟨rfl, rfl⟩ := hs
    exact ⟨_, _, h1, fun a ha _ => Or.inl ha, fun Γ' ρ hρ t' ht' => .op ht'⟩
  | einst h1 =>
    cases F <;> simp [Frame.plug] at hs
    obtain ⟨rfl, rfl⟩ := hs
    exact ⟨_, _, h1, fun a ha _ => ha, fun Γ' ρ hρ t' ht' => .einst ht'⟩
  | tinst h1 hb =>
    cases F <;> simp [Frame.plug] at hs
    obtain ⟨rfl, rfl⟩ := hs
    exact ⟨_, _, h1, fun a ha _ => ha, fun Γ' ρ hρ t' ht' => .tinst ht' hb⟩
  | proj h1 hi =>
    cases F <;> simp [Frame.plug] at hs
    obtain ⟨rfl, rfl⟩ := hs
    exact ⟨_, _, h1, fun a ha _ => ha, fun Γ' ρ hρ t' ht' => .proj ht' hi⟩
  | eqSafe h1 h2 he hb =>
    cases F <;> simp [Frame.plug] at hs
    · obtain ⟨rfl, rfl⟩ := hs
      exact ⟨_, _, h1, fun a ha _ => Or.inl ha, fun Γ' ρ hρ t' ht' => .eqSafe ht' (h2.ren hρ) he hb⟩
    · obtain ⟨rfl, rfl⟩ := hs
      exact ⟨_, _, h2, fun a ha _ => Or.inr ha, fun Γ' ρ hρ t' ht' => .eqSafe (h1.ren hρ) ht' he hb⟩
  | eqPanic hm h1 h2 he hb =>
    cases F <;> simp [Frame.plug] at hs
    · obtain ⟨rfl, rfl⟩ := hs
      exact ⟨_, _, h1, fun a ha _ => Or.inl (Or.inl ha),
        fun Γ' ρ hρ t' ht' => .eqPanic hm ht' (h2.ren hρ) he hb⟩
    · obtain ⟨rfl, rfl⟩ := hs
      exact ⟨_, _, h2, fun a ha _ => Or.inl (Or.inr ha),
        fun Γ' ρ hρ t' ht' => .eqPanic hm (h1.ren hρ) ht' he hb⟩
  | lt h1 h2 he hb =>
    cases F <;> simp [Frame.plug] at hs
    · obtain ⟨rfl, rfl⟩ := hs
      exact ⟨_, _, h1, fun a ha _ => Or.inl ha, fun Γ' ρ hρ t' ht' => .lt ht' (h2.ren hρ) he hb⟩
    · obtain ⟨rfl, rfl⟩ := hs
      exact ⟨_, _, h2, fun a ha _ => Or.inr ha, fun Γ' ρ hρ t' ht' => .lt (h1.ren hρ) ht' he hb⟩
  | with_ h1 h2 hv =>
    cases F <;> simp [Frame.plug] at hs
    · obtain ⟨rfl, rfl, rfl⟩ := hs
      exact ⟨_, _, h1, fun a ha _ => Or.inl (Or.inr ha),
        fun Γ' ρ hρ t' ht' => .with_ ht' (h2.ren hρ) hv⟩
    · obtain ⟨rfl, rfl, rfl⟩ := hs
      refine ⟨_, _, h2, fun a ha hc => Or.inl (Or.inl ⟨ha, fun c h => hc ⟨c, h⟩⟩),
        fun Γ' ρ hρ t' ht' => .with_ (h1.ren hρ) ht' hv⟩
  | tup hl hz ih =>
    rename_i ε
    cases F <;> simp [Frame.plug] at hs
    rename_i vs ts'
    subst hs
    obtain ⟨τs₁, τ₀, τs₂, rfl, h1, h2⟩ := split_types hl
    rw [zip_hole h1.symm] at hz
    refine ⟨τ₀, ε, hz (t, τ₀) (by simp), fun a ha _ => ha, fun Γ' ρ hρ t' ht' => ?_⟩
    simp only [Frame.ren, Frame.plug]
    refine .tup (by simp [h1, h2]) ?_
    rw [zip_hole (by simp [h1])]
    intro p hp
    simp only [List.mem_append, List.mem_cons] at hp
    rcases hp with hp | rfl | hp
    · rw [List.zip_map_left, List.mem_map] at hp
      obtain ⟨q, hq, rfl⟩ := hp
      exact (hz q (by simp [hq])).ren hρ
    · exact ht'
    · rw [List.zip_map_left, List.mem_map] at hp
      obtain ⟨q, hq, rfl⟩ := hp
      exact (hz q (by simp [hq])).ren hρ
  | _ => cases F <;> simp [Frame.plug] at hs

/-- Typing of `Calls`: the argument has the operation's input type, the continuation types
    in the context extended by the result, and the operation's label is in the effect. -/
theorem calls_typing {t : Tm} {o : Nat} {v k : Tm} (hc : Calls t o v k) :
    ∀ {Γ : List Ty} {T : Ty} {ε : Eff}, HasType m Δ Γ t T ε →
      HasType m Δ Γ v (.base (Sig.tin o)) ∅ ∧
      HasType m Δ (.base (Sig.tout o) :: Γ) k T ε ∧ ε (.lab (Sig.lbl o) (Coloring.col o)) := by
  induction hc with
  | here hv =>
    intro Γ T ε h
    obtain ⟨ε', h1, rfl, h3⟩ := inv_op h
    refine ⟨h1.value_pure hv.value, .sub (.var rfl) (Eff.empty_subset _) (.refl _), h3 _ (Or.inr rfl)⟩
  | @frame F t o v k hok hcap _ ih =>
    intro Γ T ε h
    obtain ⟨τ₀, ε₀, h1, h2, h3⟩ := frame_typing h
    obtain ⟨i1, i2, i3⟩ := ih h1
    exact ⟨i1, h3 _ Nat.succ (fun n τ hn => by simpa using hn) _ i2,
      h2 _ i3 (fun h => hcap ((Frame.capt_col F _ _ _).mp h))⟩

end FrameTyping

end Drics.Col
