"""Save each session's change as a unified diff against its starting codebase.

    python3 -I bench/agent2/save_diffs.py RUN

Writes bench/agent2/results/RUN/diffs/TASK.LANG.MODEL.sK.diff (standard library only).
"""

import difflib
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

SKIP_DIRS = {"__pycache__", "audit", "incident", ".claude"}


def files(root):
    out = {}
    for d, dirs, fs in os.walk(root):
        dirs[:] = [x for x in dirs if x not in SKIP_DIRS]
        for f in fs:
            p = os.path.join(d, f)
            try:
                out[os.path.relpath(p, root)] = open(p, encoding="utf-8").read().splitlines(True)
            except (UnicodeDecodeError, OSError):
                out[os.path.relpath(p, root)] = ["<binary>\n"]
    return out


def main(run):
    base = os.path.join(lib.WORK, run)
    outdir = os.path.join(lib.AGENT, "results", run, "diffs")
    os.makedirs(outdir, exist_ok=True)
    for tid in sorted(os.listdir(base)):
        if tid.startswith("_"):
            continue
        task = lib.load_task(tid)
        for lang in lib.LANGS:
            with tempfile.TemporaryDirectory(dir=lib._grade_tmp()) as tmp:
                start = files(lib.build(task, lang, os.path.join(tmp, "s")))
                ldir = os.path.join(base, tid, lang)
                if not os.path.isdir(ldir):
                    continue
                for model in sorted(os.listdir(ldir)):
                    for s in sorted(os.listdir(os.path.join(ldir, model))):
                        repo = os.path.join(ldir, model, s, "repo")
                        if not os.path.isdir(repo):
                            continue
                        end = files(repo)
                        text = []
                        for name in sorted(set(start) | set(end)):
                            a, b = start.get(name, []), end.get(name, [])
                            if a != b:
                                text.extend(difflib.unified_diff(a, b, "a/" + name, "b/" + name))
                        with open(os.path.join(outdir, f"{tid}.{lang}.{model}.{s}.diff"), "w") as f:
                            f.writelines(text)


if __name__ == "__main__":
    main(sys.argv[1])
