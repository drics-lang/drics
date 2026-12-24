#!/usr/bin/env python3
"""DricsBench: score a folder of solutions against every task.

Usage:
    python3 -I bench/run_all.py [SOLUTIONS_DIR] [--tier N] [--drics PATH] [--json]

SOLUTIONS_DIR defaults to bench/reference. A solution for task NNN-slug is the file
NNN-slug.drc in that folder; a missing file counts as a failed task.
--tier N scores only the tasks of tier N (a task without a "tier" field is tier 1).
Exits 0 only if every task passes.
"""

import json
import os
import sys
import time

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import run  # noqa: E402  (bench/run.py)


def main():
    argv = sys.argv[1:]
    as_json = "--json" in argv
    argv = [a for a in argv if a != "--json"]
    tier = None
    if "--tier" in argv:
        k = argv.index("--tier")
        tier = int(argv[k + 1])
        del argv[k:k + 2]
    drics, _, pos = run.parse_cli(argv)
    sol_dir = pos[0] if pos else os.path.join(run.BENCH, "reference")
    drics = os.path.abspath(drics)

    results = []
    for name in sorted(os.listdir(run.TASKS)):
        if not name.endswith(".json"):
            continue
        task = run.find_task(os.path.join(run.TASKS, name))
        if tier is not None and task.get("tier", 1) != tier:
            continue
        sol = os.path.join(sol_dir, task["id"] + ".drc")
        start = time.monotonic()
        if os.path.isfile(sol):
            res = run.evaluate(task, sol, drics)
        else:
            n = len(task["examples"])
            res = {"task": task["id"], "ok": False, "passed": 0, "failed": n, "total": n,
                   "check_errors": ["no solution file"], "failures": []}
        res["difficulty"] = task["difficulty"]
        res["tier"] = task.get("tier", 1)
        res["seconds"] = round(time.monotonic() - start, 2)
        results.append(res)
        if not as_json:
            mark = "PASS" if res["ok"] else "FAIL"
            print(f"{mark}  {task['id']:<24} {task['difficulty']:<7} "
                  f"{res['passed']}/{res['total']} examples  {res['seconds']}s")
            for e in res["check_errors"]:
                print(f"        {e}")

    solved = sum(r["ok"] for r in results)
    by_diff = {}
    for r in results:
        d = by_diff.setdefault(r["difficulty"], [0, 0])
        d[0] += r["ok"]
        d[1] += 1
    summary = {"solved": solved, "total": len(results),
               "pass_rate": round(solved / len(results), 3) if results else 0.0,
               "by_difficulty": {k: f"{v[0]}/{v[1]}" for k, v in sorted(by_diff.items())}}
    by_tier = {}
    for r in results:
        t = by_tier.setdefault(r["tier"], [0, 0])
        t[0] += r["ok"]
        t[1] += 1
    summary["by_tier"] = {f"tier {k}": f"{v[0]}/{v[1]}" for k, v in sorted(by_tier.items())}
    if as_json:
        print(json.dumps({"summary": summary, "results": results}, indent=2))
    else:
        print(f"\nDricsBench: {solved}/{len(results)} tasks passed "
              f"({summary['pass_rate'] * 100:.1f}%)  "
              + "  ".join(f"{k} {v}" for k, v in summary["by_difficulty"].items()))
        print("  ".join(f"{k}: {v}" for k, v in summary["by_tier"].items()))
    return 0 if results and solved == len(results) else 1


if __name__ == "__main__":
    sys.exit(main())
