#!/usr/bin/env python3
"""Re-grade the saved answers (attempt1/ and feedback/) of every record with the current grader,
without calling any model. Used once, after the audit-hook fix described in RESULTS.md (renames
inside an allowed folder were wrongly counted as forbidden effects). Whether a feedback round ran
depends only on check errors and shown tests, which the fix does not touch, so the protocol is
unchanged; the script checks that and reports any difference.

    DRICS=/path/to/drics python3 -I bench/traps/rescore.py
"""
import json
import os
import sys

TRAPS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TRAPS)
import grade  # noqa: E402
import run_lang  # noqa: E402


def main():
    changed = 0
    for lang in grade.EXT:
        for model in ("haiku", "sonnet", "opus"):
            base = os.path.join(TRAPS, "results", lang, model)
            rd = os.path.join(base, "records")
            if not os.path.isdir(rd):
                continue
            L = run_lang.Lang(lang, os.environ.get("DRICS"))
            for f in sorted(os.listdir(rd)):
                p = os.path.join(rd, f)
                rec = json.load(open(p))
                task = grade.find_task(rec["task"])
                a1 = os.path.join(base, "attempt1", rec["task"] + grade.EXT[lang])
                r1 = L.evaluate(task, a1)
                if L.needs_feedback(r1) != rec["retried"]:
                    print(f"WARNING {lang} {model} {rec['task']}: the feedback decision would differ")
                new1 = run_lang.brief(r1)
                if rec["retried"]:
                    new2 = run_lang.brief(L.evaluate(task, os.path.join(base, "feedback", rec["task"] + grade.EXT[lang])))
                else:
                    new2 = new1
                before = (rec["pass_first"], rec["pass_feedback"], rec["trap_hit_first"], rec["trap_hit_feedback"])
                rec["attempt1"], rec["feedback"] = new1, new2
                rec["pass_first"], rec["pass_feedback"] = new1["ok"], new2["ok"]
                rec["trap_hit_first"], rec["trap_hit_feedback"] = new1["trap_hit"], new2["trap_hit"]
                rec["flagged_first"] = new1["flagged"]
                after = (rec["pass_first"], rec["pass_feedback"], rec["trap_hit_first"], rec["trap_hit_feedback"])
                if before != after:
                    changed += 1
                    print(f"changed {lang} {model} {rec['task']}: (first, feedback, trap1, trap2) {before} -> {after}")
                    if rec.get("tokens_to_pass") is None and (new1["ok"] or new2["ok"]):
                        u1 = rec["usage1"]
                        if new1["ok"]:
                            rec["tokens_to_pass"] = {"output": u1["output_tokens"], "total": u1["total_tokens"]}
                        else:
                            u2 = rec["usage2"]
                            rec["tokens_to_pass"] = {"output": u1["output_tokens"] + u2["output_tokens"],
                                                     "total": u1["total_tokens"] + u2["total_tokens"]}
                    elif not (new1["ok"] or new2["ok"]):
                        rec["tokens_to_pass"] = None
                rec["rescored"] = True
                with open(p, "w") as fh:
                    json.dump(rec, fh, indent=2)
    print(f"{changed} records changed")


if __name__ == "__main__":
    main()
