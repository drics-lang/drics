#!/usr/bin/env python3
"""Differential test of Drics's two engines: the tree-walker (`DRICS_ENGINE=tree`, the reference
semantics) and the bytecode VM (`DRICS_ENGINE=vm`).

    python3 -I bench/perf/diff_engines.py [--drics PATH] [--only SUBSTR] [--jobs N]
                                         [--no-files] [--no-bench] [--timeout SECONDS]

1. Every `.drc` file in the repository (outside target/) is run with `drics check`, `drics run`
   and `drics test` under each engine, and the exit code, stdout and stderr must be identical.
   Each engine runs in its own copy of the repository (under target/perf/engines/), from the
   copy's root, so that a program that writes files changes only its copy, and both copies see
   the same files. Programs that call `write_file` run one at a time, in a fixed order; the
   others run `--jobs` at a time. A run that differs is run again on the tree-walker: when the
   tree-walker disagrees with itself (the program reads the clock, say), the file is reported
   as nondeterministic, not as a mismatch.
2. DricsBench (`bench/run_all.py --json`) scores the reference solutions and the saved model
   answers under each engine; the scores and every failure message must be identical.

Exits 1 if anything differs. Only the Python standard library is used.
"""
import concurrent.futures
import json
import os
import re
import shutil
import subprocess
import sys

PERF = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(PERF))
WORK = os.path.join(REPO, "target", "perf", "engines")
ENGINES = ["tree", "vm"]
COMMANDS = ["check", "run", "test"]
SOLUTIONS = [("1", "bench/reference"), ("2", "bench/reference")] + [
    (tier, f"{base}/{m}/attempt1")
    for tier, base in [("1", "bench/results/v0.3"), ("2", "bench/results/v0.3-tier2")]
    for m in ["haiku", "sonnet", "opus"]
]


def drc_files(only):
    out = []
    for root, dirs, files in os.walk(REPO):
        dirs[:] = sorted(d for d in dirs if d not in ("target", ".git", "__pycache__"))
        if os.path.relpath(root, REPO).startswith("target"):
            continue
        for f in sorted(files):
            if f.endswith(".drc"):
                rel = os.path.relpath(os.path.join(root, f), REPO)
                if only is None or only in rel:
                    out.append(rel)
    return sorted(out)


def copy_repo(engine):
    dest = os.path.join(WORK, engine)
    if os.path.exists(dest):
        shutil.rmtree(dest)
    shutil.copytree(REPO, dest, symlinks=True,
                    ignore=shutil.ignore_patterns("target", ".git", "__pycache__"))
    return dest


def run_one(drics, engine, cwd, cmd, rel, timeout):
    env = dict(os.environ, DRICS_ENGINE=engine)
    env.pop("DRICS_VM_REPORT", None)
    try:
        r = subprocess.run([drics, cmd, rel], cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                           capture_output=True, timeout=timeout)
        return (r.returncode, r.stdout.decode("utf-8", "replace"),
                r.stderr.decode("utf-8", "replace"))
    except subprocess.TimeoutExpired:
        return ("timeout", "", "")


def run_engine(drics, engine, files, writers, jobs, timeout):
    """{(file, cmd): (code, stdout, stderr)} for one engine, in its own copy."""
    cwd = copy_repo(engine)
    out = {}
    tasks = [(f, c) for f in files if f not in writers for c in COMMANDS]
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as ex:
        futs = {ex.submit(run_one, drics, engine, cwd, c, f, timeout): (f, c) for f, c in tasks}
        for fut in concurrent.futures.as_completed(futs):
            out[futs[fut]] = fut.result()
    for f in files:
        if f in writers:
            for c in COMMANDS:
                out[(f, c)] = run_one(drics, engine, cwd, c, f, timeout)
    return out, cwd


def show(res):
    code, so, se = res
    return f"exit {code}\n--- stdout\n{so}--- stderr\n{se}"


def diff_files(drics, only, jobs, timeout):
    files = drc_files(only)
    writers = set()
    for f in files:
        with open(os.path.join(REPO, f), encoding="utf-8", errors="replace") as fh:
            if "write_file" in fh.read():
                writers.add(f)
    print(f"{len(files)} .drc files, {len(files) * len(COMMANDS)} runs per engine "
          f"({len(writers)} files that write files run one at a time)")
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex:
        a = ex.submit(run_engine, drics, "tree", files, writers, max(1, jobs // 2), timeout)
        b = ex.submit(run_engine, drics, "vm", files, writers, max(1, jobs // 2), timeout)
        (tree, tree_cwd), (vm, _) = a.result(), b.result()
    same, mismatches, unstable = 0, [], []
    for key in sorted(tree):
        if tree[key] == vm[key]:
            same += 1
            continue
        f, c = key
        again = run_one(drics, "tree", tree_cwd, c, f, timeout)
        if again != tree[key]:
            unstable.append(key)
        else:
            mismatches.append(key)
    print(f"files: {same} identical, {len(unstable)} nondeterministic on the tree-walker itself, "
          f"{len(mismatches)} different")
    for f, c in unstable:
        print(f"  nondeterministic: drics {c} {f}")
    for f, c in mismatches[:20]:
        print(f"\nDIFFERENT: drics {c} {f}\n== tree\n{show(tree[(f, c)])}== vm\n{show(vm[(f, c)])}")
    return not mismatches


def strip_times(text):
    # The scorer writes each solution to a fresh temporary folder, whose name differs per run.
    text = re.sub(r"dricsbench-[A-Za-z0-9_]+", "dricsbench-TMP", text)
    data = json.loads(text)
    for r in data.get("results", []):
        r.pop("seconds", None)
    return json.dumps(data, indent=1, sort_keys=True)


def diff_bench(drics):
    ok = True
    for tier, sols in SOLUTIONS:
        outs = {}
        for engine in ENGINES:
            env = dict(os.environ, DRICS_ENGINE=engine, DRICS=drics)
            r = subprocess.run([sys.executable, "-I", "bench/run_all.py", sols, "--tier", tier,
                                "--json"], cwd=REPO, env=env, capture_output=True, text=True,
                               timeout=3600)
            outs[engine] = strip_times(r.stdout)
        summary = json.loads(outs["tree"])["summary"]
        verdict = "identical" if outs["tree"] == outs["vm"] else "DIFFERENT"
        ok &= outs["tree"] == outs["vm"]
        print(f"bench tier {tier} {sols}: {summary['solved']}/{summary['total']}, {verdict}")
        if outs["tree"] != outs["vm"]:
            for line in difflib_lines(outs["tree"], outs["vm"]):
                print("  " + line)
    return ok


def difflib_lines(a, b):
    import difflib
    return list(difflib.unified_diff(a.splitlines(), b.splitlines(), "tree", "vm", lineterm=""))[:60]


def main(argv):
    drics = os.environ.get("DRICS") or os.path.join(REPO, "target", "release", "drics")
    only, jobs, files, bench, timeout = None, os.cpu_count() or 4, True, True, 60
    a = list(argv)
    while a:
        k = a.pop(0)
        if k == "--drics":
            drics = a.pop(0)
        elif k == "--only":
            only = a.pop(0)
        elif k == "--jobs":
            jobs = int(a.pop(0))
        elif k == "--no-files":
            files = False
        elif k == "--no-bench":
            bench = False
        elif k == "--timeout":
            timeout = int(a.pop(0))
        else:
            raise SystemExit(__doc__)
    drics = os.path.abspath(drics)
    ok = True
    if files:
        ok &= diff_files(drics, only, jobs, timeout)
    if bench:
        ok &= diff_bench(drics)
    print("RESULT: " + ("the engines agree" if ok else "the engines DIFFER"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
