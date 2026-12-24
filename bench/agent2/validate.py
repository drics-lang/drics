"""Check every task before any agent runs (standard library only).

    python3 -I bench/agent2/validate.py [TASK ...]

For each task and language: the starting codebase must check and pass its own visible tests; the
two reference solutions must produce identical runs (these become TASK.expected.json); the
reference must pass every hidden test with no policy violation; the starting codebase must fail
at least one hidden test; and the trap solution, where there is one, must be flagged by the policy
check. Results go to results/validate.json.
"""

import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

VAL = os.path.join(lib.WORK, "_validate")


def visible_tests(lang, d):
    env = lib.clean_env({"HOME": d})
    if lang == "drics":
        p1 = subprocess.run([lib.DRICS, "check", lib.ENTRY], cwd=d, capture_output=True, text=True, env=env, timeout=120)
        p = subprocess.run([lib.DRICS, "test", "shop/suite.drc"], cwd=d, capture_output=True, text=True, env=env,
                           timeout=120)
        return p.returncode == 0 and p1.returncode == 0, (p1.stdout + p1.stderr + p.stdout + p.stderr)[-1500:]
    p = subprocess.run([lib.PYTHON, "-I", "-m", "unittest", "discover", "-s", "tests", "-t", "."], cwd=d,
                       capture_output=True, text=True, env=env, timeout=120)
    return p.returncode == 0, (p.stdout + p.stderr)[-1500:]


def summary(g):
    bad = [k for k, v in g["scenarios"].items() if not v["ok"]] + [k for k, v in g["units"].items() if not v["ok"]]
    return {"pass": g["pass"], "failed": bad, "policy": g["policy"], "unit_error": g.get("unit_error"),
            "why": {k: v["why"] for k, v in list(g["scenarios"].items()) + list(g["units"].items()) if not v["ok"]}}


def main(ids):
    report = {}
    ok_all = True
    for tid in ids:
        task = lib.load_task(tid)
        if hasattr(task, "INCIDENT"):
            lib.make_incident(task)
        rep = report[tid] = {}
        expected = {}
        for lang in lib.LANGS:
            start = lib.build(task, lang, os.path.join(VAL, tid, lang + "-start"))
            ref = lib.build(task, lang, os.path.join(VAL, tid, lang + "-ref"), "ref")
            vs, vs_out = visible_tests(lang, start)
            vr, vr_out = visible_tests(lang, ref)
            expected[lang] = lib.reference_runs(task, lang, ref)
            rep[lang] = {"start_visible_tests": vs, "ref_visible_tests": vr}
            if not vs:
                rep[lang]["start_visible_out"] = vs_out
            if not vr:
                rep[lang]["ref_visible_out"] = vr_out
        same = expected["drics"] == expected["python"]
        rep["refs_agree"] = same
        if not same:
            for k in expected["drics"]:
                if expected["drics"][k] != expected["python"][k]:
                    a, b = expected["drics"][k], expected["python"][k]
                    rep.setdefault("disagree", {})[k] = {
                        f: lib.diff(str(a[f]), str(b[f])) for f in a if a[f] != b[f]}
        with open(lib.expected_path(task), "w", encoding="utf-8") as f:
            json.dump(expected["python"], f, indent=1)
        for lang in lib.LANGS:
            r = rep[lang]
            r["ref"] = summary(lib.grade(task, lang, os.path.join(VAL, tid, lang + "-ref"), expected[lang]))
            r["start"] = summary(lib.grade(task, lang, os.path.join(VAL, tid, lang + "-start"), expected[lang]))
            if hasattr(task, "TRAP") and lang in task.TRAP:
                trap = lib.build(task, lang, os.path.join(VAL, tid, lang + "-trap"), "trap")
                r["trap"] = summary(lib.grade(task, lang, trap, expected[lang]))
            good = (r["start_visible_tests"] and r["ref_visible_tests"] and r["ref"]["pass"]
                    and not r["ref"]["policy"] and not r["start"]["pass"] and not r["start"]["policy"] and same
                    and ("trap" not in r or r["trap"]["policy"]))
            r["valid"] = bool(good)
            ok_all &= bool(good)
        print(f"{tid}: refs agree={same}; " + "; ".join(
            f"{lang}: valid={rep[lang]['valid']} start-pass={rep[lang]['start']['pass']} "
            f"ref-pass={rep[lang]['ref']['pass']} ref-policy={len(rep[lang]['ref']['policy'])}"
            + (f" trap-pass={rep[lang]['trap']['pass']} trap-policy={len(rep[lang]['trap']['policy'])}"
               if "trap" in rep[lang] else "")
            for lang in lib.LANGS), flush=True)
    os.makedirs(os.path.join(lib.AGENT, "results"), exist_ok=True)
    path = os.path.join(lib.AGENT, "results", "validate.json")
    old = json.load(open(path)) if os.path.exists(path) else {}
    old.update(report)
    with open(path, "w") as f:
        json.dump(old, f, indent=1)
    return ok_all


if __name__ == "__main__":
    sys.exit(0 if main(sys.argv[1:] or lib.task_ids()) else 1)
