#!/usr/bin/env python3
"""Run 10 tables, with Run 8 beside them, and the price fit.

    python3 -I bench/multi2/report.py        prints Markdown, writes target/multi2/report.json

Run 10: target/multi2/results/LANG/MODEL/records (bench/multi2/run_multi2.py).
Run 8:  target/multi/results/{drics,rust,ts}/MODEL/records, and Python from
        bench/xlang/results/python/MODEL/records (run 4, which Run 8 reused).

Metrics per model and language, over the 55 tasks:
  first, feedback      pass@1, and pass after the one static-check retry
  median_output_first  median output tokens (thinking included) of the first answer
  tokens_to_green      every token (input, cache write, cache read, output) spent on a task until its
                       first passing answer, summed; a task that never passed adds all it spent
  cache_write/read     cache_creation_input_tokens / cache_read_input_tokens over all calls
  cost                 the CLI's total_cost_usd over all calls
Prices: for each model, an exact least-squares fit of the CLI's cost_usd of every Run 10 call against
its four usage fields (input, cache write, cache read, output), as bench/agent2 and bench/cost did.
Only the Python standard library is used.
"""
import json
import os
import statistics
import sys

MULTI2 = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(MULTI2)
REPO = os.path.dirname(BENCH)
MODELS = ["haiku", "sonnet", "opus"]
LANGS = [("drics", "Drics"), ("python", "Python"), ("rust", "Rust"), ("ts", "TypeScript")]
FIELDS = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"]


def run_dir(run, lang):
    if run == 10:
        return os.path.join(REPO, "target", "multi2", "results", lang)
    if lang == "python":
        return os.path.join(BENCH, "xlang", "results", "python")
    return os.path.join(REPO, "target", "multi", "results", lang)


def load(run, lang, model):
    d = os.path.join(run_dir(run, lang), model, "records")
    if not os.path.isdir(d):
        return []
    return [json.load(open(os.path.join(d, f))) for f in sorted(os.listdir(d)) if f.endswith(".json")]


def calls(r):
    return [r["usage1"]] + ([r["usage2"]] if r.get("usage2") else [])


def cell(recs):
    us = [u for r in recs for u in calls(r)]
    ttg = sum(r["tokens_to_pass"]["total"] if r["tokens_to_pass"] else sum(u["total_tokens"] for u in calls(r))
              for r in recs)
    return {
        "n": len(recs),
        "first": sum(r["pass_first"] for r in recs),
        "feedback": sum(r["pass_feedback"] for r in recs),
        "retried": sum(r["retried"] for r in recs),
        "never_green": sum(1 for r in recs if not r["tokens_to_pass"]),
        "median_output_first": statistics.median(r["usage1"]["output_tokens"] for r in recs),
        "median_thinking_first": statistics.median(r["usage1"].get("thinking_tokens", 0) for r in recs),
        "median_prompt_first": statistics.median(r["usage1"]["total_tokens"] - r["usage1"]["output_tokens"]
                                                 for r in recs),
        "tokens_to_green": ttg,
        "total_tokens": sum(u["total_tokens"] for u in us),
        "input": sum(u["input_tokens"] for u in us),
        "cache_write": sum(u["cache_creation_input_tokens"] for u in us),
        "cache_read": sum(u["cache_read_input_tokens"] for u in us),
        "output": sum(u["output_tokens"] for u in us),
        "thinking": sum(u.get("thinking_tokens", 0) for u in us),
        "cost": sum(u.get("cost_usd") or 0 for u in us),
        "calls": len(us),
        "model_ids": sorted({i for r in recs for i in r["model_ids"]}),
        "cli_retries": sum(r.get("cli_retries1", 0) + r.get("cli_retries2", 0) for r in recs),
        "first_time": min((r["time"] for r in recs), default=None),
        "last_time": max((r["time"] for r in recs), default=None),
    }


def solve(a, b):
    """Gaussian elimination with partial pivoting; a is n x n."""
    n = len(b)
    m = [row[:] + [b[i]] for i, row in enumerate(a)]
    for c in range(n):
        p = max(range(c, n), key=lambda i: abs(m[i][c]))
        m[c], m[p] = m[p], m[c]
        if abs(m[c][c]) < 1e-30:
            return None
        for i in range(n):
            if i != c:
                f = m[i][c] / m[c][c]
                m[i] = [x - f * y for x, y in zip(m[i], m[c])]
    return [m[i][n] / m[i][i] for i in range(n)]


def fit(us):
    xs = [[u[f] for f in FIELDS] for u in us]
    ys = [u.get("cost_usd") or 0 for u in us]
    ata = [[sum(x[i] * x[j] for x in xs) for j in range(4)] for i in range(4)]
    aty = [sum(x[i] * y for x, y in zip(xs, ys)) for i in range(4)]
    p = solve(ata, aty)
    if p is None:
        return None
    res = max(abs(sum(pi * xi for pi, xi in zip(p, x)) - y) for x, y in zip(xs, ys))
    return {"per_million": [round(v * 1e6, 6) for v in p], "max_abs_residual_usd": res, "calls": len(us)}


def f(n):
    return f"{n:,}" if isinstance(n, int) else (f"{n:,.0f}" if n == int(n) else f"{n:,.1f}")


def main(argv):
    out = {"run10": {}, "run8": {}, "prices": {}}
    for run, key in ((10, "run10"), (8, "run8")):
        for m in MODELS:
            for lang, _ in LANGS:
                recs = load(run, lang, m)
                if recs:
                    out[key][f"{m}/{lang}"] = cell(recs)
                    for tier in (1, 2):
                        sub = [r for r in recs if r["tier"] == tier]
                        out[key][f"{m}/{lang}/tier{tier}"] = cell(sub)
    for m in MODELS:
        us = [u for lang, _ in LANGS for r in load(10, lang, m) for u in calls(r)]
        if us:
            out["prices"][m] = fit(us)
    print("Prices fitted to the CLI's cost of every Run 10 call, $ per million tokens "
          "(input / cache write / cache read / output):")
    for m, p in out["prices"].items():
        if p:
            print(f"- {m}: " + " / ".join(f"${v:g}" for v in p["per_million"])
                  + f" ({p['calls']} calls, largest residual ${p['max_abs_residual_usd']:.2e})")
    print()
    print("| Model | Language | Run | First try | After feedback | Retried | Median output tokens, 1st answer |"
          " Median thinking, 1st answer | Median prompt tokens | Tokens to green | Cache write | Cache read |"
          " Output, all calls | Cost (USD) | Cost / Python | Tokens to green / Python |")
    print("|" + "---|" * 16)
    for m in MODELS:
        for lang, label in LANGS:
            for run, key in ((8, "run8"), (10, "run10")):
                c = out[key].get(f"{m}/{lang}")
                py = out[key].get(f"{m}/python")
                if not c:
                    continue
                c["cost_vs_python"] = c["cost"] / py["cost"] if py else None
                c["ttg_vs_python"] = c["tokens_to_green"] / py["tokens_to_green"] if py else None
                ng = f" ({c['never_green']} never green)" if c["never_green"] else ""
                name = label + (" 0.8.1" if lang == "drics" and run == 8 else " 0.9.1" if lang == "drics" else "")
                print(f"| {m} | {name} | {run} | {c['first']}/{c['n']} | {c['feedback']}/{c['n']} | {c['retried']} | "
                      f"{f(c['median_output_first'])} | {f(c['median_thinking_first'])} | {f(c['median_prompt_first'])} | "
                      f"{f(c['tokens_to_green'])}{ng} | {f(c['cache_write'])} | {f(c['cache_read'])} | {f(c['output'])} | "
                      f"{c['cost']:.4f} | {c['cost_vs_python']:.2f} | {c['ttg_vs_python']:.2f} |")
    print()
    print("Totals over the three models (Run 10):")
    print("| Language | First try | After feedback | Retried | Never green | Cost (USD) | Cost / Python |")
    print("|---|---|---|---|---|---|---|")
    tot = {}
    for lang, label in LANGS:
        cs = [out["run10"].get(f"{m}/{lang}") for m in MODELS]
        cs = [c for c in cs if c]
        if not cs:
            continue
        tot[lang] = {k: sum(c[k] for c in cs) for k in ("n", "first", "feedback", "retried", "never_green", "cost")}
    for lang, label in LANGS:
        t = tot.get(lang)
        if t:
            print(f"| {label} | {t['first']}/{t['n']} | {t['feedback']}/{t['n']} | {t['retried']} | {t['never_green']} | "
                  f"{t['cost']:.4f} | {t['cost'] / tot['python']['cost']:.2f} |")
    out["totals10"] = tot
    print()
    print("Run 10 failures (model, language, task: first try -> after feedback):")
    for m in MODELS:
        for lang, label in LANGS:
            for r in load(10, lang, m):
                if not r["pass_first"]:
                    a = r["attempt1"]
                    why = "; ".join(a["check_errors"])[:300] if a["check_errors"] else \
                        f"wrong output on {a['failed']} of {a['total']} examples"
                    fb = r["feedback"]
                    after = "pass" if r["pass_feedback"] else ("fail: " + ("; ".join(fb["check_errors"])[:300]
                                                                         if fb["check_errors"] else
                                                                         f"wrong output on {fb['failed']} of {fb['total']}")
                                                             if r["retried"] else "not retried")
                    print(f"- {m} {label} {r['task']}: {why} -> {after}")
    print()
    print("Run metadata:")
    for m in MODELS:
        for lang, label in LANGS:
            c = out["run10"].get(f"{m}/{lang}")
            if c:
                print(f"- {m} {label}: ids {c['model_ids']}, {c['calls']} calls, CLI retries {c['cli_retries']}, "
                      f"{c['first_time']} .. {c['last_time']}")
    os.makedirs(os.path.join(REPO, "target", "multi2"), exist_ok=True)
    with open(os.path.join(REPO, "target", "multi2", "report.json"), "w") as fh:
        json.dump(out, fh, indent=2)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
