# A sampling profiler for when `perf` is not allowed (kernel.perf_event_paranoid > 2): gdb runs
# the program, kick.sh interrupts it every PMP_INTERVAL seconds (default 0.003), and each time this
# script records the interpreter thread's stack, innermost frame last, with file:line for frames in
# src/. Build with debug info first:
#
#   CARGO_PROFILE_RELEASE_DEBUG=true CARGO_TARGET_DIR=target/prof cargo build --release
#   PMP_OUT=target/perf/fib.txt gdb -q -batch -x bench/perf/profile/pmp.py \
#       --args target/prof/release/drics run bench/perf/progs/fib.drc
#   python3 -I bench/perf/profile/report.py target/perf/fib.txt
import os
import subprocess

import gdb

out = os.environ.get("PMP_OUT", "samples.txt")
interval = os.environ.get("PMP_INTERVAL", "0.003")
here = os.path.dirname(os.path.abspath(__file__)) if "__file__" in dir() else "bench/perf/profile"
gdb.execute("set pagination off")
gdb.execute("set print frame-arguments none")
gdb.execute("handle SIGUSR1 stop print nopass")
gdb.execute("set startup-with-shell off")
subprocess.Popen([os.path.join(here, "kick.sh"), str(os.getpid()), interval])
stacks = []
try:
    gdb.execute("run", to_string=True)
except gdb.error:
    pass
while True:
    inf = gdb.selected_inferior()
    if not inf.is_valid() or inf.pid == 0:
        break
    best = None
    for th in inf.threads():
        th.switch()
        f = gdb.newest_frame()
        names = []
        while f is not None and len(names) < 60:
            n = f.name() or "??"
            try:
                sal = f.find_sal()
                file = sal.symtab.filename if sal.symtab else ""
                if file.startswith("src/") or "/drics/src/" in file:
                    n = n + "@" + os.path.basename(file) + ":" + str(sal.line)
            except Exception:
                pass
            names.append(n)
            f = f.older()
        # The main thread only waits for the interpreter thread.
        if not any("thread::scope" in n or "join" in n for n in names[:12]):
            if best is None or len(names) > len(best):
                best = names
    if best:
        stacks.append(";".join(reversed(best)))
    try:
        gdb.execute("continue", to_string=True)
    except gdb.error:
        break
with open(out, "w") as fh:
    for s in stacks:
        fh.write(s + "\n")
