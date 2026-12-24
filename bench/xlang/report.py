#!/usr/bin/env python3
"""Summarize bench/xlang/results/{drics,python}/MODEL/records into tables (Markdown) and JSON.

    python3 -I bench/xlang/report.py            prints Markdown, writes results/summary.json
"""
import json
import os
import statistics

XLANG = os.path.dirname(os.path.abspath(__file__))
RES = os.path.join(XLANG, "results")
MODELS = ["haiku", "sonnet", "opus"]
LANGS = ["drics", "python"]


def load(lang, model):
    d = os.path.join(RES, lang, model, "records")
    if not os.path.isdir(d):
        return []
    return [json.load(open(os.path.join(d, f))) for f in sorted(os.listdir(d)) if f.endswith(".json")]


def med(xs):
    return int(statistics.median(xs)) if xs else None


def cell(recs):
    n = len(recs)
    return {
        "n": n,
        "first": sum(r["pass_first"] for r in recs),
        "feedback": sum(r["pass_feedback"] for r in recs),
        "retried": sum(r["retried"] for r in recs),
        "median_output_first": med([r["usage1"]["output_tokens"] for r in recs]),
        "median_thinking_first": med([r["usage1"].get("thinking_tokens", 0) for r in recs]),
        "median_output_to_pass": med([r["tokens_to_pass"]["output"] for r in recs if r["tokens_to_pass"]]),
        "median_total_to_pass": med([r["tokens_to_pass"]["total"] for r in recs if r["tokens_to_pass"]]),
        "sum_output_all_calls": sum(r["usage1"]["output_tokens"] + (r.get("usage2") or {}).get("output_tokens", 0)
                                    for r in recs),
        "sum_total_all_calls": sum(r["usage1"]["total_tokens"] + (r.get("usage2") or {}).get("total_tokens", 0)
                                   for r in recs),
        "median_prompt_tokens": med([r["usage1"]["total_tokens"] - r["usage1"]["output_tokens"] for r in recs]),
        "cost_usd": round(sum((r["usage1"].get("cost_usd") or 0) + ((r.get("usage2") or {}).get("cost_usd") or 0)
                              for r in recs), 4),
    }


def reason(a):
    if a["check_errors"]:
        return "; ".join(e.splitlines()[-1] if e.startswith("importing") else e for e in a["check_errors"])[:220]
    fs = a.get("failures") or []
    return f"wrong output on {len(fs)} of {a['total']} examples (e.g. example {fs[0]['example']})" if fs else "?"


def main():
    out = {}
    lines = ["| Model | Language | Tier | First try | After feedback | Retried | Median output tokens, first answer | Median output tokens to pass | Median total tokens to pass |",
             "|---|---|---|---|---|---|---|---|---|"]
    for m in MODELS:
        for lang in LANGS:
            recs = load(lang, m)
            if not recs:
                continue
            for tier, sub in (("1", [r for r in recs if r["tier"] == 1]), ("2", [r for r in recs if r["tier"] == 2]),
                              ("all", recs)):
                c = cell(sub)
                out[f"{m}/{lang}/tier {tier}"] = c
                lines.append(f"| {m} | {lang} | {tier} | {c['first']}/{c['n']} | {c['feedback']}/{c['n']} | {c['retried']} | "
                             f"{c['median_output_first']} | {c['median_output_to_pass']} | {c['median_total_to_pass']} |")
    print("\n".join(lines))
    print()
    print("| Model | Language | Output tokens, all calls | Total tokens, all calls | Median prompt tokens | Cost (USD, CLI estimate) |")
    print("|---|---|---|---|---|---|")
    for m in MODELS:
        for lang in LANGS:
            c = out.get(f"{m}/{lang}/tier all")
            if c:
                print(f"| {m} | {lang} | {c['sum_output_all_calls']} | {c['sum_total_all_calls']} | "
                      f"{c['median_prompt_tokens']} | {c['cost_usd']} |")
    print()
    print("| Model | Language | Median thinking tokens, first answer | Median answer size (chars), first answer |")
    print("|---|---|---|---|")
    for m in MODELS:
        for lang in LANGS:
            recs = load(lang, m)
            if recs:
                ext = ".drc" if lang == "drics" else ".py"
                sizes = [os.path.getsize(os.path.join(RES, lang, m, "attempt1", r["task"] + ext)) for r in recs]
                print(f"| {m} | {lang} | {med([r['usage1'].get('thinking_tokens', 0) for r in recs])} | {med(sizes)} |")
    print()
    fails = {}
    for m in MODELS:
        for lang in LANGS:
            for r in load(lang, m):
                if not r["pass_first"] or not r["pass_feedback"]:
                    fails.setdefault(lang, []).append(
                        f"- {m}, {r['task']}: first try: {'pass' if r['pass_first'] else reason(r['attempt1'])}"
                        f" -> after feedback: {'pass' if r['pass_feedback'] else ('not retried; ' if not r['retried'] else '') + reason(r['feedback'])}")
    for lang in LANGS:
        print(f"### {lang} failures\n")
        print("\n".join(fails.get(lang, ["- none"])))
        print()
    ids = {}
    for m in MODELS:
        for lang in LANGS:
            for r in load(lang, m):
                ids.setdefault(m, set()).update(r["model_ids"])
    out["model_ids"] = {m: sorted(v) for m, v in ids.items()}
    with open(os.path.join(RES, "summary.json"), "w") as f:
        json.dump(out, f, indent=2)


if __name__ == "__main__":
    main()
