"""Run every quality gate for the current Drics build and append one line to bench/HISTORY.md,
so each stage can be compared with the one before.

    python3 -I bench/stage_check.py [--label TEXT] [--no-cargo]

Gates: cargo fmt/clippy/test, examples/shop, DricsBench references, saved model answers
(tier 1 and 2, three models), the programs, fmt --check, the guide check, and the speed suite
(bench/perf/run_perf.py, if it exists). Only the Python standard library is used.
"""
import datetime
import json
import os
import re
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DRICS = os.path.join(REPO, "target", "release", "drics")


def sh(args, timeout=1200, env=None):
    p = subprocess.run(args, cwd=REPO, capture_output=True, text=True, timeout=timeout, env=env)
    return p.returncode, p.stdout + p.stderr


def last(text, pattern):
    hits = re.findall(pattern, text)
    return hits[-1] if hits else None


def doc_drift(version):
    """Problems where the docs no longer match the build: the version in Cargo.toml, the README
    title and `drics version`; and error codes listed in only one of the README's diagnostics
    table and docs/reference/diagnostics.md (retired codes are listed in both)."""
    probs = []
    cargo = open(os.path.join(REPO, "Cargo.toml"), encoding="utf-8").read()
    m = re.search(r'^version = "([^"]+)"', cargo, re.M)
    cv = m.group(1) if m else "?"
    readme = open(os.path.join(REPO, "README.md"), encoding="utf-8").read()
    m = re.search(r"^# Drics \(prototype ([^)]+)\)", readme, re.M)
    rv = m.group(1) if m else "?"
    if not (cv == rv == version):
        probs.append(f"version: Cargo.toml {cv}, README {rv}, drics {version}")
    ref = open(os.path.join(REPO, "docs", "reference", "diagnostics.md"), encoding="utf-8").read()
    def codes(text):
        found = set()
        for cell in re.findall(r"^\| ([^|]+)\|", text, re.M):
            for a, b in re.findall(r"([EWRLP]\d{3})(?:`?\s*(?:–|-|to)\s*`?([EWRLP]\d{3}))?", cell):
                if b and a[0] == b[0]:
                    found.update(f"{a[0]}{n:03d}" for n in range(int(a[1:]), int(b[1:]) + 1))
                else:
                    found.add(a)
        return found
    a = codes(readme)
    b = codes(ref)
    if a - b:
        probs.append("only in README: " + ",".join(sorted(a - b)))
    if b - a:
        probs.append("only in reference: " + ",".join(sorted(b - a)))
    return probs


def saved_scores(folder, tier, env):
    """Score the saved model answers in folder on the tier's tasks they cover. The saved answers
    are for tasks 001-055 only, so tasks without an answer file (056-170 and later) are left out
    instead of counted as failures. Returns the number passed (as earlier rows of HISTORY.md show it),
or None if run_all gave no JSON."""
    _, out = sh([sys.executable, "-I", "bench/run_all.py", "--json", "--tier", str(tier), folder], env=env)
    try:
        results = json.loads(out[out.index("{"):])["results"]
    except (ValueError, KeyError):
        return None
    have = [r for r in results if os.path.isfile(os.path.join(REPO, folder, r["task"] + ".drc"))]
    return sum(r["ok"] for r in have)


def saved_answers(env):
    """The "saved" column: h/s/o tier-1 and tier-2 scores of the saved model answers."""
    saved = []
    for m in ["haiku", "sonnet", "opus"]:
        a = saved_scores(f"bench/results/v0.3/{m}/attempt1", 1, env)
        b = saved_scores(f"bench/results/v0.3-tier2/{m}/attempt1", 2, env)
        saved.append(f"{m[0]}{a}+{b}")
    return " ".join(saved)


def main(argv):
    label = ""
    if "--label" in argv:
        label = argv[argv.index("--label") + 1]
    row = {}
    ok = True
    if "--no-cargo" not in argv:
        for name, cmd in [("fmt", ["cargo", "fmt", "--check"]),
                          ("clippy", ["cargo", "clippy", "-q", "--all-targets", "--", "-D", "warnings"])]:
            code, _ = sh(cmd)
            row[name] = "ok" if code == 0 else "FAIL"
            ok &= code == 0
        code, out = sh(["cargo", "test", "-q"])
        passed = sum(int(n) for n in re.findall(r"ok\. (\d+) passed", out))
        failed = sum(int(n) for n in re.findall(r"(\d+) failed", out))
        row["tests"] = f"{passed}" + ("" if code == 0 else f" ({failed} failed)")
        ok &= code == 0
        code, _ = sh(["cargo", "build", "-q", "--release"])
        ok &= code == 0
    _, ver = sh([DRICS, "--version"])
    row["version"] = ver.strip().split()[-1] if ver.strip() else "?"
    _, out = sh([DRICS, "test", "examples/shop.drc"])
    row["shop"] = last(out, r"(\d+ passed, \d+ failed)") or "FAIL"
    env = dict(os.environ, DRICS=DRICS)
    _, out = sh([sys.executable, "-I", "bench/run_all.py"], env=env)
    row["bench"] = last(out, r"tier 1: \d+/\d+  tier 2: \d+/\d+") or "FAIL"
    row["saved"] = saved_answers(env)
    progs = []
    for p in ["loglens", "rules", "todo"]:
        _, out = sh([DRICS, "test", f"programs/{p}/{p}.drc"])
        progs.append(last(out, r"(\d+) passed, 0 failed") or "FAIL")
    props = []
    for p in sorted(os.listdir(os.path.join(REPO, "programs"))):
        if not os.path.isfile(os.path.join(REPO, "programs", p, f"{p}.drc")):
            continue
        _, out = sh([DRICS, "test", "--props", f"programs/{p}/{p}.drc"])
        props.append(last(out, r"props \(seed \d+\): (\d+) passed, 0 failed") or "FAIL")
    row["programs"] = "/".join(progs) + " props " + "/".join(props)
    code, _ = sh([DRICS, "fmt", "--check", "examples", "programs", "src/std"])
    row["fmt"] = "ok" if code == 0 else "FAIL"
    _, out = sh([sys.executable, "-I", "-B", "bench/guide/check_guide.py"], env=env)
    row["guide"] = "ok" if re.search(r", 0 failures", out) else "FAIL"
    drift = doc_drift(row["version"])
    row["docs"] = "ok" if not drift else "DRIFT: " + "; ".join(drift)
    perf = os.path.join(REPO, "bench", "perf", "run_perf.py")
    if os.path.exists(perf):
        _, out = sh([sys.executable, "-I", perf, "--summary"], timeout=3600, env=env)
        row["speed"] = last(out, r"SUMMARY: (.*)") or "?"
    stamp = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
    hist = os.path.join(REPO, "bench", "HISTORY.md")
    cols = ["version", "tests", "fmt", "clippy", "shop", "bench", "saved", "programs", "guide", "docs", "speed"]
    if not os.path.exists(hist):
        with open(hist, "w", encoding="utf-8") as f:
            f.write("# Stage history\n\nOne line per `python3 -I bench/stage_check.py` run.\n\n")
            f.write("| when | label | " + " | ".join(cols) + " |\n")
            f.write("|" + "---|" * (len(cols) + 2) + "\n")
    with open(hist, "a", encoding="utf-8") as f:
        f.write(f"| {stamp} | {label} | " + " | ".join(str(row.get(c, "-")) for c in cols) + " |\n")
    for c in cols:
        print(f"{c:9} {row.get(c, '-')}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
