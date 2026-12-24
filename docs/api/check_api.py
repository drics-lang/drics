#!/usr/bin/env python3
"""Check that docs/api/ is the API documentation `drics doc` writes for the standard library,
and that every doc test of the standard library passes.

Usage:
    DRICS=/path/to/drics python3 -I docs/api/check_api.py

It writes the HTML and Markdown pages of `drics doc std` to a scratch directory, compares them
with docs/api/ file by file (every page there must be written, and no other page may be there,
except this script), then runs `drics test std --doc`. It prints one line per check and exits
with 1 if any failed. To update docs/api/ after changing a doc comment of src/std/:

    drics doc std -o docs/api && drics doc std --format md -o docs/api
"""
import difflib
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
TIMEOUT = 300


def run(drics, args):
    env = dict(os.environ)
    env.pop("DRICS_ENGINE", None)
    return subprocess.run([drics] + args, capture_output=True, text=True, timeout=TIMEOUT, env=env)


def main():
    drics = os.environ.get("DRICS")
    if not drics:
        print("set DRICS to the drics binary")
        return 2
    failed = 0
    with tempfile.TemporaryDirectory() as tmp:
        for fmt in ("html", "md"):
            p = run(drics, ["doc", "std", "--format", fmt, "-o", tmp])
            if p.returncode != 0:
                print(f"FAILED drics doc std --format {fmt}: exit {p.returncode}\n{p.stderr}")
                return 1
        want = sorted(os.listdir(tmp))
        have = sorted(f for f in os.listdir(HERE) if f != os.path.basename(__file__))
        for name in sorted(set(want) | set(have)):
            if name not in have:
                print(f"FAILED {name}: missing from docs/api/")
                failed += 1
                continue
            if name not in want:
                print(f"FAILED {name}: in docs/api/, but drics doc does not write it")
                failed += 1
                continue
            with open(os.path.join(tmp, name), encoding="utf-8") as f:
                new = f.read()
            with open(os.path.join(HERE, name), encoding="utf-8") as f:
                old = f.read()
            if new == old:
                print(f"ok     {name}")
            else:
                failed += 1
                print(f"FAILED {name}: out of date")
                diff = difflib.unified_diff(
                    old.splitlines(), new.splitlines(), "docs/api/" + name, "drics doc", lineterm=""
                )
                for line in list(diff)[:20]:
                    print("    " + line)
    p = run(drics, ["test", "std", "--doc"])
    total = p.stdout.strip().splitlines()[-1] if p.stdout.strip() else ""
    if p.returncode == 0:
        print(f"ok     doc tests of std: {total}")
    else:
        failed += 1
        print(f"FAILED doc tests of std: {total}\n{p.stdout}{p.stderr}")
    pages = len([f for f in os.listdir(HERE) if f != os.path.basename(__file__)])
    print(f"\n{pages} pages, {failed} failed")
    if failed:
        print("to update: drics doc std -o docs/api && drics doc std --format md -o docs/api")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
