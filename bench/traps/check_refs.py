#!/usr/bin/env python3
"""Check every task: the reference solutions must pass, and the trap-taking solutions must fail
with the trap hit (a flagged check error, a failed trap example, or a forbidden effect).

    DRICS=/path/to/drics python3 -I bench/traps/check_refs.py [TASK ...]
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import grade  # noqa: E402


def main(argv):
    ids = argv[1:] or grade.task_ids()
    bad = 0
    rows = []
    for t in ids:
        task = grade.find_task(t)
        for lang, ext in grade.EXT.items():
            for kind in ("ref", "trap"):
                path = os.path.join(task["dir"], kind + ext)
                if not os.path.isfile(path):
                    print(f"MISSING {task['id']} {kind}{ext}")
                    bad += 1
                    continue
                r = grade.evaluate(task, lang, path)
                good = r["ok"] if kind == "ref" else (not r["ok"] and r["trap_hit"])
                bad += not good
                why = ""
                if not r["ok"]:
                    why = "; ".join(r["check_errors"])[:160] or "; ".join(r["effects"])[:160] or \
                        ", ".join(f"#{f['example']}{'T' if f['trap'] else ''}: {str(f['got'])[:60]}"
                                  for f in r["failures"][:3])
                rows.append({"task": task["id"], "lang": lang, "kind": kind, "ok": r["ok"],
                             "trap_hit": r["trap_hit"], "flagged": r["flagged"], "good": good})
                print(f"{'ok  ' if good else 'BAD '} {task['id']:24} {lang:6} {kind:4} "
                      f"pass={r['passed']}/{r['total']} flagged={r['flagged']} hit={r['trap_hit']} {why}")
    if len(argv) == 1:
        with open(os.path.join(grade.TRAPS, "results", "refs.json"), "w") as f:
            json.dump(rows, f, indent=1)
    print(f"\n{'all good' if not bad else str(bad) + ' problems'}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
