#!/usr/bin/env bash
# Stops clocks: stop.sh [native treevm ice soak diff]  (default: all). The fuzz clocks keep their
# state and resume where they stopped (start.sh); the soak, if stopped early, starts again.
for name in ${*:-native treevm ice soak diff}; do
  systemctl --user stop "drics-clock-$name" && echo "stopped drics-clock-$name"
done
