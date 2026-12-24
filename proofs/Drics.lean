/-
  Mechanization of docs/CORE_CALCULUS.md (draft 2 with Amendment A, the December 23, 2026
  changes 1A–4A, and Amendment B as drafted) in Lean 4 core.
  See README.md for the map from definitions to sections, and FINDINGS.md for the problems found.
-/
import Drics.Syntax
import Drics.Subst
import Drics.TmSubst
import Drics.Bounds
import Drics.Typing
import Drics.Semantics
import Drics.Lemmas
import Drics.Inversion
import Drics.Preservation
import Drics.Progress
import Drics.EffectSafety
import Drics.Termination
import Drics.Purity
import Drics.BeforeDec23
import Drics.Sandbox
import Drics.Col.Bridge
import Drics.Col.Lift
import Drics.Theorem6
import Drics.Theorem5
import Drics.Check.Infer
import Drics.Check.Elab
import Drics.Check.Json
