#!/usr/bin/env python3
"""Guide-placement and guide-size experiments: Drics DricsBench with the guide in the user message
(as Run 8) or in the system prompt (where the `claude` CLI's prompt cache can reuse it across tasks).

Usage:
    DRICS=bench/multi/bin/drics-0.8.1 python3 -I bench/cost/run_cost.py VARIANT MODEL \
        --guide PATH [--tasks 001,002] [--jobs 4] [--out DIR]

VARIANT:
  user    the Run 8 prompt unchanged: one fixed sentence, then the guide, then the task, all in the
          user message (the guide is already a stable prefix of the message);
  system  the guide appended to the Run 8 system prompt inside <drics-guide> tags; the user message
          is the Run 8 prompt with the guide block replaced by "Its guide is in the system prompt."
The default output folder is target/cost/results/VARIANT-GUIDENAME/drics/MODEL/.

Everything else is bench/multi/run_multi.py's protocol, through bench/guide/run_guide.py's `ask`,
`solve` and record format, imported unchanged: one prompt per task, no tools, an empty folder, one
retry only if `drics check` rejects the answer (the retry prompt carries the same user prompt plus the
answer and the diagnostics, and the same system prompt), hidden test results never shown.
Only the Python standard library is used.
"""
import os
import sys

COST = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(COST)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(BENCH, "guide"))
import run_guide as rg  # noqa: E402  (bench/guide/run_guide.py: protocol, ask, solve)

GUIDE_BLOCK = "Its guide is below. Use only features it describes.\n\n<drics-guide>\n{readme}\n</drics-guide>"
SYS_NOTE = "Its guide is in the system prompt. Use only features it describes."
BASE_SYSTEM = rg.SYSTEM["drics"]


def main(argv):
    args = argv[1:]
    if len(args) < 2 or args[0] not in ("user", "system"):
        print(__doc__)
        return 2
    variant, model = args[0], args[1]
    opts = {"--tasks": None, "--jobs": "4", "--out": None,
            "--guide": os.path.join(BENCH, "multi", "drics-for-models-0.8.1.md")}
    rest = args[2:]
    while rest:
        k = rest.pop(0)
        if k not in opts or not rest:
            print(f"unknown or incomplete option {k}")
            return 2
        opts[k] = rest.pop(0)
    drics = os.environ.get("DRICS")
    if not (drics and os.path.isfile(drics)):
        print("set DRICS to the drics binary")
        return 2
    gname = os.path.splitext(os.path.basename(opts["--guide"]))[0]
    out = opts["--out"] or os.path.join(REPO, "target", "cost", "results", f"{variant}-{gname}")
    if variant == "system":
        for name in ("PROMPT_TEMPLATE", "PROMPT_TEMPLATE_TIER2"):
            t = getattr(rg.run, name)
            assert GUIDE_BLOCK in t, name
            setattr(rg.run, name, t.replace(GUIDE_BLOCK, SYS_NOTE))
        # rg.main freezes the guide into OUT/drics/MODEL/guide-prompt/README.md; use that copy.
        orig_use = rg.use_guide

        def use_guide(guide, o):
            orig_use(guide, o)
            text = open(os.path.join(o, "guide-prompt", "README.md"), encoding="utf-8").read().strip()
            rg.SYSTEM["drics"] = BASE_SYSTEM + "\n\n<drics-guide>\n" + text + "\n</drics-guide>"

        rg.use_guide = use_guide
    argv2 = [argv[0], "drics", model, "--jobs", opts["--jobs"], "--out", out, "--guide", opts["--guide"]]
    if opts["--tasks"]:
        argv2 += ["--tasks", opts["--tasks"]]
    return rg.main(argv2)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
