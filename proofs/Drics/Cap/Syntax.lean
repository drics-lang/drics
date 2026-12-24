/-
  Theorem 5 (Capability elaboration), the target calculus: syntax, substitution and erasure.
  See the strategy at the top of `Drics/Theorem5.lean` and FINDINGS.md, F-18.

  The target is the core without `with`, in which
  * every function takes, besides its argument, one **capability parameter** `κ`:
    `lam τ t` is `λx:τ. λκ. t` (it binds the term variable `x` and the capability `κ`);
  * every call passes a capability: `app t₁ t₂ c` is `t₁ t₂ c`;
  * every primitive needs a capability: `op o c t` is `op_o(c, t)`.
  A capability expression `c` is `κ` (the capability parameter of the innermost function) or a
  capability value `cap S` (granting the labels in `S`). No typing rule produces `cap S`: a
  program cannot forge a capability (no ambient authority); the run time passes `cap S` to the
  program once, as the root capability.

  Types are the types of the core (`Ty`), read differently: in the target, `arr a ε b` is the type
  `a → Cap ε → b` of a function that takes an `a` and a capability for `ε`, and has no effect.
  `Cap ε` bundles one `Cap ℓ` for each `ℓ ∈ ε` (and an abstract one for each effect variable).
-/
import Drics.TmSubst

namespace Drics.Cap

universe u

/-- A capability expression: `κ`, or a capability value `cap S`. -/
inductive CapE where
  | kap
  | lit (S : Eff)

/-- Target terms: the core without `with`, with capability parameters and arguments. -/
inductive TTm where
  | var (n : Nat)
  | int (n : Int)
  | bool (b : Bool)
  | unit
  | lam (τ : Ty) (t : TTm)
  | app (t₁ t₂ : TTm) (c : CapE)
  | let_ (t₁ t₂ : TTm)
  | ite (c t₁ t₂ : TTm)
  | op (o : Nat) (c : CapE) (t : TTm)
  | abort
  | elam (v : TTm)
  | eapp (t : TTm) (ε : Eff)
  | tlam (bs : List Bound) (v : TTm)
  | tapp (t : TTm) (τ : Ty)
  | tup (ts : List TTm)
  | proj (t : TTm) (i : Nat)
  | eq (t₁ t₂ : TTm)
  | lt (t₁ t₂ : TTm)
  | recv (R : Nat) (vs : List TTm)
  | prov (l : Label) (hs : List TTm)

inductive TValue : TTm → Prop where
  | int (n : Int) : TValue (.int n)
  | bool (b : Bool) : TValue (.bool b)
  | unit : TValue .unit
  | lam (τ : Ty) (t : TTm) : TValue (.lam τ t)
  | elam (v : TTm) : TValue (.elam v)
  | tlam (bs : List Bound) (v : TTm) : TValue (.tlam bs v)
  | tup (vs : List TTm) : (∀ v ∈ vs, TValue v) → TValue (.tup vs)
  | recv (R : Nat) (vs : List TTm) : (∀ v ∈ vs, TValue v) → TValue (.recv R vs)
  | prov (l : Label) (hs : List TTm) : TValue (.prov l hs)

section TTmRec
variable {motive : TTm → Sort u}
    (var : ∀ n, motive (.var n))
    (int : ∀ n, motive (.int n))
    (bool : ∀ b, motive (.bool b))
    (unit : motive .unit)
    (lam : ∀ τ t, motive t → motive (.lam τ t))
    (app : ∀ t₁ t₂ c, motive t₁ → motive t₂ → motive (.app t₁ t₂ c))
    (let_ : ∀ t₁ t₂, motive t₁ → motive t₂ → motive (.let_ t₁ t₂))
    (ite : ∀ c t₁ t₂, motive c → motive t₁ → motive t₂ → motive (.ite c t₁ t₂))
    (op : ∀ o c t, motive t → motive (.op o c t))
    (abort : motive .abort)
    (elam : ∀ v, motive v → motive (.elam v))
    (eapp : ∀ t ε, motive t → motive (.eapp t ε))
    (tlam : ∀ bs v, motive v → motive (.tlam bs v))
    (tapp : ∀ t τ, motive t → motive (.tapp t τ))
    (tup : ∀ ts, (∀ t ∈ ts, motive t) → motive (.tup ts))
    (proj : ∀ t i, motive t → motive (.proj t i))
    (eq : ∀ t₁ t₂, motive t₁ → motive t₂ → motive (.eq t₁ t₂))
    (lt : ∀ t₁ t₂, motive t₁ → motive t₂ → motive (.lt t₁ t₂))
    (recv : ∀ R vs, (∀ t ∈ vs, motive t) → motive (.recv R vs))
    (prov : ∀ l hs, (∀ t ∈ hs, motive t) → motive (.prov l hs))

/-- Custom induction principle for `TTm` (a nested inductive). -/
@[elab_as_elim]
def TTm.rec' : ∀ t, motive t
  | .var n => var n
  | .int n => int n
  | .bool b => bool b
  | .unit => unit
  | .lam τ t => lam τ t (TTm.rec' t)
  | .app t₁ t₂ c => app t₁ t₂ c (TTm.rec' t₁) (TTm.rec' t₂)
  | .let_ t₁ t₂ => let_ t₁ t₂ (TTm.rec' t₁) (TTm.rec' t₂)
  | .ite c t₁ t₂ => ite c t₁ t₂ (TTm.rec' c) (TTm.rec' t₁) (TTm.rec' t₂)
  | .op o c t => op o c t (TTm.rec' t)
  | .abort => abort
  | .elam v => elam v (TTm.rec' v)
  | .eapp t ε => eapp t ε (TTm.rec' t)
  | .tlam bs v => tlam bs v (TTm.rec' v)
  | .tapp t τ => tapp t τ (TTm.rec' t)
  | .tup ts => tup ts (fun t _ => TTm.rec' t)
  | .proj t i => proj t i (TTm.rec' t)
  | .eq t₁ t₂ => eq t₁ t₂ (TTm.rec' t₁) (TTm.rec' t₂)
  | .lt t₁ t₂ => lt t₁ t₂ (TTm.rec' t₁) (TTm.rec' t₂)
  | .recv R vs => recv R vs (fun t _ => TTm.rec' t)
  | .prov l hs => prov l hs (fun t _ => TTm.rec' t)

end TTmRec

/-! ## Renaming and substitution -/

mutual
def TTm.renT (ρ : Nat → Nat) : TTm → TTm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam (τ.ren ρ) (t.renT ρ)
  | .app t₁ t₂ c => .app (t₁.renT ρ) (t₂.renT ρ) c
  | .let_ t₁ t₂ => .let_ (t₁.renT ρ) (t₂.renT ρ)
  | .ite c t₁ t₂ => .ite (c.renT ρ) (t₁.renT ρ) (t₂.renT ρ)
  | .op o c t => .op o c (t.renT ρ)
  | .abort => .abort
  | .elam v => .elam (v.renT (upRen ρ))
  | .eapp t ε => .eapp (t.renT ρ) (ε.ren ρ)
  | .tlam bs v => .tlam bs (v.renT (upRen ρ))
  | .tapp t τ => .tapp (t.renT ρ) (τ.ren ρ)
  | .tup ts => .tup (TTm.renTL ρ ts)
  | .proj t i => .proj (t.renT ρ) i
  | .eq t₁ t₂ => .eq (t₁.renT ρ) (t₂.renT ρ)
  | .lt t₁ t₂ => .lt (t₁.renT ρ) (t₂.renT ρ)
  | .recv R vs => .recv R (TTm.renTL ρ vs)
  | .prov l hs => .prov l (TTm.renTL ρ hs)
def TTm.renTL (ρ : Nat → Nat) : List TTm → List TTm
  | [] => []
  | t :: ts => t.renT ρ :: TTm.renTL ρ ts
end

mutual
def TTm.substT (σ : Nat → TArg) : TTm → TTm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam (τ.subst σ) (t.substT σ)
  | .app t₁ t₂ c => .app (t₁.substT σ) (t₂.substT σ) c
  | .let_ t₁ t₂ => .let_ (t₁.substT σ) (t₂.substT σ)
  | .ite c t₁ t₂ => .ite (c.substT σ) (t₁.substT σ) (t₂.substT σ)
  | .op o c t => .op o c (t.substT σ)
  | .abort => .abort
  | .elam v => .elam (v.substT (upS σ))
  | .eapp t ε => .eapp (t.substT σ) (ε.subst (effS σ))
  | .tlam bs v => .tlam bs (v.substT (upS σ))
  | .tapp t τ => .tapp (t.substT σ) (τ.subst σ)
  | .tup ts => .tup (TTm.substTL σ ts)
  | .proj t i => .proj (t.substT σ) i
  | .eq t₁ t₂ => .eq (t₁.substT σ) (t₂.substT σ)
  | .lt t₁ t₂ => .lt (t₁.substT σ) (t₂.substT σ)
  | .recv R vs => .recv R (TTm.substTL σ vs)
  | .prov l hs => .prov l (TTm.substTL σ hs)
def TTm.substTL (σ : Nat → TArg) : List TTm → List TTm
  | [] => []
  | t :: ts => t.substT σ :: TTm.substTL σ ts
end

mutual
def TTm.ren (ρ : Nat → Nat) : TTm → TTm
  | .var n => .var (ρ n)
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ (t.ren (upRen ρ))
  | .app t₁ t₂ c => .app (t₁.ren ρ) (t₂.ren ρ) c
  | .let_ t₁ t₂ => .let_ (t₁.ren ρ) (t₂.ren (upRen ρ))
  | .ite c t₁ t₂ => .ite (c.ren ρ) (t₁.ren ρ) (t₂.ren ρ)
  | .op o c t => .op o c (t.ren ρ)
  | .abort => .abort
  | .elam v => .elam (v.ren ρ)
  | .eapp t ε => .eapp (t.ren ρ) ε
  | .tlam bs v => .tlam bs (v.ren ρ)
  | .tapp t τ => .tapp (t.ren ρ) τ
  | .tup ts => .tup (TTm.renL ρ ts)
  | .proj t i => .proj (t.ren ρ) i
  | .eq t₁ t₂ => .eq (t₁.ren ρ) (t₂.ren ρ)
  | .lt t₁ t₂ => .lt (t₁.ren ρ) (t₂.ren ρ)
  | .recv R vs => .recv R (TTm.renL ρ vs)
  | .prov l hs => .prov l (TTm.renL ρ hs)
def TTm.renL (ρ : Nat → Nat) : List TTm → List TTm
  | [] => []
  | t :: ts => t.ren ρ :: TTm.renL ρ ts
end

def upT (σ : Nat → TTm) : Nat → TTm
  | 0 => .var 0
  | n + 1 => (σ n).ren Nat.succ

def upTT (σ : Nat → TTm) : Nat → TTm := fun n => (σ n).renT Nat.succ

mutual
def TTm.subst (σ : Nat → TTm) : TTm → TTm
  | .var n => σ n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ (t.subst (upT σ))
  | .app t₁ t₂ c => .app (t₁.subst σ) (t₂.subst σ) c
  | .let_ t₁ t₂ => .let_ (t₁.subst σ) (t₂.subst (upT σ))
  | .ite c t₁ t₂ => .ite (c.subst σ) (t₁.subst σ) (t₂.subst σ)
  | .op o c t => .op o c (t.subst σ)
  | .abort => .abort
  | .elam v => .elam (v.subst (upTT σ))
  | .eapp t ε => .eapp (t.subst σ) ε
  | .tlam bs v => .tlam bs (v.subst (upTT σ))
  | .tapp t τ => .tapp (t.subst σ) τ
  | .tup ts => .tup (TTm.substL σ ts)
  | .proj t i => .proj (t.subst σ) i
  | .eq t₁ t₂ => .eq (t₁.subst σ) (t₂.subst σ)
  | .lt t₁ t₂ => .lt (t₁.subst σ) (t₂.subst σ)
  | .recv R vs => .recv R (TTm.substL σ vs)
  | .prov l hs => .prov l (TTm.substL σ hs)
def TTm.substL (σ : Nat → TTm) : List TTm → List TTm
  | [] => []
  | t :: ts => t.subst σ :: TTm.substL σ ts
end

def CapE.fill (c : CapE) : CapE → CapE
  | .kap => c
  | .lit S => .lit S

/- `t[c/κ]`: the capability `c` for the `κ` of the current function. It stops at `λ` (which
    binds its own `κ`) and at the bodies of `Λe`, `Λα` and providers, which hold values. -/
mutual
def TTm.csubst (c : CapE) : TTm → TTm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ t
  | .app t₁ t₂ c' => .app (t₁.csubst c) (t₂.csubst c) (c.fill c')
  | .let_ t₁ t₂ => .let_ (t₁.csubst c) (t₂.csubst c)
  | .ite c₀ t₁ t₂ => .ite (c₀.csubst c) (t₁.csubst c) (t₂.csubst c)
  | .op o c' t => .op o (c.fill c') (t.csubst c)
  | .abort => .abort
  | .elam v => .elam v
  | .eapp t ε => .eapp (t.csubst c) ε
  | .tlam bs v => .tlam bs v
  | .tapp t τ => .tapp (t.csubst c) τ
  | .tup ts => .tup (TTm.csubstL c ts)
  | .proj t i => .proj (t.csubst c) i
  | .eq t₁ t₂ => .eq (t₁.csubst c) (t₂.csubst c)
  | .lt t₁ t₂ => .lt (t₁.csubst c) (t₂.csubst c)
  | .recv R vs => .recv R (TTm.csubstL c vs)
  | .prov l hs => .prov l hs
def TTm.csubstL (c : CapE) : List TTm → List TTm
  | [] => []
  | t :: ts => t.csubst c :: TTm.csubstL c ts
end

@[simp] theorem TTm.renTL_eq (ρ : Nat → Nat) : ∀ ts, TTm.renTL ρ ts = ts.map (TTm.renT ρ)
  | [] => rfl
  | t :: ts => by simp [TTm.renTL, TTm.renTL_eq ρ ts]
@[simp] theorem TTm.substTL_eq (σ : Nat → TArg) : ∀ ts, TTm.substTL σ ts = ts.map (TTm.substT σ)
  | [] => rfl
  | t :: ts => by simp [TTm.substTL, TTm.substTL_eq σ ts]
@[simp] theorem TTm.renL_eq (ρ : Nat → Nat) : ∀ ts, TTm.renL ρ ts = ts.map (TTm.ren ρ)
  | [] => rfl
  | t :: ts => by simp [TTm.renL, TTm.renL_eq ρ ts]
@[simp] theorem TTm.substL_eq (σ : Nat → TTm) : ∀ ts, TTm.substL σ ts = ts.map (TTm.subst σ)
  | [] => rfl
  | t :: ts => by simp [TTm.substL, TTm.substL_eq σ ts]
@[simp] theorem TTm.csubstL_eq (c : CapE) : ∀ ts, TTm.csubstL c ts = ts.map (TTm.csubst c)
  | [] => rfl
  | t :: ts => by simp [TTm.csubstL, TTm.csubstL_eq c ts]

def tconsT (v : TTm) : Nat → TTm
  | 0 => v
  | n + 1 => .var n

def TTm.subst0 (t v : TTm) : TTm := t.subst (tconsT v)
def TTm.substT0 (t : TTm) (a : TArg) : TTm := t.substT (cons0 a)

/-! ## Erasure: forgetting the capabilities gives a term of the core -/

mutual
def TTm.er : TTm → Tm
  | .var n => .var n
  | .int n => .int n
  | .bool b => .bool b
  | .unit => .unit
  | .lam τ t => .lam τ t.er
  | .app t₁ t₂ _ => .app t₁.er t₂.er
  | .let_ t₁ t₂ => .let_ t₁.er t₂.er
  | .ite c t₁ t₂ => .ite c.er t₁.er t₂.er
  | .op o _ t => .op o t.er
  | .abort => .abort
  | .elam v => .elam v.er
  | .eapp t ε => .eapp t.er ε
  | .tlam bs v => .tlam bs v.er
  | .tapp t τ => .tapp t.er τ
  | .tup ts => .tup (TTm.erL ts)
  | .proj t i => .proj t.er i
  | .eq t₁ t₂ => .eq t₁.er t₂.er
  | .lt t₁ t₂ => .lt t₁.er t₂.er
  | .recv R vs => .recv R (TTm.erL vs)
  | .prov l hs => .prov l (TTm.erL hs)
def TTm.erL : List TTm → List Tm
  | [] => []
  | t :: ts => t.er :: TTm.erL ts
end

@[simp] theorem TTm.erL_eq : ∀ ts, TTm.erL ts = ts.map TTm.er
  | [] => rfl
  | t :: ts => by simp [TTm.erL, TTm.erL_eq ts]

theorem TTm.er_renT : ∀ (t : TTm) (ρ : Nat → Nat), (t.renT ρ).er = t.er.renT ρ := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [TTm.renT, TTm.er, Tm.renT, List.map_inj_left]

theorem TTm.er_substT : ∀ (t : TTm) (σ : Nat → TArg), (t.substT σ).er = t.er.substT σ := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [TTm.substT, TTm.er, Tm.substT, List.map_inj_left]

theorem TTm.er_ren : ∀ (t : TTm) (ρ : Nat → Nat), (t.ren ρ).er = t.er.ren ρ := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [TTm.ren, TTm.er, Tm.ren, List.map_inj_left]

theorem upT_er (σ : Nat → TTm) : (fun n => (upT σ n).er) = upTm (fun n => (σ n).er) := by
  funext n; cases n with
  | zero => rfl
  | succ n => simp [upT, upTm, TTm.er_ren]

theorem upTT_er (σ : Nat → TTm) : (fun n => (upTT σ n).er) = upTmT (fun n => (σ n).er) := by
  funext n; simp [upTT, upTmT, TTm.er_renT]

theorem TTm.er_subst : ∀ (t : TTm) (σ : Nat → TTm), (t.subst σ).er = t.er.subst (fun n => (σ n).er) := by
  intro t
  induction t using TTm.rec' with
  | lam τ t ih => intro σ; simp [TTm.subst, TTm.er, Tm.subst, ih, upT_er]
  | let_ t₁ t₂ ih₁ ih₂ => intro σ; simp [TTm.subst, TTm.er, Tm.subst, ih₁, ih₂, upT_er]
  | elam v ih => intro σ; simp [TTm.subst, TTm.er, Tm.subst, ih, upTT_er]
  | tlam bs v ih => intro σ; simp [TTm.subst, TTm.er, Tm.subst, ih, upTT_er]
  | _ => intros; simp_all [TTm.subst, TTm.er, Tm.subst, List.map_inj_left]

theorem TTm.er_csubst : ∀ (t : TTm) (c : CapE), (t.csubst c).er = t.er := by
  intro t
  induction t using TTm.rec' with
  | _ => intros; simp_all [TTm.csubst, TTm.er, List.map_inj_left]

theorem tconsT_er (v : TTm) : (fun n => (tconsT v n).er) = tcons v.er := by
  funext n; cases n <;> rfl

theorem TTm.er_subst0 (t v : TTm) : (t.subst0 v).er = t.er.subst0 v.er := by
  simp [TTm.subst0, Tm.subst0, TTm.er_subst, tconsT_er]

theorem TTm.er_substT0 (t : TTm) (a : TArg) : (t.substT0 a).er = t.er.substT0 a := by
  simp [TTm.substT0, Tm.substT0, TTm.er_substT]

end Drics.Cap
