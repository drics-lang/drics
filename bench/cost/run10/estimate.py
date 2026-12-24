#!/usr/bin/env python3
"""Expected savings of each proposal in bench/cost/ANALYSIS.md, from Run 10's per-task, per-model
Drics-minus-Python output gap (records) and Run 10's output prices (target/multi2/report.json).

Model: saving = sum over affected (task, model) of max(gap, 0) * fraction. The fractions are
assumptions, anchored on one measurement: listing Heap in the guide (the +built-ins run) cut sonnet's
and opus's output on the three heap tasks by 1,053 and 1,063 tokens, 34-35% of their gap there, while
haiku moved by +420 (noise; haiku's per-task SD between two runs is ~1,900 tokens on tier 2).
So `lo` takes haiku at 0, `mid` takes haiku at half the fraction, `hi` takes every model at the fraction.
No model calls. Usage: python3 -I bench/cost/run10/estimate.py"""
import json, os
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
RES = os.path.join(REPO, "target", "multi2", "results")
M = ["haiku", "sonnet", "opus"]
price = {m: v["per_million"][3] / 1e6 for m, v in json.load(open(os.path.join(REPO, "target", "multi2", "report.json")))["prices"].items()}

def load(lang, m):
    d = os.path.join(RES, lang, m, "records"); out = {}
    for f in os.listdir(d):
        r = json.load(open(os.path.join(d, f)))
        out[r["task"][:3]] = sum(r[k]["output_tokens"] for k in ("usage1", "usage2") if r.get(k))
    return out
gap = {m: {t: load("drics", m)[t] - load("python", m)[t] for t in load("drics", m)} for m in M}

# (id, kind, text, tasks, fraction of the affected gap). Tasks overlap between proposals, so the
# total row caps each (task, model) at the largest single fraction plus half of the rest.
P = [
 ("T1", "bench", "Reword 055 so BigInt is allowed (Drics; Rust keeps its sentence)", ["055"], 0.75),
 ("G0", "guide (done)", "Current guide lists the 0.9.1-0.9.12 built-ins (Heap, Set, split_once, or_err, enumerate, take, ...)",
        ["044", "046", "052", "028", "050", "014", "019", "024", "040", "013", "033"], 0.20),
 ("G1", "guide", "Recipes: priority queue with Heap of tuples, count + sort_by, stack pop with ok_or()?",
        ["046", "052", "044", "043", "041", "025", "035", "040", "013", "033", "002"], 0.15),
 ("G2", "guide", "Recipes: line parsing with split_once / or_err / map_err, building strings",
        ["028", "050", "019", "014", "024", "011", "049", "042"], 0.15),
 ("G3", "guide", "Recipes: tables (fill with map, t[i][j] = v, range(..).reverse()), state through recursion",
        ["048", "030", "053", "026", "047", "038", "029"], 0.15),
 ("G4", "guide", "Rule fixes: and/or short-circuit, \"{\" is plain, unary minus, file may import, trap 6 parse_float",
        ["053", "055", "046", "048", "052", "035", "040", "051", "031"], 0.10),
 ("L1", "language", "Allow string literals inside ${} (retire L004)", ["044", "049", "042", "031", "040", "041", "050"], 0.10),
 ("L2", "language", "`while let Some(x) = e { }`", ["043", "041", "025", "046", "052", "055", "035"], 0.05),
 ("L3", "library", "ASCII predicates (is_ascii_alpha, is_ascii_alnum, is_lower, is_upper)", ["040", "050", "041", "055", "031", "034"], 0.10),
 ("L4", "library", "List.filled(n, v) (or [v].repeat(n))", ["046", "048", "053", "055", "030", "026"], 0.05),
]

def cost(tasks, frac, haiku_scale):
    tok = usd = 0
    for m in M:
        f = frac * (haiku_scale if m == "haiku" else 1)
        for t in tasks:
            g = max(gap[m][t], 0) * f; tok += g; usd += g * price[m]
    return tok, usd

print("id | kind | proposal | affected gap (tokens, $) | saving lo / mid / hi tokens | saving lo / mid / hi $")
for pid, kind, text, tasks, frac in P:
    a = cost(tasks, 1, 1)
    r = [cost(tasks, frac, s) for s in (0, 0.5, 1)]
    print(pid, kind, text, f"{a[0]:.0f} / ${a[1]:.4f}", " / ".join(f"{x[0]:.0f}" for x in r),
          " / ".join(f"${x[1]:.4f}" for x in r), sep=" | ")
tot = sum(max(gap[m][t], 0) * price[m] for m in M for t in gap[m])
print(f"total positive output gap ${tot:.4f}; net output gap ${sum(gap[m][t]*price[m] for m in M for t in gap[m]):.4f}")
