/-
  The executable checker, part 3: an elaborator that fills the holes of an `FTm`.

  NOT VERIFIED, AND NOT TRUSTED. `elab` fills the holes that the surface language infers: the
  arguments of `t [ε]` and `t [τ]` at a call, the type arguments of a record value, the latent
  effect of a provider and the type of `abort`. Its output is checked again by the verified
  `infer` (Infer.lean); the executable reports `ok` only when `infer` accepts. A bug here can
  make the checker reject a good term, never accept a bad one.

  Since 0.9.18 it also takes, as the surface checker does: a record value's type arguments from
  the expected type (nested in a field, an argument, a tuple component or through a
  projection), and from the expected type of a generic call before its argument; and it
  instantiates a generic function used as a value where a monomorphic type is expected, or
  called with no instantiation written (`(f)(x)`). Each was found by the differential driver,
  run-20261223-213706 (18 cases grouped as record covariance, 5 unexpected rejections).
  After 0.9.18: a call whose head elaborates to a polymorphic type in any syntactic form (a
  generic function returned from a block, a `let`, an `if` or a projection, then called) gets
  holes for its binders too (the 30-day clock, hour 2, seed 20261284785712529).

  With `rx = 1` it uses the surface checker's documented extra acceptances (CORE_CALCULUS.md
  Amendment B, B6, the coordinator's note): `List`, `Option`, `Result`, tuples and the values of
  `Map` are covariant, in subtyping and in the join of `if`. That mode is outside the model; the
  differential driver uses it only to classify a disagreement as an intended extra acceptance.
-/
import Drics.Check.Infer

namespace Drics
namespace Check

variable [Sig] (F : FinSig)

/-! ## Relaxed subtyping and join (surface covariance, B6 note) -/

/- `nm = true` also makes the type arguments of records and enums covariant. That is NOT a
    documented extra acceptance, and it is unsound when a parameter occurs in an argument
    position; the driver uses it only to group a disagreement it found (see the report). -/
mutual
def FTy.subR (nm : Bool) : FTy → FTy → Bool
  | .arr a ε b, .arr a' ε' b' => a.teq a' && ε.sub ε' && b.subR nm b'
  | .prod τs, .prod τs' => FTy.subRL nm τs τs'
  | .named R τs, .named R' τs' => if nm then decide (R = R') && FTy.subRL nm τs τs'
    else (FTy.named R τs).teq (.named R' τs')
  | .list τ, .list τ' => τ.subR nm τ'
  | .option τ, .option τ' => τ.subR nm τ'
  | .result a b, .result a' b' => a.subR nm a' && b.subR nm b'
  | .map a b, .map a' b' => a.teq a' && b.subR nm b'
  | τ, τ' => τ.teq τ'
def FTy.subRL (nm : Bool) : List FTy → List FTy → Bool
  | [], [] => true
  | τ :: τs, τ' :: τs' => τ.subR nm τ' && FTy.subRL nm τs τs'
  | _, _ => false
end

mutual
def FTy.joinR (nm : Bool) : FTy → FTy → Option FTy
  | .arr a ε b, .arr a' ε' b' =>
    if a.teq a' then (b.joinR nm b').map (fun c => .arr a (ε.union ε') c) else none
  | .prod τs, .prod τs' => (FTy.joinRL nm τs τs').map .prod
  | .named R τs, .named R' τs' =>
    if nm && R == R' then (FTy.joinRL nm τs τs').map (.named R)
    else if (FTy.named R τs).teq (.named R' τs') then some (.named R τs) else none
  | .list τ, .list τ' => (τ.joinR nm τ').map .list
  | .option τ, .option τ' => (τ.joinR nm τ').map .option
  | .result a b, .result a' b' => do return .result (← a.joinR nm a') (← b.joinR nm b')
  | .map a b, .map a' b' => if a.teq a' then (b.joinR nm b').map (.map a) else none
  | τ, τ' => if τ.teq τ' then some τ else none
def FTy.joinRL (nm : Bool) : List FTy → List FTy → Option (List FTy)
  | [], [] => some []
  | τ :: τs, τ' :: τs' => do return (← τ.joinR nm τ') :: (← FTy.joinRL nm τs τs')
  | _, _ => none
end

/-- `rx`: 0 the model; 1 with the surface's documented covariance (B6 note); 2 also covariant
    record and enum arguments (only to classify). -/
def subX (rx : Nat) (τ τ' : FTy) : Bool := if rx = 0 then τ.sub τ' else τ.subR (rx ≥ 2) τ'
def joinX (rx : Nat) (τ τ' : FTy) : Option FTy :=
  if rx = 0 then τ.join τ' else τ.joinR (rx ≥ 2) τ'

/-- `chk` with the opposite answer when the depth runs out: `chk` false and `chkOpt` true means
    "not decided within the depth limit" (a non-regular recursive declaration), as opposed to a
    definite no. Used only for the message. -/
def chkOpt (Δ : List Kind) : Nat → List (FTy × Bound) → FTy → Bound → Bool
  | fuel, A, τ, B =>
    A.any (fun p => p.1.teq τ && decide (p.2 = B)) ||
    match fuel with
    | 0 => true
    | f + 1 => bstep F Δ (chkOpt Δ f ((τ, B) :: A)) τ B

def boundMsg (Δ : List Kind) (τ : FTy) (B : Bound) (what : String) : String :=
  if chkOpt F Δ bndFuel [] τ B then
    s!"{what} could not be decided within the depth limit of the bound check"
  else what

/-! ## Matching, to solve the holes of an instantiation -/

/-- Solutions for the `k` binders of a pattern: index `j < k` of the pattern is binder `j`
    (0 innermost). -/
structure Sol where
  tys : Array (Option FTy)
  effs : Array (Option EffF)

/-- The atoms of the outer context that a pattern effect fixes (indices `≥ k` shifted down). -/
def fixedAtoms (k : Nat) (e : EffF) : EffF :=
  e.filterMap (fun a => match a with
    | .lab l => some (.lab l)
    | .var n => if n < k then none else some (.var (n - k)))

def addEff (s : Sol) (j : Nat) (e : EffF) : Sol :=
  { s with effs := s.effs.modify j (fun o => some ((o.getD []).union e)) }

partial def matchTy (k : Nat) (s : Sol) (pat act : FTy) : Sol :=
  match pat, act with
  | .tvar j, _ =>
    if j < k then
      match s.tys[j]? with
      | some none => { s with tys := s.tys.set! j (some act) }
      -- matched again: a guess that covers both (the verified `infer` decides)
      | some (some old) => match old.joinR true act with
        | some c => { s with tys := s.tys.set! j (some c) }
        | none => s
      | none => s
    else s
  | .arr a ε b, .arr a' ε' b' =>
    let s := matchTy k s a a'
    let s := matchTy k s b b'
    let rest := ε'.filter (fun x => !((fixedAtoms k ε).contains x))
    ε.foldl (fun s x => match x with
      | .var j => if j < k then addEff s j rest else s
      | _ => s) s
  | .prod τs, .prod τs' => (τs.zip τs').foldl (fun s p => matchTy k s p.1 p.2) s
  | .named R τs, .named R' τs' =>
    if R = R' then (τs.zip τs').foldl (fun s p => matchTy k s p.1 p.2) s else s
  | .list τ, .list τ' | .option τ, .option τ' | .heap τ, .heap τ' => matchTy k s τ τ'
  | .map a b, .map a' b' | .result a b, .result a' b' => matchTy k (matchTy k s a a') b b'
  | .prov _ ε, .prov _ ε' =>
    let rest := ε'.filter (fun x => !((fixedAtoms k ε).contains x))
    ε.foldl (fun s x => match x with
      | .var j => if j < k then addEff s j rest else s
      | _ => s) s
  | _, _ => s

/-! ## The elaborator -/

/-- An instantiation in a spine `f [a₁] … [aₙ]`. -/
inductive Inst where
  | ty (τ : Option FTy)
  | eff (ε : Option EffF)

partial def spine : FTm → FTm × List Inst
  | .tapp t τ => let (h, is) := spine t; (h, is ++ [.ty τ])
  | .eapp t ε => let (h, is) := spine t; (h, is ++ [.eff ε])
  | t => (t, [])

def rebuild (h : FTm) : List Inst → FTm
  | [] => h
  | .ty τ :: is => rebuild (.tapp h τ) is
  | .eff ε :: is => rebuild (.eapp h ε) is

def hasHole : List Inst → Bool
  | [] => false
  | .ty none :: _ | .eff none :: _ => true
  | _ :: is => hasHole is

/-- Peel `n` binders of the kinds of the spine; return the body. -/
def peel : FTy → List Inst → Option FTy
  | τ, [] => some τ
  | .tall _ τ, .ty _ :: is => peel τ is
  | .eall τ, .eff _ :: is => peel τ is
  | _, _ => none

/-- A hole for each leading binder of a polymorphic type (`∀α`, `∀e`), outermost first. -/
def holes : FTy → List Inst
  | .tall _ τ => .ty none :: holes τ
  | .eall τ => .eff none :: holes τ
  | _ => []

/-- Fill the holes of the spine `is` (over a head whose body, under the binders, is `body`)
    from a solution of the `is.length` binders (binder j from the outside is index k-1-j). An
    unsolved type is `none`; an unsolved effect is empty. -/
def fillHoles (sol : Sol) (is : List Inst) : Option (List Inst) :=
  let k := is.length
  is.zipIdx.mapM (fun (p : Inst × Nat) =>
    match p.1 with
    | .ty (some τ) => some (Inst.ty (some τ))
    | .eff (some ε) => some (Inst.eff (some ε))
    | .ty none => match sol.tys[k - 1 - p.2]? with
      | some (some τ) => some (Inst.ty (some τ))
      | _ => none
    | .eff none => match sol.effs[k - 1 - p.2]? with
      | some (some ε) => some (Inst.eff (some ε))
      | _ => some (Inst.eff (some [])))

/-- The empty solution for `k` binders. -/
def Sol.empty (k : Nat) : Sol :=
  { tys := (List.range k).toArray.map (fun _ => none),
    effs := (List.range k).toArray.map (fun _ => none) }

/-- `f` is a variable of a polymorphic type: called as `(f)(x)`, it gets holes. -/
def isGenericVar (Γ : List FTy) : FTm → Bool
  | .var n => match Γ[n]? with
    | some τ => !(holes τ).isEmpty
    | none => false
  | _ => false

/-- `f` may elaborate to a polymorphic type that a call instantiates: a generic variable, also
    reached through the body of a `let` (a block), a branch of `if` or a projection of a tuple
    (`({ let x = e; f })(a)`). Syntactic and cheap; it only decides whether the expected type of
    the call is tried first. `d` counts the `let` binders passed (their types are not known
    here, so a variable bound by them counts as not generic). -/
partial def genericHead (Γ : List FTy) : Nat → FTm → Bool
  | d, .var n => decide (n ≥ d) && isGenericVar Γ (.var (n - d))
  | d, .let_ _ t => genericHead Γ (d + 1) t
  | d, .ite _ t₁ t₂ => genericHead Γ d t₁ || genericHead Γ d t₂
  | d, .proj (.tup ts) i => match ts[i]? with
    | some t => genericHead Γ d t
    | none => false
  | _, _ => false

/-- How deep the expected-type retries of 0.9.18 may nest (see the `.app` case). -/
def retryDepth : Nat := 4

/-- The depth of the quick bound check that finds a certain failure first (the `.tapp` case). -/
def quickFuel : Nat := 8

abbrev ElabM := Except String

def showTyShort : FTy → String
  | .base b => reprStr b
  | .arr .. => "a function type"
  | .eall _ | .tall .. => "a polymorphic type"
  | .tvar n => s!"type variable {n}"
  | .prod _ => "a tuple type"
  | .named R _ => s!"declared type {R}"
  | .list _ => "List" | .option _ => "Option" | .map .. => "Map" | .result .. => "Result"
  | .heap _ => "Heap" | .prov .. => "Provider"

mutual
partial def elabR (rx : Nat) (rt : Nat) (Δ : List Kind) (Γ : List FTy) (exp : Option FTy) :
    FTm → ElabM (FTm × FTy × EffF)
  | .var n => match Γ[n]? with
    | some τ =>
      -- A generic function used as a value where a monomorphic type is expected: the surface
      -- instantiates it, solving its arguments from the expected type (0.9.18).
      let plain : ElabM (FTm × FTy × EffF) := pure (.var n, τ, [])
      let is := holes τ
      match exp, is with
      | some e, _ :: _ =>
        if !(holes e).isEmpty then plain else
        match peel τ is with
        | none => plain
        | some body =>
          match fillHoles (matchTy is.length (Sol.empty is.length) body e) is with
          | none => plain
          | some is' => match elabR rx rt Δ Γ none (rebuild (.var n) is') with
            | .ok r => if subX rx r.2.1 e then pure r else plain
            | .error _ => plain
      | _, _ => plain
    | none => throw s!"unbound variable {n}"
  | .int n => pure (.int n, .base .int, [])
  | .bool b => pure (.bool b, .base .bool, [])
  | .unit => pure (.unit, .base .unit, [])
  | .lam τ t => do
    let bexp := match exp with | some (.arr _ _ b) => some b | _ => none
    let (t', τ₂, ε) ← elabR rx rt Δ (τ :: Γ) bexp t
    pure (.lam τ t', .arr τ ε τ₂, [])
  | .app f a₀ =>
    -- First with the expected type taking part in solving the holes of a call; if that fails or
    -- gives a type that is not the expected one, without it (the pre-0.9.18 elaboration).
    -- The expected type matters only to a call with holes. `rt` bounds how deep the retries of
    -- 0.9.18 nest in one another (each one spends one); with none left only the pre-0.9.18
    -- way is tried, so a chain of failing generic calls costs a bounded factor, not 2^depth.
    match exp, decide (rt > 0) && (hasHole (spine f).2 || genericHead Γ 0 f) with
    | some e, true => match elabApp rx rt Δ Γ (some e) f a₀ with
      | .ok r => if subX rx r.2.1 e then pure r else elabApp rx (rt - 1) Δ Γ none f a₀
      | .error _ => elabApp rx (rt - 1) Δ Γ none f a₀
    | _, _ => elabApp rx rt Δ Γ none f a₀
  | .let_ t₁ t₂ => do
    let (t₁', τ₁, ε₁) ← elabR rx rt Δ Γ none t₁
    let (t₂', τ₂, ε₂) ← elabR rx rt Δ (τ₁ :: Γ) exp t₂
    pure (.let_ t₁' t₂', τ₂, ε₁.union ε₂)
  | .ite c t₁ t₂ => do
    let (c', τc, ε₀) ← elabR rx rt Δ Γ (some (.base .bool)) c
    if !τc.teq (.base .bool) then throw "the condition of `if` is not Bool"
    let (t₁', τ₁, ε₁, t₂', τ₂, ε₂) ← (match t₁, exp with
      | .abort none, none => do
        let (t₂', τ₂, ε₂) ← elabR rx rt Δ Γ none t₂
        let (t₁', τ₁, ε₁) ← elabR rx rt Δ Γ (some τ₂) t₁
        pure (t₁', τ₁, ε₁, t₂', τ₂, ε₂)
      | _, _ => do
        let (t₁', τ₁, ε₁) ← elabR rx rt Δ Γ exp t₁
        let (t₂', τ₂, ε₂) ← elabR rx rt Δ Γ (exp.getD τ₁) t₂
        pure (t₁', τ₁, ε₁, t₂', τ₂, ε₂))
    match joinX rx τ₁ τ₂ with
    | some τ => pure (.ite c' t₁' t₂', τ, (ε₀.union ε₁).union ε₂)
    | none =>
      -- retry each branch against the other's type (a literal may take a supertype by (Sub))
      let r₁ := elabR rx rt Δ Γ (some τ₂) t₁
      let r₂ := elabR rx rt Δ Γ (some τ₁) t₂
      match r₁, r₂ with
      | .ok (t₁'', τ₁', ε₁'), _ =>
        if τ₁'.teq τ₂ then pure (.ite c' t₁'' t₂', τ₂, (ε₀.union ε₁').union ε₂) else
        match r₂ with
        | .ok (t₂'', τ₂', ε₂') =>
          if τ₂'.teq τ₁ then pure (.ite c' t₁' t₂'', τ₁, (ε₀.union ε₁).union ε₂')
          else throw "the branches of `if` have types with no join"
        | .error _ => throw "the branches of `if` have types with no join"
      | .error _, .ok (t₂'', τ₂', ε₂') =>
        if τ₂'.teq τ₁ then pure (.ite c' t₁' t₂'', τ₁, (ε₀.union ε₁).union ε₂')
        else throw "the branches of `if` have types with no join"
      | _, _ => throw "the branches of `if` have types with no join"
  | .op o t => do
    let (t', τ, ε) ← elabR rx rt Δ Γ (some (.base (Sig.tin o))) t
    if subX rx τ (.base (Sig.tin o)) then
      pure (.op o t', .base (Sig.tout o), ε.union [.lab (Sig.lbl o)])
    else throw s!"argument of primitive {o} has the wrong type"
  | .abort τ => match τ.orElse (fun _ => exp) with
    | some τ => pure (.abort (some τ), τ, [.lab .panic])
    | none => throw "cannot infer the type of abort"
  | .elam v => do
    if !v.isValue then throw "the body of Λe is not a value"
    let bexp := match exp with | some (.eall τ) => some τ | _ => none
    let (v', τ, ε) ← elabR rx rt (.eff :: Δ) (Γ.map (FTy.ren Nat.succ)) bexp v
    if !ε.isEmpty then throw "the body of Λe has an effect"
    pure (.elam v', .eall τ, [])
  | .tlam bs v => do
    if !v.isValue then throw "the body of Λα is not a value"
    let bexp := match exp with | some (.tall _ τ) => some τ | _ => none
    let (v', τ, ε) ← elabR rx rt (.ty bs :: Δ) (Γ.map (FTy.ren Nat.succ)) bexp v
    if !ε.isEmpty then throw "the body of Λα has an effect"
    pure (.tlam bs v', .tall bs τ, [])
  | .eapp t ε => do
    let some ε := ε | throw "cannot infer an effect argument outside a call"
    let (t', τ, ε') ← elabR rx rt Δ Γ none t
    match τ with
    | .eall τ => pure (.eapp t' (some ε), τ.subst (fcons0 (.eff ε)), ε')
    | _ => throw "effect instantiation of a term that is not ∀e"
  | .tapp t τ₀ => do
    let some τ₀ := τ₀ | throw "cannot infer a type argument outside a call"
    let (t', τ, ε) ← elabR rx rt Δ Γ none t
    match τ with
    | .tall bs τ =>
      -- First a bound that fails for certain within a small depth (`chkOpt` false: no branch
      -- ran out of fuel, so more fuel gives the same no): the full search on a non-regular
      -- declaration can take seconds, and the expected-type solving of 0.9.18 asks it more
      -- often. Then the full search, in order, as before.
      match bs.find? (fun B => !chkOpt F Δ quickFuel [] τ₀ B) with
      | some B => throw (boundMsg F Δ τ₀ B "a type argument does not have the required bound")
      | none =>
      match bs.find? (fun B => !chk F Δ bndFuel [] τ₀ B) with
      | none => pure (.tapp t' (some τ₀), τ.subst (fcons0 (.ty τ₀)), ε)
      | some B => throw (boundMsg F Δ τ₀ B "a type argument does not have the required bound")
    | _ => throw "type instantiation of a term that is not ∀α"
  | .tup ts => do
    let exps := match exp with | some (.prod τs) => τs.map some | _ => []
    let rs ← ts.zipIdx.mapM (fun (p : FTm × Nat) => elabR rx rt Δ Γ (exps[p.2]?.getD none) p.1)
    -- (Tup) with (Sub) on each component: give a component the expected type when it is a
    -- subtype of it (B6: "a join of element types is the use of (Sub) on each element")
    let rs := if exps.length == rs.length then
        (rs.zip exps).map (fun (r, e) => match e with
          | some τ => if !r.2.1.teq τ && subX rx r.2.1 τ then (.asc r.1 τ, τ, r.2.2) else r
          | none => r)
      else rs
    pure (.tup (rs.map (·.1)), .prod (rs.map (·.2.1)),
      rs.foldl (fun e r => e.union r.2.2) [])
  | .proj t i => do
    let (t', τ, ε) ← elabR rx rt Δ Γ none t
    match τ with
    | .prod τs => match τs[i]? with
      | some τi =>
        -- Not the expected type: again with the expected type for component `i` (and the
        -- others as found), so that a record value there takes its type arguments from it, as
        -- the surface's unification does through a projection (0.9.18).
        match exp with
        | some e =>
          if subX rx τi e || rt == 0 then pure (.proj t' i, τi, ε) else
          match elabR rx (rt - 1) Δ Γ (some (.prod (τs.set i e))) t with
          | .ok (t'', .prod τs'', ε'') => match τs''[i]? with
            | some τi'' =>
              if subX rx τi'' e then pure (.proj t'' i, τi'', ε'') else pure (.proj t' i, τi, ε)
            | none => pure (.proj t' i, τi, ε)
          | _ => pure (.proj t' i, τi, ε)
        | none => pure (.proj t' i, τi, ε)
      | none => throw "projection out of range"
    | _ => throw "projection from a non-tuple"
  | .eq t₁ t₂ => do
    let (t₁', τ₁, ε₁) ← elabR rx rt Δ Γ none t₁
    let (t₂', τ₂, ε₂) ← elabR rx rt Δ Γ (some τ₁) t₂
    if !τ₂.teq τ₁ then throw "the sides of `==` have different types"
    if !chk F Δ bndFuel [] τ₁ .eq then throw (boundMsg F Δ τ₁ .eq "the type of `==` is not Eq")
    pure (.eq t₁' t₂', .base .bool, ε₁.union ε₂)
  | .lt t₁ t₂ => do
    let (t₁', τ₁, ε₁) ← elabR rx rt Δ Γ none t₁
    let (t₂', τ₂, ε₂) ← elabR rx rt Δ Γ (some τ₁) t₂
    if !τ₂.teq τ₁ then throw "the sides of `<` have different types"
    if !chk F Δ bndFuel [] τ₁ .ord then throw (boundMsg F Δ τ₁ .ord "the type of `<` is not Ord")
    pure (.lt t₁' t₂', .base .bool, ε₁.union ε₂)
  | .with_ l p t => do
    let (p', τp, εp) ← elabR rx rt Δ Γ none p
    let (t', τ, ε) ← elabR rx rt Δ Γ exp t
    match τp with
    | .prov l' εl =>
      if l' != l then throw "the provider is for another label"
      if !visibleB l then throw "`with` takes only a user-visible label"
      pure (.with_ l p' t', τ, ((ε.diff l).union εp).union εl)
    | _ => throw "`with` needs a provider"
  | .recv R τs vs => do
    let some (.record n fs) := F.fdecl R | throw s!"{R} is not a declared record"
    if vs.length != fs.length then throw "wrong number of fields"
    if !FTm.isValueL vs then throw "a record field is not a value"
    -- The fields against the field types at the arguments `τs'`: each field is elaborated with
    -- its field type expected, so a record value nested in a field takes its own arguments from
    -- it (0.9.18), and a field whose type is a supertype of its own is ascribed, as (Sub) allows.
    let atArgsR (rt' : Nat) (τs' : List FTy) : ElabM (FTm × FTy × EffF) := do
      let rs ← (fs.zip vs).mapM (fun (f, v) => elabR rx rt' Δ Γ (some (f.inst τs')) v)
      let ts ← (fs.zip rs).mapM (fun (f, r) => do
        if !r.2.2.isEmpty then throw "a record field has an effect"
        if !subX rx r.2.1 (f.inst τs') then throw "a record field has the wrong type"
        pure (if r.2.1.teq (f.inst τs') then r.1 else .asc r.1 (f.inst τs')))
      pure (.recv R (some τs') ts, .named R τs', [])
    let atArgs := atArgsR rt
    match τs with
    | some τs' => atArgs τs'
    | none =>
      -- The surface takes the arguments from the expected type when there is one (0.9.18).
      let viaExp : Option (ElabM (FTm × FTy × EffF)) := match exp with
        | some (.named R' τs') =>
          if R' == R && τs'.length == n then
            match atArgs τs' with
            | .ok r => some (pure r)
            | .error _ => none
          else none
        | _ => none
      match viaExp with
      | some r => r
      | none =>
        let rs ← vs.mapM (elabR rx rt Δ Γ none)
        let sol := (fs.zip rs).foldl (fun s p => matchTy n s p.1 p.2.2.1) (Sol.empty n)
        let τs' := sol.tys.toList.map (·.getD (.base .unit))
        -- A record value nested in a field, inferred from its own fields only, may not match
        -- the field type at the arguments solved here: elaborate the fields again against it.
        let first : Bool := (fs.zip rs).all (fun (f, r) => r.2.2.isEmpty && subX rx r.2.1 (f.inst τs'))
        if first || rt == 0 then pure (.recv R (some τs') (rs.map (·.1)), .named R τs', [])
        else atArgsR (rt - 1) τs'
  | .prov l εl hs => do
    let rs ← hs.mapM (elabR rx rt Δ Γ none)
    let εl := εl.getD (rs.foldl (fun e r => match r.2.1 with
      | .arr _ ε _ => e.union ε
      | _ => e) [])
    pure (.prov l (some εl) (rs.map (·.1)), .prov l εl, [])
  | .asc t τ => do
    let (t', σ, ε) ← elabR rx rt Δ Γ (some τ) t
    if subX rx σ τ then pure (.asc t' τ, τ, ε)
    else throw "the term does not have the annotated type"

/-- A call `f a`, with the holes of the instantiations of `f` solved from the argument (and, with
    `rexp`, from the expected type of the call first). -/
partial def elabApp (rx : Nat) (rt : Nat) (Δ : List Kind) (Γ : List FTy) (rexp : Option FTy) (f a₀ : FTm) :
    ElabM (FTm × FTy × EffF) := do
  let (h, is₀) := spine f
  -- A generic function called with no (or too few) instantiations, as in `(f)(x)`: the
  -- surface instantiates it at the call, so its remaining binders are holes (0.9.18).
  let more := match h, hasHole is₀ with
    | .var n, false => match Γ[n]? with
      | some τh => match peel τh is₀ with
        | some body => holes body
        | none => []
      | none => []
    | _, _ => []
  let is := is₀ ++ more
  let a := a₀
  let (f', is', a) ← (if hasHole is then do
      let (h', τh, _) ← elabR rx rt Δ Γ none h
      let some body := peel τh is | throw "instantiation of a term whose type has no such binder"
      let k := is.length
      let pa ← (match body with
        | .arr pa _ _ => pure pa
        | _ => throw "a call with inferred instantiation needs a function")
      let (aFilled, τa, _) ← elabR rx rt Δ Γ none a
      -- binder j counted from the outside is index k-1-j of the body
      let init : Sol := Sol.empty k
      -- the expected type of the call, if asked, solves binders first, as the surface's
      -- unification does with a later use (0.9.18)
      let init := match rexp, body with
        | some e, .arr _ _ pb => if (holes e).isEmpty then matchTy k init pb e else init
        | _, _ => init
      let given := is.zipIdx.foldl (fun (s : Sol) (p : Inst × Nat) =>
        match p.1 with
        | .ty (some τ) => { s with tys := s.tys.set! (k - 1 - p.2) (some τ) }
        | .eff (some ε) => { s with effs := s.effs.set! (k - 1 - p.2) (some ε) }
        | _ => s) init
      let sol := matchTy k given pa τa
      let is'' ← is.zipIdx.mapM (fun (p : Inst × Nat) =>
        match p.1 with
        | .ty (some τ) => pure (Inst.ty (some τ))
        | .eff (some ε) => pure (Inst.eff (some ε))
        | .ty none => match sol.tys[k - 1 - p.2]? with
          | some (some τ) => pure (Inst.ty (some τ))
          | _ => throw "cannot infer a type argument"
        | .eff none => match sol.effs[k - 1 - p.2]? with
          | some (some ε) => pure (Inst.eff (some ε))
          | _ => pure (Inst.eff (some [])))
      -- the argument with its own holes filled: elaborating it again below does not solve
      -- them again (that would be exponential in the nesting of such calls)
      pure (rebuild h' is'', is'', aFilled)
    else pure (f, is, a))
  let _ := is'
  let (f'', τf, ε₁) ← elabR rx rt Δ Γ none f'
  match τf with
  | .arr pa ε pb => do
    let (a', τa, ε₂) ← elabR rx rt Δ Γ (some pa) a
    if subX rx τa pa then pure (.app f'' a', pb, (ε₁.union ε₂).union ε)
    else
      let msg := s!"argument has {showTyShort τa}, which is not a subtype of the parameter type"
      -- The argument as written, against the solved parameter type: the holes the solving
      -- pass filled in it (a record value's type arguments, say) are then taken from the
      -- expected type, as the surface does (0.9.18). Only on failure, so the cost of the
      -- second pass is not paid for every nested call.
      if !hasHole is || rt == 0 then throw msg else
      match elabR rx (rt - 1) Δ Γ (some pa) a₀ with
      | .ok (a'', τa'', ε₂'') =>
        if subX rx τa'' pa then pure (.app f'' a'', pb, (ε₁.union ε₂'').union ε)
        else throw msg
      | .error _ => throw msg
  | τ =>
    -- The head elaborated to a polymorphic type whatever its form (a generic function reached
    -- through a `let`, a block, an `if` or a projection, `({ let x = e; f })(a)`): the surface
    -- instantiates it at the call, so its binders become holes, solved from the argument and
    -- the expected type as above. The holes are peeled from `τ`, so the next head is not
    -- polymorphic at the top, and this happens at most once per binder prefix.
    match holes τ with
    | [] => throw s!"call of a non-function ({showTyShort τ})"
    | hs => elabApp rx rt Δ Γ rexp (rebuild f'' hs) a₀
end

/-- The elaborator, with the expected-type retries of 0.9.18 nested at most `retryDepth` deep. -/
def elabT (rx : Nat) (Δ : List Kind) (Γ : List FTy) (exp : Option FTy) (t : FTm) :
    ElabM (FTm × FTy × EffF) :=
  elabR F rx retryDepth Δ Γ exp t

end Check
end Drics
