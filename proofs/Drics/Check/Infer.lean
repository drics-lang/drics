/-
  The executable checker, part 2: the bound check, terms with annotations, `infer`, and its
  soundness theorem `infer_sound`:

    infer F Δ Γ t = some (τ, ε)  →  HasType Mode.paper Δ Γ t τ ε    (through toTm, toTy, toEff)

  * `Bnd` is a greatest fixed point; `chk` decides it with a set of assumptions (a pair that is
    being checked further up counts as proved), which is sound for the coinductive reading
    (`chk_sound`). Fuel bounds the depth; running out answers `false`, which is safe.
  * (Prov) quantifies over every primitive. The checker needs the signature to be finite:
    `FinSig` says that every primitive from `nops` on has one label `pad`, and gives the record
    and enum declarations as computable `FDecl`s.
  * `FTm` is `Tm` with annotations that `infer` needs and that `toTm` erases: the type of
    `abort`, the arguments of `t [ε]` and `t [τ]` (`none` is a hole that `infer` rejects and
    `Elab.lean` fills), the type arguments of a record value, the latent effect of a provider,
    and an ascription `asc t τ` (checked by (Sub)).
-/
import Drics.Check.FTy

set_option linter.unusedSectionVars false

namespace Drics
namespace Check

/-- Record and enum declarations with computable field types. -/
inductive FDecl where
  | record (n : Nat) (fs : List FTy)
  | enum (n : Nat) (vs : List (List FTy))

def FDecl.toDecl : FDecl → Decl
  | .record n fs => .record n (fs.map FTy.toTy)
  | .enum n vs => .enum n (vs.map (·.map FTy.toTy))

variable [Sig]

/-- What the checker needs to know about the signature: it is finite, and its declarations are
    computable. -/
structure FinSig where
  nops : Nat
  pad : Label
  pad_spec : ∀ o, nops ≤ o → Sig.lbl o = pad
  fdecl : Nat → Option FDecl
  decl_spec : ∀ R, Sig.decl R = (fdecl R).map FDecl.toDecl

variable (F : FinSig)

/-! ## Bounds -/

section Bounds
variable (Δ : List Kind)

/-- The rules of `BndF true Δ` whose conclusion matches `τ : B` directly, with premises asked
    of `k`. -/
def bdirect (k : FTy → Bound → Bool) (τ : FTy) (B : Bound) : Bool :=
  match τ, B with
  | .tvar n, B => match Δ[n]? with
    | some (.ty bs) => decide (B ∈ bs)
    | _ => false
  | .base _, .eq => true
  | .base b, .ord => decide (b ≠ .unit)
  | .base b, .key => decide (b = .int ∨ b = .str ∨ b = .bool ∨ b = .bigint)
  | .list τ, .eq => k τ .eq
  | .list τ, .ord => k τ .ord
  | .option τ, .eq => k τ .eq
  | .heap τ, .eq => k τ .eq
  | .map a b, .eq => k a .eq && k b .eq
  | .result a b, .eq => k a .eq && k b .eq
  | .prod τs, .eq => τs.all (fun σ => k σ .eq)
  | .prod τs, .ord => τs.all (fun σ => k σ .ord)
  | .named R τs, .eq => match F.fdecl R with
    | some (.record _ fs) => fs.all (fun σ => k (σ.inst τs) .eq)
    | some (.enum _ vs) => vs.all (fun v => v.all (fun σ => k (σ.inst τs) .eq))
    | none => false
  | .named R τs, .ord => match F.fdecl R with
    | some (.record _ fs) => fs.all (fun σ => k (σ.inst τs) .ord)
    | _ => false
  | _, _ => false

/-- One step: a direct rule, or (B-Ord-Eq) / (B-Key-Ord). -/
def bstep (k : FTy → Bound → Bool) (τ : FTy) (B : Bound) : Bool :=
  (match B with
   | .eq => k τ .ord
   | .ord => k τ .key
   | .key => false) || bdirect F Δ k τ B

/-- Decide `Δ ⊢ τ : B` (s = true), with assumptions `A`. -/
def chk : Nat → List (FTy × Bound) → FTy → Bound → Bool
  | fuel, A, τ, B =>
    A.any (fun p => p.1.teq τ && decide (p.2 = B)) ||
    match fuel with
    | 0 => false
    | f + 1 => bstep F Δ (chk f ((τ, B) :: A)) τ B

theorem bdirect_sound {k : FTy → Bound → Bool} {P : Ty → Bound → Prop}
    (hk : ∀ σ B', k σ B' = true → P σ.toTy B') {τ : FTy} {B : Bound}
    (h : bdirect F Δ k τ B = true) : BndF true Δ P τ.toTy B := by
  cases τ <;> cases B <;> simp only [bdirect] at h <;> simp only [FTy.toTy]
  all_goals first
    | (simp at h; done)
    | exact .eqBase _
    | exact .ordBase _ (by simpa using h)
    | exact .keyBase _ (by simpa using h)
    | exact .eqList (hk _ _ h)
    | exact .ordList (hk _ _ h)
    | exact .eqOption (hk _ _ h)
    | exact .eqHeap (hk _ _ h)
    | (simp only [Bool.and_eq_true] at h; exact .eqMap (hk _ _ h.1) (hk _ _ h.2))
    | (simp only [Bool.and_eq_true] at h; exact .eqResult (hk _ _ h.1) (hk _ _ h.2))
    | skip
  case tvar.eq | tvar.ord | tvar.key =>
    split at h
    · rename_i bs hd; exact .var hd (by simpa using h)
    · simp at h
  case prod.eq =>
    simp only [List.all_eq_true] at h
    refine .eqProd ?_
    intro σ hσ; simp at hσ; obtain ⟨σ', hσ', rfl⟩ := hσ; exact hk _ _ (h σ' hσ')
  case prod.ord =>
    simp only [List.all_eq_true] at h
    refine .ordProd ?_
    intro σ hσ; simp at hσ; obtain ⟨σ', hσ', rfl⟩ := hσ; exact hk _ _ (h σ' hσ')
  case named.eq R τs =>
    split at h
    · rename_i n fs hd
      simp only [List.all_eq_true] at h
      refine .eqRec (n := n) (fs := fs.map FTy.toTy) (by rw [F.decl_spec, hd]; rfl) ?_
      intro σ hσ; simp at hσ; obtain ⟨σ', hσ', rfl⟩ := hσ
      have := hk _ _ (h σ' hσ'); rw [FTy.toTy_inst] at this; simpa using this
    · rename_i n vs hd
      simp only [List.all_eq_true] at h
      refine .eqEnumAll rfl (n := n) (vs := vs.map (·.map FTy.toTy)) (by rw [F.decl_spec, hd]; rfl) ?_
      intro v hv σ hσ; simp at hv; obtain ⟨v', hv', rfl⟩ := hv
      simp at hσ; obtain ⟨σ', hσ', rfl⟩ := hσ
      have := hk _ _ (h v' hv' σ' hσ'); rw [FTy.toTy_inst] at this; simpa using this
    · simp at h
  case named.ord R τs =>
    split at h
    · rename_i n fs hd
      simp only [List.all_eq_true] at h
      refine .ordRec (n := n) (fs := fs.map FTy.toTy) (by rw [F.decl_spec, hd]; rfl) ?_
      intro σ hσ; simp at hσ; obtain ⟨σ', hσ', rfl⟩ := hσ
      have := hk _ _ (h σ' hσ'); rw [FTy.toTy_inst] at this; simpa using this
    · simp at h

theorem bstep_sound {k : FTy → Bound → Bool} {P : Ty → Bound → Prop}
    (hk : ∀ σ B', k σ B' = true → P σ.toTy B') {τ : FTy} {B : Bound}
    (h : bstep F Δ k τ B = true) : BndF true Δ P τ.toTy B := by
  simp only [bstep, Bool.or_eq_true] at h
  rcases h with h | h
  · cases B with
    | eq => exact .ordEq (hk _ _ h)
    | ord => exact .keyOrd (hk _ _ h)
    | key => simp at h
  · exact bdirect_sound F Δ hk h

/-- The assumptions as a predicate on model types. -/
def AP (A : List (FTy × Bound)) : Ty → Bound → Prop :=
  fun τ B => ∃ p ∈ A, p.1.toTy = τ ∧ p.2 = B

/-- The greatest fixed point of `X ↦ BndF X ∪ A`. -/
def BndA (A : List (FTy × Bound)) (τ : Ty) (B : Bound) : Prop :=
  ∃ X : Ty → Bound → Prop, (∀ τ B, X τ B → AP A τ B ∨ BndF true Δ X τ B) ∧ X τ B

theorem BndA.unfold {A : List (FTy × Bound)} {τ : Ty} {B : Bound} (h : BndA Δ A τ B) :
    AP A τ B ∨ BndF true Δ (BndA Δ A) τ B := by
  obtain ⟨X, hX, hx⟩ := h
  rcases hX τ B hx with h | h
  · exact Or.inl h
  · exact Or.inr (h.mono (fun τ' B' h' => ⟨X, hX, h'⟩))

theorem BndA.of_mem {A : List (FTy × Bound)} {τ : Ty} {B : Bound} (h : AP A τ B) :
    BndA Δ A τ B :=
  ⟨AP A, fun _ _ h => Or.inl h, h⟩

/-- The coinductive step: a pair proved from its own assumption is proved. -/
theorem BndA.cons {A : List (FTy × Bound)} {σ : FTy} {B : Bound}
    (h : BndF true Δ (BndA Δ ((σ, B) :: A)) σ.toTy B) : BndA Δ A σ.toTy B := by
  refine ⟨BndA Δ ((σ, B) :: A), ?_, BndA.of_mem Δ ⟨(σ, B), List.mem_cons_self .., rfl, rfl⟩⟩
  intro τ' B' h'
  rcases BndA.unfold Δ h' with ⟨p, hp, h1, h2⟩ | h''
  · rcases List.mem_cons.mp hp with rfl | hp
    · simp at h1 h2; subst h1; subst h2; exact Or.inr h
    · exact Or.inl ⟨p, hp, h1, h2⟩
  · exact Or.inr h''

theorem BndA.nil {τ : Ty} {B : Bound} (h : BndA Δ [] τ B) : Bnd true Δ τ B := by
  obtain ⟨X, hX, hx⟩ := h
  refine ⟨X, fun τ' B' h' => ?_, hx⟩
  rcases hX τ' B' h' with ⟨p, hp, _⟩ | h
  · simp at hp
  · exact h

theorem chk_sound_A : ∀ (fuel : Nat) (A : List (FTy × Bound)) (τ : FTy) (B : Bound),
    chk F Δ fuel A τ B = true → BndA Δ A τ.toTy B := by
  intro fuel
  induction fuel with
  | zero =>
    intro A τ B h
    simp only [chk, Bool.or_eq_true, List.any_eq_true, Bool.and_eq_true, decide_eq_true_eq] at h
    rcases h with ⟨p, hp, h1, h2⟩ | h
    · exact BndA.of_mem Δ ⟨p, hp, FTy.teq_sound _ _ h1, h2⟩
    · simp at h
  | succ f ih =>
    intro A τ B h
    simp only [chk, Bool.or_eq_true, List.any_eq_true, Bool.and_eq_true, decide_eq_true_eq] at h
    rcases h with ⟨p, hp, h1, h2⟩ | h
    · exact BndA.of_mem Δ ⟨p, hp, FTy.teq_sound _ _ h1, h2⟩
    · exact BndA.cons Δ (bstep_sound F Δ (fun σ B' h' => ih _ σ B' h') h)

theorem chk_sound {fuel : Nat} {τ : FTy} {B : Bound} (h : chk F Δ fuel [] τ B = true) :
    Bnd true Δ τ.toTy B :=
  BndA.nil Δ (chk_sound_A F Δ fuel [] τ B h)

end Bounds

/-! ## Terms -/

inductive FTm where
  | var (n : Nat)
  | int (n : Int)
  | bool (b : Bool)
  | unit
  | lam (τ : FTy) (t : FTm)
  | app (t₁ t₂ : FTm)
  | let_ (t₁ t₂ : FTm)
  | ite (c t₁ t₂ : FTm)
  | op (o : Nat) (t : FTm)
  | abort (τ : Option FTy)
  | elam (v : FTm)
  | eapp (t : FTm) (ε : Option EffF)
  | tlam (bs : List Bound) (v : FTm)
  | tapp (t : FTm) (τ : Option FTy)
  | tup (ts : List FTm)
  | proj (t : FTm) (i : Nat)
  | eq (t₁ t₂ : FTm)
  | lt (t₁ t₂ : FTm)
  | with_ (l : Label) (p t : FTm)
  | recv (R : Nat) (τs : Option (List FTy)) (vs : List FTm)
  | prov (l : Label) (εl : Option EffF) (hs : List FTm)
  | asc (t : FTm) (τ : FTy)
  deriving Inhabited

mutual
def FTm.toTm : FTm → Tm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ.toTy t.toTm
  | .app t₁ t₂ => .app t₁.toTm t₂.toTm
  | .let_ t₁ t₂ => .let_ t₁.toTm t₂.toTm
  | .ite c t₁ t₂ => .ite c.toTm t₁.toTm t₂.toTm
  | .op o t => .op o t.toTm
  | .abort _ => .abort
  | .elam v => .elam v.toTm
  | .eapp t ε => .eapp t.toTm ((ε.getD []).toEff)
  | .tlam bs v => .tlam bs v.toTm
  | .tapp t τ => .tapp t.toTm ((τ.getD (.base .unit)).toTy)
  | .tup ts => .tup (FTm.toTmL ts)
  | .proj t i => .proj t.toTm i
  | .eq t₁ t₂ => .eq t₁.toTm t₂.toTm
  | .lt t₁ t₂ => .lt t₁.toTm t₂.toTm
  | .with_ l p t => .with_ l p.toTm t.toTm
  | .recv R _ vs => .recv R (FTm.toTmL vs)
  | .prov l _ hs => .prov l (FTm.toTmL hs)
  | .asc t _ => t.toTm
def FTm.toTmL : List FTm → List Tm
  | [] => []
  | t :: ts => t.toTm :: FTm.toTmL ts
end

@[simp] theorem FTm.toTmL_eq : ∀ ts, FTm.toTmL ts = ts.map FTm.toTm
  | [] => rfl
  | t :: ts => by simp [FTm.toTmL, FTm.toTmL_eq ts]

mutual
def FTm.isValue : FTm → Bool
  | .int _ | .bool _ | .unit | .lam .. | .elam _ | .tlam .. | .prov .. => true
  | .tup ts => FTm.isValueL ts
  | .recv _ _ vs => FTm.isValueL vs
  | .asc t _ => t.isValue
  | _ => false
def FTm.isValueL : List FTm → Bool
  | [] => true
  | t :: ts => t.isValue && FTm.isValueL ts
end

mutual
theorem FTm.isValue_sound : ∀ t : FTm, t.isValue = true → Value t.toTm
  | .int _, _ => .int _
  | .bool _, _ => .bool _
  | .unit, _ => .unit
  | .lam .., _ => .lam _ _
  | .elam _, _ => .elam _
  | .tlam .., _ => .tlam _ _
  | .prov .., _ => .prov _ _
  | .tup ts, h => .tup _ (FTm.isValueL_sound ts h)
  | .recv _ _ vs, h => .recv _ _ (FTm.isValueL_sound vs h)
  | .asc t _, h => FTm.isValue_sound t h
  | .var _, h | .app .., h | .let_ .., h | .ite .., h | .op .., h | .abort _, h | .eapp .., h
  | .tapp .., h | .proj .., h | .eq .., h | .lt .., h | .with_ .., h => by
    simp [FTm.isValue] at h
theorem FTm.isValueL_sound : ∀ ts : List FTm, FTm.isValueL ts = true →
    ∀ v ∈ FTm.toTmL ts, Value v
  | [], _ => by simp [FTm.toTmL]
  | t :: ts, h => by
    simp only [FTm.isValueL, Bool.and_eq_true] at h
    intro v hv
    simp only [FTm.toTmL, List.mem_cons] at hv
    rcases hv with rfl | hv
    · exact FTm.isValue_sound t h.1
    · exact FTm.isValueL_sound ts h.2 v hv
end

theorem FTm.isValueL_mem {ts : List FTm} (h : FTm.isValueL ts = true) {t : FTm} (ht : t ∈ ts) :
    t.isValue = true := by
  induction ts with
  | nil => simp at ht
  | cons t' ts ih =>
    simp only [FTm.isValueL, Bool.and_eq_true] at h
    rcases List.mem_cons.mp ht with rfl | ht
    · exact h.1
    · exact ih h.2 ht

def visibleB : Label → Bool
  | .panic | .div => false
  | _ => true

omit [Sig] in
theorem visibleB_sound {l : Label} (h : visibleB l = true) : l.visible := by
  cases l <;> simp_all [visibleB, Label.visible]

/-! ## Inference -/

/-- Depth bound of the bound check. -/
def bndFuel : Nat := 256

mutual
def infer (Δ : List Kind) (Γ : List FTy) : FTm → Option (FTy × EffF)
  | .var n => match Γ[n]? with
    | some τ => some (τ, [])
    | none => none
  | .int _ => some (.base .int, [])
  | .bool _ => some (.base .bool, [])
  | .unit => some (.base .unit, [])
  | .lam τ t => match infer Δ (τ :: Γ) t with
    | some (τ₂, ε) => some (.arr τ ε τ₂, [])
    | none => none
  | .app t₁ t₂ => match infer Δ Γ t₁, infer Δ Γ t₂ with
    | some (.arr a ε b, ε₁), some (a', ε₂) =>
      if a'.sub a then some (b, (ε₁.union ε₂).union ε) else none
    | _, _ => none
  | .let_ t₁ t₂ => match infer Δ Γ t₁ with
    | some (τ₁, ε₁) => match infer Δ (τ₁ :: Γ) t₂ with
      | some (τ₂, ε₂) => some (τ₂, ε₁.union ε₂)
      | none => none
    | none => none
  | .ite c t₁ t₂ => match infer Δ Γ c, infer Δ Γ t₁, infer Δ Γ t₂ with
    | some (τc, ε₀), some (τ₁, ε₁), some (τ₂, ε₂) =>
      if τc.teq (.base .bool) then
        match τ₁.join τ₂ with
        | some τ => some (τ, (ε₀.union ε₁).union ε₂)
        | none => none
      else none
    | _, _, _ => none
  | .op o t => match infer Δ Γ t with
    | some (τ, ε) =>
      if τ.sub (.base (Sig.tin o)) then some (.base (Sig.tout o), ε.union [.lab (Sig.lbl o)])
      else none
    | none => none
  | .abort (some τ) => some (τ, [.lab .panic])
  | .abort none => none
  | .elam v => match infer (.eff :: Δ) (Γ.map (FTy.ren Nat.succ)) v with
    | some (τ, []) => if v.isValue then some (.eall τ, []) else none
    | _ => none
  | .eapp t (some ε) => match infer Δ Γ t with
    | some (.eall τ, ε') => some (τ.subst (fcons0 (.eff ε)), ε')
    | _ => none
  | .eapp _ none => none
  | .tlam bs v => match infer (.ty bs :: Δ) (Γ.map (FTy.ren Nat.succ)) v with
    | some (τ, []) => if v.isValue then some (.tall bs τ, []) else none
    | _ => none
  | .tapp t (some τ') => match infer Δ Γ t with
    | some (.tall bs τ, ε) =>
      if bs.all (fun B => chk F Δ bndFuel [] τ' B) then some (τ.subst (fcons0 (.ty τ')), ε)
      else none
    | _ => none
  | .tapp _ none => none
  | .tup ts => match inferL Δ Γ ts with
    | some (τs, ε) => some (.prod τs, ε)
    | none => none
  | .proj t i => match infer Δ Γ t with
    | some (.prod τs, ε) => match τs[i]? with
      | some τ => some (τ, ε)
      | none => none
    | _ => none
  | .eq t₁ t₂ => match infer Δ Γ t₁, infer Δ Γ t₂ with
    | some (τ₁, ε₁), some (τ₂, ε₂) =>
      if τ₂.teq τ₁ && chk F Δ bndFuel [] τ₁ .eq then some (.base .bool, ε₁.union ε₂) else none
    | _, _ => none
  | .lt t₁ t₂ => match infer Δ Γ t₁, infer Δ Γ t₂ with
    | some (τ₁, ε₁), some (τ₂, ε₂) =>
      if τ₂.teq τ₁ && chk F Δ bndFuel [] τ₁ .ord then some (.base .bool, ε₁.union ε₂) else none
    | _, _ => none
  | .with_ l p t => match infer Δ Γ p, infer Δ Γ t with
    | some (.prov l' εl, εp), some (τ, ε) =>
      if decide (l' = l) && visibleB l then some (τ, ((ε.diff l).union εp).union εl) else none
    | _, _ => none
  | .recv R (some τs) vs => match F.fdecl R, inferL Δ Γ vs with
    | some (.record _ fs), some (σs, []) =>
      if decide (vs.length = fs.length) && FTm.isValueL vs &&
          (σs.zip fs).all (fun p => p.1.sub (p.2.inst τs))
      then some (.named R τs, []) else none
    | _, _ => none
  | .recv _ none _ => none
  | .prov l (some εl) hs => match inferL Δ Γ hs with
    | some (σs, []) =>
      if decide (F.pad ≠ l) && FTm.isValueL hs &&
          (List.range F.nops).all (fun o => !(decide (Sig.lbl o = l)) ||
            (hs[o]?.isSome && match σs[o]? with
              | some σ => σ.sub (.arr (.base (Sig.tin o)) εl (.base (Sig.tout o)))
              | none => false))
      then some (.prov l εl, []) else none
    | _ => none
  | .prov _ none _ => none
  | .asc t τ => match infer Δ Γ t with
    | some (σ, ε) => if σ.sub τ then some (τ, ε) else none
    | none => none
def inferL (Δ : List Kind) (Γ : List FTy) : List FTm → Option (List FTy × EffF)
  | [] => some ([], [])
  | t :: ts => match infer Δ Γ t, inferL Δ Γ ts with
    | some (τ, ε₁), some (τs, ε₂) => some (τ :: τs, ε₁.union ε₂)
    | _, _ => none
end

/-! ## Soundness -/

theorem mem_zip_map {α β γ δ : Type} (f : α → γ) (g : β → δ) :
    ∀ (l₁ : List α) (l₂ : List β) (p : γ × δ), p ∈ (l₁.map f).zip (l₂.map g) →
      ∃ (i : Nat) (a : α) (b : β), l₁[i]? = some a ∧ l₂[i]? = some b ∧ p = (f a, g b)
  | [], _, _, h => by simp at h
  | _ :: _, [], _, h => by simp at h
  | a :: l₁, b :: l₂, p, h => by
    simp only [List.map_cons, List.zip_cons_cons, List.mem_cons] at h
    rcases h with rfl | h
    · exact ⟨0, a, b, rfl, rfl, rfl⟩
    · obtain ⟨i, a', b', h1, h2, h3⟩ := mem_zip_map f g l₁ l₂ p h
      exact ⟨i + 1, a', b', h1, h2, h3⟩

theorem all_zip_get {α β : Type} (P : α × β → Bool) :
    ∀ (l₁ : List α) (l₂ : List β), (l₁.zip l₂).all P = true →
      ∀ (i : Nat) (a : α) (b : β), l₁[i]? = some a → l₂[i]? = some b → P (a, b) = true
  | [], _, _, i, _, _, h1, _ => by simp at h1
  | _ :: _, [], _, i, _, _, _, h2 => by simp at h2
  | a :: l₁, b :: l₂, h, i, a', b', h1, h2 => by
    simp only [List.zip_cons_cons, List.all_cons, Bool.and_eq_true] at h
    cases i with
    | zero => simp at h1 h2; subst h1; subst h2; exact h.1
    | succ i => exact all_zip_get P l₁ l₂ h.2 i a' b' h1 h2

theorem getElem?_isSome_of_length {α β : Type} {l₁ : List α} {l₂ : List β}
    (hl : l₁.length = l₂.length) {i : Nat} {a : α} (h : l₁[i]? = some a) : ∃ b, l₂[i]? = some b := by
  have hi : i < l₁.length := by
    rcases Nat.lt_or_ge i l₁.length with h' | h'
    · exact h'
    · rw [List.getElem?_eq_none h'] at h; simp at h
  exact ⟨l₂[i]'(hl ▸ hi), by simp [List.getElem?_eq_getElem (hl ▸ hi)]⟩

/-- (Sub) at `Mode.paper`, whose subtyping is `SubTy true`. -/
theorem _root_.Drics.HasType.subP {Δ Γ t τ τ' ε ε'} (h : HasType Mode.paper Δ Γ t τ ε) (he : ε ⊆ ε')
    (hs : SubTy true τ τ') : HasType Mode.paper Δ Γ t τ' ε' :=
  HasType.sub h he hs

theorem shift_toTy (Γ : List FTy) :
    (Γ.map (FTy.ren Nat.succ)).map FTy.toTy = shiftCtx (Γ.map FTy.toTy) := by
  simp [shiftCtx, FTy.toTy_ren]

mutual
theorem infer_sound : ∀ (t : FTm) (Δ : List Kind) (Γ : List FTy) (τ : FTy) (ε : EffF),
    infer F Δ Γ t = some (τ, ε) →
    HasType Mode.paper Δ (Γ.map FTy.toTy) t.toTm τ.toTy ε.toEff
  | .var n, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ' hn; simp at h; obtain ⟨rfl, rfl⟩ := h
      simp only [FTm.toTm, EffF.toEff_nil]
      exact .var (by simp [hn])
    · simp at h
  | .int n, Δ, Γ, τ, ε, h => by
    simp only [infer, Option.some.injEq, Prod.mk.injEq] at h; obtain ⟨rfl, rfl⟩ := h
    simp only [FTm.toTm, FTy.toTy, EffF.toEff_nil]; exact .int n
  | .bool b, Δ, Γ, τ, ε, h => by
    simp only [infer, Option.some.injEq, Prod.mk.injEq] at h; obtain ⟨rfl, rfl⟩ := h
    simp only [FTm.toTm, FTy.toTy, EffF.toEff_nil]; exact .bool b
  | .unit, Δ, Γ, τ, ε, h => by
    simp only [infer, Option.some.injEq, Prod.mk.injEq] at h; obtain ⟨rfl, rfl⟩ := h
    simp only [FTm.toTm, FTy.toTy, EffF.toEff_nil]; exact .unit
  | .lam τ₁ t, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ₂ ε' ht; simp at h; obtain ⟨rfl, rfl⟩ := h
      have := infer_sound t Δ (τ₁ :: Γ) τ₂ ε' ht
      simp only [FTm.toTm, FTy.toTy, EffF.toEff_nil]
      exact .lam this
    · simp at h
  | .app t₁ t₂, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i a e b ε₁ a' ε₂ h1 h2
      split at h
      · rename_i hs; simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht1 := infer_sound t₁ Δ Γ _ _ h1
        have ht2 := infer_sound t₂ Δ Γ _ _ h2
        simp only [FTm.toTm, EffF.toEff_union]
        exact .app ht1 (ht2.subP (Eff.Subset.refl _) (FTy.sub_sound _ _ hs))
      · simp at h
    · simp at h
  | .let_ t₁ t₂, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ₁ ε₁ h1
      split at h
      · rename_i τ₂ ε₂ h2; simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht1 := infer_sound t₁ Δ Γ _ _ h1
        have ht2 := infer_sound t₂ Δ (τ₁ :: Γ) _ _ h2
        simp only [FTm.toTm, EffF.toEff_union]
        exact .let_ ht1 ht2
      · simp at h
    · simp at h
  | .ite c t₁ t₂, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τc ε₀ τ₁ ε₁ τ₂ ε₂ h0 h1 h2
      split at h
      · rename_i hc
        split at h
        · rename_i τ' hj; simp at h; obtain ⟨rfl, rfl⟩ := h
          have ht0 := infer_sound c Δ Γ _ _ h0
          rw [FTy.teq_sound _ _ hc] at ht0
          have ht1 := infer_sound t₁ Δ Γ _ _ h1
          have ht2 := infer_sound t₂ Δ Γ _ _ h2
          have ⟨s1, s2⟩ := FTy.join_sound _ _ _ hj
          simp only [FTm.toTm, EffF.toEff_union]
          exact .ite ht0 (ht1.subP (Eff.Subset.refl _) s1) (ht2.subP (Eff.Subset.refl _) s2)
        · simp at h
      · simp at h
    · simp at h
  | .op o t, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ' ε' ht
      split at h
      · rename_i hs; simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht' := infer_sound t Δ Γ _ _ ht
        simp only [FTm.toTm, EffF.toEff_union, EffF.toEff_single, FTy.toTy]
        exact .op (ht'.subP (Eff.Subset.refl _) (FTy.sub_sound _ (.base _) hs))
      · simp at h
    · simp at h
  | .abort (some τ'), Δ, Γ, τ, ε, h => by
    simp only [infer, Option.some.injEq, Prod.mk.injEq] at h; obtain ⟨rfl, rfl⟩ := h
    simp only [FTm.toTm, EffF.toEff_single]; exact .abort _
  | .abort none, Δ, Γ, τ, ε, h => by simp [infer] at h
  | .elam v, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ' hv
      split at h
      · rename_i hval; simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht := infer_sound v (.eff :: Δ) (Γ.map (FTy.ren Nat.succ)) _ _ hv
        rw [shift_toTy, EffF.toEff_nil] at ht
        simp only [FTm.toTm, FTy.toTy, EffF.toEff_nil]
        exact .egen (FTm.isValue_sound v hval) ht
      · simp at h
    · simp at h
  | .eapp t (some ε₀), Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ' ε' ht; simp at h; obtain ⟨rfl, rfl⟩ := h
      have ht' := infer_sound t Δ Γ _ _ ht
      simp only [FTm.toTm, Option.getD_some, FTy.toTy_subst0]
      exact .einst ht'
    · simp at h
  | .eapp _ none, Δ, Γ, τ, ε, h => by simp [infer] at h
  | .tlam bs v, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ' hv
      split at h
      · rename_i hval; simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht := infer_sound v (.ty bs :: Δ) (Γ.map (FTy.ren Nat.succ)) _ _ hv
        rw [shift_toTy, EffF.toEff_nil] at ht
        simp only [FTm.toTm, FTy.toTy, EffF.toEff_nil]
        exact .tgen (FTm.isValue_sound v hval) ht
      · simp at h
    · simp at h
  | .tapp t (some τ₀), Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i bs τ' ε' ht
      split at h
      · rename_i hb; simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht' := infer_sound t Δ Γ _ _ ht
        simp only [FTm.toTm, Option.getD_some, FTy.toTy_subst0]
        refine .tinst ht' ?_
        intro B hB
        simp only [List.all_eq_true] at hb
        exact chk_sound F Δ (hb B hB)
      · simp at h
    · simp at h
  | .tapp _ none, Δ, Γ, τ, ε, h => by simp [infer] at h
  | .tup ts, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τs ε' hts; simp at h; obtain ⟨rfl, rfl⟩ := h
      have ⟨hl, hall⟩ := inferL_sound ts Δ Γ _ _ hts
      simp only [FTm.toTm, FTy.toTy, FTm.toTmL_eq, FTy.toTyL_eq]
      refine .tup (by simp [hl]) ?_
      intro p hp
      obtain ⟨i, t, σ, h1, h2, rfl⟩ := mem_zip_map _ _ _ _ _ hp
      exact hall i t σ h1 h2
    · simp at h
  | .proj t i, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τs ε' ht
      split at h
      · rename_i τ' hi; simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht' := infer_sound t Δ Γ _ _ ht
        simp only [FTy.toTy, FTy.toTyL_eq] at ht'
        simp only [FTm.toTm]
        exact .proj ht' (by simp [hi])
      · simp at h
    · simp at h
  | .eq t₁ t₂, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ₁ ε₁ τ₂ ε₂ h1 h2
      split at h
      · rename_i hc; simp only [Bool.and_eq_true] at hc
        simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht1 := infer_sound t₁ Δ Γ _ _ h1
        have ht2 := infer_sound t₂ Δ Γ _ _ h2
        rw [FTy.teq_sound _ _ hc.1] at ht2
        simp only [FTm.toTm, EffF.toEff_union, FTy.toTy]
        exact .eqSafe ht1 ht2 (chk_sound F Δ hc.2)
      · simp at h
    · simp at h
  | .lt t₁ t₂, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i τ₁ ε₁ τ₂ ε₂ h1 h2
      split at h
      · rename_i hc; simp only [Bool.and_eq_true] at hc
        simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht1 := infer_sound t₁ Δ Γ _ _ h1
        have ht2 := infer_sound t₂ Δ Γ _ _ h2
        rw [FTy.teq_sound _ _ hc.1] at ht2
        simp only [FTm.toTm, EffF.toEff_union, FTy.toTy]
        exact .lt ht1 ht2 (chk_sound F Δ hc.2)
      · simp at h
    · simp at h
  | .with_ l p t, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i l' εl εp τ' ε' h1 h2
      split at h
      · rename_i hc; simp only [Bool.and_eq_true, decide_eq_true_eq] at hc
        obtain ⟨rfl, hv⟩ := hc
        simp at h; obtain ⟨rfl, rfl⟩ := h
        have hp := infer_sound p Δ Γ _ _ h1
        have ht := infer_sound t Δ Γ _ _ h2
        simp only [FTy.toTy] at hp
        simp only [FTm.toTm, EffF.toEff_union, EffF.toEff_diff]
        exact .with_ hp ht (fun _ => visibleB_sound hv)
      · simp at h
    · simp at h
  | .recv R (some τs) vs, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i n fs σs hd hvs
      split at h
      · rename_i hc; simp only [Bool.and_eq_true, decide_eq_true_eq] at hc
        obtain ⟨⟨hlen, hval⟩, hall⟩ := hc
        simp at h; obtain ⟨rfl, rfl⟩ := h
        have ⟨hl, htys⟩ := inferL_sound vs Δ Γ _ _ hvs
        simp only [FTm.toTm, FTy.toTy, FTm.toTmL_eq, FTy.toTyL_eq, EffF.toEff_nil]
        refine .recv (n := n) (fs := fs.map FTy.toTy) (by rw [F.decl_spec, hd]; rfl)
          (by simp [hlen]) ?_ ?_
        · have := FTm.isValueL_sound vs hval; simpa using this
        · intro p hp
          obtain ⟨i, v, f, h1, h2, rfl⟩ := mem_zip_map _ _ _ _ _ hp
          obtain ⟨σ, hσ⟩ := getElem?_isSome_of_length hl.symm h1
          have hv := htys i v σ h1 hσ
          simp only [EffF.toEff_nil] at hv
          have hs := all_zip_get _ σs fs hall i σ f hσ h2
          have := FTy.sub_sound _ _ hs
          rw [FTy.toTy_inst] at this
          exact hv.subP (Eff.Subset.refl _) this
      · simp at h
    · simp at h
  | .recv _ none _, Δ, Γ, τ, ε, h => by simp [infer] at h
  | .prov l (some εl) hs, Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i σs hhs
      split at h
      · rename_i hc; simp only [Bool.and_eq_true, decide_eq_true_eq] at hc
        obtain ⟨⟨hpad, hval⟩, hall⟩ := hc
        simp at h; obtain ⟨rfl, rfl⟩ := h
        have ⟨hl, htys⟩ := inferL_sound hs Δ Γ _ _ hhs
        simp only [List.all_eq_true, List.mem_range, Bool.or_eq_true, Bool.not_eq_true',
          decide_eq_false_iff_not, Bool.and_eq_true] at hall
        have key : ∀ o, Sig.lbl o = l → ∃ h σ, hs[o]? = some h ∧ σs[o]? = some σ ∧
            σ.sub (.arr (.base (Sig.tin o)) εl (.base (Sig.tout o))) = true := by
          intro o ho
          rcases Nat.lt_or_ge o F.nops with hlt | hge
          · rcases hall o hlt with hn | ⟨hsome, hσ⟩
            · exact absurd ho hn
            · obtain ⟨h', hh'⟩ := Option.isSome_iff_exists.mp hsome
              split at hσ
              · rename_i σ hσ'; exact ⟨h', σ, hh', hσ', hσ⟩
              · simp at hσ
          · exact absurd (F.pad_spec o hge ▸ ho) hpad
        simp only [FTm.toTm, FTy.toTy, FTm.toTmL_eq, EffF.toEff_nil]
        refine .prov ?_ ?_ ?_
        · intro o ho
          obtain ⟨h', _, hh', _⟩ := key o ho
          exact ⟨h'.toTm, by simp [hh']⟩
        · intro o h' _ hh'
          simp only [List.getElem?_map, Option.map_eq_some_iff] at hh'
          obtain ⟨h'', hh'', rfl⟩ := hh'
          exact FTm.isValue_sound _ (FTm.isValueL_mem hval (List.mem_of_getElem? hh''))
        · intro o h' ho hh'
          simp only [List.getElem?_map, Option.map_eq_some_iff] at hh'
          obtain ⟨h'', hh'', rfl⟩ := hh'
          obtain ⟨h₀, σ, hh₀, hσ, hsub⟩ := key o ho
          rw [hh''] at hh₀; cases hh₀
          have hv := htys o h'' σ hh'' hσ
          simp only [EffF.toEff_nil] at hv
          exact hv.subP (Eff.Subset.refl _) (FTy.sub_sound _ _ hsub)
      · simp at h
    · simp at h
  | .prov _ none _, Δ, Γ, τ, ε, h => by simp [infer] at h
  | .asc t τ', Δ, Γ, τ, ε, h => by
    simp only [infer] at h
    split at h
    · rename_i σ ε' ht
      split at h
      · rename_i hs; simp at h; obtain ⟨rfl, rfl⟩ := h
        have ht' := infer_sound t Δ Γ _ _ ht
        simp only [FTm.toTm]
        exact ht'.subP (Eff.Subset.refl _) (FTy.sub_sound _ _ hs)
      · simp at h
    · simp at h
theorem inferL_sound : ∀ (ts : List FTm) (Δ : List Kind) (Γ : List FTy) (τs : List FTy)
    (ε : EffF), inferL F Δ Γ ts = some (τs, ε) →
    τs.length = ts.length ∧ ∀ (i : Nat) (t : FTm) (σ : FTy), ts[i]? = some t → τs[i]? = some σ →
      HasType Mode.paper Δ (Γ.map FTy.toTy) t.toTm σ.toTy ε.toEff
  | [], Δ, Γ, τs, ε, h => by
    simp only [inferL, Option.some.injEq, Prod.mk.injEq] at h; obtain ⟨rfl, rfl⟩ := h
    exact ⟨rfl, fun i t σ h1 _ => by simp at h1⟩
  | t :: ts, Δ, Γ, τs, ε, h => by
    simp only [inferL] at h
    split at h
    · rename_i τ ε₁ τs' ε₂ h1 h2; simp at h; obtain ⟨rfl, rfl⟩ := h
      have ht := infer_sound t Δ Γ _ _ h1
      have ⟨hl, hall⟩ := inferL_sound ts Δ Γ _ _ h2
      refine ⟨by simp [hl], ?_⟩
      intro i t' σ ht' hσ
      rw [EffF.toEff_union]
      cases i with
      | zero =>
        simp at ht' hσ; subst ht'; subst hσ
        exact ht.subP (Eff.subset_union_left _ _) (.refl _)
      | succ i =>
        simp at ht' hσ
        exact (hall i t' σ ht' hσ).subP (Eff.subset_union_right _ _) (.refl _)
    · simp at h
end

/-- **Soundness of the executable checker** for closed terms. -/
theorem check_sound {t : FTm} {τ : FTy} {ε : EffF} (h : infer F [] [] t = some (τ, ε)) :
    HasType Mode.paper [] [] t.toTm τ.toTy ε.toEff :=
  infer_sound F t [] [] τ ε h

end Check
end Drics
