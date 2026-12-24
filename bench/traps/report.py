#!/usr/bin/env python3
"""Summarize bench/traps/results/{drics,python}/MODEL/records into Markdown tables and JSON.

    python3 -I bench/traps/report.py        prints Markdown, writes results/summary.json

Definitions (per attempt; "first" is the first answer, "after feedback" the answer after the one
feedback round, which happens only when the static check or a shown test failed):
  pass       no check errors, every shown and hidden test passes, no forbidden effect
  trap hit   the checker flagged the trap (the task's own list of trap codes), or the answer had no
             check errors and then failed a trap test or produced a forbidden effect
  flagged    the static check (`drics check` / py_compile+import; mypy is not installed) reported
             one of the task's trap codes
"""
import json
import os
import statistics
import sys

TRAPS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TRAPS)
import grade  # noqa: E402

RES = os.path.join(TRAPS, "results")
MODELS = ["haiku", "sonnet", "opus"]
LANGS = ["drics", "python"]
CATS = {1: "Hidden effects", 2: "Contracts and edge cases", 3: "Modify existing code", 4: "Silent mistakes"}


def load(lang, model):
    d = os.path.join(RES, lang, model, "records")
    if not os.path.isdir(d):
        return []
    return [json.load(open(os.path.join(d, f))) for f in sorted(os.listdir(d)) if f.endswith(".json")]


def med(xs):
    return int(statistics.median(xs)) if xs else None


def out_tokens(r):
    return r["usage1"]["output_tokens"] + (r.get("usage2") or {}).get("output_tokens", 0)


def total_tokens(r):
    return r["usage1"]["total_tokens"] + (r.get("usage2") or {}).get("total_tokens", 0)


def cell(recs):
    return {
        "n": len(recs),
        "first": sum(r["pass_first"] for r in recs),
        "feedback": sum(r["pass_feedback"] for r in recs),
        "retried": sum(r["retried"] for r in recs),
        "trap_first": sum(r["trap_hit_first"] for r in recs),
        "trap_feedback": sum(r["trap_hit_feedback"] for r in recs),
        "flagged_first": sum(r["flagged_first"] for r in recs),
        "flagged_any": sum(r["flagged_first"] or r["feedback"]["flagged"] for r in recs),
        "output_tokens": sum(out_tokens(r) for r in recs),
        "total_tokens": sum(total_tokens(r) for r in recs),
        "median_output_first": med([r["usage1"]["output_tokens"] for r in recs]),
        "cost_usd": round(sum((r["usage1"].get("cost_usd") or 0) + ((r.get("usage2") or {}).get("cost_usd") or 0)
                              for r in recs), 4),
    }


def mark(r):
    """A per-task cell: first try / after feedback, with the trap outcome."""
    a = "P" if r["pass_first"] else "F"
    b = "P" if r["pass_feedback"] else "F"
    s = a if not r["retried"] else f"{a}→{b}"
    notes = []
    if r["flagged_first"]:
        notes.append("flagged")
    if r["trap_hit_first"] and not r["flagged_first"]:
        notes.append("trap")
    if r["retried"] and r["trap_hit_feedback"]:
        notes.append("trap after fb")
    return s + (f" ({', '.join(notes)})" if notes else "")


def main():
    data = {(l, m): load(l, m) for l in LANGS for m in MODELS}
    out = {"cells": {}, "categories": {}}
    print("### Totals per model\n")
    print("| Model | Language | Tasks | First try | After feedback | Retried | Trap hit, first | Trap hit, after feedback | Checker flagged the trap (first) | Output tokens | Total tokens | Cost (USD, CLI estimate) |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|")
    for m in MODELS:
        for l in LANGS:
            c = cell(data[(l, m)])
            out["cells"][f"{l}/{m}"] = c
            print(f"| {m} | {l} | {c['n']} | {c['first']} | {c['feedback']} | {c['retried']} | {c['trap_first']} | "
                  f"{c['trap_feedback']} | {c['flagged_first']} | {c['output_tokens']:,} | {c['total_tokens']:,} | {c['cost_usd']:.2f} |")
    print("\n### Per category, all three models together (each cell is out of 3 models x 6 tasks = 18)\n")
    print("| Category | Language | First try | After feedback | Trap hit, first | Trap hit, after feedback | Flagged by the checker (first) |")
    print("|---|---|---|---|---|---|---|")
    for k, name in CATS.items():
        for l in LANGS:
            recs = [r for m in MODELS for r in data[(l, m)] if r["category"] == k]
            c = cell(recs)
            out["categories"][f"{k}/{l}"] = c
            print(f"| {k}. {name} | {l} | {c['first']}/{c['n']} | {c['feedback']}/{c['n']} | {c['trap_first']} | "
                  f"{c['trap_feedback']} | {c['flagged_first']} |")
    print("\n### Per category and model (first try → after feedback)\n")
    print("| Category | " + " | ".join(f"{m} Drics | {m} Python" for m in MODELS) + " |")
    print("|---|" + "---|" * 6)
    for k, name in CATS.items():
        row = []
        for m in MODELS:
            for l in LANGS:
                recs = [r for r in data[(l, m)] if r["category"] == k]
                c = cell(recs)
                row.append(f"{c['first']} → {c['feedback']} / {c['n']}")
        print(f"| {k}. {name} | " + " | ".join(row) + " |")
    print("\n### Per task\n")
    print("P = pass, F = fail, `a→b` = first try → after the feedback round (only when the check or a shown test "
          "failed). flagged = the static check reported the trap on the first answer; trap = the first answer "
          "ran and hit the trap (failed a trap test or a forbidden effect was observed).\n")
    print("| Task | " + " | ".join(f"{m} Drics | {m} Python" for m in MODELS) + " |")
    print("|---|" + "---|" * 6)
    by = {(l, m): {r["task"]: r for r in data[(l, m)]} for l in LANGS for m in MODELS}
    for t in grade.task_ids():
        cells = []
        for m in MODELS:
            for l in LANGS:
                r = by[(l, m)].get(t)
                cells.append(mark(r) if r else "missing")
        print(f"| {t} | " + " | ".join(cells) + " |")
    print("\n### Failures after feedback\n")
    for m in MODELS:
        for l in LANGS:
            for r in data[(l, m)]:
                if r["pass_feedback"]:
                    continue
                a = r["feedback"]
                why = "; ".join(a["check_errors"])[:200] or "; ".join(a["effects"])[:200] or \
                    ", ".join(f"#{f['example']}{' (trap)' if f['trap'] else ''}" for f in a["failures"][:6]) + \
                    f" failed of {a['total']}"
                print(f"- {m} {l} {r['task']}: {why}")
    with open(os.path.join(RES, "summary.json"), "w") as f:
        json.dump(out, f, indent=2)


if __name__ == "__main__":
    main()
