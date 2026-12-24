#!/usr/bin/env python3
"""Compare two Drics binaries on the speed suite, with their runs interleaved (A, B, A, B, ...)
so that a change in machine load affects both alike.

    python3 -I bench/perf/ab.py OLD NEW [--runs 5] [--only a,b] [--cpu N]

Prints, for each program, the fastest and the median CPU time (user + system) of each binary and
NEW's speed-up by the fastest run, then the geometric mean. Outputs must agree. CPU time, and the
fastest of several runs, are used because they are the least disturbed by other work on a busy
machine (another process on the same core's hyper-thread makes a run take more CPU time, never
less). `--cpu N` pins every run to CPU N with `taskset`: on a CPU with fast and slow cores, pick
one core of one kind. Only the Python standard library is used.
"""
import math
import os
import resource
import statistics
import subprocess
import sys

sys.dont_write_bytecode = True
PERF = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, PERF)
from run_perf import PROGRAMS, PROGS  # noqa: E402


def cpu_run(cmd):
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=3600)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    if r.returncode != 0:
        raise SystemExit(f"{' '.join(cmd)} failed: {r.stderr.strip()}")
    return (after.ru_utime - before.ru_utime) + (after.ru_stime - before.ru_stime), r.stdout


def main(argv):
    a = list(argv)
    runs, only, bins, pin = 5, None, [], []
    while a:
        k = a.pop(0)
        if k == "--runs":
            runs = int(a.pop(0))
        elif k == "--only":
            only = a.pop(0).split(",")
        elif k == "--cpu":
            pin = ["taskset", "-c", a.pop(0)]
        else:
            bins.append(os.path.abspath(k))
    if len(bins) != 2:
        raise SystemExit(__doc__)
    old, new = bins
    speedups = []
    print("| program | old CPU s (min / median) | new CPU s (min / median) | speed-up |\n"
          "|---|---|---|---|")
    for p in PROGRAMS:
        if only and p not in only:
            continue
        src = os.path.join(PROGS, p + ".drc")
        t = {old: [], new: []}
        outs = set()
        for _ in range(runs):
            for b in (old, new):
                c, out = cpu_run(pin + [b, "run", src])
                t[b].append(c)
                outs.add(out)
        if len(outs) != 1:
            raise SystemExit(f"{p}: outputs differ: {outs}")
        mo, mn = min(t[old]), min(t[new])
        speedups.append(mo / mn)
        print(f"| {p} | {mo:.3f} / {statistics.median(t[old]):.3f} | "
              f"{mn:.3f} / {statistics.median(t[new]):.3f} | {mo / mn:.2f}x |", flush=True)
    g = math.exp(sum(math.log(x) for x in speedups) / len(speedups))
    print(f"| geomean | | | {g:.2f}x |")


if __name__ == "__main__":
    main(sys.argv[1:])
