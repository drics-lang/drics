#!/usr/bin/env python3
"""Run 10 Drics-vs-Python output gap, per model and per task, thinking separated from visible output.
Reads target/multi2/results/LANG/MODEL/records/*.json and target/multi2/report.json (prices). No model calls.
Usage: python3 -I bench/cost/run10/gap.py [--json OUT]"""
import json, os, sys
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
RES = os.path.join(REPO, "target", "multi2", "results")
MODELS = ["haiku", "sonnet", "opus"]

def load(lang, model):
    d = os.path.join(RES, lang, model, "records"); out = {}
    for f in sorted(os.listdir(d)):
        r = json.load(open(os.path.join(d, f)))
        o = t = 0
        for k in ("usage1", "usage2"):
            u = r.get(k)
            if u: o += u["output_tokens"]; t += u.get("thinking_tokens", 0)
        out[r["task"]] = {"out": o, "think": t, "vis": o - t}
    return out

prices = json.load(open(os.path.join(REPO, "target", "multi2", "report.json")))["prices"]
def oprice(m):
    p = prices[m]
    if isinstance(p, dict):
        for k in ("output", "out"): 
            if k in p: return p[k]
    return p[-1] if isinstance(p, list) else None

data = {m: {"drics": load("drics", m), "python": load("python", m)} for m in MODELS}
tasks = sorted(data["haiku"]["drics"])
print("prices:", json.dumps(prices))
print("\n## per model")
print("model | drics out | py out | gap | drics think | py think | think gap | drics vis | py vis | vis gap | out ratio")
for m in MODELS:
    D, P = data[m]["drics"], data[m]["python"]
    s = lambda X, k: sum(X[t][k] for t in tasks)
    print(m, s(D,"out"), s(P,"out"), s(D,"out")-s(P,"out"), s(D,"think"), s(P,"think"), s(D,"think")-s(P,"think"),
          s(D,"vis"), s(P,"vis"), s(D,"vis")-s(P,"vis"), round(s(D,"out")/s(P,"out"),2), sep=" | ")
tot = {"out": 0, "think": 0, "vis": 0}
rows = []
for t in tasks:
    r = {"task": t}
    for m in MODELS:
        D, P = data[m]["drics"][t], data[m]["python"][t]
        for k in ("out", "think", "vis"):
            r[f"{m}_{k}"] = D[k] - P[k]
        r[f"{m}_d"] = D["out"]; r[f"{m}_p"] = P["out"]
    for k in ("out", "think", "vis"):
        r[k] = sum(r[f"{m}_{k}"] for m in MODELS)
    r["d"] = sum(r[f"{m}_d"] for m in MODELS); r["p"] = sum(r[f"{m}_p"] for m in MODELS)
    rows.append(r)
G = sum(r["out"] for r in rows)
pos = sum(r["out"] for r in rows if r["out"] > 0)
print(f"\n## per task (sum of 3 models). total gap {G}, sum of positive gaps {pos}")
print("task | drics | py | ratio | gap | share of total gap | think gap | vis gap | haiku gap (th/vis) | sonnet gap (th/vis) | opus gap (th/vis) | cum share")
cum = 0
for r in sorted(rows, key=lambda r: -r["out"]):
    cum += r["out"]
    print(r["task"], r["d"], r["p"], round(r["d"]/max(r["p"],1),2), r["out"], f"{100*r['out']/G:.1f}%", r["think"], r["vis"],
          *[f"{r[m+'_out']} ({r[m+'_think']}/{r[m+'_vis']})" for m in MODELS], f"{100*cum/G:.0f}%", sep=" | ")
OP = {m: prices[m]["per_million"][3] / 1e6 for m in MODELS}
for r in rows:
    r["usd"] = sum(r[f"{m}_out"] * OP[m] for m in MODELS)
    r["usd_think"] = sum(r[f"{m}_think"] * OP[m] for m in MODELS)
GU = sum(r["usd"] for r in rows)
print(f"\n## per task, ranked by dollar gap (output priced per model). total output-dollar gap ${GU:.4f}")
print("task | $ gap | share | $ of thinking | haiku $ | sonnet $ | opus $ | cum share")
cum = 0
for r in sorted(rows, key=lambda r: -r["usd"]):
    cum += r["usd"]
    print(r["task"], f"{r['usd']:.4f}", f"{100*r['usd']/GU:.1f}%", f"{r['usd_think']:.4f}",
          *[f"{r[m+'_out']*OP[m]:.4f}" for m in MODELS], f"{100*cum/GU:.0f}%", sep=" | ")
for m in MODELS:
    D, P = data[m]["drics"], data[m]["python"]
    g = sum(D[t]["out"] - P[t]["out"] for t in tasks); th = sum(D[t]["think"] - P[t]["think"] for t in tasks)
    print(f"{m}: output gap ${g*OP[m]:.4f}, thinking gap ${th*OP[m]:.4f}, visible gap ${(g-th)*OP[m]:.4f}")
if "--json" in sys.argv:
    json.dump(rows, open(sys.argv[sys.argv.index("--json")+1], "w"), indent=1)
