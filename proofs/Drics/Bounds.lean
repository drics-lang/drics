/-
  Section 2.1 of docs/CORE_CALCULUS.md (draft 2) and Amendment A, part 1: the bound judgment
  `Δ ⊢ τ : B`, read coinductively (as the greatest fixed point), as the text requires for
  recursive record and enum names.

  `BndF s Δ X` is one step of the rules, with premises looked up in `X`; `Bnd s Δ` is its
  greatest fixed point, defined as the union of all post-fixed points (Knaster–Tarski), which
  needs no `coinductive` command.

  The flag `s` selects the enum rule:
  * `s = true`: (Eq-Enum) as written since December 23, 2026 (2A), "every variant is Eq";
  * `s = false`: (Eq-Enum) as written before, "some variant Vⱼ has every field Eq" (historical,
    used only by `Mode.dec22`; see FINDINGS.md, F-05).
  (Eq) always uses `Bnd true`.
-/
import Drics.TmSubst

namespace Drics

variable [Sig]

/-- One step of the bound rules of Section 2.1 with Amendment A. -/
inductive BndF (s : Bool) (Δ : List Kind) (X : Ty → Bound → Prop) : Ty → Bound → Prop where
  /-- (B-Var) -/
  | var {n : Nat} {bs : List Bound} {B : Bound} :
      Δ[n]? = some (.ty bs) → B ∈ bs → BndF s Δ X (.tvar n) B
  /-- (B-Key-Ord) -/
  | keyOrd {τ : Ty} : X τ .key → BndF s Δ X τ .ord
  /-- (B-Ord-Eq) -/
  | ordEq {τ : Ty} : X τ .ord → BndF s Δ X τ .eq
  /-- (Eq-Base), with `BigInt` (Amendment A): every base type. -/
  | eqBase (b : Base) : BndF s Δ X (.base b) .eq
  /-- (Eq-Ctor), including `Heap τ` (Amendment A). -/
  | eqList {τ : Ty} : X τ .eq → BndF s Δ X (.list τ) .eq
  | eqOption {τ : Ty} : X τ .eq → BndF s Δ X (.option τ) .eq
  | eqHeap {τ : Ty} : X τ .eq → BndF s Δ X (.heap τ) .eq
  /-- (Eq-Ctor₂) -/
  | eqMap {a b : Ty} : X a .eq → X b .eq → BndF s Δ X (.map a b) .eq
  | eqResult {a b : Ty} : X a .eq → X b .eq → BndF s Δ X (.result a b) .eq
  /-- (Eq-Prod) -/
  | eqProd {τs : List Ty} : (∀ τ ∈ τs, X τ .eq) → BndF s Δ X (.prod τs) .eq
  /-- (Eq-Rec) -/
  | eqRec {R n : Nat} {fs τs : List Ty} :
      Sig.decl R = some (.record n fs) → (∀ σ ∈ fs, X (σ.inst τs) .eq) →
      BndF s Δ X (.named R τs) .eq
  /-- (Eq-Enum), as written: some variant has every field `Eq`. -/
  | eqEnum {R n : Nat} {vs : List (List Ty)} {τs : List Ty} : s = false →
      Sig.decl R = some (.enum n vs) → (∃ v ∈ vs, ∀ σ ∈ v, X (σ.inst τs) .eq) →
      BndF s Δ X (.named R τs) .eq
  /-- (Eq-Enum), strict reading: every variant has every field `Eq`. -/
  | eqEnumAll {R n : Nat} {vs : List (List Ty)} {τs : List Ty} : s = true →
      Sig.decl R = some (.enum n vs) → (∀ v ∈ vs, ∀ σ ∈ v, X (σ.inst τs) .eq) →
      BndF s Δ X (.named R τs) .eq
  /-- (Ord-Base), with `BigInt`: every base type but `Unit`. -/
  | ordBase (b : Base) : b ≠ .unit → BndF s Δ X (.base b) .ord
  /-- (Ord-Prod) -/
  | ordProd {τs : List Ty} : (∀ τ ∈ τs, X τ .ord) → BndF s Δ X (.prod τs) .ord
  /-- (Ord-Rec) -/
  | ordRec {R n : Nat} {fs τs : List Ty} :
      Sig.decl R = some (.record n fs) → (∀ σ ∈ fs, X (σ.inst τs) .ord) →
      BndF s Δ X (.named R τs) .ord
  /-- (Ord-List), Amendment A. -/
  | ordList {τ : Ty} : X τ .ord → BndF s Δ X (.list τ) .ord
  /-- (Key-Base), with `BigInt`. -/
  | keyBase (b : Base) : (b = .int ∨ b = .str ∨ b = .bool ∨ b = .bigint) →
      BndF s Δ X (.base b) .key

/-- `Δ ⊢ τ : B`, the greatest fixed point of `BndF`. -/
def Bnd (s : Bool) (Δ : List Kind) (τ : Ty) (B : Bound) : Prop :=
  ∃ X : Ty → Bound → Prop, (∀ τ B, X τ B → BndF s Δ X τ B) ∧ X τ B

theorem BndF.mono {s : Bool} {Δ : List Kind} {X Y : Ty → Bound → Prop}
    (hXY : ∀ τ B, X τ B → Y τ B) {τ : Ty} {B : Bound} (h : BndF s Δ X τ B) : BndF s Δ Y τ B := by
  cases h with
  | var h1 h2 => exact .var h1 h2
  | keyOrd h => exact .keyOrd (hXY _ _ h)
  | ordEq h => exact .ordEq (hXY _ _ h)
  | eqBase b => exact .eqBase b
  | eqList h => exact .eqList (hXY _ _ h)
  | eqOption h => exact .eqOption (hXY _ _ h)
  | eqHeap h => exact .eqHeap (hXY _ _ h)
  | eqMap h1 h2 => exact .eqMap (hXY _ _ h1) (hXY _ _ h2)
  | eqResult h1 h2 => exact .eqResult (hXY _ _ h1) (hXY _ _ h2)
  | eqProd h => exact .eqProd (fun τ hm => hXY _ _ (h τ hm))
  | eqRec hd h => exact .eqRec hd (fun σ hm => hXY _ _ (h σ hm))
  | eqEnum hs hd h =>
    obtain ⟨v, hv, h⟩ := h
    exact .eqEnum hs hd ⟨v, hv, fun σ hm => hXY _ _ (h σ hm)⟩
  | eqEnumAll hs hd h => exact .eqEnumAll hs hd (fun v hv σ hm => hXY _ _ (h v hv σ hm))
  | ordBase b h => exact .ordBase b h
  | ordProd h => exact .ordProd (fun τ hm => hXY _ _ (h τ hm))
  | ordRec hd h => exact .ordRec hd (fun σ hm => hXY _ _ (h σ hm))
  | ordList h => exact .ordList (hXY _ _ h)
  | keyBase b h => exact .keyBase b h

theorem Bnd.unfold {s : Bool} {Δ : List Kind} {τ : Ty} {B : Bound} (h : Bnd s Δ τ B) :
    BndF s Δ (Bnd s Δ) τ B := by
  obtain ⟨X, hX, hx⟩ := h
  exact (hX τ B hx).mono (fun τ' B' h' => ⟨X, hX, h'⟩)

theorem Bnd.fold {s : Bool} {Δ : List Kind} {τ : Ty} {B : Bound} (h : BndF s Δ (Bnd s Δ) τ B) :
    Bnd s Δ τ B := by
  refine ⟨fun τ' B' => Bnd s Δ τ' B' ∨ (τ' = τ ∧ B' = B), ?_, Or.inr ⟨rfl, rfl⟩⟩
  intro τ' B' h'
  rcases h' with h' | ⟨rfl, rfl⟩
  · exact (Bnd.unfold h').mono (fun _ _ => Or.inl)
  · exact h.mono (fun _ _ => Or.inl)

/-- Coinduction principle. -/
theorem Bnd.coind {s : Bool} {Δ : List Kind} (X : Ty → Bound → Prop)
    (hX : ∀ τ B, X τ B → BndF s Δ X τ B) {τ : Ty} {B : Bound} (h : X τ B) : Bnd s Δ τ B :=
  ⟨X, hX, h⟩

/-- The substitution lemma for bounds that Theorem 2 (draft 2) names: if `Δ, α:B̄ ⊢ σ : B'` and
    `Δ ⊢ τ : B` for each `B ∈ B̄`, then `Δ ⊢ σ[τ/α] : B'`; here for any simultaneous
    substitution `θ` that respects the bounds of `Δ`. -/
theorem Bnd.subst {s : Bool} {Δ Δ' : List Kind} {θ : Nat → TArg}
    (hθ : ∀ n bs, Δ[n]? = some (.ty bs) → ∀ B ∈ bs, Bnd s Δ' (θ n).toTy B)
    {τ : Ty} {B : Bound} (h : Bnd s Δ τ B) : Bnd s Δ' (τ.subst θ) B := by
  apply Bnd.coind (fun τ' B' => Bnd s Δ' τ' B' ∨ ∃ σ, τ' = σ.subst θ ∧ Bnd s Δ σ B')
    _ (Or.inr ⟨τ, rfl, h⟩)
  intro τ' B' h'
  rcases h' with h' | ⟨σ, rfl, hσ⟩
  · exact (Bnd.unfold h').mono (fun _ _ => Or.inl)
  · have hu := Bnd.unfold hσ
    have img : ∀ σ' B'', Bnd s Δ σ' B'' →
        (fun τ' B' => Bnd s Δ' τ' B' ∨ ∃ σ, τ' = σ.subst θ ∧ Bnd s Δ σ B') (σ'.subst θ) B'' :=
      fun σ' B'' h => Or.inr ⟨σ', rfl, h⟩
    cases hu with
    | var h1 h2 =>
      simp only [Ty.subst]
      exact (Bnd.unfold (hθ _ _ h1 _ h2)).mono (fun _ _ => Or.inl)
    | keyOrd h => exact .keyOrd (img _ _ h)
    | ordEq h => exact .ordEq (img _ _ h)
    | eqBase b => simp only [Ty.subst]; exact .eqBase b
    | eqList h => simp only [Ty.subst]; exact .eqList (img _ _ h)
    | eqOption h => simp only [Ty.subst]; exact .eqOption (img _ _ h)
    | eqHeap h => simp only [Ty.subst]; exact .eqHeap (img _ _ h)
    | eqMap h1 h2 => simp only [Ty.subst]; exact .eqMap (img _ _ h1) (img _ _ h2)
    | eqResult h1 h2 => simp only [Ty.subst]; exact .eqResult (img _ _ h1) (img _ _ h2)
    | eqProd h =>
      simp only [Ty.subst, Ty.substL_eq]
      exact .eqProd (fun τ hm => by
        obtain ⟨τ0, hm0, rfl⟩ := List.mem_map.mp hm
        exact img _ _ (h τ0 hm0))
    | eqRec hd h =>
      simp only [Ty.subst, Ty.substL_eq]
      exact .eqRec hd (fun σ hm => by rw [← inst_subst]; exact img _ _ (h σ hm))
    | eqEnum hs hd h =>
      simp only [Ty.subst, Ty.substL_eq]
      obtain ⟨v, hv, h⟩ := h
      exact .eqEnum hs hd ⟨v, hv, fun σ hm => by rw [← inst_subst]; exact img _ _ (h σ hm)⟩
    | eqEnumAll hs hd h =>
      simp only [Ty.subst, Ty.substL_eq]
      exact .eqEnumAll hs hd (fun v hv σ hm => by rw [← inst_subst]; exact img _ _ (h v hv σ hm))
    | ordBase b h => simp only [Ty.subst]; exact .ordBase b h
    | ordProd h =>
      simp only [Ty.subst, Ty.substL_eq]
      exact .ordProd (fun τ hm => by
        obtain ⟨τ0, hm0, rfl⟩ := List.mem_map.mp hm
        exact img _ _ (h τ0 hm0))
    | ordRec hd h =>
      simp only [Ty.subst, Ty.substL_eq]
      exact .ordRec hd (fun σ hm => by rw [← inst_subst]; exact img _ _ (h σ hm))
    | ordList h => simp only [Ty.subst]; exact .ordList (img _ _ h)
    | keyBase b h => simp only [Ty.subst]; exact .keyBase b h

/-! ### Inversion lemmas -/

section Inversion
variable {s : Bool} {Δ : List Kind}

theorem Bnd.ord_eq {τ : Ty} (h : Bnd s Δ τ .ord) : Bnd s Δ τ .eq := Bnd.fold (.ordEq h)
theorem Bnd.key_ord {τ : Ty} (h : Bnd s Δ τ .key) : Bnd s Δ τ .ord := Bnd.fold (.keyOrd h)

theorem Bnd.key_shape {τ : Ty} (h : Bnd s Δ τ .key) :
    (∃ n, τ = .tvar n) ∨ ∃ b, τ = .base b ∧ (b = .int ∨ b = .str ∨ b = .bool ∨ b = .bigint) := by
  cases Bnd.unfold h with
  | var => exact Or.inl ⟨_, rfl⟩
  | keyBase b hb => exact Or.inr ⟨b, rfl, hb⟩

theorem Bnd.ord_shape {τ : Ty} (h : Bnd s Δ τ .ord) :
    (∃ n, τ = .tvar n) ∨ (∃ b, τ = .base b ∧ b ≠ .unit) ∨
    (∃ τs, τ = .prod τs ∧ ∀ τ' ∈ τs, Bnd s Δ τ' .ord) ∨
    (∃ R n fs τs, τ = .named R τs ∧ Sig.decl R = some (.record n fs) ∧
        ∀ σ ∈ fs, Bnd s Δ (σ.inst τs) .ord) ∨
    (∃ τ', τ = .list τ' ∧ Bnd s Δ τ' .ord) := by
  cases Bnd.unfold h with
  | var => exact Or.inl ⟨_, rfl⟩
  | keyOrd hk =>
    rcases Bnd.key_shape hk with ⟨n, rfl⟩ | ⟨b, rfl, hb⟩
    · exact Or.inl ⟨n, rfl⟩
    · refine Or.inr (Or.inl ⟨b, rfl, ?_⟩)
      rcases hb with rfl | rfl | rfl | rfl <;> simp
  | ordBase b hb => exact Or.inr (Or.inl ⟨b, rfl, hb⟩)
  | ordProd hc => exact Or.inr (Or.inr (Or.inl ⟨_, rfl, hc⟩))
  | ordRec hd hc => exact Or.inr (Or.inr (Or.inr (Or.inl ⟨_, _, _, _, rfl, hd, hc⟩)))
  | ordList hc => exact Or.inr (Or.inr (Or.inr (Or.inr ⟨_, rfl, hc⟩)))

theorem Bnd.eq_prod {τs : List Ty} (h : Bnd s Δ (.prod τs) .eq) : ∀ τ ∈ τs, Bnd s Δ τ .eq := by
  cases Bnd.unfold h with
  | ordEq ho =>
    rcases Bnd.ord_shape ho with ⟨_, h⟩ | ⟨_, h, _⟩ | ⟨_, h, hc⟩ | ⟨_, _, _, _, h, _⟩ | ⟨_, h, _⟩
      <;> cases h
    exact fun τ hm => (hc τ hm).ord_eq
  | eqProd hc => exact hc

theorem Bnd.ord_prod {τs : List Ty} (h : Bnd s Δ (.prod τs) .ord) : ∀ τ ∈ τs, Bnd s Δ τ .ord := by
  rcases Bnd.ord_shape h with ⟨_, h⟩ | ⟨_, h, _⟩ | ⟨_, h, hc⟩ | ⟨_, _, _, _, h, _⟩ | ⟨_, h, _⟩
    <;> cases h
  exact hc

theorem Bnd.eq_record {R n : Nat} {fs τs : List Ty} (hd : Sig.decl R = some (.record n fs))
    (h : Bnd s Δ (.named R τs) .eq) : ∀ σ ∈ fs, Bnd s Δ (σ.inst τs) .eq := by
  cases Bnd.unfold h with
  | ordEq ho =>
    rcases Bnd.ord_shape ho with ⟨_, h⟩ | ⟨_, h, _⟩ | ⟨_, h, _⟩ | ⟨_, _, _, _, h, hd', hc⟩ | ⟨_, h, _⟩
      <;> cases h
    rw [hd] at hd'; cases hd'
    exact fun σ hm => (hc σ hm).ord_eq
  | eqRec hd' hc => rw [hd] at hd'; cases hd'; exact hc
  | eqEnum _ hd' _ => rw [hd] at hd'; cases hd'
  | eqEnumAll _ hd' _ => rw [hd] at hd'; cases hd'

theorem Bnd.ord_record {R n : Nat} {fs τs : List Ty} (hd : Sig.decl R = some (.record n fs))
    (h : Bnd s Δ (.named R τs) .ord) : ∀ σ ∈ fs, Bnd s Δ (σ.inst τs) .ord := by
  rcases Bnd.ord_shape h with ⟨_, h⟩ | ⟨_, h, _⟩ | ⟨_, h, _⟩ | ⟨_, _, _, _, h, hd', hc⟩ | ⟨_, h, _⟩
    <;> cases h
  rw [hd] at hd'; cases hd'
  exact hc

/-- No bound for function types, quantified types or providers (Section 2.1, "There is no rule
    for `τ →ε τ`"). -/
theorem Bnd.not_arr {a b : Ty} {ε : Eff} {B : Bound} : ¬ Bnd s Δ (.arr a ε b) B := by
  intro h
  cases B with
  | key => rcases Bnd.key_shape h with ⟨_, h⟩ | ⟨_, h, _⟩ <;> cases h
  | ord =>
    rcases Bnd.ord_shape h with ⟨_, h⟩ | ⟨_, h, _⟩ | ⟨_, h, _⟩ | ⟨_, _, _, _, h, _⟩ | ⟨_, h, _⟩
      <;> cases h
  | eq =>
    cases Bnd.unfold h with
    | ordEq ho =>
      rcases Bnd.ord_shape ho with ⟨_, h⟩ | ⟨_, h, _⟩ | ⟨_, h, _⟩ | ⟨_, _, _, _, h, _⟩ | ⟨_, h, _⟩
        <;> cases h

theorem Bnd.eq_shape {τ : Ty} (h : Bnd s Δ τ .eq) :
    (∃ n, τ = .tvar n) ∨ (∃ b, τ = .base b) ∨
    (∃ τs, τ = .prod τs ∧ ∀ τ' ∈ τs, Bnd s Δ τ' .eq) ∨ (∃ R τs, τ = .named R τs) ∨
    (∃ a, τ = .list a) ∨ (∃ a, τ = .option a) ∨ (∃ a, τ = .heap a) ∨
    (∃ a b, τ = .map a b) ∨ (∃ a b, τ = .result a b) := by
  cases Bnd.unfold h with
  | var => exact Or.inl ⟨_, rfl⟩
  | ordEq ho =>
    rcases Bnd.ord_shape ho with ⟨n, rfl⟩ | ⟨b, rfl, _⟩ | ⟨τs, rfl, hc⟩ | ⟨R, _, _, τs, rfl, _⟩ |
      ⟨a, rfl, _⟩
    · exact Or.inl ⟨n, rfl⟩
    · exact Or.inr (Or.inl ⟨b, rfl⟩)
    · exact Or.inr (Or.inr (Or.inl ⟨τs, rfl, fun τ hm => (hc τ hm).ord_eq⟩))
    · exact Or.inr (Or.inr (Or.inr (Or.inl ⟨R, τs, rfl⟩)))
    · exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inl ⟨a, rfl⟩))))
  | eqBase b => exact Or.inr (Or.inl ⟨b, rfl⟩)
  | eqList => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inl ⟨_, rfl⟩))))
  | eqOption => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl ⟨_, rfl⟩)))))
  | eqHeap => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl ⟨_, rfl⟩))))))
  | eqMap => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl ⟨_, _, rfl⟩)))))))
  | eqResult => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr ⟨_, _, rfl⟩)))))))
  | eqProd hc => exact Or.inr (Or.inr (Or.inl ⟨_, rfl, hc⟩))
  | eqRec => exact Or.inr (Or.inr (Or.inr (Or.inl ⟨_, _, rfl⟩)))
  | eqEnum => exact Or.inr (Or.inr (Or.inr (Or.inl ⟨_, _, rfl⟩)))
  | eqEnumAll => exact Or.inr (Or.inr (Or.inr (Or.inl ⟨_, _, rfl⟩)))

end Inversion

end Drics
