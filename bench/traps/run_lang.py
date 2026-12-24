#!/usr/bin/env python3
"""Trap benchmark: run one model on the trap tasks in Drics or in Python.

Usage:
    python3 -I bench/traps/run_lang.py LANG MODEL [--tasks 1.01,2] [--jobs 4] [--out DIR]

LANG is `drics` or `python`. MODEL is passed to `claude --model` (haiku, sonnet, opus).
Copied from bench/xlang/run_lang.py (December 22, 2026) and adapted; the protocol is the same:

  1. One prompt per task, no tools, an empty working folder, a plain system prompt.
     Drics gets the frozen 0.5 README (results/drics-readme/README.md) plus the task; Python gets
     the task and no guide. The task text is the same in meaning (grade.build_prompt).
  2. The reply's longest fenced block is saved as attempt1/TASK.{drc,py} and scored (grade.py).
  3. Only when the static check rejects the answer, or one of the tests shown in the prompt fails,
     the model is asked once more, with that feedback: for Drics `drics check --json` plus the
     signature rules; for Python the py_compile/import errors and the signature rules (mypy is
     not installed); for both, the shown tests that failed and what they got. Hidden tests and
     observed effects are never shown. The new answer goes to feedback/.
Each task's record is written to records/TASK.json, so an interrupted run can be resumed.

Only the Python standard library is used. Drics is taken from the DRICS environment variable.
"""

import concurrent.futures
import datetime
import json
import os
import re
import subprocess
import sys
import tempfile
import time

TRAPS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TRAPS)
import grade  # noqa: E402  (bench/traps/grade.py: both graders and the prompts)

SYSTEM = {
    "drics": ("You are an expert programmer. You are writing code in Drics, a new programming language "
              "described in the user's message. Answer with the code only, in one fenced code block."),
    "python": ("You are an expert programmer. You are writing code in Python 3. "
               "Answer with the code only, in one fenced code block."),
}
EXT = {"drics": ".drc", "python": ".py"}
FENCE = {"drics": "drics", "python": "python"}


def log_line(path, obj):
    with open(path, "a") as f:
        f.write(json.dumps(obj) + "\n")


def ask(model, prompt, system, cwd, errlog):
    """One prompt. Returns (reply, model ids, usage). Retries with backoff on CLI errors."""
    cmd = ["claude", "-p", "--model", model, "--tools", "", "--strict-mcp-config",
           "--no-session-persistence", "--output-format", "json", "--system-prompt", system]
    delay = 20
    for attempt in range(7):
        err = None
        try:
            p = subprocess.run(cmd, input=prompt, capture_output=True, text=True, cwd=cwd, timeout=900)
            try:
                data = json.loads(p.stdout)
            except json.JSONDecodeError:
                data = None
            if data and not data.get("is_error"):
                ids = sorted((data.get("modelUsage") or {}).keys())
                u = data.get("usage") or {}
                usage = {k: u.get(k, 0) for k in ("input_tokens", "cache_creation_input_tokens",
                                                   "cache_read_input_tokens", "output_tokens")}
                usage["thinking_tokens"] = (u.get("output_tokens_details") or {}).get("thinking_tokens", 0)
                usage["total_tokens"] = sum(usage[k] for k in ("input_tokens", "cache_creation_input_tokens",
                                                                "cache_read_input_tokens", "output_tokens"))
                usage["cost_usd"] = data.get("total_cost_usd")
                usage["duration_ms"] = data.get("duration_ms")
                return data.get("result", ""), ids, usage, attempt
            err = (data or {}).get("result") or p.stderr[-800:] or p.stdout[-800:]
        except subprocess.TimeoutExpired:
            err = "timeout after 900s"
        log_line(errlog, {"time": now(), "model": model, "attempt": attempt, "error": str(err)[:800]})
        time.sleep(delay)
        delay = min(delay * 2, 600)
    raise RuntimeError(f"claude failed 7 times: {str(err)[:300]}")


def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")


def extract_code(reply):
    blocks = re.findall(r"```[a-zA-Z0-9_+-]*\n(.*?)```", reply, re.S)
    if not blocks:
        return reply.strip() + "\n"
    return max(blocks, key=len).rstrip() + "\n"


class Lang:
    def __init__(self, lang, drics):
        self.lang, self.drics = lang, drics

    def task(self, name):
        return grade.find_task(name)

    def prompt(self, task):
        return grade.build_prompt(task, self.lang)

    def evaluate(self, task, path):
        return grade.evaluate(task, self.lang, path, self.drics)

    def needs_feedback(self, res):
        return bool(res["check_errors"] or res["shown_failed"])

    def diagnostics(self, path, res):
        """The feedback text: the static check and the shown tests (never hidden tests or effects)."""
        parts = []
        if self.lang == "drics" and res.get("check_json"):
            parts.append(res["check_json"])
        if res["check_errors"]:
            parts.append("\n".join(f"- {e}" for e in res["check_errors"]))
        if res["shown_failed"]:
            parts.append("These tests from the task failed:\n" + "\n".join(
                f"- {f['test']}\n  got: {f['got']}" for f in res["shown_failed"]))
        return "\n\n".join(parts)

    def retry_prompt(self, prompt, code, diags):
        if self.lang == "drics":
            what = "`drics check --json`, the task's signature rules and the tests shown in the task report these problems:"
        else:
            what = ("Compiling and importing the file, the task's signature rules and the tests shown in the "
                    "task report these problems:")
        return (prompt + f"\n\nYour previous answer was:\n\n```{FENCE[self.lang]}\n" + code + "```\n\n"
                + what + "\n\n" + diags + "\n\nReply with the corrected complete source file.")


def brief(res):
    return {k: res.get(k) for k in ("ok", "passed", "total", "check_errors", "effects", "failures",
                                    "trap_examples_failed", "trap_examples", "flagged", "trap_hit", "stderr")}


def solve(L, model, name, out, cwd):
    rec_path = os.path.join(out, "records", name + ".json")
    if os.path.exists(rec_path):
        return name, json.load(open(rec_path))["model_ids"], True
    task = L.task(name)
    prompt = L.prompt(task)
    errlog = os.path.join(out, "cli_errors.jsonl")
    reply, ids, u1, tries1 = ask(model, prompt, SYSTEM[L.lang], cwd, errlog)
    code = extract_code(reply)
    a1 = os.path.join(out, "attempt1", name + EXT[L.lang])
    with open(a1, "w") as f:
        f.write(code)
    r1 = L.evaluate(task, a1)
    rec = {"task": name, "category": task["category"], "lang": L.lang, "model": model, "model_ids": ids,
           "time": now(), "prompt_chars": len(prompt), "attempt1": brief(r1), "usage1": u1,
           "cli_retries1": tries1, "retried": False}
    fb = os.path.join(out, "feedback", name + EXT[L.lang])
    if L.needs_feedback(r1):
        diags = L.diagnostics(a1, r1)
        reply2, _, u2, tries2 = ask(model, L.retry_prompt(prompt, code, diags), SYSTEM[L.lang], cwd, errlog)
        code = extract_code(reply2)
        with open(fb, "w") as f:
            f.write(code)
        r2 = L.evaluate(task, fb)
        rec.update(retried=True, feedback_text=diags[:4000], feedback=brief(r2), usage2=u2,
                   cli_retries2=tries2)
    else:
        with open(fb, "w") as f:
            f.write(code)
        rec["feedback"] = rec["attempt1"]
    ok1, ok2 = rec["attempt1"]["ok"], rec["feedback"]["ok"]
    rec["pass_first"], rec["pass_feedback"] = ok1, ok2
    rec["trap_hit_first"], rec["trap_hit_feedback"] = rec["attempt1"]["trap_hit"], rec["feedback"]["trap_hit"]
    rec["flagged_first"] = rec["attempt1"]["flagged"]
    if ok1:
        rec["tokens_to_pass"] = {"output": u1["output_tokens"], "total": u1["total_tokens"]}
    elif ok2:
        rec["tokens_to_pass"] = {"output": u1["output_tokens"] + rec["usage2"]["output_tokens"],
                                 "total": u1["total_tokens"] + rec["usage2"]["total_tokens"]}
    else:
        rec["tokens_to_pass"] = None
    with open(rec_path, "w") as f:
        json.dump(rec, f, indent=2)
    return name, ids, False


def main(argv):
    args = argv[1:]
    if len(args) < 2 or args[0] not in EXT:
        print(__doc__)
        return 2
    lang, model = args[0], args[1]
    opts = {"--tasks": None, "--jobs": "4", "--out": os.path.join(TRAPS, "results")}
    rest = args[2:]
    while rest:
        k = rest.pop(0)
        if k not in opts or not rest:
            print(f"unknown or incomplete option {k}")
            return 2
        opts[k] = rest.pop(0)
    drics = os.environ.get("DRICS")
    if lang == "drics" and not (drics and os.path.isfile(drics)):
        print("set DRICS to the drics binary")
        return 2
    L = Lang(lang, drics)
    ids = grade.task_ids()
    if opts["--tasks"]:
        wanted = opts["--tasks"].split(",")
        ids = [i for i in ids if any(i.startswith(w) for w in wanted)]
    out = os.path.join(opts["--out"], lang, model)
    for sub in ("attempt1", "feedback", "records"):
        os.makedirs(os.path.join(out, sub), exist_ok=True)
    started = now()
    with tempfile.TemporaryDirectory() as empty:
        with concurrent.futures.ThreadPoolExecutor(int(opts["--jobs"])) as pool:
            futs = {pool.submit(solve, L, model, t, out, empty): t for t in ids}
            for fut in concurrent.futures.as_completed(futs):
                try:
                    name, mid, skipped = fut.result()
                    print(f"{'skip' if skipped else 'done'} {name}", flush=True)
                except Exception as e:  # recorded as missing; rerun to resume
                    print(f"ERROR {futs[fut]}: {e}", flush=True)
                    log_line(os.path.join(out, "cli_errors.jsonl"),
                             {"time": now(), "task": futs[fut], "fatal": str(e)[:800]})
    recs = [json.load(open(os.path.join(out, "records", f)))
            for f in sorted(os.listdir(os.path.join(out, "records")))]
    summary = {"lang": lang, "model": model, "model_ids": sorted({i for r in recs for i in r["model_ids"]}),
               "last_started": started, "finished": now(), "tasks_recorded": len(recs),
               "pass_first": sum(r["pass_first"] for r in recs),
               "pass_feedback": sum(r["pass_feedback"] for r in recs),
               "failed_first": [r["task"] for r in recs if not r["pass_first"]],
               "failed_feedback": [r["task"] for r in recs if not r["pass_feedback"]]}
    with open(os.path.join(out, "summary.json"), "w") as f:
        json.dump(summary, f, indent=2)
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
