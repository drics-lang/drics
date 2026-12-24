#!/bin/sh
# Check every drics block of bench/cost/guide-draft.md, and run the recipes with tests.
# Usage: sh bench/cost/run10/check_draft.sh [DRICS_BINARY]   (no network, no model calls)
set -e
HERE=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$HERE/../../.." && pwd)
D=${1:-$REPO/target/release/drics}
DRICS=$D python3 -I "$REPO/bench/guide/check_guide.py" "$REPO/bench/cost/guide-draft.md"
TMP=$(mktemp -d)
python3 -I - "$REPO/bench/cost/guide-draft.md" "$HERE/probes/recipes_tests.part" "$TMP/recipes_test.drc" <<'PY'
import re, sys
g = open(sys.argv[1]).read()
block = re.search(r"## Recipes\n\n```drics\n(.*?)```", g, re.S).group(1)
open(sys.argv[3], "w").write(block + "\n" + open(sys.argv[2]).read())
PY
cp "$TMP/recipes_test.drc" "$HERE/probes/recipes_test.drc"
"$D" check "$TMP/recipes_test.drc" && "$D" test "$TMP/recipes_test.drc"
rm -rf "$TMP"
# Inline forms the draft's prose tells models to write (0.9.13: uses std.regex).
"$D" check "$HERE/probes/inline_forms.drc" && "$D" test "$HERE/probes/inline_forms.drc" --allow File
