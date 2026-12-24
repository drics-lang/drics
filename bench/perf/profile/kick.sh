#!/bin/bash
# kick.sh GDB_PID INTERVAL: sends SIGUSR1 every INTERVAL seconds to the `drics` process that gdb
# started, until it exits, so that gdb stops it and pmp.py records a stack each time.
while :; do c=$(pgrep -P "$1" -x drics | head -1); [ -n "$c" ] && break; sleep 0.005; done
while kill -USR1 "$c" 2>/dev/null; do sleep "$2"; done
