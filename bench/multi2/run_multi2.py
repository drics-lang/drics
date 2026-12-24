#!/usr/bin/env python3
"""Multi-language DricsBench, Run 10: one model on the 55 tasks in Drics 0.9.1, Python, Rust or TypeScript.

Usage:
    DRICS=bench/multi2/bin/drics-0.9.1 python3 -I bench/multi2/run_multi2.py LANG MODEL \
        [--tasks 001,002] [--jobs 4] [--out DIR] [--guide PATH]

LANG is `drics`, `python`, `rust`, `ts` or `go` (Go added with the 200-task extension). MODEL is passed to `claude --model` (haiku, sonnet, opus).
The default output folder is target/multi2/results/LANG/MODEL/; the default guide is
bench/multi2/drics-for-models-0.9.1.md (the frozen copy).

This is bench/multi/run_multi.py (Run 8) with one change: **the Drics guide is sent in the system
prompt**, where the `claude` CLI caches it across calls (bench/cost, variant C3). Everything else is
imported unchanged from bench/multi/run_multi.py and bench/guide/run_guide.py: `ask`, `solve`, the record
format, the graders, the retry rule (one retry, only when the static check rejects the answer, with the
check's output; hidden test results never shown), and the prompts of Python, Rust and TypeScript.

The system prompts (every call, first answer and retry, goes through `claude --system-prompt`):
  drics   Run 8's Drics instruction + "\\n\\n<drics-guide>\\n" + the guide + "\\n</drics-guide>"
  python  Run 8's (run 4's) Python instruction, unchanged
  rust    Run 8's Rust instruction, unchanged
  ts      Run 8's TypeScript instruction, unchanged
The Drics user message is Run 8's, with the guide block ("Its guide is below. Use only features it
describes." + <drics-guide>...</drics-guide>) replaced by "Its guide is in the system prompt. Use
only features it describes." The other languages' user messages are Run 8's, unchanged.
`--print-prompts TASK` prints both prompts for every language and exits (no model call).
Only the Python standard library is used.
"""
import os
import sys

MULTI2 = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(MULTI2)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(BENCH, "multi"))
import run_multi as rm  # noqa: E402  (bench/multi/run_multi.py: Rust/TS graders and prompts)

rg = rm.rg  # bench/guide/run_guide.py, as imported (and extended for Rust/TS) by run_multi

GUIDE_BLOCK = "Its guide is below. Use only features it describes.\n\n<drics-guide>\n{readme}\n</drics-guide>"
SYS_NOTE = "Its guide is in the system prompt. Use only features it describes."
# Go, added with the 200-task extension (bench/multi/grade_go.py), as bench/stdlib added it to its
# tier: Run 8's Rust/TS instruction with "Go" in it, and `go build`'s output as the retry feedback.
rg.SYSTEM["go"] = ("You are an expert programmer. You are writing code in Go. "
                   "Answer with the code only, in one fenced code block.")
rg.EXT["go"], rg.FENCE["go"] = ".go", "go"
rm.GRADER["go"] = __import__("grade_go")
rm.WHAT["go"] = "Building the file with `go build`, and the task's signature rules, report these problems:"
BASE_SYSTEM = dict(rg.SYSTEM)  # Run 8's system prompts, before the guide is appended
for _name in ("PROMPT_TEMPLATE", "PROMPT_TEMPLATE_TIER2"):
    _t = getattr(rg.run, _name)
    assert GUIDE_BLOCK in _t, _name
    setattr(rg.run, _name, _t.replace(GUIDE_BLOCK, SYS_NOTE))

_orig_use_guide = rg.use_guide


def use_guide(guide, out):
    """Freeze the guide in OUT/guide-prompt/README.md (as Run 8), then put that copy in the system prompt."""
    _orig_use_guide(guide, out)
    text = open(os.path.join(out, "guide-prompt", "README.md"), encoding="utf-8").read().strip()
    rg.SYSTEM["drics"] = drics_system(text)


def drics_system(text):
    return BASE_SYSTEM["drics"] + "\n\n<drics-guide>\n" + text + "\n</drics-guide>"


rg.use_guide = use_guide


class Lang(rm.Lang):
    """Run 8's Lang; Python goes to run_guide's own Lang (pygrade), as in bench/xlang run 4."""

    def _base(self, meth, *a):
        return getattr(super(rm.Lang, self), meth)(*a)  # run_guide.Lang's own method

    def task(self, name):
        return self._base("task", name) if self.lang == "python" else super().task(name)

    def prompt(self, task):
        return self._base("prompt", task) if self.lang == "python" else super().prompt(task)

    def evaluate(self, task, path):
        return self._base("evaluate", task, path) if self.lang == "python" else super().evaluate(task, path)

    def diagnostics(self, path, res):
        return self._base("diagnostics", path, res) if self.lang == "python" else super().diagnostics(path, res)

    def retry_prompt(self, prompt, code, diags):
        if self.lang == "python":
            return self._base("retry_prompt", prompt, code, diags)
        return super().retry_prompt(prompt, code, diags)


DEFAULT_GUIDE = os.path.join(MULTI2, "drics-for-models-0.9.1.md")


def print_prompts(task_id, guide):
    import io
    text = open(guide, encoding="utf-8").read().strip()
    # run.build_prompt reads REPO/README.md for {readme}; with the guide block replaced, it is unused.
    for lang in ("drics", "python", "rust", "ts", "go"):
        L = Lang(lang, os.environ.get("DRICS"))
        t = L.task(_task_file(task_id)[:-5])
        system = drics_system(text) if lang == "drics" else BASE_SYSTEM[lang]
        buf = io.StringIO()
        buf.write(f"===== {lang}: system prompt ({len(system)} chars) =====\n{system}\n")
        buf.write(f"===== {lang}: user message =====\n{L.prompt(t)}\n")
        print(buf.getvalue())


def _task_file(task_id):
    return [f for f in sorted(os.listdir(rg.run.TASKS)) if f.startswith(task_id) and f.endswith(".json")][0]


def main(argv):
    args = argv[1:]
    if len(args) == 2 and args[0] == "--print-prompts":
        print_prompts(args[1], DEFAULT_GUIDE)
        return 0
    if len(args) < 2 or args[0] not in ("drics", "python", "rust", "ts", "go"):
        print(__doc__)
        return 2
    lang, model = args[0], args[1]
    opts = {"--tasks": None, "--jobs": "4", "--out": os.path.join(REPO, "target", "multi2", "results"),
            "--guide": DEFAULT_GUIDE}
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
    rg.Lang = Lang
    if lang != "drics":
        rg.run.TASKS = os.path.join(BENCH, "tasks")
    rg.GUIDE_DIR = MULTI2
    argv2 = [argv[0], lang, model, "--jobs", opts["--jobs"], "--out", opts["--out"], "--guide", opts["--guide"]]
    if opts["--tasks"]:
        argv2 += ["--tasks", opts["--tasks"]]
    return rg.main(argv2)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
