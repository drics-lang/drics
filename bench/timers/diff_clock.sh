#!/usr/bin/env bash
# Clock (e): the 30-day checker differential (POLICY.md). Runs difftest.py in one-hour chunks
# against the frozen binaries in bin/ (drics-$VERSION and drics-core-check-$VERSION), each chunk
# with its own seed, and keeps the hours done in state/diff.state, so a reboot or a move to
# another machine is a pause: the clock resumes at the next chunk (an interrupted chunk is lost).
# A chunk with any UNSOUND_* or UNEXPECTED_* result stops the clock: a finding resets it.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(cat "$HERE/bin/VERSION")"
RUST="$HERE/bin/drics-$VERSION"
LEAN="$HERE/bin/drics-core-check-$VERSION"
STATE="$HERE/state/diff.state"
LOGDIR="$HERE/logs/diff"
WORK="$HERE/state/diff-work"
mkdir -p "$LOGDIR" "$HERE/state" "$WORK"
export TMPDIR="$WORK"
log() { echo "$(date '+%Y-%m-%d %H:%M:%S') $*" >> "$HERE/logs/diff.log"; }

[ -f "$STATE" ] || echo "0" > "$STATE"
log "start: $VERSION, drics $(sha256sum "$RUST" | cut -c1-16), lean $(sha256sum "$LEAN" | cut -c1-16), resuming after $(cat "$STATE") h"
while true; do
  done_h="$(cat "$STATE")"
  if [ "$done_h" -ge 720 ]; then log "done: 720 h (30 days) with no finding"; exit 0; fi
  n=$((done_h + 1))
  out="$LOGDIR/hour-$n.txt"
  python3 -I "$HERE/differential/difftest.py" --minutes 60 --seed $((20261224000 + n)) \
      --bin "$RUST" --lean "$LEAN" --log "$LOGDIR/hour-$n.jsonl" > "$out" 2>&1
  rc=$?
  rm -rf "${WORK:?}"/*
  if [ $rc -ne 0 ]; then log "hour $n: difftest exited $rc (see $out); retrying in 60 s"; sleep 60; continue; fi
  # The summary is the last JSON object in the output: {"programs": N, "counts": {...}}.
  summary="$(python3 -I -c '
import json, sys
t = open(sys.argv[1]).read(); i = t.rfind("\n{\n")
d = json.loads(t[i + 1:t.index("\n}", i) + 2]) if i >= 0 else {}
c = d.get("counts", {})
bad = [k + "=" + str(v) for k, v in c.items() if v and k.startswith(("UNSOUND", "UNEXPECTED", "RUST_CRASH", "RUST_MISSES"))]
print(("BAD " + " ".join(bad)) if bad else "ok %s programs, %s" % (d.get("programs", "?"), " ".join(k + "=" + str(v) for k, v in c.items())))
' "$out" 2>&1)"
  case "$summary" in BAD*|Traceback*|*Error*) bad="$summary" ;; *) bad="" ;; esac
  if [ -n "$bad" ]; then
    log "hour $n: FINDING, clock stopped: $(echo "$bad" | tr '\n' ';')"
    exit 2
  fi
  echo "$n" > "$STATE"
  log "hour $n done: $summary"
done
