#!/usr/bin/env python3
"""Tables for run 8: Drics 0.8.1 (compact guide), Rust and TypeScript from target/multi/results,
and Python from bench/xlang/results (run 4, December 22, 2026; reused, not rerun).

    python3 -I bench/multi/report.py [--results DIR]     prints Markdown, writes DIR/summary.json

Per-cell metrics are bench/xlang/report.py's `cell` (imported, read-only), plus "tokens to green":
the total tokens (input, cache and output, every call) spent on a task until its first passing
answer, summed over the tasks; a task that never passed adds every token spent on it, and the
number of such tasks is given next to the sum.
"""
import json
import os
import statistics
import sys

MULTI = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(MULTI)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(BENCH, "xlang"))
import report as xr  # noqa: E402  (bench/xlang/report.py)

MODELS = ["haiku", "sonnet", "opus"]


def sources(res):
    return [("Drics 0.8.1", os.path.join(res, "drics")),
            ("Python", os.path.join(BENCH, "xlang", "results", "python")),
            ("Rust", os.path.join(res, "rust")),
            ("TypeScript", os.path.join(res, "ts"))]


def load(d, model):
    d = os.path.join(d, model, "records")
    if not os.path.isdir(d):
        return []
    return [json.load(open(os.path.join(d, f))) for f in sorted(os.listdir(d)) if f.endswith(".json")]


def spent(r):
    return r["usage1"]["total_tokens"] + (r.get("usage2") or {}).get("total_tokens", 0)


def green(recs):
    tot = sum(r["tokens_to_pass"]["total"] if r["tokens_to_pass"] else spent(r) for r in recs)
    return tot, sum(1 for r in recs if not r["tokens_to_pass"])


def cell(recs):
    c = xr.cell(recs)
    c["tokens_to_green"], c["never_green"] = green(recs)
    c["output_to_green"] = sum(r["tokens_to_pass"]["output"] if r["tokens_to_pass"] else
                               r["usage1"]["output_tokens"] + (r.get("usage2") or {}).get("output_tokens", 0)
                               for r in recs)
    c["median_answer_chars"] = None
    return c


def main(argv):
    res = os.path.join(REPO, "target", "multi", "results")
    if "--results" in argv:
        res = argv[argv.index("--results") + 1]
    out = {}
    print("| Model | Language | Tier | First try | After feedback | Median output tokens, first answer |"
          " Total tokens to green | Cost (USD) |")
    print("|---|---|---|---|---|---|---|---|")
    for m in MODELS:
        for label, d in sources(res):
            recs = load(d, m)
            if not recs:
                continue
            ids = sorted({i for r in recs for i in r["model_ids"]})
            for tier, sel in (("1", [r for r in recs if r["tier"] == 1]), ("2", [r for r in recs if r["tier"] == 2]),
                              ("all", recs)):
                c = cell(sel)
                out[f"{m}/{label}/{tier}"] = c
                ng = f" ({c['never_green']} never green)" if c["never_green"] else ""
                print(f"| {m} | {label} | {tier} | {c['first']}/{c['n']} | {c['feedback']}/{c['n']} | "
                      f"{c['median_output_first']:,} | {c['tokens_to_green']:,}{ng} | {c['cost_usd']:.2f} |")
            out[f"{m}/{label}/model_ids"] = ids
            out[f"{m}/{label}/failed_first"] = [r["task"] for r in recs if not r["pass_first"]]
            out[f"{m}/{label}/failed_feedback"] = [r["task"] for r in recs if not r["pass_feedback"]]
            out[f"{m}/{label}/first_time"] = min(r["time"] for r in recs)
    print()
    print("| Model | Language | Output tokens, all calls | Output tokens to green | Total tokens, all calls |"
          " Median prompt tokens | Median total tokens to pass | Cost (USD) |")
    print("|---|---|---|---|---|---|---|---|")
    for m in MODELS:
        for label, _ in sources(res):
            c = out.get(f"{m}/{label}/all")
            if c:
                print(f"| {m} | {label} | {c['sum_output_all_calls']:,} | {c['output_to_green']:,} | "
                      f"{c['sum_total_all_calls']:,} | {c['median_prompt_tokens']:,} | {c['median_total_to_pass']:,} | "
                      f"{c['cost_usd']:.2f} |")
    print()
    print("Failures (model, language, task: first try -> after feedback):")
    for m in MODELS:
        for label, d in sources(res):
            for r in load(d, m):
                if not r["pass_first"]:
                    after = "pass" if r["pass_feedback"] else ("fail: " + xr.reason(r["feedback"]) if r["retried"]
                                                             else "not retried")
                    print(f"- {m} {label} {r['task']}: {xr.reason(r['attempt1'])} -> {after}")
    with open(os.path.join(res, "summary.json"), "w") as f:
        json.dump(out, f, indent=2)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
