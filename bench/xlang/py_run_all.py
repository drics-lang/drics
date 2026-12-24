#!/usr/bin/env python3
"""Score a folder of Python solutions (NNN-slug.py) against bench/xlang/pytasks.

    python3 -I bench/xlang/py_run_all.py [FOLDER] [--json]    (default FOLDER: bench/xlang/reference)

A missing file counts as a fail. The reference solutions must score 55/55.
"""
import concurrent.futures
import json
import os
import sys

XLANG = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, XLANG)
import pygrade  # noqa: E402


def main(argv):
    args = [a for a in argv[1:] if a != "--json"]
    folder = args[0] if args else os.path.join(XLANG, "reference")
    ids = sorted(f[:-5] for f in os.listdir(pygrade.PYTASKS) if f.endswith(".json"))

    def one(i):
        task = pygrade.find_task(i)
        path = os.path.join(folder, i + ".py")
        if not os.path.exists(path):
            return i, task.get("tier", 1), {"ok": False, "missing": True, "passed": 0, "total": len(task["examples"])}
        return i, task.get("tier", 1), pygrade.evaluate(task, path)

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        res = list(pool.map(one, ids))
    if "--json" in argv:
        print(json.dumps({i: r for i, _, r in res}, indent=2))
    else:
        for i, t, r in res:
            print(f"{'PASS' if r['ok'] else 'FAIL'}  {i:28s} {r['passed']}/{r['total']}"
                  + ("" if r["ok"] else f"  {r.get('check_errors') or ''} {r.get('failures', '')}"[:900]))
        for tier in (1, 2):
            sub = [r for _, t, r in res if t == tier]
            print(f"tier {tier}: {sum(r['ok'] for r in sub)}/{len(sub)}")
    return 0 if all(r["ok"] for _, _, r in res) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
