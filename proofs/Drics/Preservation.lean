/-
  Theorem 2 (Preservation) of docs/CORE_CALCULUS.md, Section 4:
  if `Γ ⊢ t : τ ! ε` and `t —α→ t'`, then `Γ ⊢ t' : τ ! ε'` for some `ε' ⊆ ε`.
  Draft 2: the statement includes `∀α:B̄` and the case `(Λα:B̄. v) [τ] —→ v[τ/α]`, which uses
  the bound substitution lemma `Bnd.subst` (Bounds.lean).

  Proved for `Mode.paper`, the rules as written since December 23, 2026, with `ε' = ε`. For the
  rules before December 23 (`Mode.dec22`) the theorem is false; see BeforeDec23.lean and
  FINDINGS.md (F-04, F-05).
-/
import Drics.Inversion

namespace Drics

variable [Sig]

section Preservation
variable {Δ : List Kind} {Γ : List Ty}

local notation "HT" => HasType Mode.paper

theorem HasType.anyEff {t : Tm} {T : Ty} {e ε : Eff} (h : HT Δ Γ t T e) (he : ∀ a, ¬ e a) :
    HT Δ Γ t T ε :=
  .sub h (fun a ha => absurd ha (he a)) (.refl _)

theorem isFn_not_eq {s : Bool} {v : Tm} {τ : Ty} {ε : Eff} {m : Mode} (hf : IsFn v) (hv : Value v)
    (h : HasType m Δ Γ v τ ε) (hb : Bnd s Δ τ .eq) : False := by
  have hs := value_shape h hv
  rcases Bnd.eq_shape hb with ⟨_, rfl⟩ | ⟨b, rfl⟩ | ⟨_, rfl, _⟩ | ⟨_, _, rfl⟩ | ⟨_, rfl⟩ |
    ⟨_, rfl⟩ | ⟨_, rfl⟩ | ⟨_, _, rfl⟩ | ⟨_, _, rfl⟩ <;> simp only [ValShape] at hs
  · cases hs <;> cases hf
  · obtain ⟨_, rfl⟩ := hs; cases hf
  · obtain ⟨_, _, _, rfl, _⟩ := hs; cases hf

theorem getElem?_zip_mem {α β : Type} {l₁ : List α} {l₂ : List β} {i : Nat} {a : α} {b : β}
    (h₁ : l₁[i]? = some a) (h₂ : l₂[i]? = some b) : (a, b) ∈ l₁.zip l₂ := by
  apply List.mem_of_getElem?
  rw [List.getElem?_zip_eq_some]
  exact ⟨h₁, h₂⟩

/-- The typing of the two sides of a tuple comparison, with a common list of component types. -/
theorem tup_cons_typing {v : Tm} {vs : List Tm} {τ : Ty} {ε : Eff} (h : HT Δ Γ (.tup (v :: vs)) τ ε)
    (hv : Value (.tup (v :: vs))) :
    ∃ τ₀ τs, τ = .prod (τ₀ :: τs) ∧ HT Δ Γ v τ₀ ∅ ∧ HT Δ Γ (.tup vs) (.prod τs) ∅ := by
  obtain ⟨τs, ε', rfl, _, hl, hz⟩ := inv_tup h
  cases τs with
  | nil => simp at hl
  | cons τ₀ τs =>
    cases hv with
    | tup _ hvs =>
    refine ⟨τ₀, τs, rfl, (hz (v, τ₀) (by simp)).value_pure (hvs v (by simp)), ?_⟩
    refine HasType.value_pure (.tup (by simpa using hl) (fun p hp => hz p (by simp [hp])))
      (.tup _ (fun u hu => hvs u (by simp [hu])))

theorem preservation {t : Tm} {α : Act} {t' : Tm} (hs : Step t α t') :
    ∀ {Δ : List Kind} {Γ : List Ty} {T : Ty} {ε : Eff}, HT Δ Γ t T ε → HT Δ Γ t' T ε := by
  induction hs with
  | beta hv =>
    intro Δ Γ T ε h
    obtain ⟨τ₁, εf, τ₂, ε₁, ε₂, h1, h2, hT, he⟩ := inv_app h
    obtain ⟨ε', τ₂', hb, hst⟩ := inv_lam h1
    obtain ⟨a', e', b', heq, ha, hb', hee, _⟩ := SubTy.arr_inv hst
    cases heq
    have hv' : HT Δ Γ _ _ ∅ := .sub (h2.value_pure hv) (Eff.Subset.refl _) ha
    exact .sub (hb.subst0 hv') (fun a h => he a (Or.inr (hee a h))) (hb'.trans hT)
  | letv hv =>
    intro Δ Γ T ε h
    obtain ⟨τ₁, τ₂, ε₁, ε₂, h1, h2, hT, he⟩ := inv_let h
    exact .sub (h2.subst0 (h1.value_pure hv)) (fun a h => he a (Or.inr h)) hT
  | iteT =>
    intro Δ Γ T ε h
    obtain ⟨τ, ε₀, ε₁, ε₂, h0, h1, h2, hT, he⟩ := inv_ite h
    exact .sub h1 (fun a h => he a (Or.inl (Or.inr h))) hT
  | iteF =>
    intro Δ Γ T ε h
    obtain ⟨τ, ε₀, ε₁, ε₂, h0, h1, h2, hT, he⟩ := inv_ite h
    exact .sub h2 (fun a h => he a (Or.inr h)) hT
  | @ebeta v ε₀ =>
    intro Δ Γ T ε h
    obtain ⟨τ, ε', h1, hT, he⟩ := inv_eapp h
    obtain ⟨τ', hv, heq⟩ := inv_elam h1
    cases heq
    have := hv.substT0 (a := .eff ε₀) (fun bs hk => by cases hk)
    exact .sub this (Eff.empty_subset _) hT
  | @tbeta bs₀ v τ₀ =>
    intro Δ Γ T ε h
    obtain ⟨bs, τ, ε', h1, hb, hT, he⟩ := inv_tapp h
    obtain ⟨τ', hv, heq⟩ := inv_tlam h1
    cases heq
    have := hv.substT0 (a := .ty τ₀) (fun bs' hk B hB => by
      cases hk; exact ⟨hb B hB, hb B hB⟩)
    exact .sub this (Eff.empty_subset _) hT
  | proj hvs hi =>
    intro Δ Γ T ε h
    obtain ⟨τs, τ, ε', h1, hτ, hT, he⟩ := inv_proj h
    obtain ⟨τs', ε'', heq, he', hl, hz⟩ := inv_tup h1
    cases heq
    have hm := getElem?_zip_mem hi hτ
    have hv := hvs _ (List.mem_of_getElem? hi)
    exact .sub ((hz _ hm).value_pure hv) (Eff.empty_subset _) hT
  | op hv hr =>
    intro Δ Γ T ε h
    obtain ⟨ε', h1, rfl, he⟩ := inv_op h
    exact .sub hr.typed (Eff.empty_subset _) (.refl _)
  | eqInt =>
    intro Δ Γ T ε h
    obtain ⟨_, _, _, _, _, _, rfl, _, _⟩ := inv_eq h
    exact (HasType.bool _).anyEff (by simp)
  | eqBool =>
    intro Δ Γ T ε h
    obtain ⟨_, _, _, _, _, _, rfl, _, _⟩ := inv_eq h
    exact (HasType.bool _).anyEff (by simp)
  | eqUnit =>
    intro Δ Γ T ε h
    obtain ⟨_, _, _, _, _, _, rfl, _, _⟩ := inv_eq h
    exact (HasType.bool _).anyEff (by simp)
  | eqNil =>
    intro Δ Γ T ε h
    obtain ⟨_, _, _, _, _, _, rfl, _, _⟩ := inv_eq h
    exact (HasType.bool _).anyEff (by simp)
  | eqCons hv hw hvs hws =>
    intro Δ Γ T ε h
    obtain ⟨τ, ε₁, ε₂, εq, h1, h2, rfl, he, hb⟩ := inv_eq h
    have hb' : Bnd true Δ τ .eq := by rcases hb with ⟨hb, _⟩ | ⟨hb, _⟩ <;> exact hb
    obtain ⟨τ₀, τs, rfl, hv1, hvs1⟩ :=
      tup_cons_typing h1 (.tup _ (fun u hu => by
        simp at hu; rcases hu with rfl | hu; exact hv; exact hvs u hu))
    obtain ⟨τ₀', τs', heq, hw1, hws1⟩ :=
      tup_cons_typing h2 (.tup _ (fun u hu => by
        simp at hu; rcases hu with rfl | hu; exact hw; exact hws u hu))
    cases heq
    have hc := Bnd.eq_prod hb'
    have hb0 : Bnd true Δ τ₀ .eq := hc τ₀ (by simp)
    have hbs : Bnd true Δ (.prod τs) .eq := Bnd.fold (.eqProd (fun τ hm => hc τ (by simp [hm])))
    exact (HasType.ite (.eqSafe hv1 hw1 hb0) (.eqSafe hvs1 hws1 hbs) (.bool false)).anyEff
      (by simp)
  | eqRec hvs hws =>
    intro Δ Γ T ε h
    obtain ⟨τ, ε₁, ε₂, εq, h1, h2, rfl, he, hb⟩ := inv_eq h
    have hb' : Bnd true Δ τ .eq := by rcases hb with ⟨hb, _⟩ | ⟨hb, _⟩ <;> exact hb
    obtain ⟨n, fs, τs, hd, rfl, hl, hz⟩ := inv_recv h1
    obtain ⟨n', fs', τs', hd', heq, hl', hz'⟩ := inv_recv h2
    cases heq
    rw [hd] at hd'; cases hd'
    have hc := Bnd.eq_record hd hb'
    have hbp : Bnd true Δ (.prod (fs.map (·.inst τs))) .eq :=
      Bnd.fold (.eqProd (forall_mem_map hc))
    have ht1 : HT Δ Γ (.tup _) (.prod (fs.map (·.inst τs))) ∅ :=
      .tup (by simpa using hl) (by
        intro p hp; rw [List.zip_map_right, List.mem_map] at hp
        obtain ⟨q, hq, rfl⟩ := hp; exact hz q hq)
    have ht2 : HT Δ Γ (.tup _) (.prod (fs.map (·.inst τs))) ∅ :=
      .tup (by simpa using hl') (by
        intro p hp; rw [List.zip_map_right, List.mem_map] at hp
        obtain ⟨q, hq, rfl⟩ := hp; exact hz' q hq)
    exact (HasType.eqSafe ht1 ht2 hbp).anyEff (by simp)
  | @eqFun v₀ w₀ hf hg =>
    intro Δ Γ T ε h
    obtain ⟨τ, ε₁, ε₂, εq, h1, h2, rfl, he, hb⟩ := inv_eq h
    have hb' : Bnd true Δ τ .eq := by rcases hb with ⟨hb, _⟩ | ⟨hb, _⟩ <;> exact hb
    have hv : Value v₀ := by cases hf <;> constructor
    exact (isFn_not_eq hf hv h1 hb').elim
  | ltInt =>
    intro Δ Γ T ε h
    obtain ⟨_, _, _, _, _, rfl, _, _⟩ := inv_lt h
    exact (HasType.bool _).anyEff (by simp)
  | ltBool =>
    intro Δ Γ T ε h
    obtain ⟨_, _, _, _, _, rfl, _, _⟩ := inv_lt h
    exact (HasType.bool _).anyEff (by simp)
  | ltLex h₁ h₂ hvs hws hl hne =>
    rename_i ts ts' us vs ws v w
    intro Δ Γ T ε h
    obtain ⟨τ, ε₁, ε₂, ht1, ht2, rfl, he, hb⟩ := inv_lt h
    obtain ⟨τs, e1, rfl, _, hl1, hz1⟩ := inv_tup ht1
    obtain ⟨τs', e2, heq, _, hl2, hz2⟩ := inv_tup ht2
    cases heq
    subst h₁; subst h₂
    obtain ⟨τs₁, τ₀, τs₂, rfl, hlen1, hlen2⟩ := split_types hl1
    rw [zip_hole hlen1.symm] at hz1 hz2
    have hc := Bnd.ord_prod hb
    have hb0 : Bnd true Δ τ₀ .ord := hc τ₀ (by simp)
    have hv1 := (hz1 (v, τ₀) (by simp)).value_pure (hvs v (by simp))
    have hw1 := (hz2 (w, τ₀) (by simp)).value_pure (hws w (by simp))
    exact (HasType.lt hv1 hw1 hb0).anyEff (by simp)
  | ltSame =>
    intro Δ Γ T ε h
    obtain ⟨_, _, _, _, _, rfl, _, _⟩ := inv_lt h
    exact (HasType.bool _).anyEff (by simp)
  | ltRec hvs hws =>
    intro Δ Γ T ε h
    obtain ⟨τ, ε₁, ε₂, h1, h2, rfl, he, hb⟩ := inv_lt h
    obtain ⟨n, fs, τs, hd, rfl, hl, hz⟩ := inv_recv h1
    obtain ⟨n', fs', τs', hd', heq, hl', hz'⟩ := inv_recv h2
    cases heq
    rw [hd] at hd'; cases hd'
    have hc := Bnd.ord_record hd hb
    have hbp : Bnd true Δ (.prod (fs.map (·.inst τs))) .ord :=
      Bnd.fold (.ordProd (forall_mem_map hc))
    have ht1 : HT Δ Γ (.tup _) (.prod (fs.map (·.inst τs))) ∅ :=
      .tup (by simpa using hl) (by
        intro p hp; rw [List.zip_map_right, List.mem_map] at hp
        obtain ⟨q, hq, rfl⟩ := hp; exact hz q hq)
    have ht2 : HT Δ Γ (.tup _) (.prod (fs.map (·.inst τs))) ∅ :=
      .tup (by simpa using hl') (by
        intro p hp; rw [List.zip_map_right, List.mem_map] at hp
        obtain ⟨q, hq, rfl⟩ := hp; exact hz' q hq)
    exact (HasType.lt ht1 ht2 hbp).anyEff (by simp)
  | withV hh hw =>
    intro Δ Γ T ε h
    obtain ⟨τ, εt, εp, εl, h1, h2, hT, he, _⟩ := inv_with h
    exact .sub (h2.value_pure hw) (Eff.empty_subset _) hT
  | @handle l₀ l₀' hs₀ o₀ f₀ t₀ v₀ k₀ hf hc hl =>
    intro Δ Γ T ε h
    obtain ⟨τ, εt, εp, εl, h1, h2, hT, he, hvis⟩ := inv_with h
    obtain ⟨εl', heq, _, _, hhs⟩ := inv_prov h1
    cases heq
    obtain ⟨hv, hk, _⟩ := calls_typing hc h2
    have hfty := hhs _ _ hl hf
    have hp : HT Δ (.base (Sig.tout o₀) :: Γ) ((Tm.prov l₀ hs₀).ren Nat.succ) (.prov l₀ εl) ∅ :=
      (h1.value_pure (.prov _ _)).weaken _
    have happ := HasType.app hfty hv
    have hw := HasType.with_ hp hk hvis
    refine .sub (.let_ happ hw) ?_ hT
    intro a ha
    apply he
    simp only [Eff.mem_union, Eff.mem_empty, false_or, or_false] at ha ⊢
    rcases ha with ha | (ha | ha)
    · exact Or.inr ha
    · exact Or.inl (Or.inl ha)
    · exact Or.inr ha
  | ctx hok _ hcap ih =>
    intro Δ Γ T ε h
    obtain ⟨τ₀, ε₀, ht, _, hrep⟩ := frame_typing h
    have := hrep Γ id (fun n τ hn => hn) _ (ih ht)
    rwa [Frame.ren_id] at this
  | @abortF F hok =>
    intro Δ Γ T ε h
    obtain ⟨τ₀, ε₀, ht, hcapt, _⟩ := frame_typing h
    have hp := inv_abort ht
    by_cases hc : F.capt (.lab .panic)
    · cases F <;> simp [Frame.capt] at hc
      subst hc
      obtain ⟨_, _, _, _, _, _, _, _, hvis⟩ := inv_with h
      exact (hvis rfl).elim
    · exact .sub (.abort _) (fun a ha => by cases ha; exact hcapt _ hp hc) (.refl _)

/-- **Theorem 2 (Preservation)**, in the form of the text: `Γ ⊢ t' : τ ! ε'` for some `ε' ⊆ ε`. -/
theorem theorem2_preservation {Δ : List Kind} {Γ : List Ty} {t t' : Tm} {α : Act} {τ : Ty}
    {ε : Eff} (h : HT Δ Γ t τ ε) (hs : Step t α t') : ∃ ε', ε' ⊆ ε ∧ HT Δ Γ t' τ ε' :=
  ⟨ε, Eff.Subset.refl _, preservation hs h⟩

theorem preservation_steps {t t' : Tm} {tr : List Act} (hs : Steps t tr t') :
    ∀ {Δ : List Kind} {Γ : List Ty} {T : Ty} {ε : Eff}, HT Δ Γ t T ε → HT Δ Γ t' T ε := by
  induction hs with
  | refl => exact fun h => h
  | step h1 _ ih => exact fun h => ih (preservation h1 h)

end Preservation

end Drics
