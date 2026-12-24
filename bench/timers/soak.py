#!/usr/bin/env python3
"""Clock (c): the 72-hour runtime soak (docs/PRODUCTION.md Section 14, bench/timers/POLICY.md).

Runs the soak programs in bench/timers/soak/ as long-lived event loops, fed one event per line
on standard input at a fixed rate:
  events-native, docs-native   built with the frozen `drics build -O2`, DRICS_LEAK_CHECK=1
  events-vm, docs-vm, files-vm  the frozen `drics run` (files-vm uses std.fs, std.regex and
                                std.time, which native code refuses with E651)
Every minute it samples each process's RSS into logs/soak-rss.tsv. A process fails when:
  * it exits before the end (a crash, a run-time error, a signal);
  * its RSS grows beyond GROWTH x baseline + SLACK_MIB, where the baseline is its largest RSS
    in minutes 15 to 30 (after warm-up);
  * (native) the hourly leak-check run (LEAK_EVENTS events, then `quit`) exits with 3 or any
    other non-zero code, or the final `quit` after 72 hours does.
A soak cannot be paused: if this driver is restarted, the 72 hours start again (POLICY.md).

Run with `python3 -I bench/timers/soak.py` (soak.sh does).
"""

import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
VERSION = open(os.path.join(HERE, "bin", "VERSION")).read().strip()
DRICS = os.path.join(HERE, "bin", f"drics-{VERSION}")
WORK = os.path.join(ROOT, "target", "timers", "soak")
LOGDIR = os.path.join(HERE, "logs", "soak")
LOG = os.path.join(HERE, "logs", "soak.log")
RSS = os.path.join(HERE, "logs", "soak-rss.tsv")
STATE = os.path.join(HERE, "state", "soak.json")
HOURS = float(os.environ.get("SOAK_HOURS", "72"))
RATE = int(os.environ.get("SOAK_RATE", "100"))  # events per second per process
GROWTH, SLACK_MIB = 1.25, 8
BASE_FROM, BASE_TO = 15 * 60, 30 * 60
LEAK_EVENTS = 20000


def log(msg):
    with open(LOG, "a") as f:
        f.write(time.strftime("%Y-%m-%d %H:%M:%S") + " " + msg + "\n")


def rss_kib(pid):
    try:
        with open(f"/proc/{pid}/status") as f:
            for line in f:
                if line.startswith("VmRSS:"):
                    return int(line.split()[1])
    except OSError:
        return None
    return None


def build(name):
    out = os.path.join(WORK, "build", name)
    src = os.path.join(HERE, "soak", name + ".drc")
    r = subprocess.run([DRICS, "build", src, "-O2", "-o", out], capture_output=True, text=True)
    if r.returncode != 0:
        log(f"FAILURE: drics build {name}.drc failed: {r.stderr[-2000:]}")
        sys.exit(1)
    return out


def main():
    os.makedirs(os.path.join(WORK, "build"), exist_ok=True)
    os.makedirs(LOGDIR, exist_ok=True)
    files_dir = os.path.join(WORK, "files")
    native = {n: build(n) for n in ("events", "docs")}
    specs = {
        "events-native": ([native["events"]], True),
        "docs-native": ([native["docs"]], True),
        "events-vm": ([DRICS, "run", os.path.join(HERE, "soak", "events.drc"), "--allow", "Io"], False),
        "docs-vm": ([DRICS, "run", os.path.join(HERE, "soak", "docs.drc"), "--allow", "Io"], False),
        "files-vm": ([DRICS, "run", os.path.join(HERE, "soak", "files.drc"), "--allow",
                      f"Io,Env,Clock,File:{files_dir}", "--", files_dir], False),
    }
    start = time.time()
    end = start + HOURS * 3600
    procs, info = {}, {}
    env = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "DRICS_LEAK_CHECK": "1"}
    for name, (cmd, is_native) in specs.items():
        out = open(os.path.join(LOGDIR, name + ".out"), "w")
        err = open(os.path.join(LOGDIR, name + ".err"), "w")
        procs[name] = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=out, stderr=err,
                                       env=env, cwd=WORK, text=True)
        info[name] = {"pid": procs[name].pid, "native": is_native, "events": 0, "rss_kib": None,
                      "baseline_kib": None, "max_kib": 0, "status": "running", "leak_checks": 0}
    log(f"start: {VERSION}, {len(procs)} processes "
        + ", ".join(f"{n} pid {p.pid}" for n, p in procs.items())
        + f", {RATE} events/s each, until {time.strftime('%Y-%m-%d %H:%M', time.localtime(end))}")
    with open(RSS, "a") as f:
        f.write("# start " + time.strftime("%Y-%m-%dT%H:%M:%S") + "\ttime\tminutes\t"
                + "\t".join(procs) + "\n")
    failures = []
    tick = 0.25
    per_tick = max(1, int(RATE * tick))
    batch = "e\n" * per_tick
    next_sample = start + 60
    next_leak = start + 3600
    baseline_samples = {n: [] for n in procs}

    def fail(name, why):
        failures.append(f"{name}: {why}")
        info[name]["status"] = "FAILED: " + why
        log(f"FAILURE {name}: {why}")

    def save():
        st = {"version": VERSION, "started": time.strftime("%Y-%m-%dT%H:%M:%S%z", time.localtime(start)),
              "ends": time.strftime("%Y-%m-%dT%H:%M:%S%z", time.localtime(end)),
              "hours_done": round((time.time() - start) / 3600, 3), "hours_target": HOURS,
              "driver_pid": os.getpid(), "failures": failures, "processes": info,
              "updated": time.strftime("%Y-%m-%dT%H:%M:%S%z")}
        with open(STATE + ".tmp", "w") as f:
            json.dump(st, f, indent=1)
        os.replace(STATE + ".tmp", STATE)

    save()
    while time.time() < end:
        for name, p in procs.items():
            if info[name]["status"] != "running" and p.poll() is not None:
                continue
            if p.poll() is not None:
                tail = open(os.path.join(LOGDIR, name + ".err")).read()[-500:]
                fail(name, f"exited early with {p.returncode}: {tail.strip()}")
                continue
            try:
                p.stdin.write(batch)
                p.stdin.flush()
                info[name]["events"] += per_tick
            except (BrokenPipeError, OSError):
                pass
        now = time.time()
        if now >= next_sample:
            next_sample += 60
            el = now - start
            row = []
            for name, p in procs.items():
                r = rss_kib(p.pid) if p.poll() is None else None
                row.append(str(r) if r is not None else "-")
                if r is None:
                    continue
                i = info[name]
                i["rss_kib"] = r
                i["max_kib"] = max(i["max_kib"], r)
                if BASE_FROM <= el <= BASE_TO:
                    baseline_samples[name].append(r)
                elif el > BASE_TO and i["baseline_kib"] is None and baseline_samples[name]:
                    i["baseline_kib"] = max(baseline_samples[name])
                b = i["baseline_kib"]
                if b and i["status"] == "running" and r > b * GROWTH + SLACK_MIB * 1024:
                    fail(name, f"RSS grew from {b} KiB (baseline) to {r} KiB after {el / 3600:.2f} h")
            with open(RSS, "a") as f:
                f.write(f"\t{time.strftime('%Y-%m-%dT%H:%M:%S')}\t{el / 60:.0f}\t" + "\t".join(row) + "\n")
            save()
        if now >= next_leak:
            next_leak += 3600
            for n, exe in native.items():
                r = subprocess.run([exe], input="e\n" * LEAK_EVENTS + "quit\n", capture_output=True,
                                   text=True, env=env, cwd=WORK)
                info[f"{n}-native"]["leak_checks"] += 1
                if r.returncode != 0:
                    fail(f"{n}-native", f"hourly leak-check run exited {r.returncode}"
                         + (" (3: objects left at exit, a leak)" if r.returncode == 3 else "")
                         + f": {r.stderr[-300:].strip()}")
            log(f"hourly: {(now - start) / 3600:.1f} h, leak checks ok so far: {not failures}, RSS KiB "
                + ", ".join(f"{n} {i['rss_kib']}" for n, i in info.items()))
        time.sleep(tick)
    # The end: ask each to stop; a native one runs its leak check at this normal exit.
    for name, p in procs.items():
        if p.poll() is None:
            try:
                p.stdin.write("quit\n")
                p.stdin.close()
            except OSError:
                pass
    for name, p in procs.items():
        try:
            rc = p.wait(timeout=300)
        except subprocess.TimeoutExpired:
            p.kill()
            rc = "timeout"
        if info[name]["status"] == "running":
            if rc == 0:
                info[name]["status"] = "passed"
            else:
                fail(name, f"final quit exited {rc}" + (" (3: a leak)" if rc == 3 else ""))
    save()
    log(f"END after {(time.time() - start) / 3600:.2f} h: " + ("PASS" if not failures else "FAIL: " + "; ".join(failures)))


if __name__ == "__main__":
    main()
