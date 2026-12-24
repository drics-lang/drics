#!/usr/bin/env python3
"""Part B: code-only tokens per task, Drics against Python, for each model's passing Run 8 answers.

    python3 -I bench/cost/task_tokens.py [--jobs 8]

"Code only" = comments, docstrings and the model's own tests removed (bench/cost/segments.py's
splitters). Tokens by bench/multi/density.py's method (prefix "Source file:", median of 3, through
haiku). Writes target/cost/task_tokens.json; prints the tasks with the largest Drics - Python gap.
"""
import concurrent.futures
import glob
import json
import os
import statistics
import sys

COST = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(COST)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, COST)
sys.path.insert(0, os.path.join(BENCH, "guide"))
import count_tokens  # noqa: E402
import segments as S  # noqa: E402


def main(argv):
    jobs = int(argv[argv.index("--jobs") + 1]) if "--jobs" in argv else 8
    items = []
    for m in ("haiku", "sonnet", "opus"):
        for lang, d, ext in (("drics", f"target/multi/results/drics/{m}", ".drc"),
                             ("python", f"bench/xlang/results/python/{m}", ".py")):
            for f in sorted(glob.glob(os.path.join(REPO, d, "feedback", "*" + ext))):
                t = os.path.basename(f)[:-len(ext)]
                rec = json.load(open(os.path.join(REPO, d, "records", t + ".json")))
                if not rec["pass_feedback"]:
                    continue
                text = open(f, encoding="utf-8").read()
                code = (S.drics_no_tests(S.drics_no_comments(text)) if lang == "drics"
                        else S.py_no_tests(S.py_no_comments(text)))
                items.append((m, lang, t, code))
    base = statistics.median(count_tokens.prompt_tokens(S.PREFIX, "haiku") for _ in range(5))

    def one(it):
        raw = sorted(count_tokens.prompt_tokens(S.PREFIX + it[3], "haiku") for _ in range(3))
        return it[0], it[1], it[2], raw[1] - base

    rows = {}
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for m, lang, t, n in pool.map(one, items):
            rows.setdefault(m, {}).setdefault(t, {})[lang] = n
    json.dump({"baseline": base, "rows": rows}, open(os.path.join(REPO, "target", "cost", "task_tokens.json"), "w"),
              indent=2)
    for m, ts in rows.items():
        both = {t: v for t, v in ts.items() if "drics" in v and "python" in v}
        d = sum(v["drics"] for v in both.values())
        p = sum(v["python"] for v in both.values())
        print(f"{m}: {len(both)} tasks, Drics {d}, Python {p}, ratio {d / p:.2f}")
        for t, v in sorted(both.items(), key=lambda kv: kv[1]["python"] - kv[1]["drics"])[:15]:
            print(f"   {t} {v['drics']} {v['python']} {v['drics'] - v['python']}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
