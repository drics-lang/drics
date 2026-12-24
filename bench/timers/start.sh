#!/usr/bin/env bash
# Starts the clocks as transient systemd user units, which survive the login session
# (lingering is on for this user) but not a reboot. Limits, all clocks together: 4 cores
# (CPU affinity 8-11), nice 19, and 3000 MiB of memory (MemoryMax per unit, no swap).
#   start.sh            start every clock that is not running
#   start.sh NAME...    start only these (native treevm ice soak)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
# name   cpus  memory  command
UNITS="native 8,9 600M fuzz.sh:native
treevm 11 500M fuzz.sh:treevm
ice 10 700M fuzz.sh:ice
soak 11 700M soak.sh
diff 10 500M diff_clock.sh"
want="${*:-native treevm ice soak diff}"
echo "$UNITS" | while read -r name cpus mem cmd; do
  case " $want " in *" $name "*) ;; *) continue ;; esac
  unit="drics-clock-$name"
  if systemctl --user is-active -q "$unit"; then
    echo "$unit: already running"; continue
  fi
  systemctl --user reset-failed "$unit" 2>/dev/null
  script="${cmd%%:*}"; arg="${cmd#*:}"; [ "$arg" = "$cmd" ] && arg=""
  systemd-run --user --unit="$unit" --description="Drics quality clock $name (bench/timers)" \
    -p Nice=19 -p CPUAffinity="$cpus" -p MemoryMax="$mem" -p MemorySwapMax=0 -p OOMPolicy=continue -p CPUWeight=20 \
    -p IOWeight=20 -p WorkingDirectory="$HERE" -p KillMode=control-group \
    /bin/bash "$HERE/$script" $arg
  sleep 1
  echo "$unit: MainPID $(systemctl --user show -p MainPID --value "$unit"), cpus $cpus, MemoryMax $mem"
done
