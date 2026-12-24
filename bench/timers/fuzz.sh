#!/usr/bin/env bash
# Clocks (a) and (b) of docs/PRODUCTION.md Section 14 (bench/timers/POLICY.md).
#
#   fuzz.sh treevm   (b) tree-walker against VM: tests/vm_fuzz.rs's first generator, forever,
#                        in batches of BATCH seeds from DRICS_FUZZ_START (frozen test binary)
#   fuzz.sh native   (b) native (drics build, -O0 and -O2, leak check on) against VM:
#                        tests/vm_fuzz.rs's subset generator with DRICS_FUZZ_NATIVE=1
#   fuzz.sh ice      (a) random and mutated source to drics check/fmt/run (ice_fuzz.py)
#
# Each mode loops forever over new seeds, resumes from bench/timers/state/<mode>.state, logs to
# bench/timers/logs/<mode>.log and saves the full output of any failing batch (with the
# program text, which the test binary prints) in bench/timers/repro/<mode>/.
# start.sh runs each one in its own systemd user unit with nice 19, a CPU set and MemoryMax.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
VERSION="$(cat "$HERE/bin/VERSION")"
DRICS="$HERE/bin/drics-$VERSION"
TESTBIN="$HERE/bin/vm_fuzz-$VERSION"
MODE="${1:?usage: fuzz.sh treevm|native|ice}"
LOG="$HERE/logs/$MODE.log"
STATE="$HERE/state/$MODE.state"
REPRO="$HERE/repro/$MODE"
mkdir -p "$HERE/logs" "$HERE/state" "$REPRO"

log() { echo "$(date '+%Y-%m-%d %H:%M:%S') $*" >>"$LOG"; }

if [ "$MODE" = ice ]; then
  exec python3 -I "$HERE/ice_fuzz.py" --bin "$DRICS"
fi

case "$MODE" in
  treevm)
    TEST=the_vm_and_the_tree_walker_agree_on_random_programs
    BATCH=20000
    FIRST=1000000000
    EXTRA=()
    EVERY=10
    ;;
  native)
    TEST=the_native_backend_and_the_vm_agree_on_random_programs
    BATCH=96
    FIRST=1000000000
    EXTRA=(DRICS_FUZZ_NATIVE=1)
    EVERY=4
    ;;
  *) echo "unknown mode $MODE" >&2; exit 2 ;;
esac

# The state: next seed, seeds done, batches, failing batches, seconds of fuzzing.
next=$FIRST done_seeds=0 batches=0 failures=0 warnings=0 active=0
started="$(date -Iseconds)"
# shellcheck disable=SC1090
[ -f "$STATE" ] && . "$STATE"
save() {
  cat >"$STATE.tmp" <<EOF
next=$next
done_seeds=$done_seeds
batches=$batches
failures=$failures
warnings=$warnings
active=$active
started='$started'
binary='$(basename "$TESTBIN")'
updated='$(date -Iseconds)'
EOF
  mv "$STATE.tmp" "$STATE"
}
log "start: $(basename "$TESTBIN") ($(sha256sum "$TESTBIN" | cut -c1-16)), test $TEST, resuming at seed $next, $done_seeds seeds and $((active / 60)) min done, cpus $(taskset -pc $$ | sed 's/.*: //')"
save

out="$HERE/state/$MODE.batch.out"

# A batch whose test binary died (a signal, or the unit's OOM kill): run it again in chunks,
# then seed by seed in the chunks that die, and print the seeds that die alone.
run_seeds() {
  env DRICS_FUZZ_SEEDS="$2" DRICS_FUZZ_START="$1" "${EXTRA[@]}" \
    "$TESTBIN" --exact "$TEST" --nocapture --test-threads=1 >"$out.bisect" 2>&1
  local r=$?
  [ $r -gt 128 ] || ! grep -q 'test result' "$out.bisect"
}
find_killer() {
  local start=$1 n=$2 chunk=$(( $2 / 20 > 0 ? $2 / 20 : 1 )) c s found=""
  for ((c = start; c < start + n; c += chunk)); do
    run_seeds "$c" "$chunk" || continue
    for ((s = c; s < c + chunk; s++)); do
      if run_seeds "$s" 1; then
        found="$found $s"
        cp "$out.bisect" "$REPRO/killer-seed-$s.log"
      fi
    done
  done
  echo "${found# }"
}
while true; do
  t0=$(date +%s)
  env DRICS_FUZZ_SEEDS=$BATCH DRICS_FUZZ_START=$next "${EXTRA[@]}" \
    "$TESTBIN" --exact "$TEST" --nocapture --test-threads=1 >"$out" 2>&1
  rc=$?
  t1=$(date +%s)
  summary="$(grep -m1 -E '^(native )?fuzz' "$out" | sed 's/{[^}]*}//')"
  if [ $rc -eq 0 ]; then
    :
  elif grep -qE 'MISMATCH|REFUSED|panicked at' "$out" && ! grep -q 'only [0-9]* of [0-9]* programs checked' "$out"; then
    failures=$((failures + 1))
    cp "$out" "$REPRO/seeds-$next-$((next + BATCH)).log"
    log "FAILURE seeds $next..$((next + BATCH)) exit $rc: $(grep -m3 -oE '(NATIVE )?MISMATCH for seed [0-9]+( at -O[0-9])?|REFUSED seed [0-9]+|panicked at [^ ]+' "$out" | tr '\n' ' ') -> repro/$MODE/seeds-$next-$((next + BATCH)).log"
  elif [ $rc -gt 128 ] || ! grep -q 'test result' "$out"; then
    failures=$((failures + 1))
    cp "$out" "$REPRO/seeds-$next-$((next + BATCH)).log"
    log "FAILURE seeds $next..$((next + BATCH)): the test binary died (exit $rc; 137 is SIGKILL, usually the unit's OOM kill) -> repro/$MODE/seeds-$next-$((next + BATCH)).log"
    bad="$(find_killer "$next" "$BATCH")"
    log "  the seeds that kill the test binary on their own: ${bad:-none (only the batch together)}"
  else
    # Only the generator-quality assertion (90% checked) failed: not a backend failure.
    warnings=$((warnings + 1))
    cp "$out" "$REPRO/warn-seeds-$next-$((next + BATCH)).log"
    log "warning seeds $next..$((next + BATCH)): $(grep -m1 -o 'only [0-9]* of [0-9]* programs checked' "$out")"
  fi
  next=$((next + BATCH))
  done_seeds=$((done_seeds + BATCH))
  batches=$((batches + 1))
  active=$((active + t1 - t0))
  save
  if [ $((batches % EVERY)) -eq 0 ] || [ $rc -ne 0 ]; then
    log "progress: $done_seeds seeds, $(awk "BEGIN{printf \"%.2f\", $active/3600}") h, $failures failing batches, last: ${summary:-?} ($((t1 - t0)) s)"
  fi
done
