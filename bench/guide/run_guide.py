#!/usr/bin/env python3
"""DricsBench with a compact language guide: a copy of bench/xlang/run_lang.py whose Drics prompt
carries a guide file (by default docs/guide/drics-for-models.md) in place of the README.

Usage:
    python3 -I bench/guide/run_guide.py drics MODEL --guide PATH [--tasks 001,002] [--jobs 4] [--out DIR]

The guide is copied to OUT/drics/MODEL/guide.md when the run starts (or reused, if that copy exists,
so that resumed and rerun tasks see the same text), and its sha256 goes into every record.
In the prompt template, "Its complete reference is the README below" and the <drics-readme> tags
become "Its guide is below" and <drics-guide>; everything else is the same as bench/xlang.

Original docstring of bench/xlang/run_lang.py:

LANG is `drics` or `python`. MODEL is passed to `claude --model` (haiku, sonnet, opus).

Protocol (the same for both languages, and the same as bench/run_model.py):
  1. One prompt per task, no tools, an empty working folder, a plain system prompt.
     Drics gets the language README (the snapshot in results/drics-readme/README.md) plus the task;
     Python gets the ported task (pytasks/) and no guide.
  2. The reply's longest fenced block is saved as attempt1/NNN-slug.{drc,py} and scored.
  3. Only when the static check rejects the answer is the model asked once more, with the
     check's output: `drics check --json` plus the signature rules for Drics; for Python the
     compile/import error and the signature/forbidden-call rules (pygrade.static_check).
     Hidden test results are never shown. The new answer goes to feedback/.
Each task's record (both calls' token usage, scores, errors) is written to records/NNN-slug.json,
so an interrupted run can be resumed: tasks with a record are skipped.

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

import hashlib  # noqa: E402
import shutil  # noqa: E402

GUIDE_DIR = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(GUIDE_DIR)
XLANG = os.path.join(BENCH, "xlang")
sys.dont_write_bytecode = True  # do not write __pycache__ into bench/ or bench/xlang/
sys.path.insert(0, BENCH)
sys.path.insert(0, XLANG)
import run  # noqa: E402  (bench/run.py: Drics grader and prompt)
import pygrade  # noqa: E402  (bench/xlang/pygrade.py: Python grader and prompt)

# The Drics prompt reads README.md from run.REPO; point it at the frozen snapshot so that
# edits to the repository README during the run do not change the prompt.
OLD_INTRO = ("Its complete reference\nis the README below. Use only features it describes.\n\n"
             "<drics-readme>\n{readme}\n</drics-readme>")
NEW_INTRO = "Its guide is below. Use only features it describes.\n\n<drics-guide>\n{readme}\n</drics-guide>"
for _name in ("PROMPT_TEMPLATE", "PROMPT_TEMPLATE_TIER2"):
    _t = getattr(run, _name)
    assert OLD_INTRO in _t, _name
    setattr(run, _name, _t.replace(OLD_INTRO, NEW_INTRO))
GUIDE_SHA = None


def use_guide(guide, out):
    """Freeze the guide in OUT/guide-prompt/README.md (run.build_prompt reads REPO/README.md)."""
    global GUIDE_SHA
    snap = os.path.join(out, "guide-prompt")
    os.makedirs(snap, exist_ok=True)
    frozen = os.path.join(snap, "README.md")
    if not os.path.exists(frozen):
        shutil.copyfile(guide, frozen)
    run.REPO = snap
    GUIDE_SHA = hashlib.sha256(open(frozen, "rb").read()).hexdigest()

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
        return run.find_task(name) if self.lang == "drics" else pygrade.find_task(name)

    def prompt(self, task):
        return run.build_prompt(task) if self.lang == "drics" else pygrade.build_prompt(task)

    def evaluate(self, task, path):
        if self.lang == "drics":
            return run.evaluate(task, path, self.drics)
        return pygrade.evaluate(task, path)

    def diagnostics(self, path, res):
        """The feedback text: what the static check says (never hidden test results)."""
        if self.lang == "drics":
            p = subprocess.run([self.drics, "check", path, "--json"], capture_output=True, text=True)
            return (p.stdout.strip() or json.dumps(res["check_errors"])) + "\n" + "\n".join(
                f"- {e}" for e in res["check_errors"])
        return "\n".join(f"- {e}" for e in res["check_errors"])

    def retry_prompt(self, prompt, code, diags):
        if self.lang == "drics":
            what = "`drics check --json` and the task's signature rules report these problems:"
        else:
            what = "Compiling and importing the file, and the task's signature rules, report these problems:"
        return (prompt + f"\n\nYour previous answer was:\n\n```{FENCE[self.lang]}\n" + code + "```\n\n"
                + what + "\n\n" + diags + "\n\nReply with the corrected complete source file.")


def brief(res):
    return {k: res.get(k) for k in ("ok", "passed", "failed", "total", "check_errors", "failures", "stderr")}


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
    rec = {"task": name, "tier": task.get("tier", 1), "lang": L.lang, "model": model, "model_ids": ids,
           "time": now(), "guide_sha256": GUIDE_SHA, "prompt_chars": len(prompt), "attempt1": brief(r1), "usage1": u1,
           "cli_retries1": tries1, "retried": False}
    fb = os.path.join(out, "feedback", name + EXT[L.lang])
    if r1["check_errors"]:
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
    opts = {"--tasks": None, "--jobs": "4", "--out": os.path.join(GUIDE_DIR, "results"),
            "--guide": os.path.join(os.path.dirname(BENCH), "docs", "guide", "drics-for-models.md")}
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
    ids = sorted(f[:-5] for f in os.listdir(run.TASKS) if f.endswith(".json"))
    if opts["--tasks"]:
        wanted = opts["--tasks"].split(",")
        ids = [i for i in ids if any(i.startswith(w) for w in wanted)]
    out = os.path.join(opts["--out"], lang, model)
    for sub in ("attempt1", "feedback", "records"):
        os.makedirs(os.path.join(out, sub), exist_ok=True)
    if lang == "drics":
        use_guide(opts["--guide"], out)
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
    summary = {"lang": lang, "model": model, "guide_sha256": GUIDE_SHA, "model_ids": sorted({i for r in recs for i in r["model_ids"]}),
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
