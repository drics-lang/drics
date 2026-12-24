#!/usr/bin/env python3
"""Run a model on DricsBench through the `claude` command-line tool.

Usage:
    python3 -I bench/run_model.py MODEL [--tasks 001,002] [--tier N] [--jobs 6] [--out DIR] [--drics PATH]

For every task it sends the standard prompt (`run.py --prompt`), with no tools, from an empty
folder, and saves the reply's code as OUT/MODEL/attempt1/NNN-slug.drc. That folder's score is
pass@1, the gate G0 number. Then, for every solution that `drics check` rejects, it sends the
check's JSON diagnostics back once and saves the new code in OUT/MODEL/feedback/: that folder's
score is pass@1 with one round of check feedback. Hidden test results are never shown to the model.

Both scores, the model's own ID and the time are written to OUT/MODEL/summary.json.
Only the Python standard library is used.
"""

import concurrent.futures
import datetime
import json
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import run  # noqa: E402  (bench/run.py)

SYSTEM = (
    "You are an expert programmer. You are writing code in Drics, a new programming language "
    "described in the user's message. Answer with the code only, in one fenced code block."
)


def ask(model, prompt, cwd):
    """Sends one prompt to the model. Returns (reply text, model id)."""
    cmd = [
        "claude", "-p", "--model", model, "--tools", "", "--strict-mcp-config",
        "--no-session-persistence", "--output-format", "json", "--system-prompt", SYSTEM,
    ]
    for attempt in range(3):
        p = subprocess.run(cmd, input=prompt, capture_output=True, text=True, cwd=cwd, timeout=600)
        try:
            data = json.loads(p.stdout)
        except json.JSONDecodeError:
            data = None
        if data and not data.get("is_error"):
            ids = list((data.get("modelUsage") or {}).keys())
            return data.get("result", ""), ",".join(ids) or model
        if attempt == 2:
            raise RuntimeError(f"claude failed: {p.stderr[-500:] or p.stdout[-500:]}")
    raise AssertionError


def extract_code(reply):
    blocks = re.findall(r"```[a-zA-Z]*\n(.*?)```", reply, re.S)
    if not blocks:
        return reply.strip() + "\n"
    # The longest block is the solution; a short one is usually an example call.
    return max(blocks, key=len).rstrip() + "\n"


def check_json(drics, path):
    p = subprocess.run([drics, "check", path, "--json"], capture_output=True, text=True)
    return p.stdout.strip()


def solve(model, task_id, out, drics, cwd):
    task = run.find_task(task_id)
    name = task["id"]
    prompt = run.build_prompt(task)
    reply, model_id = ask(model, prompt, cwd)
    code = extract_code(reply)
    a1 = os.path.join(out, "attempt1", name + ".drc")
    with open(a1, "w") as f:
        f.write(code)
    res = run.evaluate(task, a1, drics)
    fb = os.path.join(out, "feedback", name + ".drc")
    if res["check_errors"]:
        diags = check_json(drics, a1) or json.dumps(res["check_errors"])
        retry = (
            prompt
            + "\n\nYour previous answer was:\n\n```drics\n" + code + "```\n\n"
            + "`drics check --json` and the task's signature rules report these problems:\n\n"
            + diags + "\n" + "\n".join(f"- {e}" for e in res["check_errors"])
            + "\n\nReply with the corrected complete source file."
        )
        reply2, _ = ask(model, retry, cwd)
        code = extract_code(reply2)
    with open(fb, "w") as f:
        f.write(code)
    return name, model_id


def score(folder, drics):
    results = {}
    for fn in sorted(os.listdir(folder)):
        if fn.endswith(".drc"):
            task = run.find_task(fn[:-3])
            results[fn[:-3]] = run.evaluate(task, os.path.join(folder, fn), drics)
    return results


def task_tier(name):
    return run.find_task(name).get("tier", 1)


def summarize(results):
    ok = [k for k, r in results.items() if r["ok"]]
    g0 = [k for k in results if int(k[:3]) <= 30]
    out = {
        "passed": len(ok),
        "total": len(results),
        "g0_passed": len([k for k in ok if int(k[:3]) <= 30]),
        "g0_total": len(g0),
        "failed": sorted(set(results) - set(ok)),
    }
    tiers = sorted({task_tier(k) for k in results})
    out["by_tier"] = {
        f"tier {t}": f"{len([k for k in ok if task_tier(k) == t])}/"
                     f"{len([k for k in results if task_tier(k) == t])}" for t in tiers}
    return out


def main(argv):
    args = argv[1:]
    if not args or args[0].startswith("-"):
        print(__doc__)
        return 2
    model = args.pop(0)
    opts = {"--tasks": None, "--tier": None, "--jobs": "6", "--out": os.path.join(HERE, "results"), "--drics": None}
    while args:
        k = args.pop(0)
        if k not in opts or not args:
            print(f"unknown or incomplete option {k}")
            return 2
        opts[k] = args.pop(0)
    drics = os.path.abspath(opts["--drics"] or os.path.join(REPO, "target", "release", "drics"))
    ids = sorted(f[:-5] for f in os.listdir(os.path.join(HERE, "tasks")) if f.endswith(".json"))
    if opts["--tasks"]:
        wanted = opts["--tasks"].split(",")
        ids = [i for i in ids if any(i.startswith(w) for w in wanted)]
    if opts["--tier"]:
        ids = [i for i in ids if task_tier(i) == int(opts["--tier"])]
    out = os.path.join(opts["--out"], model)
    for sub in ("attempt1", "feedback"):
        os.makedirs(os.path.join(out, sub), exist_ok=True)

    started = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")
    model_ids = set()
    with tempfile.TemporaryDirectory() as empty:
        with concurrent.futures.ThreadPoolExecutor(int(opts["--jobs"])) as pool:
            futs = {pool.submit(solve, model, t, out, drics, empty): t for t in ids}
            for fut in concurrent.futures.as_completed(futs):
                try:
                    name, mid = fut.result()
                    model_ids.add(mid)
                    print(f"done {name}", flush=True)
                except Exception as e:  # keep going; the task scores as a fail
                    print(f"ERROR {futs[fut]}: {e}", flush=True)

    summary = {
        "model": model,
        "model_ids": sorted(model_ids),
        "started": started,
        "readme_version": "0.3",
        "temperature": "CLI default",
        "protocol": "one attempt, no tools; feedback = one retry with `drics check --json` output only",
        "pass_at_1": summarize(score(os.path.join(out, "attempt1"), drics)),
        "with_check_feedback": summarize(score(os.path.join(out, "feedback"), drics)),
    }
    with open(os.path.join(out, "summary.json"), "w") as f:
        json.dump(summary, f, indent=2)
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
