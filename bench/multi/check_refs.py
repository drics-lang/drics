#!/usr/bin/env python3
"""Grade the reference solutions: python3 -I bench/multi/check_refs.py rust|ts|go [FIRST-LAST] [--jobs 8]

Every reference (reference/rs/NNN-slug.rs, reference/ts/NNN-slug.ts, reference/go/NNN-slug.go) must pass;
a missing one fails. Go was added with the 200-task extension; the tier split now reads each task's tier."""
import concurrent.futures
import json
import os
import sys

MULTI = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, MULTI)
import grade_rs  # noqa: E402
import grade_ts  # noqa: E402
import grade_go  # noqa: E402


def main(argv):
    args = argv[1:]
    jobs = 8
    if "--jobs" in args:
        i = args.index("--jobs")
        jobs = int(args[i + 1])
        del args[i:i + 2]
    lang = args[0]
    lo, hi = (int(x) for x in args[1].split("-")) if len(args) > 1 else (1, 55)
    g, folder, ext = {"rust": (grade_rs, "rs", ".rs"), "ts": (grade_ts, "ts", ".ts"),
                      "go": (grade_go, "go", ".go")}[lang]
    tdir = os.path.join(MULTI, {"rust": "rstasks", "ts": "tstasks", "go": "gotasks"}[lang])
    ids = sorted(f[:-5] for f in os.listdir(tdir) if f.endswith(".json") and lo <= int(f[:3]) <= hi)

    def one(tid):
        path = os.path.join(MULTI, "reference", folder, tid + ext)
        if not os.path.exists(path):
            return tid, {"ok": False, "check_errors": ["missing reference"], "passed": 0, "total": 0, "tier": 1}
        task = g.find_task(tid)
        r = g.evaluate(task, path)
        r["tier"] = task.get("tier", 1)
        return tid, r

    ok = 0
    t1 = t2 = 0
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for tid, r in sorted(pool.map(one, ids)):
            ok += r["ok"]
            if r["ok"]:
                if r.get("tier", 1) == 1:
                    t1 += 1
                else:
                    t2 += 1
            print(f"{'PASS' if r['ok'] else 'FAIL'}  {tid:28s} {r['passed']}/{r['total']}")
            if not r["ok"]:
                print("    " + json.dumps({k: r.get(k) for k in ("check_errors", "failures", "stderr")})[:1500])
    print(f"{lang}: {ok}/{len(ids)} references pass (tier 1: {t1}, tier 2: {t2})")
    return 0 if ok == len(ids) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
