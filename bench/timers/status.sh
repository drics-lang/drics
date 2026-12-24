#!/usr/bin/env bash
# The state of every clock: unit, PID, memory, progress, failures. bench/timers/status.sh [-v]
HERE="$(cd "$(dirname "$0")" && pwd)"
echo "frozen binary: $(cat "$HERE/bin/VERSION"), $(grep drics- "$HERE/bin/SHA256SUMS")"
total=0
for name in native treevm ice soak diff; do
  unit="drics-clock-$name"
  state=$(systemctl --user show -p ActiveState --value "$unit" 2>/dev/null)
  pid=$(systemctl --user show -p MainPID --value "$unit" 2>/dev/null)
  mem=$(systemctl --user show -p MemoryCurrent --value "$unit" 2>/dev/null)
  cpu=$(systemctl --user show -p CPUUsageNSec --value "$unit" 2>/dev/null)
  case "$mem" in ''|*[!0-9]*) mem=0 ;; esac
  case "$cpu" in ''|*[!0-9]*) cpu=0 ;; esac
  total=$((total + mem))
  printf '%-22s %-9s pid %-8s mem %5d MiB  cpu %s s\n' "$unit" "${state:-absent}" "${pid:-?}" \
    $((mem / 1048576)) "$((cpu / 1000000000))"
done
echo "memory of all clocks: $((total / 1048576)) MiB (limit 3000 MiB)"
echo
for mode in treevm native; do
  f="$HERE/state/$mode.state"
  [ -f "$f" ] || { echo "$mode: no state yet"; continue; }
  # shellcheck disable=SC1090
  ( . "$f"; printf '(b) %-7s %9d seeds (next %d), %6.2f h of fuzzing, %d failing batches, %d warnings, since %s\n' \
      "$mode" "$done_seeds" "$next" "$(awk "BEGIN{print $active/3600}")" "$failures" "$warnings" "$started" )
done
python3 -I - "$HERE" <<'PY'
import json, os, sys
h = sys.argv[1]
p = os.path.join(h, "state", "ice.json")
if os.path.exists(p):
    s = json.load(open(p))
    print(f"(a) ice     {s['iter']:9d} inputs, {s['execs']} runs, {s['active_seconds']/3600:6.2f} h, "
          f"{s['ices']} ICEs in {sum(1 for k in s['sigs'])} signatures, {s['notes']} notes (run timeouts/OOM), since {s['started']}")
    for k, v in sorted(s["sigs"].items(), key=lambda kv: -kv[1]):
        print(f"      {v:6d}  {k}")
else:
    print("(a) ice: no state yet")
p = os.path.join(h, "state", "soak.json")
if os.path.exists(p):
    s = json.load(open(p))
    print(f"(c) soak    {s['hours_done']:.2f} of {s['hours_target']} h, started {s['started']}, ends {s['ends']}, "
          f"{len(s['failures'])} failures")
    for n, i in s["processes"].items():
        print(f"      {n:14s} pid {i['pid']:<8} {i['status']:8s} events {i['events']:>10}  RSS {i['rss_kib']} KiB  "
              f"baseline {i['baseline_kib']}  max {i['max_kib']}  leak checks {i['leak_checks']}")
    for f in s["failures"]:
        print("      FAILURE " + f)
else:
    print("(c) soak: no state yet")
PY
echo
echo "recent failures (logs/*.log):"
grep -h -E 'FAILURE|ICE ' "$HERE"/logs/*.log 2>/dev/null | tail -n 8 || true
[ "${1:-}" = -v ] && for f in "$HERE"/logs/*.log; do echo "== $f"; tail -n 5 "$f"; done
exit 0
