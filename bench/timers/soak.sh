#!/usr/bin/env bash
# Clock (c): the 72-hour runtime soak. See soak.py for what it runs and checks;
# start.sh runs it in a systemd user unit (nice 19, one core, MemoryMax).
HERE="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$HERE/logs" "$HERE/state"
exec python3 -I "$HERE/soak.py"
