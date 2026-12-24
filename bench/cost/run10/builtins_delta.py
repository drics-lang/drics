#!/usr/bin/env python3
"""Per-task output/thinking: Run 10 Drics (0.9.1 guide) vs the supplementary +built-ins guide run.
Reads target/multi2/results{,-builtins}/drics/MODEL/records. No model calls."""
import json, os
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
def load(root, m):
    d = os.path.join(REPO, "target", "multi2", root, "drics", m, "records"); out = {}
    for f in os.listdir(d):
        r = json.load(open(os.path.join(d, f))); o = t = 0
        for k in ("usage1", "usage2"):
            if r.get(k): o += r[k]["output_tokens"]; t += r[k].get("thinking_tokens", 0)
        out[r["task"]] = (o, t)
    return out
M = ["haiku", "sonnet", "opus"]
A = {m: load("results", m) for m in M}; B = {m: load("results-builtins", m) for m in M}
tasks = sorted(A["haiku"])
print("task | run10 out (think) | builtins out (think) | delta out | delta think  [sum of 3 models]")
for t in tasks:
    a = [sum(A[m][t][i] for m in M) for i in (0, 1)]; b = [sum(B[m][t][i] for m in M) for i in (0, 1)]
    print(t, f"{a[0]} ({a[1]})", f"{b[0]} ({b[1]})", b[0]-a[0], b[1]-a[1], sep=" | ")
for m in M:
    print(m, "run10", sum(v[0] for v in A[m].values()), "builtins", sum(v[0] for v in B[m].values()))
