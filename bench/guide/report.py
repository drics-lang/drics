#!/usr/bin/env python3
"""Compare the README guide (bench/xlang), the compact guide (bench/guide) and Python (bench/xlang).

    python3 -I bench/guide/report.py            prints Markdown, writes bench/guide/results/summary.json

Uses the same per-cell metrics as bench/xlang/report.py (imported from there, read-only).
"""
import json
import os
import sys

GUIDE = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(GUIDE)
sys.path.insert(0, os.path.join(BENCH, "xlang"))
sys.dont_write_bytecode = True  # do not write __pycache__ into bench/xlang/
import report as xr  # noqa: E402  (bench/xlang/report.py)

MODELS = ["haiku", "sonnet", "opus"]
SOURCES = [  # (label, results root, language folder)
    ("Drics, README", os.path.join(BENCH, "xlang", "results"), "drics"),
    ("Drics, compact guide (round 1)", os.path.join(GUIDE, "results", "round1"), "drics"),
    ("Python, no guide", os.path.join(BENCH, "xlang", "results"), "python"),
]


def load(root, lang, model):
    d = os.path.join(root, lang, model, "records")
    if not os.path.isdir(d):
        return []
    return [json.load(open(os.path.join(d, f))) for f in sorted(os.listdir(d)) if f.endswith(".json")]


def main():
    out = {}
    print("| Model | Prompt | Tier 1 first / feedback | Tier 2 first / feedback | All first / feedback |"
          " Median output tokens, first answer | Median total tokens to pass |")
    print("|---|---|---|---|---|---|---|")
    for m in MODELS:
        for label, root, lang in SOURCES:
            recs = load(root, lang, m)
            if not recs:
                continue
            c1 = xr.cell([r for r in recs if r["tier"] == 1])
            c2 = xr.cell([r for r in recs if r["tier"] == 2])
            c = xr.cell(recs)
            out[f"{m}/{label}"] = {"tier1": c1, "tier2": c2, "all": c,
                                   "failed_first": [r["task"] for r in recs if not r["pass_first"]],
                                   "failed_feedback": [r["task"] for r in recs if not r["pass_feedback"]]}
            print(f"| {m} | {label} | {c1['first']}/{c1['n']} / {c1['feedback']}/{c1['n']} | "
                  f"{c2['first']}/{c2['n']} / {c2['feedback']}/{c2['n']} | {c['first']}/{c['n']} / {c['feedback']}/{c['n']} | "
                  f"{c['median_output_first']:,} | {c['median_total_to_pass']:,} |")
    print()
    print("| Model | Prompt | Output tokens, all calls | Total tokens, all calls | Median prompt tokens | Cost (USD, CLI estimate) |")
    print("|---|---|---|---|---|---|")
    for m in MODELS:
        for label, _, _ in SOURCES:
            c = (out.get(f"{m}/{label}") or {}).get("all")
            if c:
                print(f"| {m} | {label} | {c['sum_output_all_calls']:,} | {c['sum_total_all_calls']:,} | "
                      f"{c['median_prompt_tokens']:,} | {c['cost_usd']:.2f} |")
    print()
    print("Failures (first try -> after feedback):")
    for k, v in out.items():
        if v["failed_first"] or v["failed_feedback"]:
            print(f"- {k}: first {v['failed_first']}, after feedback {v['failed_feedback']}")
    with open(os.path.join(GUIDE, "results", "summary.json"), "w") as f:
        json.dump(out, f, indent=2)


if __name__ == "__main__":
    main()
