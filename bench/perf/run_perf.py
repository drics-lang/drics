#!/usr/bin/env python3
"""The Drics speed suite: twenty CPU-bound programs, each written in Drics, Python, Rust, JavaScript,
Go and Swift with the same algorithm, timed against each other. The first ten are listed in
RESULTS.md; the ten added after them (December 2026) are nbody, binary_trees, fannkuch,
mandelbrot, wordfreq, tokenizer, pqueue, edit_distance, bigint and sets.

    python3 -I bench/perf/run_perf.py [--runs 5] [--drics PATH] [--only a,b] [--langs Drics,Python]
                                      [--summary] [--no-save] [--timeout SECONDS]
                                      [--native [OPT] [--release]] [--pin CPUS] [--best] [--name NAME]

Each program runs `--runs` times per language (default 5) and the median wall time is kept, with the
median CPU time (user + system) beside it. Start-up is measured separately, with `hello`, and is not
subtracted. Every language's output must be the same, or the run stops. Rust is compiled first with
`rustc -O` into target/perf/ (compile time not counted), Python runs as `python3 -I`, JavaScript as
`node FILE.js`, Drics as `drics run FILE.drc`, from $DRICS, `--drics`, or target/release/drics.

Go (0.9.18) is compiled with `go build` and its defaults (not stripped, as Rust is not), from
progs/PROG.go into target/perf/go-PROG, with only the standard library: GOPROXY=off, GOTOOLCHAIN=local,
and the build cache, GOPATH and Go's telemetry files under target/perf-go/ (delete it when done).
Go takes part when `go` is on PATH (or $GO names it); otherwise it is left out with a note. Go's
map is a hash table, like map.rs's HashMap; Go's standard library has no ordered map, so there is no
Go counterpart of map_btree.rs (see GO.md). Swift (0.9.18, SWIFT.md) is wired the same way: it
takes part when `swiftc` is on PATH (or $SWIFTC names it) and progs/PROG.swift exists for hello
and every program asked for, built with `swiftc -O` into target/perf/swift-PROG, with the module
cache and swiftc's temporary files under target/perf-swift/ (delete it when done). Swift's
Dictionary is a hash table too; its standard library has no ordered map either.

`--pin CPUS` runs every timed program under `taskset -c CPUS` (on a shared machine). `--best` uses
the fastest of the `--runs` runs instead of the median, in the table and the geomeans (both are
saved either way). `--name NAME` saves to results/NAME.json instead.

`--native` (0.9.5, RFC 0010 stage 1) adds a language, Native: the Drics program built
with `drics build FILE.drc -o target/perf/native-PROG` (at `-O2`, or OPT such as `-O3`, and `--release` if given;
build time not counted, as for Rust), then timed like the others. Only the programs `drics build` compiles so far
take part (0.9.5: fib and loop_sum; 0.9.6, stage 2: also records, listops, strings, parser,
spectral and hello; 0.9.7, stage 3: all ten; later, all of the second ten but sets, as `Set` is
not in the subset yet), and the results go to
results/<drics-version>-native.json. Drics's Map is ordered, so for `map` Rust is also timed with
an ordered BTreeMap (progs/map_btree.rs, "Rust BTreeMap"): the native geomean against Rust is given
both with map.rs's HashMap and, like for like, with the BTreeMap.

Results go to bench/perf/results/<drics-version>.json (unless `--no-save`), and a table is printed.
Since 0.9.25 each language's entry also has `max_s`, `stdev_s`, `cv` (standard deviation over mean)
and `peak_rss_kib` (peak memory, from one more run under GNU time, or null without it), and `builds` has, for
Native, Rust and Go, each program's build time and binary size; a second table prints them.
`--summary` prints, last, one line:

    SUMMARY: geomean Drics/Python = X.XX, Drics/Rust = Y, Drics/Go = Z

(with `, Native/Rust = A.AA, Native/Go = B.BB` after it under `--native`; Go only if it ran).

Only the Python standard library is used.
"""
import json
import math
import os
import platform
import shutil
import statistics
import resource
import subprocess
import tempfile
import sys
import time

PERF = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(PERF))
PROGS = os.path.join(PERF, "progs")
OUT = os.path.join(REPO, "target", "perf")
RESULTS = os.path.join(PERF, "results")
PROGRAMS = ["loop_sum", "fib", "sort", "strings", "map", "records", "closures", "parser",
            "spectral", "listops",
            "nbody", "binary_trees", "fannkuch", "mandelbrot", "wordfreq", "tokenizer", "pqueue",
            "edit_distance", "bigint", "sets"]
GO = os.environ.get("GO") or shutil.which("go")
GO_HOME = os.path.join(REPO, "target", "perf-go")
SWIFTC = os.environ.get("SWIFTC") or shutil.which("swiftc")
SWIFT_DIR = PROGS  # progs/PROG.swift, beside the other languages
SWIFT_HOME = os.path.join(REPO, "target", "perf-swift")
LANGS = (["Drics", "Python", "Rust", "JavaScript"] + (["Go"] if GO else [])
         + (["Swift"] if SWIFTC else []))
# The programs in `drics build`'s subset so far (RFC 0010; the first ten since stage 3, 0.9.7;
# sets is left out: `drics build` refuses `Set` with E651).
NATIVE_PROGRAMS = ["loop_sum", "fib", "sort", "strings", "map", "records", "closures", "parser",
                   "spectral", "listops", "nbody", "binary_trees", "fannkuch", "mandelbrot",
                   "wordfreq", "tokenizer", "pqueue", "edit_distance", "bigint", "hello"]


def go_env():
    """The environment for `go build`: the standard library only, nothing from the network, every
    cache under target/perf-go/."""
    env = dict(os.environ, GOCACHE=os.path.join(GO_HOME, "cache"),
               GOPATH=os.path.join(GO_HOME, "gopath"), GOMODCACHE=os.path.join(GO_HOME, "mod"),
               XDG_CONFIG_HOME=os.path.join(GO_HOME, "config"), GOPROXY="off",
               GOTOOLCHAIN="local", GOTELEMETRY="off", GOFLAGS="", GO111MODULE="")
    return env


def swift_env():
    """The environment for `swiftc`: its temporary files (and clang's module cache, besides
    `-module-cache-path`) under target/perf-swift/."""
    tmp = os.path.join(SWIFT_HOME, "tmp")
    os.makedirs(tmp, exist_ok=True)
    return dict(os.environ, TMPDIR=tmp, CLANG_MODULE_CACHE_PATH=os.path.join(SWIFT_HOME, "cache"))


def timed(cmd, timeout):
    """Runs `cmd` once: (wall seconds, cpu seconds, stdout)."""
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    t0 = time.perf_counter()
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    wall = time.perf_counter() - t0
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = (after.ru_utime - before.ru_utime) + (after.ru_stime - before.ru_stime)
    if r.returncode != 0:
        raise SystemExit(f"{' '.join(cmd)} failed ({r.returncode}): {r.stderr.strip()}")
    return wall, cpu, " ".join(r.stdout.split())


GNU_TIME = "/usr/bin/time"


def peak_rss(cmd, timeout):
    """The peak memory (RSS, KiB) of one more, untimed run of `cmd`, from GNU time, or None
    without it. Not from this script's own `wait4`: on Linux a child's peak includes this
    Python process's memory, which it shares until it runs `exec`, so nothing would show less
    than about 15 MiB; GNU time is small, so its children start near 1.4 MiB."""
    if not os.access(GNU_TIME, os.X_OK):
        return None
    with tempfile.NamedTemporaryFile("r", suffix=".rss") as f:
        r = subprocess.run([GNU_TIME, "-f", "%M", "-o", f.name] + cmd, capture_output=True,
                           timeout=timeout)
        if r.returncode != 0:
            return None
        return int(f.read().split()[-1])


def built(cmd, path, builds, lang, prog, **kw):
    """Runs a build command, and records how long it took and the size of what it made."""
    t0 = time.perf_counter()
    subprocess.run(cmd, check=True, capture_output=True, **kw)
    builds.setdefault(lang, {})[prog] = {"build_s": round(time.perf_counter() - t0, 3),
                                         "bytes": os.path.getsize(path)}


def commands(prog, drics):
    src = os.path.join(PROGS, prog)
    return {"Drics": [drics, "run", src + ".drc"],
            "Python": [sys.executable, "-I", src + ".py"],
            "Rust": [os.path.join(OUT, prog)],
            "Rust BTreeMap": [os.path.join(OUT, prog + "_btree")],
            "Native": [os.path.join(OUT, "native-" + prog)],
            "JavaScript": ["node", src + ".js"],
            "Go": [os.path.join(OUT, "go-" + prog)],
            "Swift": [os.path.join(OUT, "swift-" + prog)]}


def geomean(xs):
    xs = [x for x in xs if x and x > 0]
    return math.exp(sum(math.log(x) for x in xs) / len(xs)) if xs else float("nan")


def main(argv):
    runs, drics, only, langs = 5, os.environ.get("DRICS"), None, list(LANGS)
    summary, save, timeout = False, True, 1800
    native, native_opt, native_release = False, "-O2", False
    pin, stat, name = [], "median_s", None
    a = list(argv)
    while a:
        k = a.pop(0)
        if k == "--runs":
            runs = int(a.pop(0))
        elif k == "--drics":
            drics = a.pop(0)
        elif k == "--only":
            only = a.pop(0).split(",")
        elif k == "--langs":
            langs = a.pop(0).split(",")
        elif k == "--summary":
            summary = True
        elif k == "--no-save":
            save = False
        elif k == "--timeout":
            timeout = float(a.pop(0))
        elif k == "--native":
            native = True
            while a and (a[0].startswith("-O") or a[0] == "--release"):
                if a[0] == "--release":
                    native_release = bool(a.pop(0))
                else:
                    native_opt = a.pop(0)
        elif k == "--pin":
            pin = ["taskset", "-c", a.pop(0)]
        elif k == "--name":
            name = a.pop(0)
        elif k == "--best":
            stat = "min_s"
        else:
            raise SystemExit(f"unknown argument {k}\n\n{__doc__}")
    drics = os.path.abspath(drics or os.path.join(REPO, "target", "release", "drics"))
    programs = [p for p in PROGRAMS if only is None or p in only]
    if "Go" in langs and not GO:
        print("note: `go` is not on PATH; Go is left out", file=sys.stderr)
        langs.remove("Go")
    if "Swift" in langs:
        missing = [p for p in ["hello"] + programs
                   if not os.path.exists(os.path.join(SWIFT_DIR, p + ".swift"))]
        if not SWIFTC or missing:
            print("note: Swift is left out: " + ("`swiftc` is not on PATH" if not SWIFTC else
                  "no progs/" + ".swift, progs/".join(missing) + ".swift"), file=sys.stderr)
            langs.remove("Swift")
    if native:
        programs = [p for p in programs if p in NATIVE_PROGRAMS]
        if "Native" not in langs:
            langs.insert(1, "Native")
    os.makedirs(OUT, exist_ok=True)
    builds = {}
    if "Native" in langs:
        for p in [q for q in ["hello"] + programs if q in NATIVE_PROGRAMS]:
            built([drics, "build", os.path.join(PROGS, p + ".drc"), "-o",
                   os.path.join(OUT, "native-" + p), native_opt]
                  + (["--release"] if native_release else []),
                  os.path.join(OUT, "native-" + p), builds, "Native", p)
    if "Rust" in langs:
        for p in ["hello"] + programs + (["map_btree"] if native and "map" in programs else []):
            built(["rustc", "--edition", "2021", "-O", "-o", os.path.join(OUT, p),
                   os.path.join(PROGS, p + ".rs")], os.path.join(OUT, p), builds, "Rust", p)
    if "Go" in langs:
        for p in ["hello"] + programs:
            built([GO, "build", "-o", os.path.join(OUT, "go-" + p),
                   os.path.join(PROGS, p + ".go")], os.path.join(OUT, "go-" + p), builds, "Go", p,
                  env=go_env(), cwd=PROGS)
    if "Swift" in langs:
        os.makedirs(SWIFT_HOME, exist_ok=True)
        for p in ["hello"] + programs:
            subprocess.run([SWIFTC, "-O", "-module-cache-path", os.path.join(SWIFT_HOME, "cache"),
                            "-o", os.path.join(OUT, "swift-" + p),
                            os.path.join(SWIFT_DIR, p + ".swift")],
                           check=True, env=swift_env())
    version = subprocess.run([drics, "--version"], capture_output=True, text=True).stdout.split()[-1]
    res = {"drics_version": version, "drics": drics, "runs": runs,
           "when": time.strftime("%Y-%m-%d %H:%M"),
           "machine": {"platform": platform.platform(), "cpus": os.cpu_count(),
                       "load_avg": os.getloadavg()},
           "versions": {
               "python": sys.version.split()[0],
               "rustc": subprocess.run(["rustc", "--version"], capture_output=True,
                                       text=True).stdout.strip(),
               "node": subprocess.run(["node", "--version"], capture_output=True,
                                      text=True).stdout.strip(),
               "go": subprocess.run([GO, "version"], capture_output=True, text=True,
                                    env=go_env()).stdout.strip() if "Go" in langs else None,
               "swift": subprocess.run([SWIFTC, "--version"], capture_output=True,
                                       text=True).stdout.strip() if "Swift" in langs else None},
           "pin": " ".join(pin) or None, "stat": stat,
           "startup": {}, "programs": {}, "builds": builds}

    def measure(prog):
        outs, row = {}, {}
        extra = ["Rust BTreeMap"] if prog == "map" and native and "Rust" in langs else []
        for lang in langs + extra:
            if lang == "Native" and prog not in NATIVE_PROGRAMS:
                continue
            walls, cpus = [], []
            for _ in range(runs):
                w, c, out = timed(pin + commands(prog, drics)[lang], timeout)
                walls.append(w)
                cpus.append(c)
                outs[lang] = out
            sd = statistics.stdev(walls) if len(walls) > 1 else 0.0
            row[lang] = {"median_s": statistics.median(walls), "min_s": min(walls),
                         "max_s": max(walls), "stdev_s": sd,
                         "cv": sd / statistics.mean(walls),
                         "cpu_median_s": statistics.median(cpus), "cpu_min_s": min(cpus),
                         "peak_rss_kib": peak_rss(pin + commands(prog, drics)[lang], timeout),
                         "times_s": [round(t, 4) for t in walls]}
            if not summary:
                print(f"  {prog:9} {lang:10} {row[lang][stat]:8.3f} s", file=sys.stderr)
        if len(set(outs.values())) != 1:
            raise SystemExit(f"{prog}: outputs differ: {outs}")
        return outs[langs[0]], row

    _, res["startup"] = measure("hello")
    for p in programs:
        out, row = measure(p)
        res["programs"][p] = {"output": out, "times": row}

    def ratio(p, lang):
        t = res["programs"][p]["times"]
        if "Drics" in t and lang in t:
            return t["Drics"][stat] / t[lang][stat]
        return None

    res["geomean"] = {f"Drics/{lang}": geomean([ratio(p, lang) for p in programs])
                      for lang in langs if lang != "Drics"}
    if "Native" in langs:
        res["native_opt"] = native_opt + (" --release" if native_release else "")
        res["geomean"].update({f"Native/{lang}": geomean(
            [res["programs"][p]["times"]["Native"][stat] / res["programs"][p]["times"][lang][stat]
             for p in programs]) for lang in langs if lang != "Native"})
        if "Rust" in langs:
            def like(p):
                t = res["programs"][p]["times"]
                return t["Native"][stat] / t.get("Rust BTreeMap", t["Rust"])[stat]
            res["geomean"]["Native/Rust (map vs BTreeMap)"] = geomean([like(p) for p in programs])
    if save and "Drics" in langs and (only is None or native):
        os.makedirs(RESULTS, exist_ok=True)
        name = name or version + ("-native" if native else "")
        with open(os.path.join(RESULTS, name + ".json"), "w", encoding="utf-8") as f:
            json.dump(res, f, indent=1)
            f.write("\n")

    print(f"Drics {version}, {'fastest' if stat == 'min_s' else 'median'} of {runs} runs, wall seconds"
          f" (start-up included)" + (f", pinned with `{' '.join(pin)}`" if pin else "")
          + (f"; Native is `drics build` at {res['native_opt']}" if "Native" in langs else ""))
    over = [y for y in ("Drics", "Native") if y in langs]
    pairs = [(y, x) for y in over for x in langs if x != y and not (y == "Native" and x == "Drics")]
    head = "| program | " + " | ".join(langs) + " | " + " | ".join(f"{y}/{x}" for y, x in pairs) + " |"
    print(head)
    print("|" + "---|" * (head.count("|") - 1))

    def cell(t, x):
        return f"{t[x][stat]:.3f}" if x in t else ""

    def rel(t, y, x):
        return f"{t[y][stat] / t[x][stat]:.2f}" if y in t and x in t else ""

    for p in ["hello"] + programs:
        t = res["startup"] if p == "hello" else res["programs"][p]["times"]
        cells = [cell(t, x) for x in langs] + [rel(t, y, x) for y, x in pairs]
        print(f"| {p if p != 'hello' else 'start-up (hello)'} | " + " | ".join(cells) + " |")
        if "Rust BTreeMap" in t:
            b = dict(t, Rust=t["Rust BTreeMap"])
            cells = [cell(b, x) for x in langs] + [rel(b, y, x) for y, x in pairs]
            print("| map (Rust BTreeMap) | " + " | ".join(cells) + " |")
    print("| geomean | " + " | ".join("" for _ in langs) + " | " + " | ".join(
        f"{res['geomean'].get(f'{y}/{x}', float('nan')):.2f}" for y, x in pairs) + " |")
    if "Native/Rust (map vs BTreeMap)" in res["geomean"]:
        print(f"Native/Rust geomean with map against Rust's BTreeMap (like for like): "
              f"{res['geomean']['Native/Rust (map vs BTreeMap)']:.2f}")
    # Resources: peak memory, how much the runs vary, and for compiled
    # languages the build time and the binary's size.
    print()
    print("| program | " + " | ".join(f"{x} MiB" for x in langs) + " | "
          + " | ".join(f"{x} CV" for x in langs) + " |")
    print("|" + "---|" * (2 * len(langs) + 1))
    for p in programs:
        t = res["programs"][p]["times"]
        print(f"| {p} | " + " | ".join(f"{t[x]['peak_rss_kib'] / 1024:.1f}" if t.get(x, {}).get("peak_rss_kib") else ""
                                      for x in langs) + " | "
              + " | ".join(f"{100 * t[x]['cv']:.0f}%" if x in t else "" for x in langs) + " |")
    for x, b in builds.items():
        ps = [p for p in programs if p in b]
        if ps:
            print(f"{x}: build {geomean([b[p]['build_s'] for p in ps]):.2f} s and "
                  f"{geomean([b[p]['bytes'] for p in ps]) / 1024:.0f} KiB a program (geomeans)")
    if summary:
        g = res["geomean"]
        print(f"SUMMARY: geomean Drics/Python = {g.get('Drics/Python', float('nan')):.2f}, "
              f"Drics/Rust = {g.get('Drics/Rust', float('nan')):.0f}"
              + (f", Drics/Go = {g['Drics/Go']:.0f}" if "Drics/Go" in g else "")
              + "".join(f", Native/{x} = {g[f'Native/{x}']:.2f}" for x in ("Rust", "Go", "Swift")
                        if f"Native/{x}" in g))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
