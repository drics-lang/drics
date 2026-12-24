/-
  The executable checker, part 4: JSON in and out, and the signature built from the request.
  Not part of the trusted base beyond `mkSig`/`mkFin`, which build a `Sig` and its `FinSig`
  from the request's primitives and declarations (the proof obligations are discharged here).

  Request (one JSON object per line):
    {"sig": {"ops": [["Io","Int","Int"], ...],          -- primitive o: label, τ_in, τ_out
             "decls": [{"record": [n, [ty, ...]]}, {"enum": [n, [[ty, ...], ...]]}, ...]},
     "term": tm}
  Types:   {"base":"Int"|"Float"|"Str"|"Bool"|"Unit"|"BigInt"} | {"arr":[ty,eff,ty]} | {"eall":ty}
           | {"tvar":n} | {"tall":[["Eq","Ord","Key"...],ty]} | {"prod":[ty...]} | {"named":[R,[ty...]]}
           | {"list":ty} | {"option":ty} | {"map":[ty,ty]} | {"result":[ty,ty]} | {"heap":ty}
           | {"prov":[label,eff]}
  Effects: an array of labels ("Io", ...) and effect-variable indices (numbers).
  Terms:   {"var":n} | {"int":n} | {"bool":b} | "unit" | {"lam":[ty,tm]} | {"app":[tm,tm]}
           | {"let":[tm,tm]} | {"if":[tm,tm,tm]} | {"op":[o,tm]} | {"abort":ty|null}
           | {"elam":tm} | {"eapp":[tm,eff|null]} | {"tlam":[[bound...],tm]} | {"tapp":[tm,ty|null]}
           | {"tup":[tm...]} | {"proj":[tm,i]} | {"eq":[tm,tm]} | {"lt":[tm,tm]}
           | {"with":[label,tm,tm]} | {"rec":[R,[ty...]|null,[tm...]]} | {"prov":[label,eff|null,[tm...]]}
           | {"asc":[tm,ty]}
  `null` is a hole that the (unverified) elaborator fills.
  Answer: {"ok":true,"type":ty,"effect":eff} when the verified `infer` accepts the elaborated term,
  else {"ok":false,"why":...}; both carry "relaxed":bool, whether the elaborator accepts with the
  surface checker's documented covariance (B6 note), which is outside the model; a rejection also
  carries "relaxed_named": the same with covariant record and enum arguments as well, which is not
  documented and is unsound (used only to group differential results).
-/
import Lean.Data.Json
import Drics.Check.Elab

namespace Drics
namespace Check

open Lean (Json)

abbrev JM := Except String

def parseLabel : String → JM Label
  | "Io" => pure .io | "File" => pure .file | "Net" => pure .net | "Clock" => pure .clock
  | "Env" => pure .env | "Random" => pure .random | "Db" => pure .db | "Unsafe" => pure .unsafe_
  | "Panic" => pure .panic | "Div" => pure .div
  | s => throw s!"unknown label {s}"

def labelName : Label → String
  | .io => "Io" | .file => "File" | .net => "Net" | .clock => "Clock" | .env => "Env"
  | .random => "Random" | .db => "Db" | .unsafe_ => "Unsafe" | .panic => "Panic" | .div => "Div"

def parseBase : String → JM Base
  | "Int" => pure .int | "Float" => pure .float | "Str" => pure .str | "Bool" => pure .bool
  | "Unit" => pure .unit | "BigInt" => pure .bigint
  | s => throw s!"unknown base type {s}"

def baseName : Base → String
  | .int => "Int" | .float => "Float" | .str => "Str" | .bool => "Bool" | .unit => "Unit"
  | .bigint => "BigInt"

def parseBound : String → JM Bound
  | "Eq" => pure .eq | "Ord" => pure .ord | "Key" => pure .key
  | s => throw s!"unknown bound {s}"

def boundName : Bound → String
  | .eq => "Eq" | .ord => "Ord" | .key => "Key"

def key1 (j : Json) : JM (String × Json) := do
  let kvs ← j.getObj?
  match kvs.toList with
  | [(k, v)] => pure (k, v)
  | _ => throw s!"expected an object with one key: {j.compress}"

def arrN (j : Json) (n : Nat) : JM (Array Json) := do
  let a ← j.getArr?
  if a.size != n then throw s!"expected an array of {n}: {j.compress}"
  pure a

def parseEff (j : Json) : JM EffF := do
  let a ← j.getArr?
  a.toList.mapM fun x => match x with
    | .str s => return .lab (← parseLabel s)
    | _ => return .var (← x.getNat?)

partial def parseTy (j : Json) : JM FTy := do
  let (k, v) ← key1 j
  match k with
  | "base" => return .base (← parseBase (← v.getStr?))
  | "arr" => let a ← arrN v 3; return .arr (← parseTy a[0]!) (← parseEff a[1]!) (← parseTy a[2]!)
  | "eall" => return .eall (← parseTy v)
  | "tvar" => return .tvar (← v.getNat?)
  | "tall" =>
    let a ← arrN v 2
    let bs ← (← a[0]!.getArr?).toList.mapM (fun b => do parseBound (← b.getStr?))
    return .tall bs (← parseTy a[1]!)
  | "prod" => return .prod (← (← v.getArr?).toList.mapM parseTy)
  | "named" =>
    let a ← arrN v 2
    return .named (← a[0]!.getNat?) (← (← a[1]!.getArr?).toList.mapM parseTy)
  | "list" => return .list (← parseTy v)
  | "option" => return .option (← parseTy v)
  | "map" => let a ← arrN v 2; return .map (← parseTy a[0]!) (← parseTy a[1]!)
  | "result" => let a ← arrN v 2; return .result (← parseTy a[0]!) (← parseTy a[1]!)
  | "heap" => return .heap (← parseTy v)
  | "prov" => let a ← arrN v 2; return .prov (← parseLabel (← a[0]!.getStr?)) (← parseEff a[1]!)
  | _ => throw s!"unknown type former {k}"

def effJson (e : EffF) : Json :=
  -- deduplicated, labels first in a fixed order, then variables ascending
  let labs := [Label.io, .file, .net, .clock, .env, .random, .db, .unsafe_, .panic, .div].filter
    (fun l => e.contains (.lab l))
  let vars : List Nat := ((e.filterMap (fun a => match a with | .var n => some n | _ => none)).eraseDups
    ).mergeSort (fun a b => decide (a ≤ b))
  Json.arr ((labs.map (fun l => Json.str (labelName l)) ++ vars.map (fun (n : Nat) => (n : Json))).toArray)

partial def tyJson : FTy → Json
  | .base b => Json.mkObj [("base", baseName b)]
  | .arr a e b => Json.mkObj [("arr", Json.arr #[tyJson a, effJson e, tyJson b])]
  | .eall τ => Json.mkObj [("eall", tyJson τ)]
  | .tvar n => Json.mkObj [("tvar", n)]
  | .tall bs τ => Json.mkObj [("tall", Json.arr #[Json.arr (bs.map (fun b => Json.str (boundName b))).toArray, tyJson τ])]
  | .prod τs => Json.mkObj [("prod", Json.arr (τs.map tyJson).toArray)]
  | .named R τs => Json.mkObj [("named", Json.arr #[R, Json.arr (τs.map tyJson).toArray])]
  | .list τ => Json.mkObj [("list", tyJson τ)]
  | .option τ => Json.mkObj [("option", tyJson τ)]
  | .map a b => Json.mkObj [("map", Json.arr #[tyJson a, tyJson b])]
  | .result a b => Json.mkObj [("result", Json.arr #[tyJson a, tyJson b])]
  | .heap τ => Json.mkObj [("heap", tyJson τ)]
  | .prov l e => Json.mkObj [("prov", Json.arr #[Json.str (labelName l), effJson e])]

def optP {α} (p : Json → JM α) (j : Json) : JM (Option α) :=
  match j with
  | .null => pure none
  | _ => some <$> p j

partial def parseTm (j : Json) : JM FTm := do
  if let .str "unit" := j then return .unit
  let (k, v) ← key1 j
  match k with
  | "var" => return .var (← v.getNat?)
  | "int" => return .int (← v.getInt?)
  | "bool" => return .bool (← v.getBool?)
  | "lam" => let a ← arrN v 2; return .lam (← parseTy a[0]!) (← parseTm a[1]!)
  | "app" => let a ← arrN v 2; return .app (← parseTm a[0]!) (← parseTm a[1]!)
  | "let" => let a ← arrN v 2; return .let_ (← parseTm a[0]!) (← parseTm a[1]!)
  | "if" => let a ← arrN v 3; return .ite (← parseTm a[0]!) (← parseTm a[1]!) (← parseTm a[2]!)
  | "op" => let a ← arrN v 2; return .op (← a[0]!.getNat?) (← parseTm a[1]!)
  | "abort" => return .abort (← optP parseTy v)
  | "elam" => return .elam (← parseTm v)
  | "eapp" => let a ← arrN v 2; return .eapp (← parseTm a[0]!) (← optP parseEff a[1]!)
  | "tlam" =>
    let a ← arrN v 2
    let bs ← (← a[0]!.getArr?).toList.mapM (fun b => do parseBound (← b.getStr?))
    return .tlam bs (← parseTm a[1]!)
  | "tapp" => let a ← arrN v 2; return .tapp (← parseTm a[0]!) (← optP parseTy a[1]!)
  | "tup" => return .tup (← (← v.getArr?).toList.mapM parseTm)
  | "proj" => let a ← arrN v 2; return .proj (← parseTm a[0]!) (← a[1]!.getNat?)
  | "eq" => let a ← arrN v 2; return .eq (← parseTm a[0]!) (← parseTm a[1]!)
  | "lt" => let a ← arrN v 2; return .lt (← parseTm a[0]!) (← parseTm a[1]!)
  | "with" =>
    let a ← arrN v 3
    return .with_ (← parseLabel (← a[0]!.getStr?)) (← parseTm a[1]!) (← parseTm a[2]!)
  | "rec" =>
    let a ← arrN v 3
    return .recv (← a[0]!.getNat?) (← optP (fun x => do (← x.getArr?).toList.mapM parseTy) a[1]!)
      (← (← a[2]!.getArr?).toList.mapM parseTm)
  | "prov" =>
    let a ← arrN v 3
    return .prov (← parseLabel (← a[0]!.getStr?)) (← optP parseEff a[1]!)
      (← (← a[2]!.getArr?).toList.mapM parseTm)
  | "asc" => let a ← arrN v 2; return .asc (← parseTm a[0]!) (← parseTy a[1]!)
  | _ => throw s!"unknown term former {k}"

def parseDecl (j : Json) : JM FDecl := do
  let (k, v) ← key1 j
  let a ← arrN v 2
  match k with
  | "record" => return .record (← a[0]!.getNat?) (← (← a[1]!.getArr?).toList.mapM parseTy)
  | "enum" =>
    return .enum (← a[0]!.getNat?)
      (← (← a[1]!.getArr?).toList.mapM (fun x => do (← x.getArr?).toList.mapM parseTy))
  | _ => throw s!"unknown declaration {k}"

/-! ## The signature of a request -/

structure SigData where
  ops : Array (Label × Base × Base)
  decls : Array FDecl

def SigData.lbl (d : SigData) (o : Nat) : Label :=
  match d.ops[o]? with
  | some (l, _, _) => if visibleB l then l else .io
  | none => .unsafe_

theorem SigData.lbl_visible (d : SigData) (o : Nat) : (d.lbl o).visible := by
  unfold SigData.lbl
  split
  · split
    · rename_i h; exact visibleB_sound h
    · trivial
  · trivial

/-- The primitives of the request, then `Unsafe : Unit → Unit` for every index beyond them. -/
@[reducible] def mkSig (d : SigData) : Sig where
  lbl := d.lbl
  tin o := match d.ops[o]? with
    | some (_, b, _) => b
    | none => .unit
  tout o := match d.ops[o]? with
    | some (_, _, b) => b
    | none => .unit
  decl R := (d.decls[R]?).map FDecl.toDecl
  lbl_visible := d.lbl_visible

def mkFin (d : SigData) : @FinSig (mkSig d) :=
  @FinSig.mk (mkSig d) d.ops.size .unsafe_
    (fun o ho => by
      show d.lbl o = .unsafe_
      unfold SigData.lbl
      rw [Array.getElem?_eq_none ho])
    (fun R => d.decls[R]?) (fun _ => rfl)

def parseSig (j : Json) : JM SigData := do
  let ops ← (match j.getObjVal? "ops" with
    | .ok o => o.getArr?
    | .error _ => pure #[])
  let ops ← ops.mapM fun o => do
    let a ← arrN o 3
    let l ← parseLabel (← a[0]!.getStr?)
    if !visibleB l then throw "a primitive's label must be user-visible (B1)"
    return (l, ← parseBase (← a[1]!.getStr?), ← parseBase (← a[2]!.getStr?))
  let decls ← (match j.getObjVal? "decls" with
    | .ok o => o.getArr?
    | .error _ => pure #[])
  return { ops, decls := ← decls.mapM parseDecl }

/-- Answer one request. -/
def answer (req : Json) : Json :=
  match (do
      let sd ← parseSig ((req.getObjVal? "sig").toOption.getD (Json.mkObj []))
      let t ← parseTm (← req.getObjVal? "term")
      pure (sd, t) : JM (SigData × FTm)) with
  | .error e => Json.mkObj [("ok", false), ("why", s!"bad request: {e}"), ("relaxed", false)]
  | .ok (sd, t) =>
    letI := mkSig sd
    let F := mkFin sd
    let relaxed := match elabT F 1 [] [] none t with
      | .ok _ => true
      | .error _ => false
    match elabT F 0 [] [] none t with
    | .error e =>
      let named := match elabT F 2 [] [] none t with
        | .ok _ => true
        | .error _ => false
      Json.mkObj [("ok", false), ("why", e), ("relaxed", relaxed), ("relaxed_named", named)]
    | .ok (t', _, _) =>
      match infer F [] [] t' with
      | some (τ, ε) => Json.mkObj [("ok", true), ("type", tyJson τ), ("effect", effJson ε),
          ("relaxed", relaxed)]
      | none => Json.mkObj [("ok", false),
          ("why", "the elaborated term is rejected by the verified checker"), ("relaxed", relaxed)]

def answerLine (line : String) : String :=
  match Json.parse line with
  | .error e => (Json.mkObj [("ok", false), ("why", s!"bad JSON: {e}"), ("relaxed", false)]).compress
  | .ok j => (answer j).compress

end Check
end Drics
