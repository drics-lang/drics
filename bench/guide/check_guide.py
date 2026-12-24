#!/usr/bin/env python3
"""Check every ```drics block of a guide with `drics check` (and `drics test` when it has tests),
plus bench/guide/trap_forms.drc, which holds the inline forms the guide tells models to write.

Usage: DRICS=/path/to/drics python3 -I bench/guide/check_guide.py [docs/guide/drics-for-models.md]
"""
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))


def main(argv):
    drics = os.environ.get("DRICS")
    if not (drics and os.path.isfile(drics)):
        print("set DRICS to the drics binary")
        return 2
    guide = argv[1] if len(argv) > 1 else os.path.join(REPO, "docs", "guide", "drics-for-models.md")
    blocks = re.findall(r"```drics\n(.*?)```", open(guide, encoding="utf-8").read(), re.S)
    blocks.append(open(os.path.join(HERE, "trap_forms.drc"), encoding="utf-8").read())
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        for i, code in enumerate(blocks, 1):
            path = os.path.join(tmp, f"block{i}.drc")
            with open(path, "w") as f:
                f.write(code)
            for cmd in (["check"], ["test"]) if "test \"" in code else (["check"],):
                p = subprocess.run([drics] + cmd + [path], capture_output=True, text=True)
                out = (p.stdout + p.stderr).strip()
                ok = p.returncode == 0 and "warning" not in out
                bad += not ok
                print(f"block {i} {cmd[0]}: {'ok' if ok else 'FAIL'}")
                if not ok:
                    print(out)
    print(f"{len(blocks)} blocks, {bad} failures")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
