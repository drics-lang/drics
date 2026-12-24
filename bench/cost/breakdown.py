#!/usr/bin/env python3
"""Part A: where Run 8's tokens and dollars go, per model and language. No model calls.

    python3 -I bench/cost/breakdown.py [--guide-tokens 3076]

Reads the Run 8 records (target/multi/results/{drics,rust,ts}/MODEL/records, and Python's
bench/xlang/results/python/MODEL/records) and splits every call's usage into:
  prompt = input + cache_creation + cache_read (the guide's share is GUIDE_TOKENS per Drics call,
           measured with bench/cost/measure_text.py; the rest is task text plus the CLI's own wrapper),
  output = thinking + visible answer,
  retries = everything spent in the second (feedback) call.
Prices are per million tokens and were recovered by an exact least-squares fit of the CLI's
cost_usd against the usage fields of all 662 Run 8 calls (max residual < 1e-16 USD):
input, 1-hour cache write (2x input), cache read (0.1x input, from the one cached call), output.
Three costs are given:
  cli      = what the CLI charged (every prompt written to the 1-hour cache, almost never read),
  nocache  = the same tokens with every prompt token at the plain input price,
  sysguide = the guide in the system prompt so it is read from cache (0.1x) on every call after the
             first; the rest of the prompt as the CLI charged it.
Writes target/cost/breakdown.json and prints Markdown tables.
"""
import glob
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PRICE = {  # USD per token: input, cache write (1h), cache read, output
    "haiku": (0.1e-6, 0.2e-6, 0.01e-6, 0.5e-6),
    "sonnet": (2e-6, 4e-6, 0.2e-6, 10e-6),
    "opus": (4e-6, 8e-6, 0.4e-6, 20e-6),
}
DIRS = {
    "drics": "target/multi/results/drics/{m}/records",
    "python": "bench/xlang/results/python/{m}/records",
    "rust": "target/multi/results/rust/{m}/records",
    "ts": "target/multi/results/ts/{m}/records",
}


def records(lang, m, root=REPO, dirs=DIRS):
    return [json.load(open(f)) for f in sorted(glob.glob(os.path.join(root, dirs[lang].format(m=m), "*.json")))]


def tally(recs, m, guide_tokens):
    pi, pw, pr, po = PRICE[m]
    t = dict(calls=0, retries=0, prompt=0, guide=0, uncached_in=0, cache_write=0, cache_read=0,
             thinking=0, visible=0, retry_tokens=0, retry_output=0, total=0,
             cost_cli=0.0, cost_nocache=0.0, cost_sysguide=0.0, pass_first=0, pass_feedback=0)
    first = True
    for r in recs:
        t["pass_first"] += r["pass_first"]
        t["pass_feedback"] += r["pass_feedback"]
        for k in ("usage1", "usage2"):
            if k not in r:
                continue
            u = r[k]
            prompt = u["input_tokens"] + u["cache_creation_input_tokens"] + u["cache_read_input_tokens"]
            t["calls"] += 1
            t["prompt"] += prompt
            t["guide"] += guide_tokens
            t["uncached_in"] += u["input_tokens"]
            t["cache_write"] += u["cache_creation_input_tokens"]
            t["cache_read"] += u["cache_read_input_tokens"]
            t["thinking"] += u["thinking_tokens"]
            t["visible"] += u["output_tokens"] - u["thinking_tokens"]
            t["total"] += prompt + u["output_tokens"]
            cli = (u["input_tokens"] * pi + u["cache_creation_input_tokens"] * pw
                   + u["cache_read_input_tokens"] * pr + u["output_tokens"] * po)
            t["cost_cli"] += cli
            t["cost_nocache"] += prompt * pi + u["output_tokens"] * po
            if guide_tokens:
                # guide part read at 0.1x (written at 2x on the first call only); the rest as charged
                rest = cli - guide_tokens * pw if u["cache_read_input_tokens"] == 0 else cli
                t["cost_sysguide"] += rest + guide_tokens * (pw if first else pr)
                first = False
            else:
                t["cost_sysguide"] += cli
            if k == "usage2":
                t["retries"] += 1
                t["retry_tokens"] += prompt + u["output_tokens"]
                t["retry_output"] += u["output_tokens"]
    t["task_prompt"] = t["prompt"] - t["guide"]
    return t


def main(argv):
    g = 3076
    if "--guide-tokens" in argv:
        g = int(argv[argv.index("--guide-tokens") + 1])
    out = {}
    for m in PRICE:
        for lang in DIRS:
            out[f"{m}/{lang}"] = tally(records(lang, m), m, g if lang == "drics" else 0)
    os.makedirs(os.path.join(REPO, "target", "cost"), exist_ok=True)
    json.dump(out, open(os.path.join(REPO, "target", "cost", "breakdown.json"), "w"), indent=2)

    print("| Model | Language | Calls | Prompt: guide | Prompt: task + CLI | Cache write | Cache read | "
          "Thinking | Visible answer | Retry calls (tokens) | Total | / Python |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|")
    for m in PRICE:
        py = out[f"{m}/python"]["total"]
        for lang in DIRS:
            t = out[f"{m}/{lang}"]
            print(f"| {m} | {lang} | {t['calls']} | {t['guide']:,} | {t['task_prompt']:,} | {t['cache_write']:,} | "
                  f"{t['cache_read']:,} | {t['thinking']:,} | {t['visible']:,} | {t['retries']} ({t['retry_tokens']:,}) | "
                  f"{t['total']:,} | {t['total'] / py:.2f} |")
    print()
    print("| Model | Language | Cost as charged (CLI) | / Python | Cost, no caching | / Python | "
          "Cost, guide in system prompt (cached) | / Python (as charged) |")
    print("|---|---|---|---|---|---|---|---|")
    for m in PRICE:
        p = out[f"{m}/python"]
        for lang in DIRS:
            t = out[f"{m}/{lang}"]
            print(f"| {m} | {lang} | {t['cost_cli']:.4f} | {t['cost_cli'] / p['cost_cli']:.2f} | "
                  f"{t['cost_nocache']:.4f} | {t['cost_nocache'] / p['cost_nocache']:.2f} | "
                  f"{t['cost_sysguide']:.4f} | {t['cost_sysguide'] / p['cost_cli']:.2f} |")
    print()
    print("Gap Drics - Python, by source (tokens; share of the gap):")
    print("| Model | Gap | Guide | Task prompt + CLI | Thinking | Visible answer | of which retry calls |")
    print("|---|---|---|---|---|---|---|")
    for m in PRICE:
        d, p = out[f"{m}/drics"], out[f"{m}/python"]
        gap = d["total"] - p["total"]
        parts = [d["guide"], d["task_prompt"] - p["task_prompt"], d["thinking"] - p["thinking"],
                 d["visible"] - p["visible"]]
        print(f"| {m} | {gap:,} | " + " | ".join(f"{x:,} ({x / gap:.0%})" for x in parts)
              + f" | {d['retry_tokens'] - p['retry_tokens']:,} ({(d['retry_tokens'] - p['retry_tokens']) / gap:.0%}) |")
    print()
    print("Cost gap Drics - Python as charged, by source (USD; share):")
    print("| Model | Gap | Guide (write 2x) | Task prompt + CLI | Thinking | Visible answer |")
    print("|---|---|---|---|---|---|")
    for m in PRICE:
        pi, pw, pr, po = PRICE[m]
        d, p = out[f"{m}/drics"], out[f"{m}/python"]
        gap = d["cost_cli"] - p["cost_cli"]
        guide = d["guide"] * pw - (d["cache_read"] * (pw - pr))  # the one cached call read part of it
        prompt_d = d["cache_write"] * pw + d["cache_read"] * pr + d["uncached_in"] * pi
        prompt_p = p["cache_write"] * pw + p["cache_read"] * pr + p["uncached_in"] * pi
        task = (prompt_d - guide) - prompt_p
        th = (d["thinking"] - p["thinking"]) * po
        vis = (d["visible"] - p["visible"]) * po
        print(f"| {m} | {gap:.4f} | " + " | ".join(f"{x:.4f} ({x / gap:.0%})" for x in (guide, task, th, vis)) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
