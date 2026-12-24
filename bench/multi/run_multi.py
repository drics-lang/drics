#!/usr/bin/env python3
"""Multi-language DricsBench (run 8): one model on the 55 tasks in Drics, Rust or TypeScript.

Usage:
    python3 -I bench/multi/run_multi.py LANG MODEL [--tasks 001,002] [--jobs 4] [--out DIR]

LANG is `drics`, `rust` or `ts`. MODEL is passed to `claude --model` (haiku, sonnet, opus).
The default output folder is target/multi/results/LANG/MODEL/.

The protocol, the `claude` call, the record format and the token accounting are bench/guide/run_guide.py's,
imported unchanged (its `ask` and `solve`), so all three languages are run exactly as bench/xlang and
bench/guide ran Drics and Python:
  1. One prompt per task, no tools, an empty working folder, a plain system prompt.
     Drics gets the compact guide (docs/guide/drics-for-models.md, frozen per model) plus the task,
     exactly as bench/guide; Rust and TypeScript get the ported task (rstasks/, tstasks/) and no guide.
  2. The reply's longest fenced block is saved as attempt1/NNN-slug.{drc,rs,ts} and graded.
  3. Only when the static check rejects the answer is the model asked once more, with that check's
     output: `drics check --json` plus the signature rules (Drics); rustc's errors (Rust); the error
     Node prints when it loads the file, plus the signature rules (TypeScript). Hidden test results
     are never shown.

Drics is taken from the DRICS environment variable (use bench/multi/bin/drics-0.8.1).
Only the Python standard library is used.
"""

import json
import os
import sys

MULTI = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(MULTI)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(BENCH, "guide"))
sys.path.insert(0, MULTI)
import run_guide as rg  # noqa: E402  (bench/guide/run_guide.py: protocol, ask, solve)

rg.SYSTEM["rust"] = ("You are an expert programmer. You are writing code in Rust. "
                     "Answer with the code only, in one fenced code block.")
rg.SYSTEM["ts"] = ("You are an expert programmer. You are writing code in TypeScript. "
                   "Answer with the code only, in one fenced code block.")
rg.EXT.update({"rust": ".rs", "ts": ".ts"})
rg.FENCE.update({"rust": "rust", "ts": "typescript"})


class _Graders(dict):
    """Imported on first use, so a Drics run does not need the Rust and TS graders."""
    def __missing__(self, lang):
        self[lang] = __import__({"rust": "grade_rs", "ts": "grade_ts"}[lang])
        return self[lang]


GRADER = _Graders()
WHAT = {
    "rust": "Compiling the file with rustc, and the task's signature rules, report these problems:",
    "ts": ("Loading the file with Node.js (which strips the types and does not type-check), and the "
           "task's signature rules, report these problems:"),
}


class Lang(rg.Lang):
    def task(self, name):
        if self.lang == "drics":
            return super().task(name)
        return GRADER[self.lang].find_task(name)

    def prompt(self, task):
        if self.lang == "drics":
            return super().prompt(task)
        return GRADER[self.lang].build_prompt(task)

    def evaluate(self, task, path):
        if self.lang == "drics":
            return super().evaluate(task, path)
        return GRADER[self.lang].evaluate(task, path)

    def diagnostics(self, path, res):
        if self.lang == "drics":
            return super().diagnostics(path, res)
        return "\n".join(f"- {e}" for e in res["check_errors"])

    def retry_prompt(self, prompt, code, diags):
        if self.lang == "drics":
            return super().retry_prompt(prompt, code, diags)
        return (prompt + f"\n\nYour previous answer was:\n\n```{rg.FENCE[self.lang]}\n" + code + "```\n\n"
                + WHAT[self.lang] + "\n\n" + diags + "\n\nReply with the corrected complete source file.")


def main(argv):
    args = argv[1:]
    if len(args) < 2 or args[0] not in ("drics", "rust", "ts"):
        print(__doc__)
        return 2
    lang, model = args[0], args[1]
    opts = {"--tasks": None, "--jobs": "4", "--out": os.path.join(REPO, "target", "multi", "results"),
            "--guide": os.path.join(REPO, "docs", "guide", "drics-for-models.md")}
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
    # rg.main does the run; it builds rg.Lang, so swap in ours, and give it the language it knows.
    rg.Lang = Lang
    if lang != "drics":
        rg.run.TASKS = os.path.join(BENCH, "tasks")  # task ids come from bench/tasks either way
    rg.GUIDE_DIR = MULTI
    argv2 = [argv[0], lang, model, "--jobs", opts["--jobs"], "--out", opts["--out"], "--guide", opts["--guide"]]
    if opts["--tasks"]:
        argv2 += ["--tasks", opts["--tasks"]]
    return rg.main(argv2)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
