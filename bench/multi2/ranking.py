#!/usr/bin/env python3
"""The overall ranking of a multi-language DricsBench run, as Markdown, so languages are easy to compare.

    python3 -I bench/multi2/ranking.py [RESULTS]        default RESULTS: target/run13/results

RESULTS holds LANG/MODEL/records/*.json (bench/multi2/run_multi2.py). For each language, over every
model in the folder and every task with a record:

  first       answers that pass all hidden tests on the first try (pass@1, gate G0's number)
  retry       answers that pass after the one retry with the static check's message
  vs Go       first-try passes as a share of Go's (PRODUCTION.md 8: "within 10% of Go")
  cost        the CLI's cost estimate (cost_usd of every call, summed), and as a multiple of Python's

Languages are ranked by passes after the retry, then first-try passes, then cost (lower is better).
A per-model table follows. Only models present for every language are counted, so a partial run
compares like with like. Only the Python standard library is used.
"""
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
NAMES = {"drics": "Drics", "python": "Python", "rust": "Rust", "ts": "TypeScript", "go": "Go"}
MODELS = ["haiku", "sonnet", "opus"]


def load(root):
    """{lang: {model: [record, ...]}} for every folder with records."""
    out = {}
    for lang in sorted(os.listdir(root)):
        for model in sorted(os.listdir(os.path.join(root, lang))):
            d = os.path.join(root, lang, model, "records")
            if os.path.isdir(d):
                out.setdefault(lang, {})[model] = [
                    json.load(open(os.path.join(d, f))) for f in sorted(os.listdir(d))]
    return out


def cost(r):
    return sum((r.get(k) or {}).get("cost_usd") or 0 for k in ("usage1", "usage2"))


def stats(recs):
    return {"tasks": len(recs), "first": sum(r["pass_first"] for r in recs),
            "retry": sum(r["pass_feedback"] for r in recs), "cost": sum(cost(r) for r in recs)}


def main(argv):
    root = argv[1] if len(argv) > 1 else os.path.join(REPO, "target", "run13", "results")
    data = load(root)
    langs = [l for l in NAMES if l in data]
    models = [m for m in MODELS if all(m in data[l] and len(data[l][m]) for l in langs)]
    if not langs or not models:
        print("no model has records for every language yet")
        return 1
    total = {l: stats([r for m in models for r in data[l][m]]) for l in langs}
    py = total.get("python", {}).get("cost") or None
    go = total.get("go", {}).get("first") or None
    order = sorted(langs, key=lambda l: (-total[l]["retry"], -total[l]["first"], total[l]["cost"]))
    print(f"### Overall ranking ({', '.join(models)}; {total[langs[0]]['tasks']} answers per language)\n")
    print("| Rank | Language | First try | After one retry | First try vs Go | Cost (CLI estimate) | Cost vs Python |")
    print("|---|---|---|---|---|---|---|")
    for i, l in enumerate(order, 1):
        t = total[l]
        n = t["tasks"]
        vs_go = f"{100 * t['first'] / go:.1f}%" if go else "n/a"
        vs_py = f"{t['cost'] / py:.2f}×" if py else "n/a"
        name = f"**{NAMES[l]}**" if l == "drics" else NAMES[l]
        print(f"| {i} | {name} | {t['first']}/{n} ({100 * t['first'] / n:.1f}%) "
              f"| {t['retry']}/{n} ({100 * t['retry'] / n:.1f}%) | {vs_go} | ${t['cost']:.2f} | {vs_py} |")
    print("\n### By model\n")
    print("| Language | " + " | ".join(f"{m}: first / retry" for m in models) + " |")
    print("|---|" + "---|" * len(models))
    for l in order:
        cells = []
        for m in models:
            s = stats(data[l][m])
            cells.append(f"{s['first']} / {s['retry']} of {s['tasks']}")
        print(f"| {NAMES[l]} | " + " | ".join(cells) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
