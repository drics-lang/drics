#!/usr/bin/env python3
"""Part C report: the guide experiments against Run 8 Drics and Python (bench/xlang run 4).

    python3 -I bench/cost/report.py

Reads target/cost/results/VARIANT/drics/MODEL/records and the Run 8 records through
bench/cost/breakdown.py, prints a Markdown table and writes target/cost/experiments.json.
Cost is the CLI's own cost_usd, summed over all calls (it matches the fitted prices exactly).
"""
import glob
import json
import os
import re
import statistics
import sys

COST = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(COST))
sys.dont_write_bytecode = True
sys.path.insert(0, COST)
import breakdown as B  # noqa: E402

RUNS = {
    "Run 8 (guide in user message)": ("drics", B.DIRS["drics"], 3076),
    "C1 rerun: full guide, user message": ("drics", "target/cost/results/user-drics-for-models-0.8.1/drics/{m}/records", 3076),
    "C3: full guide, system prompt": ("drics", "target/cost/results/system-drics-for-models-0.8.1/drics/{m}/records", 3076),
    "C2: short guide v1, system prompt": ("drics", "target/cost/results/system-drics-short/drics/{m}/records", 1640),
    "C2: short guide v2, system prompt": ("drics", "target/cost/results/system-drics-short-v2/drics/{m}/records", 1680),
    "Python (run 4)": ("python", B.DIRS["python"], 0),
}


def tests_in(folder, ext):
    n = 0
    for f in glob.glob(os.path.join(folder, "*" + ext)):
        t = open(f, encoding="utf-8").read()
        n += bool(re.search(r"(?m)^test\s+\"", t) if ext == ".drc" else "__main__" in t)
    return n


def main():
    out = {}
    print("| Model | Run | First try | After feedback | Retries | Total tokens | Cache write | Cache read | "
          "Output (thinking) | Median thinking, 1st answer | Answers with own tests | Cost USD (CLI) | Cost / Python |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for m in ("haiku", "sonnet"):
        rows = {}
        for name, (lang, d, g) in RUNS.items():
            recs = B.records(lang, m, dirs={lang: d})
            if len(recs) != 55:
                continue
            t = B.tally(recs, m, 0)
            t["cost_cli_reported"] = sum(r["usage1"]["cost_usd"] + (r["usage2"]["cost_usd"] if "usage2" in r else 0)
                                         for r in recs)
            t["median_thinking1"] = statistics.median(r["usage1"]["thinking_tokens"] for r in recs)
            t["median_output1"] = statistics.median(r["usage1"]["output_tokens"] for r in recs)
            folder = os.path.join(REPO, os.path.dirname(d.format(m=m)), "feedback")
            t["with_tests"] = tests_in(folder, ".drc" if lang == "drics" else ".py")
            t["failed_first"] = [r["task"] for r in recs if not r["pass_first"]]
            t["failed_feedback"] = [r["task"] for r in recs if not r["pass_feedback"]]
            rows[name] = t
        py = rows["Python (run 4)"]["cost_cli_reported"]
        for name, t in rows.items():
            print(f"| {m} | {name} | {t['pass_first']}/55 | {t['pass_feedback']}/55 | {t['retries']} | {t['total']:,} | "
                  f"{t['cache_write']:,} | {t['cache_read']:,} | {t['thinking'] + t['visible']:,} ({t['thinking']:,}) | "
                  f"{t['median_thinking1']:,.0f} | {t['with_tests']} | {t['cost_cli_reported']:.4f} | "
                  f"{t['cost_cli_reported'] / py:.2f} |")
        out[m] = rows
    json.dump(out, open(os.path.join(REPO, "target", "cost", "experiments.json"), "w"), indent=2)
    for m, rows in out.items():
        for name, t in rows.items():
            if t["failed_first"] or t["failed_feedback"]:
                print(m, name, "failed first:", t["failed_first"], "after feedback:", t["failed_feedback"])
    return 0


if __name__ == "__main__":
    sys.exit(main())
