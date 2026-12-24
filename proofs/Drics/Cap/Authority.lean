/-
  Theorem 5: the target calculus has **no ambient authority**. A run performs only labels
  granted by the capability values `cap S` that the term contains: if every `cap S` in `s`
  (anywhere, also inside functions) has `S ⊆ A`, every label of every run of `s` is in `A`.
  A program `⟦t⟧` contains no capability value (`toCap_capsLe`), so all its authority is the
  root capability it is given: `⟪t⟫ = ⟦t⟧[cap S/κ]` performs only labels in `S`.
  This needs no typing: it is a property of the reduction rules (a primitive needs
  `cap S` with its label in `S`, and no rule makes a new capability value).
-/
import Drics.Cap.SimBwd

namespace Drics.Cap

def CapE.le (A : Eff) : CapE → Prop
  | .kap => True
  | .lit S => S ⊆ A

/- Every capability value in the term grants only labels in `A`. -/
mutual
def capsLe (A : Eff) : TTm → Prop
  | .var _ => True
  | .int _ => True
  | .bool _ => True
  | .unit => True
  | .lam _ t => capsLe A t
  | .app t₁ t₂ c => capsLe A t₁ ∧ capsLe A t₂ ∧ c.le A
  | .let_ t₁ t₂ => capsLe A t₁ ∧ capsLe A t₂
  | .ite c t₁ t₂ => capsLe A c ∧ capsLe A t₁ ∧ capsLe A t₂
  | .op _ c t => c.le A ∧ capsLe A t
  | .abort => True
  | .elam v => capsLe A v
  | .eapp t _ => capsLe A t
  | .tlam _ v => capsLe A v
  | .tapp t _ => capsLe A t
  | .tup ts => capsLeL A ts
  | .proj t _ => capsLe A t
  | .eq t₁ t₂ => capsLe A t₁ ∧ capsLe A t₂
  | .lt t₁ t₂ => capsLe A t₁ ∧ capsLe A t₂
  | .recv _ vs => capsLeL A vs
  | .prov _ hs => capsLeL A hs
def capsLeL (A : Eff) : List TTm → Prop
  | [] => True
  | t :: ts => capsLe A t ∧ capsLeL A ts
end

@[simp] theorem capsLeL_eq (A : Eff) : ∀ ts, capsLeL A ts ↔ ∀ t ∈ ts, capsLe A t
  | [] => by simp [capsLeL]
  | t :: ts => by simp [capsLeL, capsLeL_eq A ts]

theorem capsLe_ren (A : Eff) : ∀ (t : TTm) (ρ : Nat → Nat), capsLe A t → capsLe A (t.ren ρ) := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [capsLe, TTm.ren]

theorem capsLe_renT (A : Eff) : ∀ (t : TTm) (ρ : Nat → Nat), capsLe A t → capsLe A (t.renT ρ) := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [capsLe, TTm.renT]

theorem capsLe_substT (A : Eff) : ∀ (t : TTm) (σ : Nat → TArg), capsLe A t → capsLe A (t.substT σ) := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [capsLe, TTm.substT]

theorem capsLe_subst (A : Eff) : ∀ (t : TTm) (σ : Nat → TTm), (∀ n, capsLe A (σ n)) →
    capsLe A t → capsLe A (t.subst σ) := by
  intro t
  induction t using TTm.rec' with
  | var n => intro σ hσ _; exact hσ n
  | lam τ t ih =>
    intro σ hσ h
    refine ih _ (fun n => ?_) h
    cases n with
    | zero => trivial
    | succ n => exact capsLe_ren A _ _ (hσ n)
  | let_ t₁ t₂ ih₁ ih₂ =>
    intro σ hσ h
    refine ⟨ih₁ σ hσ h.1, ih₂ _ (fun n => ?_) h.2⟩
    cases n with
    | zero => trivial
    | succ n => exact capsLe_ren A _ _ (hσ n)
  | elam v ih => intro σ hσ h; exact ih _ (fun n => capsLe_renT A _ _ (hσ n)) h
  | tlam bs v ih => intro σ hσ h; exact ih _ (fun n => capsLe_renT A _ _ (hσ n)) h
  | _ => intros; simp_all [capsLe, TTm.subst]

theorem CapE.le_fill {A : Eff} {c c' : CapE} (hc : c.le A) (hc' : c'.le A) : (c.fill c').le A := by
  cases c' <;> simp_all [CapE.fill, CapE.le]

theorem capsLe_csubst (A : Eff) (c : CapE) (hc : c.le A) :
    ∀ (t : TTm), capsLe A t → capsLe A (t.csubst c) := by
  intro t
  induction t using TTm.rec' with
  | app t₁ t₂ c' ih₁ ih₂ =>
    intro h; exact ⟨ih₁ h.1, ih₂ h.2.1, CapE.le_fill hc h.2.2⟩
  | op o c' t ih => intro h; exact ⟨CapE.le_fill hc h.1, ih h.2⟩
  | _ => intros; simp_all [capsLe, TTm.csubst]

theorem capsLe_subst0 {A : Eff} {t v : TTm} (ht : capsLe A t) (hv : capsLe A v) :
    capsLe A (t.subst0 v) :=
  capsLe_subst A t _ (fun n => by cases n <;> simp [tconsT, capsLe, hv]) ht

def capsLeF (A : Eff) : TFrame → Prop
  | .appL t₂ c => capsLe A t₂ ∧ c.le A
  | .appR v₁ c => capsLe A v₁ ∧ c.le A
  | .letF t₂ => capsLe A t₂
  | .iteF t₁ t₂ => capsLe A t₁ ∧ capsLe A t₂
  | .opF _ c => c.le A
  | .eappF _ => True
  | .tappF _ => True
  | .tupF vs ts => (∀ v ∈ vs, capsLe A v) ∧ ∀ t ∈ ts, capsLe A t
  | .projF _ => True
  | .eqL t₂ => capsLe A t₂
  | .eqR v₁ => capsLe A v₁
  | .ltL t₂ => capsLe A t₂
  | .ltR v₁ => capsLe A v₁

theorem capsLe_plug {A : Eff} {F : TFrame} {t : TTm} :
    capsLe A (F.plug t) ↔ capsLeF A F ∧ capsLe A t := by
  cases F <;> simp [TFrame.plug, capsLeF, capsLe, or_imp, forall_and, and_comm, and_left_comm]

variable [Sig]

theorem capsLe_tbaseVal {A : Eff} {b : Base} {r : TTm} (h : TBaseVal b r) : capsLe A r := by
  cases h <;> trivial

/-- One step: the label of a step is granted by a capability value of the term, and no step
    makes a capability value that grants more. -/
theorem capsLe_step {A : Eff} {s s' : TTm} {α : Act} (hs : TStep s α s') :
    capsLe A s → (∀ l, α = .lab l → A (.lab l)) ∧ capsLe A s' := by
  induction hs with
  | beta _ =>
    intro h
    exact ⟨(fun _ e => nomatch e), capsLe_subst0 (capsLe_csubst A _ h.2.2 _ h.1) h.2.1⟩
  | letv _ => intro h; exact ⟨(fun _ e => nomatch e), capsLe_subst0 h.2 h.1⟩
  | iteT => intro h; exact ⟨(fun _ e => nomatch e), h.2.1⟩
  | iteF => intro h; exact ⟨(fun _ e => nomatch e), h.2.2⟩
  | ebeta => intro h; exact ⟨(fun _ e => nomatch e), capsLe_substT A _ _ h⟩
  | tbeta => intro h; exact ⟨(fun _ e => nomatch e), capsLe_substT A _ _ h⟩
  | proj _ hi =>
    intro h; simp only [capsLe, capsLeL_eq] at h
    exact ⟨(fun _ e => nomatch e), h _ (List.mem_of_getElem? hi)⟩
  | op hS _ hr =>
    intro h
    refine ⟨fun l hl => ?_, capsLe_tbaseVal hr⟩
    cases hl; exact h.1 _ hS
  | eqCons => intro h; exact ⟨(fun _ e => nomatch e), by simp_all [capsLe]⟩
  | eqRec => intro h; exact ⟨(fun _ e => nomatch e), by simp_all [capsLe]⟩
  | ltLex h1 h2 =>
    intro h; subst h1 h2; simp only [capsLe, capsLeL_eq] at h
    exact ⟨(fun _ e => nomatch e), h.1 _ (by simp), h.2 _ (by simp)⟩
  | ltRec => intro h; exact ⟨(fun _ e => nomatch e), by simp_all [capsLe]⟩
  | ctx _ _ ih =>
    intro h; rw [capsLe_plug] at h
    obtain ⟨h1, h2⟩ := ih h.2
    exact ⟨h1, capsLe_plug.mpr ⟨h.1, h2⟩⟩
  | _ => intro _; exact ⟨(fun _ e => nomatch e), trivial⟩

/-- **No ambient authority.** Every label performed by a run of `s` is granted by a capability
    value written in `s`. -/
theorem no_ambient_authority {A : Eff} {s s' : TTm} {tr : List Act} (hs : TSteps s tr s') :
    capsLe A s → ∀ l, Act.lab l ∈ tr → A (.lab l) := by
  induction hs with
  | refl => intro _ l hl; simp at hl
  | step h1 _ ih =>
    intro h l hl
    obtain ⟨hα, h'⟩ := capsLe_step h1 h
    simp only [List.mem_cons] at hl
    rcases hl with hl | hl
    · exact hα l hl.symm
    · exact ih h' l hl

/-- A translated program contains no capability value. -/
theorem toCap_capsLe (A : Eff) : ∀ (t : Tm), capsLe A (toCap t) := by
  intro t
  induction t using Tm.rec' with
  | _ => simp_all [toCap, capsLe, CapE.le]

theorem run_capsLe (S : Eff) (t : Tm) : capsLe S (run S t) :=
  capsLe_csubst S (.lit S) (Eff.Subset.refl S) _ (toCap_capsLe S t)

end Drics.Cap
