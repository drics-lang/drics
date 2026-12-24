#!/usr/bin/env python3
"""Time the speed programs in all four languages: median wall time of 5 runs, process start included.

    python3 -I bench/multi/speed/run_speed.py [--runs 5] [--drics PATH]

Rust is compiled once first (`rustc --edition 2021 -O`, into target/multi/speed/); compile time is
not counted. Python runs with `python3 -I`, TypeScript with `node FILE.ts` (type stripping), Drics
with `drics run FILE.drc` (the frozen 0.8.1 binary by default). Every run's output is checked
against the others'. `hello` measures process start-up alone. Writes target/multi/speed/speed.json.
"""
import json
import os
import statistics
import subprocess
import sys
import time

SPEED = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(os.path.dirname(SPEED)))
OUT = os.path.join(REPO, "target", "multi", "speed")
PROGRAMS = ["hello", "loop_sum", "fib", "sort"]


def main(argv):
    runs, drics = 5, os.path.join(REPO, "bench", "multi", "bin", "drics-0.8.1")
    a = argv[1:]
    while a:
        k = a.pop(0)
        if k == "--runs":
            runs = int(a.pop(0))
        elif k == "--drics":
            drics = a.pop(0)
    os.makedirs(OUT, exist_ok=True)
    cmds = {}
    for p in PROGRAMS:
        exe = os.path.join(OUT, p)
        subprocess.run(["rustc", "--edition", "2021", "-O", "-o", exe, os.path.join(SPEED, p + ".rs")], check=True)
        cmds[p] = {"Drics": [drics, "run", os.path.join(SPEED, p + ".drc")],
                   "Python": [sys.executable, "-I", os.path.join(SPEED, p + ".py")],
                   "Rust": [exe],
                   "TypeScript": ["node", os.path.join(SPEED, p + ".ts")]}
    res = {"runs": runs, "versions": {
        "drics": subprocess.run([drics, "--version"], capture_output=True, text=True).stdout.strip(),
        "python": sys.version.split()[0],
        "rustc": subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout.strip(),
        "node": subprocess.run(["node", "--version"], capture_output=True, text=True).stdout.strip()},
        "programs": {}}
    for p in PROGRAMS:
        outs, row = set(), {}
        for lang, cmd in cmds[p].items():
            times = []
            for _ in range(runs):
                t0 = time.perf_counter()
                r = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
                times.append(time.perf_counter() - t0)
                if r.returncode != 0:
                    raise SystemExit(f"{lang} {p} failed: {r.stderr}")
                outs.add(" ".join(r.stdout.split()))
            row[lang] = {"median_s": statistics.median(times), "times_s": times}
        if len(outs) != 1:
            raise SystemExit(f"{p}: outputs differ: {outs}")
        res["programs"][p] = {"output": outs.pop(), "times": row}
        print(p, {k: round(v["median_s"], 4) for k, v in row.items()}, flush=True)
    with open(os.path.join(OUT, "speed.json"), "w") as f:
        json.dump(res, f, indent=2)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
