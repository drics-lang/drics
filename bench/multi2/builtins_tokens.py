#!/usr/bin/env python3
"""Code-only tokens of the Drics answers: Run 10 (the 0.9.1 guide) against the built-ins variant
(bench/multi2/guides/drics-for-models-0.9.1-builtins.md, results in target/multi2/results-builtins/).

    python3 -I bench/multi2/builtins_tokens.py [--jobs 8]

Run after density2.py: it uses density2's splitters, its token method and its cache
(target/multi2/density/cache-haiku.json), so Run 10's texts are not measured again.
For each model, the tasks whose final answer passed in both runs; per task the code-only tokens.
Writes target/multi2/density/builtins_tokens.json.
"""
import concurrent.futures
import hashlib
import json
import os
import statistics
import sys

MULTI2 = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, MULTI2)
import density2 as D  # noqa: E402

RUNS = {"run10": os.path.join(D.REPO, "target", "multi2", "results", "drics"),
        "builtins": os.path.join(D.REPO, "target", "multi2", "results-builtins", "drics")}
GROUPS = {"055 (BigInt)": ["055"], "044, 046, 052 (Heap)": ["044", "046", "052"],
          "014, 028, 050 (split_once)": ["014", "028", "050"]}


def main(argv):
    jobs = int(argv[argv.index("--jobs") + 1]) if "--jobs" in argv else 8
    cache_path = os.path.join(D.OUT, "cache-haiku.json")
    cache = json.load(open(cache_path))
    items = []
    for m in ("haiku", "sonnet", "opus"):
        ok = None
        for run, d in RUNS.items():
            rd = os.path.join(d, m, "records")
            s = {f[:-5] for f in os.listdir(rd) if json.load(open(os.path.join(rd, f)))["pass_feedback"]}
            ok = s if ok is None else ok & s
        for run, d in RUNS.items():
            for t in sorted(ok):
                code = D.CODE["drics"](open(os.path.join(d, m, "feedback", t + ".drc"), encoding="utf-8").read())
                items.append((m, run, t, code))
    base = statistics.median(D.prompt_tokens(D.PREFIX, "haiku") for _ in range(5))

    def one(it):
        key = hashlib.sha256(it[3].encode()).hexdigest()
        raw = cache.get(key) or sorted(D.prompt_tokens(D.PREFIX + it[3], "haiku") for _ in range(3))
        cache[key] = raw
        return it[0], it[1], it[2], raw[1] - base

    rows = {}
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for m, run, t, n in pool.map(one, items):
            rows.setdefault(m, {}).setdefault(t, {})[run] = n
    json.dump(cache, open(cache_path, "w"))
    summary = {}
    print("| Model | Tasks | Run 10 code tokens | Built-ins variant | Change | " + " | ".join(GROUPS) + " |")
    print("|" + "---|" * (5 + len(GROUPS)))
    for m, ts in rows.items():
        a = sum(v["run10"] for v in ts.values())
        b = sum(v["builtins"] for v in ts.values())
        g = {}
        for name, ids in GROUPS.items():
            sel = [v for t, v in ts.items() if t[:3] in ids]
            g[name] = (sum(v["run10"] for v in sel), sum(v["builtins"] for v in sel), len(sel))
        summary[m] = {"tasks": len(ts), "run10": a, "builtins": b, "groups": g}
        print(f"| {m} | {len(ts)} | {a:,} | {b:,} | {b - a:+,} | "
              + " | ".join(f"{x:,} → {y:,} ({n})" for x, y, n in g.values()) + " |")
    json.dump({"baseline": base, "rows": rows, "summary": summary, "counting_cost_usd": sum(D.COST),
               "counting_calls": len(D.COST)},
              open(os.path.join(D.OUT, "builtins_tokens.json"), "w"), indent=2)
    print(f"\ncounting calls: {len(D.COST)}, CLI cost ${sum(D.COST):.4f}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
