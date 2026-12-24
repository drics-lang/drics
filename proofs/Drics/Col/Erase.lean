/-
  Erasing and adding colours (Theorem 6, `Drics/Theorem6.lean`).

  * `er` forgets the colours: a coloured effect, type or term becomes one of the model of
    CORE_CALCULUS.md (`Drics.Eff`, `Drics.Ty`, `Drics.Tm`).
  * `liftE keep`, `liftT keep`, `liftM keep` add colours: a label `ℓ` of an uncoloured effect
    becomes the coloured labels `(ℓ, c)` with `keep ℓ c`.

  Both commute with renaming and substitution, and `er ∘ lift = id` when every label keeps at
  least one colour.
-/
import Drics.Col.TmSubst
import Drics.TmSubst

namespace Drics.Col

/-! ## Erasure -/

def Eff.er (e : Eff) : Drics.Eff := fun a =>
  match a with
  | .lab l => ∃ c, e (.lab l c)
  | .var n => e (.var n)

mutual
def Ty.er : Ty → Drics.Ty
  | .base b => .base b
  | .arr a ε b => .arr a.er ε.er b.er
  | .eall τ => .eall τ.er
  | .tvar n => .tvar n
  | .tall bs τ => .tall bs τ.er
  | .prod τs => .prod (Ty.erL τs)
  | .named R τs => .named R (Ty.erL τs)
  | .list τ => .list τ.er
  | .option τ => .option τ.er
  | .map a b => .map a.er b.er
  | .result a b => .result a.er b.er
  | .heap τ => .heap τ.er
  | .prov l ε => .prov l ε.er
def Ty.erL : List Ty → List Drics.Ty
  | [] => []
  | τ :: τs => τ.er :: Ty.erL τs
end

@[simp] theorem Ty.erL_eq : ∀ τs, Ty.erL τs = τs.map Ty.er
  | [] => rfl
  | τ :: τs => by simp [Ty.erL, Ty.erL_eq τs]

def TArg.er : TArg → Drics.TArg
  | .var n => .var n
  | .ty τ => .ty τ.er
  | .eff ε => .eff ε.er

mutual
def Tm.er : Tm → Drics.Tm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ.er t.er
  | .app t₁ t₂ => .app t₁.er t₂.er
  | .let_ t₁ t₂ => .let_ t₁.er t₂.er
  | .ite c t₁ t₂ => .ite c.er t₁.er t₂.er
  | .op o t => .op o t.er
  | .abort => .abort
  | .elam v => .elam v.er
  | .eapp t ε => .eapp t.er ε.er
  | .tlam bs v => .tlam bs v.er
  | .tapp t τ => .tapp t.er τ.er
  | .tup ts => .tup (Tm.erL ts)
  | .proj t i => .proj t.er i
  | .eq t₁ t₂ => .eq t₁.er t₂.er
  | .lt t₁ t₂ => .lt t₁.er t₂.er
  | .with_ l p t => .with_ l p.er t.er
  | .recv R vs => .recv R (Tm.erL vs)
  | .prov l hs => .prov l (Tm.erL hs)
def Tm.erL : List Tm → List Drics.Tm
  | [] => []
  | t :: ts => t.er :: Tm.erL ts
end

@[simp] theorem Tm.erL_eq : ∀ ts, Tm.erL ts = ts.map Tm.er
  | [] => rfl
  | t :: ts => by simp [Tm.erL, Tm.erL_eq ts]

namespace Eff

@[simp] theorem er_lab (e : Eff) (l : Label) : e.er (.lab l) ↔ ∃ c, e (.lab l c) := Iff.rfl
@[simp] theorem er_var (e : Eff) (n : Nat) : e.er (.var n) ↔ e (.var n) := Iff.rfl

theorem er_mono {e₁ e₂ : Eff} (h : e₁ ⊆ e₂) : e₁.er ⊆ e₂.er := by
  intro a ha
  cases a with
  | lab l => obtain ⟨c, hc⟩ := ha; exact ⟨c, h _ hc⟩
  | var n => exact h _ ha

theorem er_subst (σ : Nat → Eff) (e : Eff) : (e.subst σ).er = e.er.subst (fun n => (σ n).er) := by
  apply Drics.Eff.ext; intro a
  cases a with
  | lab l =>
    simp only [er_lab, subst_lab, Drics.Eff.subst_lab, er_var]
    constructor
    · rintro ⟨c, h | ⟨n, hn, hs⟩⟩
      · exact Or.inl ⟨c, h⟩
      · exact Or.inr ⟨n, hn, c, hs⟩
    · rintro (⟨c, h⟩ | ⟨n, hn, c, hs⟩)
      · exact ⟨c, Or.inl h⟩
      · exact ⟨c, Or.inr ⟨n, hn, hs⟩⟩
  | var m =>
    simp only [er_var, subst_var, Drics.Eff.subst_var]

theorem er_evar (n : Nat) : (evar n).er = Drics.Eff.evar n := by
  apply Drics.Eff.ext; intro a
  cases a <;> simp [evar, Drics.Eff.evar]

theorem er_ren (ρ : Nat → Nat) (e : Eff) : (e.ren ρ).er = e.er.ren ρ := by
  simp only [ren, Drics.Eff.ren, er_subst, er_evar]

@[simp] theorem er_empty : (∅ : Eff).er = ∅ := by
  apply Drics.Eff.ext; intro a
  cases a <;> simp [EmptyCollection.emptyCollection, empty, Drics.Eff.empty]

@[simp] theorem er_union (e₁ e₂ : Eff) : (e₁ ∪ e₂).er = e₁.er ∪ e₂.er := by
  apply Drics.Eff.ext; intro a
  cases a with
  | lab l =>
    simp only [er_lab, mem_union, Drics.Eff.mem_union]
    constructor
    · rintro ⟨c, h | h⟩
      · exact Or.inl ⟨c, h⟩
      · exact Or.inr ⟨c, h⟩
    · rintro (⟨c, h⟩ | ⟨c, h⟩)
      · exact ⟨c, Or.inl h⟩
      · exact ⟨c, Or.inr h⟩
  | var n => simp

@[simp] theorem er_single (l : Label) (c : Bool) : (single l c).er = Drics.Eff.single l := by
  apply Drics.Eff.ext; intro a
  cases a with
  | lab l' =>
    simp only [er_lab, mem_single, Drics.Eff.mem_single, Atom.lab.injEq, Drics.Atom.lab.injEq]
    constructor
    · rintro ⟨_, rfl, _⟩; rfl
    · rintro rfl; exact ⟨c, rfl, rfl⟩
  | var n => simp [single, Drics.Eff.single]

theorem er_diff (e : Eff) (l : Label) : (e.diff l).er = e.er.diff l := by
  apply Drics.Eff.ext; intro a
  cases a with
  | lab l' =>
    simp only [er_lab, mem_diff, Drics.Eff.mem_diff, ne_eq, Atom.lab.injEq, Drics.Atom.lab.injEq]
    constructor
    · rintro ⟨c, h, hn⟩; exact ⟨⟨c, h⟩, fun h' => hn c ⟨h', rfl⟩⟩
    · rintro ⟨⟨c, h⟩, hn⟩; exact ⟨c, h, fun c' h' => hn h'.1⟩
  | var n => simp [diff, Drics.Eff.diff]

end Eff

theorem TArg.er_toTy (a : TArg) : a.toTy.er = a.er.toTy := by
  cases a <;> rfl

theorem TArg.er_toEff (a : TArg) : a.toEff.er = a.er.toEff := by
  cases a with
  | var n => exact Eff.er_evar n
  | ty τ => exact Eff.er_empty
  | eff ε => rfl

theorem upRen_er (ρ : Nat → Nat) : upRen ρ = Drics.upRen ρ := by
  funext n; cases n <;> rfl

theorem Ty.er_ren : ∀ (τ : Ty) (ρ : Nat → Nat), (τ.ren ρ).er = τ.er.ren ρ := by
  intro τ
  induction τ using Ty.rec' with
  | prod τs ih =>
    intro ρ; simp only [Ty.ren, Ty.er, Ty.renL_eq, Ty.erL_eq, Drics.Ty.ren, Drics.Ty.renL_eq,
      List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ
  | named R τs ih =>
    intro ρ; simp only [Ty.ren, Ty.er, Ty.renL_eq, Ty.erL_eq, Drics.Ty.ren, Drics.Ty.renL_eq,
      List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ
  | _ => intros; simp_all [Ty.ren, Ty.er, Drics.Ty.ren, Eff.er_ren, upRen_er]

theorem TArg.er_ren (a : TArg) (ρ : Nat → Nat) : (a.ren ρ).er = a.er.ren ρ := by
  cases a <;> simp [TArg.ren, TArg.er, Drics.TArg.ren, Ty.er_ren, Eff.er_ren]

theorem upS_er (σ : Nat → TArg) : (fun n => (upS σ n).er) = Drics.upS (fun n => (σ n).er) := by
  funext n; cases n with
  | zero => rfl
  | succ n => simp [upS, Drics.upS, TArg.er_ren]

theorem Ty.er_subst : ∀ (τ : Ty) (σ : Nat → TArg),
    (τ.subst σ).er = τ.er.subst (fun n => (σ n).er) := by
  intro τ
  induction τ using Ty.rec' with
  | prod τs ih =>
    intro σ; simp only [Ty.subst, Ty.er, Ty.substL_eq, Ty.erL_eq, Drics.Ty.subst,
      Drics.Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h σ
  | named R τs ih =>
    intro σ; simp only [Ty.subst, Ty.er, Ty.substL_eq, Ty.erL_eq, Drics.Ty.subst,
      Drics.Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h σ
  | eall τ ih => intro σ; simp only [Ty.subst, Ty.er, Drics.Ty.subst, ih, upS_er]
  | tall bs τ ih => intro σ; simp only [Ty.subst, Ty.er, Drics.Ty.subst, ih, upS_er]
  | tvar n => intro σ; simp [Ty.subst, Ty.er, Drics.Ty.subst, TArg.er_toTy]
  | _ =>
    intros
    simp_all [Ty.subst, Ty.er, Drics.Ty.subst, Eff.er_subst, TArg.er_toEff]

theorem TArg.er_subst (a : TArg) (σ : Nat → TArg) :
    (a.subst σ).er = a.er.subst (fun n => (σ n).er) := by
  cases a with
  | var n => rfl
  | ty τ => simp [TArg.subst, TArg.er, Drics.TArg.subst, Ty.er_subst]
  | eff ε => simp [TArg.subst, TArg.er, Drics.TArg.subst, Eff.er_subst, TArg.er_toEff]

theorem cons0_er (a : TArg) : (fun n => (cons0 a n).er) = Drics.cons0 a.er := by
  funext n; cases n <;> rfl

theorem Tm.er_renT : ∀ (t : Tm) (ρ : Nat → Nat), (t.renT ρ).er = t.er.renT ρ := by
  intro t
  induction t using Tm.rec' with
  | elam v ih => intro ρ; simp [Tm.renT, Tm.er, Drics.Tm.renT, ih, upRen_er]
  | tlam bs v ih => intro ρ; simp [Tm.renT, Tm.er, Drics.Tm.renT, ih, upRen_er]
  | _ =>
    intros
    simp_all [Tm.renT, Tm.er, Drics.Tm.renT, Ty.er_ren, Eff.er_ren, List.map_inj_left]

theorem Tm.er_substT : ∀ (t : Tm) (σ : Nat → TArg),
    (t.substT σ).er = t.er.substT (fun n => (σ n).er) := by
  intro t
  induction t using Tm.rec' with
  | elam v ih => intro σ; simp [Tm.substT, Tm.er, Drics.Tm.substT, ih, upS_er]
  | tlam bs v ih => intro σ; simp [Tm.substT, Tm.er, Drics.Tm.substT, ih, upS_er]
  | eapp t ε ih =>
    intro σ; simp only [Tm.substT, Tm.er, Drics.Tm.substT, ih, Eff.er_subst, TArg.er_toEff]
  | _ =>
    intros
    simp_all [Tm.substT, Tm.er, Drics.Tm.substT, Ty.er_subst, List.map_inj_left]

theorem Tm.er_ren : ∀ (t : Tm) (ρ : Nat → Nat), (t.ren ρ).er = t.er.ren ρ := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => intro ρ; simp [Tm.ren, Tm.er, Drics.Tm.ren, ih, upRen_er]
  | let_ t₁ t₂ ih₁ ih₂ => intro ρ; simp [Tm.ren, Tm.er, Drics.Tm.ren, ih₁, ih₂, upRen_er]
  | _ => intros; simp_all [Tm.ren, Tm.er, Drics.Tm.ren, List.map_inj_left]

theorem upTm_er (σ : Nat → Tm) : (fun n => (upTm σ n).er) = Drics.upTm (fun n => (σ n).er) := by
  funext n; cases n with
  | zero => rfl
  | succ n => simp [upTm, Drics.upTm, Tm.er_ren]

theorem upTmT_er (σ : Nat → Tm) :
    (fun n => (upTmT σ n).er) = Drics.upTmT (fun n => (σ n).er) := by
  funext n; simp [upTmT, Drics.upTmT, Tm.er_renT]

theorem Tm.er_subst : ∀ (t : Tm) (σ : Nat → Tm), (t.subst σ).er = t.er.subst (fun n => (σ n).er) := by
  intro t
  induction t using Tm.rec' with
  | lam τ t ih => intro σ; simp [Tm.subst, Tm.er, Drics.Tm.subst, ih, upTm_er]
  | let_ t₁ t₂ ih₁ ih₂ => intro σ; simp [Tm.subst, Tm.er, Drics.Tm.subst, ih₁, ih₂, upTm_er]
  | elam v ih => intro σ; simp [Tm.subst, Tm.er, Drics.Tm.subst, ih, upTmT_er]
  | tlam bs v ih => intro σ; simp [Tm.subst, Tm.er, Drics.Tm.subst, ih, upTmT_er]
  | _ => intros; simp_all [Tm.subst, Tm.er, Drics.Tm.subst, List.map_inj_left]

theorem tcons_er (v : Tm) : (fun n => (tcons v n).er) = Drics.tcons v.er := by
  funext n; cases n <;> rfl

theorem Tm.er_subst0 (t v : Tm) : (t.subst0 v).er = t.er.subst0 v.er := by
  simp only [Tm.subst0, Drics.Tm.subst0, Tm.er_subst, tcons_er]

theorem Tm.er_substT0 (t : Tm) (a : TArg) : (t.substT0 a).er = t.er.substT0 a.er := by
  simp only [Tm.substT0, Drics.Tm.substT0, Tm.er_substT, cons0_er]

theorem Value.er {t : Tm} (h : Value t) : Drics.Value t.er := by
  induction h with
  | tup vs _ ih =>
    simp only [Tm.er, Tm.erL_eq]
    exact .tup _ (fun v hv => by obtain ⟨u, hu, rfl⟩ := List.mem_map.mp hv; exact ih u hu)
  | recv R vs _ ih =>
    simp only [Tm.er, Tm.erL_eq]
    exact .recv _ _ (fun v hv => by obtain ⟨u, hu, rfl⟩ := List.mem_map.mp hv; exact ih u hu)
  | _ => simp only [Tm.er]; constructor

theorem Value.of_er : ∀ {t : Tm}, Drics.Value t.er → Value t := by
  intro t
  induction t using Tm.rec' with
  | tup ts ih =>
    intro h; simp only [Tm.er, Tm.erL_eq] at h
    cases h with
    | tup _ hv => exact .tup _ (fun v hm => ih v hm (hv _ (List.mem_map_of_mem hm)))
  | recv R vs ih =>
    intro h; simp only [Tm.er, Tm.erL_eq] at h
    cases h with
    | recv _ _ hv => exact .recv _ _ (fun v hm => ih v hm (hv _ (List.mem_map_of_mem hm)))
  | _ => intro h; simp only [Tm.er] at h; first | constructor | cases h

/-! ## Adding colours -/

section Lift
variable (keep : Label → Bool → Prop)

def liftE (e : Drics.Eff) : Eff := fun a =>
  match a with
  | .lab l c => e (.lab l) ∧ keep l c
  | .var n => e (.var n)

mutual
def liftT : Drics.Ty → Ty
  | .base b => .base b
  | .arr a ε b => .arr (liftT a) (liftE keep ε) (liftT b)
  | .eall τ => .eall (liftT τ)
  | .tvar n => .tvar n
  | .tall bs τ => .tall bs (liftT τ)
  | .prod τs => .prod (liftTL τs)
  | .named R τs => .named R (liftTL τs)
  | .list τ => .list (liftT τ)
  | .option τ => .option (liftT τ)
  | .map a b => .map (liftT a) (liftT b)
  | .result a b => .result (liftT a) (liftT b)
  | .heap τ => .heap (liftT τ)
  | .prov l ε => .prov l (liftE keep ε)
def liftTL : List Drics.Ty → List Ty
  | [] => []
  | τ :: τs => liftT τ :: liftTL τs
end

@[simp] theorem liftTL_eq : ∀ τs, liftTL keep τs = τs.map (liftT keep)
  | [] => rfl
  | τ :: τs => by simp [liftTL, liftTL_eq τs]

def liftA : Drics.TArg → TArg
  | .var n => .var n
  | .ty τ => .ty (liftT keep τ)
  | .eff ε => .eff (liftE keep ε)

mutual
def liftM : Drics.Tm → Tm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam (liftT keep τ) (liftM t)
  | .app t₁ t₂ => .app (liftM t₁) (liftM t₂)
  | .let_ t₁ t₂ => .let_ (liftM t₁) (liftM t₂)
  | .ite c t₁ t₂ => .ite (liftM c) (liftM t₁) (liftM t₂)
  | .op o t => .op o (liftM t)
  | .abort => .abort
  | .elam v => .elam (liftM v)
  | .eapp t ε => .eapp (liftM t) (liftE keep ε)
  | .tlam bs v => .tlam bs (liftM v)
  | .tapp t τ => .tapp (liftM t) (liftT keep τ)
  | .tup ts => .tup (liftML ts)
  | .proj t i => .proj (liftM t) i
  | .eq t₁ t₂ => .eq (liftM t₁) (liftM t₂)
  | .lt t₁ t₂ => .lt (liftM t₁) (liftM t₂)
  | .with_ l p t => .with_ l (liftM p) (liftM t)
  | .recv R vs => .recv R (liftML vs)
  | .prov l hs => .prov l (liftML hs)
def liftML : List Drics.Tm → List Tm
  | [] => []
  | t :: ts => liftM t :: liftML ts
end

@[simp] theorem liftML_eq : ∀ ts, liftML keep ts = ts.map (liftM keep)
  | [] => rfl
  | t :: ts => by simp [liftML, liftML_eq ts]

/-- Every label keeps at least one colour. -/
def KeepOK : Prop := ∀ l, ∃ c, keep l c

variable {keep}

@[simp] theorem liftE_lab (e : Drics.Eff) (l : Label) (c : Bool) :
    liftE keep e (.lab l c) ↔ e (.lab l) ∧ keep l c := Iff.rfl
@[simp] theorem liftE_var (e : Drics.Eff) (n : Nat) : liftE keep e (.var n) ↔ e (.var n) := Iff.rfl

theorem liftE_mono {e₁ e₂ : Drics.Eff} (h : e₁ ⊆ e₂) : liftE keep e₁ ⊆ liftE keep e₂ := by
  intro a ha
  cases a with
  | lab l c => exact ⟨h _ ha.1, ha.2⟩
  | var n => exact h _ ha

theorem liftE_subst (σ : Nat → Drics.Eff) (e : Drics.Eff) :
    liftE keep (e.subst σ) = (liftE keep e).subst (fun n => liftE keep (σ n)) := by
  apply Eff.ext; intro a
  cases a with
  | lab l c =>
    simp only [liftE_lab, Drics.Eff.subst_lab, Eff.subst_lab, liftE_var]
    constructor
    · rintro ⟨h | ⟨n, hn, hs⟩, hk⟩
      · exact Or.inl ⟨h, hk⟩
      · exact Or.inr ⟨n, hn, hs, hk⟩
    · rintro (⟨h, hk⟩ | ⟨n, hn, hs, hk⟩)
      · exact ⟨Or.inl h, hk⟩
      · exact ⟨Or.inr ⟨n, hn, hs⟩, hk⟩
  | var m => simp only [liftE_var, Drics.Eff.subst_var, Eff.subst_var]

theorem liftE_evar (n : Nat) : liftE keep (Drics.Eff.evar n) = Eff.evar n := by
  apply Eff.ext; intro a
  cases a <;> simp [Eff.evar, Drics.Eff.evar]

theorem liftE_ren (ρ : Nat → Nat) (e : Drics.Eff) :
    liftE keep (e.ren ρ) = (liftE keep e).ren ρ := by
  simp only [Drics.Eff.ren, Eff.ren, liftE_subst, liftE_evar]

@[simp] theorem liftE_empty : liftE keep ∅ = ∅ := by
  apply Eff.ext; intro a
  cases a <;> simp [EmptyCollection.emptyCollection, Eff.empty, Drics.Eff.empty]

@[simp] theorem liftE_union (e₁ e₂ : Drics.Eff) :
    liftE keep (e₁ ∪ e₂) = liftE keep e₁ ∪ liftE keep e₂ := by
  apply Eff.ext; intro a
  cases a with
  | lab l c =>
    simp only [liftE_lab, Drics.Eff.mem_union, Eff.mem_union]
    constructor
    · rintro ⟨h | h, hk⟩
      · exact Or.inl ⟨h, hk⟩
      · exact Or.inr ⟨h, hk⟩
    · rintro (⟨h, hk⟩ | ⟨h, hk⟩)
      · exact ⟨Or.inl h, hk⟩
      · exact ⟨Or.inr h, hk⟩
  | var n => simp

theorem liftE_diff (e : Drics.Eff) (l : Label) :
    liftE keep (e.diff l) = (liftE keep e).diff l := by
  apply Eff.ext; intro a
  cases a with
  | lab l' c =>
    simp only [liftE_lab, Drics.Eff.mem_diff, Eff.mem_diff, ne_eq, Atom.lab.injEq,
      Drics.Atom.lab.injEq]
    constructor
    · rintro ⟨⟨h, hn⟩, hk⟩; exact ⟨⟨h, hk⟩, fun c' h' => hn h'.1⟩
    · rintro ⟨⟨h, hk⟩, hn⟩; exact ⟨⟨h, fun h' => hn c ⟨h', rfl⟩⟩, hk⟩
  | var n => simp [Eff.diff, Drics.Eff.diff]

theorem er_liftE (hk : KeepOK keep) (e : Drics.Eff) : (liftE keep e).er = e := by
  apply Drics.Eff.ext; intro a
  cases a with
  | lab l =>
    simp only [Eff.er_lab, liftE_lab]
    constructor
    · rintro ⟨_, h, _⟩; exact h
    · intro h; obtain ⟨c, hc⟩ := hk l; exact ⟨c, h, hc⟩
  | var n => simp

theorem er_liftT (hk : KeepOK keep) : ∀ τ : Drics.Ty, (liftT keep τ).er = τ := by
  intro τ
  induction τ using Drics.Ty.rec' with
  | prod τs ih =>
    simp only [liftT, Ty.er, liftTL_eq, Ty.erL_eq, List.map_map]; congr 1
    conv => rhs; rw [← List.map_id τs]
    apply List.map_congr_left; intro τ h; exact ih τ h
  | named R τs ih =>
    simp only [liftT, Ty.er, liftTL_eq, Ty.erL_eq, List.map_map]; congr 1
    conv => rhs; rw [← List.map_id τs]
    apply List.map_congr_left; intro τ h; exact ih τ h
  | _ => simp_all [liftT, Ty.er, er_liftE hk]

theorem er_liftM (hk : KeepOK keep) : ∀ t : Drics.Tm, (liftM keep t).er = t := by
  intro t
  induction t using Drics.Tm.rec' with
  | tup ts ih =>
    simp only [liftM, Tm.er, liftML_eq, Tm.erL_eq, List.map_map]; congr 1
    conv => rhs; rw [← List.map_id ts]
    apply List.map_congr_left; intro t h; exact ih t h
  | recv R ts ih =>
    simp only [liftM, Tm.er, liftML_eq, Tm.erL_eq, List.map_map]; congr 1
    conv => rhs; rw [← List.map_id ts]
    apply List.map_congr_left; intro t h; exact ih t h
  | prov l ts ih =>
    simp only [liftM, Tm.er, liftML_eq, Tm.erL_eq, List.map_map]; congr 1
    conv => rhs; rw [← List.map_id ts]
    apply List.map_congr_left; intro t h; exact ih t h
  | _ => simp_all [liftM, Tm.er, er_liftE hk, er_liftT hk]

theorem liftT_ren : ∀ (τ : Drics.Ty) (ρ : Nat → Nat), liftT keep (τ.ren ρ) = (liftT keep τ).ren ρ := by
  intro τ
  induction τ using Drics.Ty.rec' with
  | prod τs ih =>
    intro ρ; simp only [liftT, Ty.ren, liftTL_eq, Ty.renL_eq, Drics.Ty.ren, Drics.Ty.renL_eq,
      List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ
  | named R τs ih =>
    intro ρ; simp only [liftT, Ty.ren, liftTL_eq, Ty.renL_eq, Drics.Ty.ren, Drics.Ty.renL_eq,
      List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h ρ
  | _ => intros; simp_all [liftT, Ty.ren, Drics.Ty.ren, liftE_ren, upRen_er]

theorem liftA_ren (a : Drics.TArg) (ρ : Nat → Nat) : liftA keep (a.ren ρ) = (liftA keep a).ren ρ := by
  cases a <;> simp [liftA, TArg.ren, Drics.TArg.ren, liftT_ren, liftE_ren]

theorem liftA_toTy (a : Drics.TArg) : liftT keep a.toTy = (liftA keep a).toTy := by
  cases a <;> rfl

theorem liftA_toEff (a : Drics.TArg) : liftE keep a.toEff = (liftA keep a).toEff := by
  cases a with
  | var n => exact liftE_evar n
  | ty τ => exact liftE_empty
  | eff ε => rfl

theorem upS_lift (σ : Nat → Drics.TArg) :
    (fun n => liftA keep (Drics.upS σ n)) = upS (fun n => liftA keep (σ n)) := by
  funext n; cases n with
  | zero => rfl
  | succ n => simp [upS, Drics.upS, liftA_ren]

theorem liftT_subst : ∀ (τ : Drics.Ty) (σ : Nat → Drics.TArg),
    liftT keep (τ.subst σ) = (liftT keep τ).subst (fun n => liftA keep (σ n)) := by
  intro τ
  induction τ using Drics.Ty.rec' with
  | prod τs ih =>
    intro σ; simp only [liftT, Ty.subst, liftTL_eq, Ty.substL_eq, Drics.Ty.subst,
      Drics.Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h σ
  | named R τs ih =>
    intro σ; simp only [liftT, Ty.subst, liftTL_eq, Ty.substL_eq, Drics.Ty.subst,
      Drics.Ty.substL_eq, List.map_map]
    congr 1; apply List.map_congr_left; intro τ h; exact ih τ h σ
  | eall τ ih => intro σ; simp only [liftT, Ty.subst, Drics.Ty.subst, ih, upS_lift]
  | tall bs τ ih => intro σ; simp only [liftT, Ty.subst, Drics.Ty.subst, ih, upS_lift]
  | tvar n => intro σ; simp [liftT, Ty.subst, Drics.Ty.subst, liftA_toTy]
  | _ => intros; simp_all [liftT, Ty.subst, Drics.Ty.subst, liftE_subst, liftA_toEff]

theorem cons0_lift (a : Drics.TArg) :
    (fun n => liftA keep (Drics.cons0 a n)) = cons0 (liftA keep a) := by
  funext n; cases n <;> rfl

theorem liftM_value {t : Drics.Tm} (h : Drics.Value t) : Value (liftM keep t) := by
  induction h with
  | tup vs _ ih =>
    simp only [liftM, liftML_eq]
    exact .tup _ (fun v hv => by obtain ⟨u, hu, rfl⟩ := List.mem_map.mp hv; exact ih u hu)
  | recv R vs _ ih =>
    simp only [liftM, liftML_eq]
    exact .recv _ _ (fun v hv => by obtain ⟨u, hu, rfl⟩ := List.mem_map.mp hv; exact ih u hu)
  | _ => simp only [liftM]; constructor

end Lift

end Drics.Col
