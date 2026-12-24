/-
  `lake exe drics-core-check`: the executable type checker of the Lean model.
  Reads requests from stdin, one JSON object per line (a single object without a trailing
  newline also works), and prints one JSON answer per line. See Drics/Check/Json.lean.
  `ok: true` means the verified checker `Drics.Check.infer` accepted the term, so by
  `Drics.Check.infer_sound` it has the printed type and effect under `HasType Mode.paper`.
-/
import Drics.Check.Json

partial def loop (stdin : IO.FS.Stream) (stdout : IO.FS.Stream) : IO Unit := do
  let line ← stdin.getLine
  if line.isEmpty then return
  let l := line.trimAscii.toString
  if !l.isEmpty then
    stdout.putStrLn (Drics.Check.answerLine l)
    stdout.flush
  loop stdin stdout

def main : IO Unit := do
  loop (← IO.getStdin) (← IO.getStdout)
