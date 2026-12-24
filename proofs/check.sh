#!/usr/bin/env bash
# Builds the Lean model and fails if a proof is incomplete.
#  1. `lake build` must succeed, and so must `lake build drics-core-check` (the executable checker).
#  2. No `sorry`, `admit` or `axiom` may appear in a .lean file, except in files under
#     Drics/Unfinished/ (unfinished work, listed in FINDINGS.md) and files whose first line is
#     `-- UNFINISHED`.
#  3. The main theorems (Axioms.lean) may depend only on Lean's three standard axioms:
#     propext, Classical.choice and Quot.sound.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.elan/bin:$PATH"

echo "== lake build"
start=$(date +%s)
lake build
lake build drics-core-check
echo "build time: $(( $(date +%s) - start ))s"

echo "== searching for sorry / admit / axiom"
bad=0
while IFS= read -r f; do
  case "$f" in
    ./Drics/Unfinished/*) echo "skipped (unfinished): $f"; continue ;;
  esac
  if [ "$(head -n 1 "$f")" = "-- UNFINISHED" ]; then
    echo "skipped (unfinished): $f"; continue
  fi
  if grep -nwE 'sorry|admit|axiom' "$f"; then
    echo "FAIL: $f contains sorry, admit or axiom"
    bad=1
  fi
done < <(find . -name '*.lean' -not -path './.lake/*' | sort)
[ "$bad" -eq 0 ] || exit 1
echo "none found"

echo "== axioms used by the main theorems"
out=$(lake env lean Axioms.lean)
echo "$out"
if echo "$out" | grep -E "depends on axioms" | grep -vqE '\[(propext|Classical\.choice|Quot\.sound)(, (propext|Classical\.choice|Quot\.sound))*\]$'; then
  echo "FAIL: a theorem depends on a non-standard axiom (or sorryAx)"
  exit 1
fi
if echo "$out" | grep -q "sorryAx"; then echo "FAIL: sorryAx"; exit 1; fi
echo "OK: all checks passed"
